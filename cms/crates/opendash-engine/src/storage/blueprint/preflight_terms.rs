use sqlx::SqliteConnection;

use opendash_core::blueprint::{BlueprintFieldError, BlueprintTermSpec, SiteBlueprintV1};

use super::{BlueprintApplyError, media::IngestedBlueprintMedia, preflight};

pub(super) fn resolve_term_featured_image_placeholder(
    raw: &str,
    path: &str,
    media_map: &std::collections::BTreeMap<String, String>,
) -> Result<String, BlueprintApplyError> {
    let trimmed = raw.trim();
    if let Some(key) = trimmed.strip_prefix("$media:") {
        media_map.get(key).cloned().ok_or_else(|| {
            BlueprintApplyError::Validation(vec![BlueprintFieldError {
                path: path.to_owned(),
                message: format!("Unknown blueprint media reference '$media:{key}'."),
            }])
        })
    } else {
        Ok(trimmed.to_owned())
    }
}

pub(super) fn has_literal_term_media_ref(terms: &[BlueprintTermSpec]) -> bool {
    terms.iter().any(|t| {
        t.featured_image
            .as_deref()
            .map(str::trim)
            .is_some_and(|s| !s.is_empty() && !s.starts_with("$media:"))
    })
}

async fn check_active_image_in_conn(
    conn: &mut SqliteConnection,
    media_id: &str,
    path: &str,
) -> Result<(), BlueprintApplyError> {
    let found: Option<String> = sqlx::query_scalar(
        "SELECT id FROM media_assets WHERE id = ? AND kind = 'image' AND lifecycle_state = 'active'",
    )
    .bind(media_id)
    .fetch_optional(&mut *conn)
    .await?;
    if found.is_none() {
        return Err(BlueprintApplyError::Validation(vec![BlueprintFieldError {
            path: path.to_owned(),
            message: format!(
                "Referenced term featured_image '{media_id}' must be an active image."
            ),
        }]));
    }
    Ok(())
}

const CORE_COMMERCE_TAXONOMIES: [&str; 4] = [
    "product_cat",
    "product_tag",
    "product_brand",
    "product_collection",
];

pub(super) async fn validate_term_prereqs_in_conn(
    conn: &mut SqliteConnection,
    blueprint: &SiteBlueprintV1,
    candidate: Option<&super::builder_preflight::Candidate>,
) -> Result<(), BlueprintApplyError> {
    let commerce_toggle = blueprint.commerce.as_ref().and_then(|c| c.enabled);
    for (i, term) in blueprint.terms.iter().enumerate() {
        let is_core_commerce_tax = CORE_COMMERCE_TAXONOMIES.contains(&term.taxonomy.as_str());
        let declared_in_bp = blueprint.taxonomies.iter().any(|t| t.key == term.taxonomy)
            || (commerce_toggle == Some(true) && is_core_commerce_tax)
            || candidate.is_some_and(|c| c.taxonomies.contains(&term.taxonomy));
        if !declared_in_bp {
            let exclude_core = i32::from(commerce_toggle == Some(false) && is_core_commerce_tax);
            let exclude_theme = i32::from(candidate.is_some());
            let exists_in_db: bool = sqlx::query_scalar(
                "SELECT EXISTS(
                    SELECT 1 FROM taxonomy_definitions
                     WHERE key = ? AND provider_status = 'active' AND declaration_state = 'declared'
                       AND (? = 0 OR owner_kind != 'core')
                       AND (? = 0 OR owner_kind != 'theme')
                )",
            )
            .bind(&term.taxonomy)
            .bind(exclude_core)
            .bind(exclude_theme)
            .fetch_one(&mut *conn)
            .await?;
            if !exists_in_db {
                return Err(BlueprintApplyError::Validation(vec![BlueprintFieldError {
                    path: format!("terms[{i}].taxonomy"),
                    message: format!("Taxonomy '{}' is not declared.", term.taxonomy),
                }]));
            }
        }
        if let Some(raw) = term.featured_image.as_deref() {
            let trimmed = raw.trim();
            if !trimmed.starts_with("$media:") {
                check_active_image_in_conn(conn, trimmed, &format!("terms[{i}].featured_image"))
                    .await?;
            }
        }
    }
    Ok(())
}

pub(super) async fn check_create_only_term_conflicts_in_conn(
    conn: &mut SqliteConnection,
    blueprint: &SiteBlueprintV1,
    plan: &preflight::PreflightLocalePlan,
) -> Result<(), BlueprintApplyError> {
    for term in &blueprint.terms {
        let target_loc = term
            .locale
            .as_deref()
            .unwrap_or(&plan.effective_default_locale);
        let db_loc = preflight::db_lookup_locale(plan, target_loc);
        let exists: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM taxonomy_terms WHERE kind = ? AND slug = ? AND locale = ?",
        )
        .bind(&term.taxonomy)
        .bind(&term.slug)
        .bind(db_loc)
        .fetch_one(&mut *conn)
        .await?;
        if exists > 0 {
            return Err(BlueprintApplyError::Conflict(format!(
                "Taxonomy term '{}:{}' already exists for locale '{target_loc}'.",
                term.taxonomy, term.slug
            )));
        }
    }
    Ok(())
}

pub(super) async fn validate_dry_run_term_media_in_conn(
    conn: &mut SqliteConnection,
    blueprint: &SiteBlueprintV1,
    media: &IngestedBlueprintMedia,
) -> Result<(), BlueprintApplyError> {
    for (i, term) in blueprint.terms.iter().enumerate() {
        let Some(raw) = term.featured_image.as_deref() else {
            continue;
        };
        let path = format!("terms[{i}].featured_image");
        let resolved = resolve_term_featured_image_placeholder(raw, &path, &media.media_map)?;
        if media.planned_images.contains(&resolved) {
            continue;
        }
        check_active_image_in_conn(conn, &resolved, &path).await?;
    }
    Ok(())
}
