//! Create-only V2 taxonomy writer and destination state snapshot for demo preview/apply.
use super::{
    demo::{Result, Tx, bad},
    demo_fields::rewrite_term_media_values,
    demo_terms::{Plan, check_public_taxonomy, check_strict_urls},
    *,
};
use crate::{
    error::ApiError,
    storage::{
        content::create_user_field_group_in_tx,
        taxonomy::{
            compute_term_schema_token, load_effective_term_schema_in_tx,
            write_term_meta_and_seo_in_tx,
        },
    },
};
use axum::http::StatusCode;
use opendash_core::{
    blueprint::demo::terms::{check_admin_term_patch_size, normalize_term_description},
    content::{FieldRole, PatchField},
};
use std::collections::BTreeSet;

fn conflict() -> BlueprintApplyError {
    BlueprintApplyError::Conflict("demo_conflict".into())
}

fn map_api_err(path: &str, err: ApiError) -> BlueprintApplyError {
    if err.0 == StatusCode::CONFLICT {
        conflict()
    } else {
        bad(path)
    }
}

pub(super) async fn check_destination(tx: &mut Tx<'_>, plan: &Plan) -> Result<()> {
    for tax in plan.selection.all_taxonomies() {
        check_public_taxonomy(tx, &tax, "terms.json").await?;
    }
    for (gi, grp) in plan.sidecar.groups.iter().enumerate() {
        let gid = format!("user:{}", grp.local_key);
        if sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(SELECT 1 FROM content_field_groups WHERE group_id = ?)",
        )
        .bind(&gid)
        .fetch_one(&mut **tx)
        .await?
        {
            return Err(conflict());
        }
        if sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(SELECT 1 FROM taxonomy_terms WHERE kind = ?)",
        )
        .bind(&grp.taxonomy)
        .fetch_one(&mut **tx)
        .await?
        {
            return Err(conflict());
        }
        let eff = load_effective_term_schema_in_tx(&mut **tx, &grp.taxonomy)
            .await
            .map_err(|_| bad(&format!("terms.json.groups[{gi}]")))?
            .ok_or_else(|| bad(&format!("terms.json.groups[{gi}]")))?;
        for spec in &grp.fields {
            if !spec.is_ui_only() && eff.effective_fields.contains_key(&spec.key) {
                return Err(conflict());
            }
        }
    }
    Ok(())
}

pub(super) async fn destination_state_snapshot(tx: &mut Tx<'_>, plan: &Plan) -> Result<Value> {
    let mut tax_defs = Vec::new();
    let mut elig = Vec::new();
    let mut group_bindings = Vec::new();
    let mut term_counts = Vec::new();
    for tax in plan.selection.all_taxonomies() {
        let def = sqlx::query_as::<
            _,
            (
                String,
                String,
                i64,
                i64,
                String,
                String,
                i64,
                String,
                String,
                String,
                String,
            ),
        >(
            "SELECT key, label, hierarchical, public, settings_json, rewrite_base, version,
                    owner_kind, coalesce(owner_id, ''), provider_status, declaration_state
               FROM taxonomy_definitions WHERE key = ?",
        )
        .bind(&tax)
        .fetch_optional(&mut **tx)
        .await?;
        tax_defs.push(json!(def));

        let rows = sqlx::query_as::<_, (String, String, String, String)>(
            "SELECT content_type_key, taxonomy_kind, provider_status, declaration_state
               FROM content_type_taxonomy_eligibility
              WHERE taxonomy_kind = ?
              ORDER BY content_type_key ASC",
        )
        .bind(&tax)
        .fetch_all(&mut **tx)
        .await?;
        elig.push(json!(rows));

        let bindings = sqlx::query_as::<_, (String, i64, String, i64, String, String, String)>(
            "SELECT g.group_id, g.version, g.status, g.active, g.fields_json, g.location_rules_json, t.association_state
               FROM content_field_group_targets t
               JOIN content_field_groups g ON g.group_id = t.group_id
              WHERE t.target_kind = 'taxonomy_term' AND t.target_key IN (?, '*')
              ORDER BY g.group_id ASC",
        )
        .bind(&tax)
        .fetch_all(&mut **tx)
        .await?;
        group_bindings.push(json!([tax, bindings]));

        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM taxonomy_terms WHERE kind = ?")
            .bind(&tax)
            .fetch_one(&mut **tx)
            .await?;
        term_counts.push(json!([tax, count]));
    }
    Ok(json!([
        plan.sidecar,
        plan.selection.descriptions,
        plan.selection.group_selectors(),
        tax_defs,
        elig,
        group_bindings,
        term_counts
    ]))
}

