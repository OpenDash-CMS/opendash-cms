use std::collections::{BTreeMap, BTreeSet};

use opendash_core::{
    api_auth::ApiScope,
    blueprint::{
        BlueprintApplyMode, BlueprintContactFormSpec, BlueprintFieldError, BlueprintMenuItemSpec,
        SiteBlueprintV1,
    },
    hooks::sanitize_plain_text,
};
use serde_json::Value;
use sqlx::SqliteConnection;

use super::{BlueprintApplyError, commerce, forms};

#[derive(Debug, Clone)]
pub(super) struct PreflightLocalePlan {
    pub current_default_locale: String,
    pub effective_default_locale: String,
    pub switching_default: bool,
}

#[derive(Debug, Clone)]
pub(super) struct MediaMetadataPatch {
    pub idx: usize,
    pub media_id: String,
    pub expected_version: i64,
    pub title: Option<String>,
    pub alt: Option<String>,
}

pub fn required_blueprint_scopes(bp: &SiteBlueprintV1) -> Vec<ApiScope> {
    let mut scopes = vec![ApiScope::DesignWrite];
    let mut push = |scope: ApiScope| {
        if !scopes.contains(&scope) {
            scopes.push(scope);
        }
    };
    if !bp.content_types.is_empty() || !bp.field_groups.is_empty() || !bp.taxonomies.is_empty() {
        push(ApiScope::SchemaWrite);
    }
    if !bp.terms.is_empty() || !bp.entries.is_empty() {
        push(ApiScope::ContentWrite);
    }
    if bp
        .entries
        .iter()
        .any(|e| e.status.as_deref() != Some("draft"))
    {
        push(ApiScope::ContentPublish);
    }
    if bp.media.iter().any(|m| {
        m.data_base64.is_some() || (m.media_id.is_some() && (m.title.is_some() || m.alt.is_some()))
    }) {
        push(ApiScope::MediaWrite);
    }
    if super::references::needs_read(bp)
        || bp
            .media
            .iter()
            .any(|m| m.media_id.is_some() && m.title.is_none() && m.alt.is_none())
    {
        push(ApiScope::ContentRead);
    }
    if let Some(c) = &bp.commerce
        && !c.products.is_empty()
    {
        push(ApiScope::ContentWrite);
        if c.products
            .iter()
            .any(|p| p.status.as_deref() != Some("draft"))
        {
            push(ApiScope::ContentPublish);
        }
    }
    scopes
}

pub(super) async fn prepare_blueprint_preflight_in_conn(
    conn: &mut SqliteConnection,
    blueprint: &SiteBlueprintV1,
    mode: BlueprintApplyMode,
) -> Result<PreflightLocalePlan, BlueprintApplyError> {
    let plan = validate_site_locale_and_timezone_in_conn(conn, blueprint).await?;
    validate_explicit_locales_in_conn(conn, blueprint, &plan).await?;
    if mode == BlueprintApplyMode::CreateOnly {
        check_create_only_conflicts_in_conn(conn, blueprint, &plan).await?;
    }
    check_trashed_entry_collisions_in_conn(conn, blueprint, &plan).await?;
    validate_reading_target_in_conn(conn, blueprint, &plan).await?;
    validate_menu_targets_in_conn(conn, blueprint, &plan).await?;
    super::entry_terms::check(conn, blueprint, &plan, false).await?;
    Ok(plan)
}

