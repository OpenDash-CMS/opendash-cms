use std::collections::BTreeMap;

use opendash_core::{
    api_auth::ApiScope,
    blueprint::{
        BlueprintApplyMode, BlueprintContactFormSpec, BlueprintFieldError, SiteBlueprintV1,
    },
    hooks::sanitize_plain_text,
};
use serde_json::Value;
use sqlx::SqliteConnection;

use super::{BlueprintApplyError, commerce, forms};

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
    if bp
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

pub(super) async fn validate_reading_target_in_conn(
    conn: &mut SqliteConnection,
    blueprint: &SiteBlueprintV1,
    default_locale: &str,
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
            && entry.locale.as_deref().unwrap_or(default_locale) == default_locale
    });
    if in_blueprint {
        return Ok(());
    }
    let exists: Option<i64> = sqlx::query_scalar(
        "SELECT id FROM content_entries WHERE content_type_key = 'page' AND slug = ? AND locale = ? LIMIT 1",
    )
    .bind(home_slug)
    .bind(default_locale)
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

pub(super) async fn check_create_only_conflicts_in_conn(
    conn: &mut SqliteConnection,
    blueprint: &SiteBlueprintV1,
    default_locale: &str,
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
    for entry in &blueprint.entries {
        let loc = entry.locale.as_deref().unwrap_or(default_locale);
        let exists: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM content_entries WHERE content_type_key = ? AND slug = ? AND locale = ?",
        )
        .bind(&entry.content_type)
        .bind(&entry.slug)
        .bind(loc)
        .fetch_one(&mut *conn)
        .await?;
        if exists > 0 {
            return Err(BlueprintApplyError::Conflict(format!(
                "Entry '{}/{}' already exists.",
                entry.content_type, entry.slug
            )));
        }
    }
    commerce::check_create_only_conflicts_in_conn(conn, blueprint, default_locale).await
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