pub(super) async fn create_groups(tx: &mut Tx<'_>, plan: &Plan) -> Result<()> {
    for (gi, (input, _)) in plan.canonical_groups.iter().enumerate() {
        create_user_field_group_in_tx(&mut **tx, input)
            .await
            .map_err(|e| map_api_err(&format!("terms.json.groups[{gi}]"), e))?;
    }
    Ok(())
}

pub(super) async fn write_terms(
    tx: &mut Tx<'_>,
    plan: &Plan,
    bp: &SiteBlueprintV1,
    default_locale: &str,
    media: &media::IngestedBlueprintMedia,
) -> Result<()> {
    let mut tokens = BTreeMap::new();
    for tax in plan.selection.all_taxonomies() {
        let eff = load_effective_term_schema_in_tx(&mut **tx, &tax)
            .await
            .map_err(|_| bad("terms.json"))?
            .ok_or_else(|| bad("terms.json"))?;
        tokens.insert(tax, compute_term_schema_token(&eff, FieldRole::Admin));
    }

    let empty_rev = BTreeMap::new();
    let mut handled = BTreeSet::new();
    for (ti, row) in plan.sidecar.terms.iter().enumerate() {
        let row_path = format!("terms.json.terms[{ti}]");
        let term_id = entry_terms::lookup(tx, &row.taxonomy, &row.locale, &row.slug)
            .await?
            .ok_or_else(|| bad(&row_path))?;
        if let Some(desc) = row.description.as_deref() {
            let norm = normalize_term_description(desc)
                .map_err(|_| bad(&format!("{row_path}.description")))?;
            sqlx::query("UPDATE taxonomy_terms SET description = ? WHERE id = ?")
                .bind(&norm)
                .bind(term_id)
                .execute(&mut **tx)
                .await?;
        }
        let token = tokens
            .get(&row.taxonomy)
            .map(String::as_str)
            .unwrap_or("");
        let patch = if let Some(vals) = &row.values {
            let specs = plan.specs_for_taxonomy(&row.taxonomy);
            let mut resolved = vals.clone();
            rewrite_term_media_values(
                &mut resolved,
                &specs,
                &media.media_map,
                &empty_rev,
                false,
                &format!("{row_path}.values"),
            )?;
            check_strict_urls(&specs, &resolved, &format!("{row_path}.values"))?;
            check_admin_term_patch_size(row.description.as_deref(), Some(&resolved), token, &row_path)
                .map_err(BlueprintApplyError::Validation)?;
            resolved
        } else {
            BTreeMap::new()
        };
        write_term_meta_and_seo_in_tx(
            &mut **tx,
            term_id,
            &row.taxonomy,
            &row.locale,
            FieldRole::Admin,
            Some(token),
            Some(&patch),
            &PatchField::Omitted,
        )
        .await
        .map_err(|e| map_api_err(&row_path, e))?;
        handled.insert((
            row.taxonomy.clone(),
            row.locale.clone(),
            row.slug.clone(),
        ));
    }

    let selected = plan.selection.all_taxonomies();
    for (tax, loc, slug) in references::implicit(bp, default_locale) {
        if !selected.contains(&tax) || handled.contains(&(tax.clone(), loc.clone(), slug.clone())) {
            continue;
        }
        let term_id = entry_terms::lookup(tx, &tax, &loc, &slug)
            .await?
            .ok_or_else(|| bad("terms.json"))?;
        let empty = BTreeMap::new();
        let token = tokens.get(&tax).map(String::as_str).unwrap_or("");
        write_term_meta_and_seo_in_tx(
            &mut **tx,
            term_id,
            &tax,
            &loc,
            FieldRole::Admin,
            Some(token),
            Some(&empty),
            &PatchField::Omitted,
        )
        .await
        .map_err(|e| map_api_err("terms.json", e))?;
    }
    Ok(())
}