async fn validate_site_locale_and_timezone_in_conn(
    conn: &mut SqliteConnection,
    blueprint: &SiteBlueprintV1,
) -> Result<PreflightLocalePlan, BlueprintApplyError> {
    let active_locales: Vec<(String, String, bool)> = sqlx::query_as(
        "SELECT code, bcp47_tag, is_default
           FROM site_locales
          WHERE deleted_at IS NULL
          ORDER BY is_default DESC, position ASC",
    )
    .fetch_all(&mut *conn)
    .await?;
    let (current_default_locale, current_default_tag) = active_locales
        .iter()
        .find(|(_, _, is_def)| *is_def)
        .map(|(code, tag, _)| (code.clone(), tag.clone()))
        .unwrap_or_else(|| ("en".to_owned(), "en".to_owned()));

    let mut effective_default_locale = current_default_locale.clone();
    let mut switching_default = false;
    if let Some(site) = &blueprint.site {
        if let Some(tz) = site.timezone.as_deref()
            && !crate::storage::settings::is_current_timezone(tz)
        {
            return Err(BlueprintApplyError::Validation(vec![BlueprintFieldError {
                path: "site.timezone".into(),
                message: format!("Unsupported timezone '{tz}'."),
            }]));
        }
        if let Some(raw_lang) = site.content_language.as_deref() {
            let (new_code, new_tag) = crate::storage::settings::normalize_locale_code(raw_lang)
                .map_err(|msg| {
                    BlueprintApplyError::Validation(vec![BlueprintFieldError {
                        path: "site.content_language".into(),
                        message: msg.to_owned(),
                    }])
                })?;
            if new_tag != current_default_tag {
                let multilingual_enabled: bool = sqlx::query_scalar(
                    "SELECT multilingual_enabled FROM site_locales_state WHERE id = 1",
                )
                .fetch_one(&mut *conn)
                .await?;
                if active_locales.len() > 1 || multilingual_enabled {
                    return Err(BlueprintApplyError::Conflict(
                        "Cannot change content_language via blueprint when multiple locales or multilingual mode are active.".into(),
                    ));
                }
                if new_code != current_default_locale {
                    let orphaned: bool = sqlx::query_scalar(
                        "SELECT EXISTS(SELECT 1 FROM site_locales WHERE code = ? AND deleted_at IS NOT NULL)",
                    )
                    .bind(&new_code)
                    .fetch_one(&mut *conn)
                    .await?;
                    if orphaned {
                        return Err(BlueprintApplyError::Conflict(format!(
                            "Locale '{new_code}' exists in orphaned locale state and must be purged before reuse."
                        )));
                    }
                    switching_default = true;
                }
            }
            effective_default_locale = new_code;
        }
    }
    Ok(PreflightLocalePlan {
        current_default_locale,
        effective_default_locale,
        switching_default,
    })
}

async fn validate_explicit_locales_in_conn(
    conn: &mut SqliteConnection,
    blueprint: &SiteBlueprintV1,
    plan: &PreflightLocalePlan,
) -> Result<(), BlueprintApplyError> {
    let db_codes: Vec<String> =
        sqlx::query_scalar("SELECT code FROM site_locales WHERE deleted_at IS NULL")
            .fetch_all(&mut *conn)
            .await?;
    let mut allowed: BTreeSet<String> = db_codes.into_iter().collect();
    if plan.switching_default {
        allowed.remove(&plan.current_default_locale);
        allowed.insert(plan.effective_default_locale.clone());
    }
    let check_loc = |loc: Option<&str>, path: String| -> Result<(), BlueprintApplyError> {
        if let Some(l) = loc
            && !allowed.contains(l)
        {
            return Err(BlueprintApplyError::Validation(vec![BlueprintFieldError {
                path,
                message: format!("Locale '{l}' is not an active site locale."),
            }]));
        }
        Ok(())
    };
    for (i, term) in blueprint.terms.iter().enumerate() {
        check_loc(term.locale.as_deref(), format!("terms[{i}].locale"))?;
    }
    for (i, entry) in blueprint.entries.iter().enumerate() {
        check_loc(entry.locale.as_deref(), format!("entries[{i}].locale"))?;
    }
    commerce::validate_product_locales(blueprint, &allowed)?;
    fn check_menu_locales(
        items: &[BlueprintMenuItemSpec],
        list_path: &str,
        allowed: &BTreeSet<String>,
    ) -> Result<(), BlueprintApplyError> {
        for (idx, item) in items.iter().enumerate() {
            let item_path = format!("{list_path}[{idx}]");
            if let Some(l) = item.locale.as_deref()
                && !allowed.contains(l)
            {
                return Err(BlueprintApplyError::Validation(vec![BlueprintFieldError {
                    path: format!("{item_path}.locale"),
                    message: format!("Locale '{l}' is not an active site locale."),
                }]));
            }
            if !item.children.is_empty() {
                check_menu_locales(&item.children, &format!("{item_path}.children"), allowed)?;
            }
        }
        Ok(())
    }
    for (i, menu) in blueprint.menus.iter().enumerate() {
        check_menu_locales(&menu.items, &format!("menus[{i}].items"), &allowed)?;
    }
    Ok(())
}

