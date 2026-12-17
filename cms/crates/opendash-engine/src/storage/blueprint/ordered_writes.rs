use std::collections::BTreeSet;

use opendash_core::blueprint::BlueprintEntrySpec;

use super::references::{self, Plan};
use super::*;
use sqlx::{Sqlite, Transaction};

pub(super) fn remap(err: BlueprintApplyError, roots: &[&str]) -> BlueprintApplyError {
    let adjust = |s: &mut String| {
        if let Some((i, rest)) = s.strip_prefix("entries[").and_then(|s| s.split_once(']'))
            && let Ok(index) = i.parse::<usize>()
            && let Some(root) = roots.get(index)
        {
            *s = format!("{root}{rest}")
        }
    };
    match err {
        BlueprintApplyError::Builder(mut list, t) => {
            for d in &mut list {
                adjust(&mut d.path);
                if let Some(path) = &mut d.related_path {
                    adjust(path)
                }
            }
            BlueprintApplyError::Builder(list, t)
        }
        BlueprintApplyError::Validation(mut list) => {
            for d in &mut list {
                adjust(&mut d.path)
            }
            BlueprintApplyError::Validation(list)
        }
        other => other,
    }
}

pub(super) async fn preview(
    conn: &mut sqlx::SqliteConnection,
    bp: &SiteBlueprintV1,
    locale: &preflight::PreflightLocalePlan,
    media: &media::IngestedBlueprintMedia,
    forms: &BTreeMap<String, i64>,
    next: Option<&builder_preflight::Candidate>,
    allow_initial: bool,
) -> Result<references::Bindings, BlueprintApplyError> {
    let default = &locale.effective_default_locale;
    let plan = references::plan(conn, bp, default, Some(locale), next).await?;
    let mut projected = bp.clone();
    projected.entries.extend(references::products(bp));
    for (i, entry) in projected.entries.iter_mut().enumerate() {
        *entry = plan.entry(i, entry)?;
    }
    plan.resolve_options(&mut projected)?;
    let paths: Vec<_> = (0..projected.entries.len()).map(|i| plan.path(i)).collect();
    builder_preflight::validate(
        conn,
        &projected,
        default,
        media,
        forms,
        next,
        false,
        plan.has_refs(),
        allow_initial,
        false,
    )
    .await
    .map_err(|e| remap(e, &paths))?;
    preflight::validate_dry_run_placeholders(&projected, &media.media_map, forms)
        .map_err(|e| remap(e, &paths))?;
    super::preflight_terms::validate_dry_run_term_media_in_conn(conn, bp, media).await?;
    Ok(plan.bindings())
}

#[allow(clippy::too_many_arguments)]
async fn materialize_node(
    tx: &mut Transaction<'_, Sqlite>,
    bp: &SiteBlueprintV1,
    products: &[BlueprintEntrySpec],
    plan: &Plan,
    i: usize,
    locale: &str,
    media: &media::IngestedBlueprintMedia,
    forms: &BTreeMap<String, i64>,
    mode: BlueprintApplyMode,
    package: bool,
    allow_initial: bool,
    treat_as_new_stub: bool,
) -> Result<(), BlueprintApplyError> {
    let entry = if i < bp.entries.len() {
        &bp.entries[i]
    } else {
        &products[i - bp.entries.len()]
    };
    plan.ensure_ready(Some(i))?;
    let resolved = plan.entry(i, entry)?;
    let root = plan.path(i);
    let mut single: SiteBlueprintV1 =
        serde_json::from_value(json!({"blueprint_version":1})).expect("empty V1");
    single.entries = vec![resolved];
    builder_preflight::validate(
        tx,
        &single,
        locale,
        media,
        forms,
        None,
        true,
        false,
        allow_initial,
        treat_as_new_stub,
    )
    .await
    .map_err(|e| remap(e, &[root]))?;
    if i < bp.entries.len() {
        entries::upsert_entries_in_tx(
            tx,
            &single.entries,
            locale,
            &media.media_map,
            forms,
            package,
        )
        .await
        .map_err(|e| remap(e, &[root]))?;
    } else {
        let j = i - bp.entries.len();
        let mut p = bp.commerce.as_ref().unwrap().products[j].clone();
        let resolved = single.entries.pop().unwrap();
        p.fields = resolved.fields;
        p.builder_blocks = resolved.builder_blocks;
        commerce::apply_product_in_tx(tx, &p, j, locale, &media.media_map, forms, mode, package)
            .await
            .map_err(|e| remap(e, &[root]))?;
    }
    Ok(())
}

pub(super) async fn write(
    tx: &mut Transaction<'_, Sqlite>,
    bp: &SiteBlueprintV1,
    locale: &str,
    media: &media::IngestedBlueprintMedia,
    forms: &BTreeMap<String, i64>,
    mode: BlueprintApplyMode,
    expected: &references::Bindings,
    package: bool,
    allow_initial: bool,
) -> Result<SiteBlueprintV1, BlueprintApplyError> {
    for (ty, loc, slug) in references::implicit(bp, locale) {
        commerce::ensure_term_exists_in_tx(tx, &ty, &loc, &slug).await?;
    }
    for menu in &bp.menus {
        sqlx::query("INSERT INTO site_menus (menu_key,title,version,origin_provenance) VALUES (?,?,1,'blueprint') ON CONFLICT(menu_key) DO NOTHING")
         .bind(&menu.key).bind(menu.title.trim()).execute(&mut **tx).await?;
    }
    let mut plan: Plan = references::plan(tx, bp, locale, None, None).await?;
    plan.check(expected)?;
    let products = references::products(bp);
    for &i in &std::mem::take(&mut plan.order) {
        materialize_node(
            tx,
            bp,
            &products,
            &plan,
            i,
            locale,
            media,
            forms,
            mode,
            package,
            allow_initial,
            false,
        )
        .await?;
        plan.written(tx, i).await?;
    }
    let cyclic = std::mem::take(&mut plan.cyclic);
    if !cyclic.is_empty() {
        let mut newly_stubbed = BTreeSet::new();
        for &i in &cyclic {
            let entry = if i < bp.entries.len() {
                &bp.entries[i]
            } else {
                &products[i - bp.entries.len()]
            };
            let loc = entry.locale.as_deref().unwrap_or(locale);
            if entries::ensure_cyclic_stub_in_tx(
                tx,
                &entry.content_type,
                &entry.slug,
                &entry.title,
                loc,
                entry.page_layout_key.as_deref(),
                mode,
            )
            .await?
            {
                newly_stubbed.insert(i);
            }
        }
        for &i in &cyclic {
            plan.written(tx, i).await?;
        }
        for &i in &cyclic {
            materialize_node(
                tx,
                bp,
                &products,
                &plan,
                i,
                locale,
                media,
                forms,
                mode,
                package,
                allow_initial,
                newly_stubbed.contains(&i),
            )
            .await?;
        }
    }
    plan.check(expected)?;
    plan.ensure_ready(None)?;
    let mut resolved = bp.clone();
    plan.resolve_options(&mut resolved)?;
    Ok(resolved)
}