async fn check_trashed_entry_collisions_in_conn(
    conn: &mut SqliteConnection,
    blueprint: &SiteBlueprintV1,
    plan: &PreflightLocalePlan,
) -> Result<(), BlueprintApplyError> {
    for entry in &blueprint.entries {
        let target_loc = entry
            .locale
            .as_deref()
            .unwrap_or(&plan.effective_default_locale);
        let db_loc = db_lookup_locale(plan, target_loc);
        let trashed: Option<i64> = sqlx::query_scalar(
            "SELECT id FROM content_entries
              WHERE content_type_key = ? AND slug = ? AND locale = ? AND trashed_at IS NOT NULL
              LIMIT 1",
        )
        .bind(&entry.content_type)
        .bind(&entry.slug)
        .bind(db_loc)
        .fetch_optional(&mut *conn)
        .await?;
        if trashed.is_some() {
            return Err(BlueprintApplyError::Conflict(format!(
                "Entry '{}/{}' is currently in Trash for locale '{target_loc}'.",
                entry.content_type, entry.slug
            )));
        }
    }
    commerce::check_trashed_product_collisions_in_conn(conn, blueprint, plan).await?;
    Ok(())
}

pub(super) fn db_lookup_locale<'a>(
    plan: &'a PreflightLocalePlan,
    target_locale: &'a str,
) -> &'a str {
    if plan.switching_default && target_locale == plan.effective_default_locale {
        &plan.current_default_locale
    } else {
        target_locale
    }
}

async fn validate_reading_target_in_conn(
    conn: &mut SqliteConnection,
    blueprint: &SiteBlueprintV1,
    plan: &PreflightLocalePlan,
) -> Result<(), BlueprintApplyError> {
    let Some(reading) = &blueprint.reading else {
        return Ok(());
    };
    let Some(home_slug) = reading.home_page_slug.as_deref() else {
        return Ok(());
    };
    let in_blueprint = blueprint.entries.iter().any(|entry| {
        entry.content_type == "page"
            && entry.slug == home_slug
            && entry
                .locale
                .as_deref()
                .unwrap_or(&plan.effective_default_locale)
                == plan.effective_default_locale
    });
    if in_blueprint {
        return Ok(());
    }
    let db_loc = db_lookup_locale(plan, &plan.effective_default_locale);
    let exists: Option<i64> = sqlx::query_scalar(
        "SELECT id FROM content_entries
          WHERE content_type_key = 'page' AND slug = ? AND locale = ? AND trashed_at IS NULL
          LIMIT 1",
    )
    .bind(home_slug)
    .bind(db_loc)
    .fetch_optional(&mut *conn)
    .await?;
    if exists.is_none() {
        return Err(BlueprintApplyError::Validation(vec![BlueprintFieldError {
            path: "reading.home_page_slug".into(),
            message: format!("Page with slug '{home_slug}' not found."),
        }]));
    }
    Ok(())
}

async fn validate_menu_targets_in_conn(
    conn: &mut SqliteConnection,
    blueprint: &SiteBlueprintV1,
    plan: &PreflightLocalePlan,
) -> Result<(), BlueprintApplyError> {
    let mut flat: Vec<(String, &BlueprintMenuItemSpec)> = Vec::new();
    fn collect<'a>(
        items: &'a [BlueprintMenuItemSpec],
        list_path: &str,
        out: &mut Vec<(String, &'a BlueprintMenuItemSpec)>,
    ) {
        for (idx, item) in items.iter().enumerate() {
            let item_path = format!("{list_path}[{idx}]");
            out.push((item_path.clone(), item));
            if !item.children.is_empty() {
                collect(&item.children, &format!("{item_path}.children"), out);
            }
        }
    }
    for (i, menu) in blueprint.menus.iter().enumerate() {
        collect(&menu.items, &format!("menus[{i}].items"), &mut flat);
    }

    let products = super::references::products(blueprint);
    let implicit = super::references::implicit(blueprint, &plan.effective_default_locale);
    for (item_path, item) in flat {
        let item_locale = item
            .locale
            .as_deref()
            .unwrap_or(&plan.effective_default_locale);
        let db_loc = db_lookup_locale(plan, item_locale);
        if let Some(entry_slug) = item.entry_slug.as_deref() {
            let bp_matches: Vec<&str> = blueprint
                .entries
                .iter()
                .chain(&products)
                .filter(|e| {
                    e.slug == entry_slug
                        && e.locale
                            .as_deref()
                            .unwrap_or(&plan.effective_default_locale)
                            == item_locale
                        && item
                            .content_type
                            .as_deref()
                            .is_none_or(|ct| e.content_type == ct)
                })
                .map(|e| e.content_type.as_str())
                .collect();
            let bp_found = if item.content_type.is_some() {
                !bp_matches.is_empty()
            } else {
                bp_matches.contains(&"page") || bp_matches.len() == 1
            };
            if bp_found {
                continue;
            }
            let valid_in_db = if let Some(ct) = item.content_type.as_deref() {
                let id: Option<i64> = sqlx::query_scalar(
                    "SELECT id FROM content_entries
                      WHERE content_type_key = ? AND slug = ? AND locale = ? AND trashed_at IS NULL
                      LIMIT 1",
                )
                .bind(ct)
                .bind(entry_slug)
                .bind(db_loc)
                .fetch_optional(&mut *conn)
                .await?;
                id.is_some()
            } else {
                let types: Vec<String> = sqlx::query_scalar(
                    "SELECT content_type_key FROM content_entries
                      WHERE slug = ? AND locale = ? AND trashed_at IS NULL",
                )
                .bind(entry_slug)
                .bind(db_loc)
                .fetch_all(&mut *conn)
                .await?;
                types.iter().any(|t| t == "page") || (types.len() == 1 && bp_matches.is_empty())
            };
            if !valid_in_db {
                return Err(BlueprintApplyError::Validation(vec![BlueprintFieldError {
                    path: format!("{item_path}.entry_slug"),
                    message: format!(
                        "Entry slug '{entry_slug}' not found for locale '{item_locale}'."
                    ),
                }]));
            }
        } else if let (Some(tax), Some(term_slug)) =
            (item.taxonomy.as_deref(), item.term_slug.as_deref())
        {
            let bp_found = blueprint.terms.iter().any(|t| {
                t.taxonomy == tax
                    && t.slug == term_slug
                    && t.locale
                        .as_deref()
                        .unwrap_or(&plan.effective_default_locale)
                        == item_locale
            });
            if bp_found
                || implicit.contains(&(
                    tax.to_owned(),
                    item_locale.to_owned(),
                    term_slug.to_owned(),
                ))
            {
                continue;
            }
            let id: Option<i64> = sqlx::query_scalar(
                "SELECT id FROM taxonomy_terms WHERE kind = ? AND slug = ? AND locale = ? LIMIT 1",
            )
            .bind(tax)
            .bind(term_slug)
            .bind(db_loc)
            .fetch_optional(&mut *conn)
            .await?;
            if id.is_none() {
                return Err(BlueprintApplyError::Validation(vec![BlueprintFieldError {
                    path: format!("{item_path}.term_slug"),
                    message: format!(
                        "Taxonomy term '{tax}:{term_slug}' not found for locale '{item_locale}'."
                    ),
                }]));
            }
        }
    }
    Ok(())
}

pub(super) fn build_report_form_ids(
    forms: &[BlueprintContactFormSpec],
    form_map: &BTreeMap<String, i64>,
) -> BTreeMap<String, i64> {
    let mut out = BTreeMap::new();
    for cf in forms {
        if let Some(&id) = form_map.get(&cf.slug) {
            out.insert(cf.slug.clone(), id);
        }
    }
    out
}

pub(super) async fn apply_media_metadata_patches_in_tx(
    tx: &mut SqliteConnection,
    patches: &[MediaMetadataPatch],
) -> Result<(), BlueprintApplyError> {
    for patch in patches {
        let title = patch.title.as_deref().map(|t| sanitize_plain_text(t, 200));
        let alt = patch.alt.as_deref().map(|a| sanitize_plain_text(a, 500));
        let res = sqlx::query(
            "UPDATE media_assets
             SET title = COALESCE(?, title),
                 alt_text = COALESCE(?, alt_text),
                 metadata_version = metadata_version + 1
             WHERE id = ? AND metadata_version = ? AND lifecycle_state = 'active'",
        )
        .bind(title)
        .bind(alt)
        .bind(&patch.media_id)
        .bind(patch.expected_version)
        .execute(&mut *tx)
        .await?;
        if res.rows_affected() == 0 {
            let active: Option<i64> = sqlx::query_scalar(
                "SELECT metadata_version FROM media_assets WHERE id = ? AND lifecycle_state = 'active'",
            )
            .bind(&patch.media_id)
            .fetch_optional(&mut *tx)
            .await?;
            return match active {
                None => Err(BlueprintApplyError::Validation(vec![BlueprintFieldError {
                    path: format!("media[{}].media_id", patch.idx),
                    message: format!(
                        "Referenced media_id '{}' is no longer active.",
                        patch.media_id
                    ),
                }])),
                Some(_) => Err(BlueprintApplyError::Conflict(format!(
                    "Media metadata for '{}' changed concurrently.",
                    patch.media_id
                ))),
            };
        }
    }
    Ok(())
}

async fn check_create_only_conflicts_in_conn(
    conn: &mut SqliteConnection,
    blueprint: &SiteBlueprintV1,
    plan: &PreflightLocalePlan,
) -> Result<(), BlueprintApplyError> {
    for ct in &blueprint.content_types {
        let exists: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM content_types WHERE key = ?")
            .bind(&ct.key)
            .fetch_one(&mut *conn)
            .await?;
        if exists > 0 {
            return Err(BlueprintApplyError::Conflict(format!(
                "Content type '{}' already exists.",
                ct.key
            )));
        }
    }
    for cf in &blueprint.contact_forms {
        let exists: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM contact_forms WHERE slug = ?")
            .bind(&cf.slug)
            .fetch_one(&mut *conn)
            .await?;
        if exists > 0 {
            return Err(BlueprintApplyError::Conflict(format!(
                "Contact form '{}' already exists.",
                cf.slug
            )));
        }
    }
    for menu in &blueprint.menus {
        let exists: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM site_menus WHERE menu_key = ?")
            .bind(&menu.key)
            .fetch_one(&mut *conn)
            .await?;
        if exists > 0 {
            return Err(BlueprintApplyError::Conflict(format!(
                "Menu '{}' already exists.",
                menu.key
            )));
        }
    }
    for entry in &blueprint.entries {
        let target_loc = entry
            .locale
            .as_deref()
            .unwrap_or(&plan.effective_default_locale);
        let db_loc = db_lookup_locale(plan, target_loc);
        let exists: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM content_entries WHERE content_type_key = ? AND slug = ? AND locale = ?",
        )
        .bind(&entry.content_type)
        .bind(&entry.slug)
        .bind(db_loc)
        .fetch_one(&mut *conn)
        .await?;
        if exists > 0 {
            return Err(BlueprintApplyError::Conflict(format!(
                "Entry '{}/{}' already exists.",
                entry.content_type, entry.slug
            )));
        }
    }
    commerce::check_create_only_conflicts_in_conn(conn, blueprint, plan).await
}

pub(super) fn validate_dry_run_placeholders(
    blueprint: &SiteBlueprintV1,
    media_map: &BTreeMap<String, String>,
    form_map: &BTreeMap<String, i64>,
) -> Result<(), BlueprintApplyError> {
    if let Some(theme) = &blueprint.theme
        && let Some(opts) = &theme.options
    {
        let mut val = Value::Object(opts.clone().into_iter().collect());
        forms::resolve_blueprint_placeholders(&mut val, "theme.options", media_map, form_map)
            .map_err(BlueprintApplyError::Validation)?;
    }
    for (idx, entry) in blueprint.entries.iter().enumerate() {
        if let Some(fields) = &entry.fields {
            let mut val = Value::Object(fields.clone().into_iter().collect());
            forms::resolve_blueprint_placeholders(
                &mut val,
                &format!("entries[{idx}].fields"),
                media_map,
                form_map,
            )
            .map_err(BlueprintApplyError::Validation)?;
        }
        if let Some(blocks) = &entry.builder_blocks {
            let mut val = Value::Array(blocks.clone());
            forms::resolve_blueprint_placeholders(
                &mut val,
                &format!("entries[{idx}].builder_blocks"),
                media_map,
                form_map,
            )
            .map_err(BlueprintApplyError::Validation)?;
        }
    }
    commerce::validate_placeholders(blueprint, media_map, form_map)
}
