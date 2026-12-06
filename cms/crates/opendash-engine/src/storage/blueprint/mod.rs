mod commerce;
mod entries;
mod forms;
mod media;
mod preflight;
mod schema;

pub use preflight::required_blueprint_scopes;

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

use opendash_core::blueprint::{
    BlueprintApplyCounts, BlueprintApplyMode, BlueprintApplyReport, BlueprintFieldError,
    SiteBlueprintV1,
};
use serde_json::{Value, json};
use sqlx::SqlitePool;

use crate::storage::theme::{RevisionActivationOutcome, activate_folder_theme};

#[derive(Debug, Default, Clone)]
pub struct BlueprintApplyOptions {
    pub assets_root: Option<PathBuf>,
    pub uploads_root: Option<PathBuf>,
    pub forbid_commerce_admin: bool,
}

#[derive(Debug)]
pub enum BlueprintApplyError {
    Validation(Vec<BlueprintFieldError>),
    Conflict(String),
    Forbidden(String),
    Internal(String),
}

impl From<sqlx::Error> for BlueprintApplyError {
    fn from(err: sqlx::Error) -> Self {
        Self::Internal(err.to_string())
    }
}

pub async fn apply_blueprint(
    db: &SqlitePool,
    themes_root: &Path,
    blueprint: &SiteBlueprintV1,
    mode: BlueprintApplyMode,
    dry_run: bool,
) -> Result<BlueprintApplyReport, BlueprintApplyError> {
    apply_blueprint_with_options(
        db,
        themes_root,
        blueprint,
        mode,
        dry_run,
        &BlueprintApplyOptions::default(),
    )
    .await
}

pub async fn apply_blueprint_with_options(
    db: &SqlitePool,
    themes_root: &Path,
    blueprint: &SiteBlueprintV1,
    mode: BlueprintApplyMode,
    dry_run: bool,
    opts: &BlueprintApplyOptions,
) -> Result<BlueprintApplyReport, BlueprintApplyError> {
    blueprint
        .validate()
        .map_err(BlueprintApplyError::Validation)?;
    if opts.forbid_commerce_admin && commerce::has_admin_commerce_fields(blueprint) {
        return Err(BlueprintApplyError::Forbidden(
            "Bearer tokens cannot modify commerce administrative configuration.".into(),
        ));
    }

    // Reject HTTP/MCP/remote media[].file before dry_run or DB; offline ingests outside tx.
    let ingested =
        media::preflight_and_ingest_media(db, themes_root, blueprint, opts, dry_run).await?;

    let res = apply_with_ingested(db, themes_root, blueprint, mode, dry_run, &ingested).await;
    if res.is_err() && !dry_run && !ingested.created_ids.is_empty() {
        let uploads_root = opts.uploads_root.clone().unwrap_or_else(|| {
            themes_root
                .parent()
                .map(|p| p.join("uploads"))
                .unwrap_or_else(|| PathBuf::from("uploads"))
        });
        media::cleanup_unreferenced_media(db, uploads_root, &ingested.created_ids).await;
    }
    res
}

async fn apply_with_ingested(
    db: &SqlitePool,
    themes_root: &Path,
    blueprint: &SiteBlueprintV1,
    mode: BlueprintApplyMode,
    dry_run: bool,
    ingested: &media::IngestedBlueprintMedia,
) -> Result<BlueprintApplyReport, BlueprintApplyError> {
    let mut warnings = Vec::new();
    let default_locale: String =
        sqlx::query_scalar("SELECT code FROM site_locales WHERE is_default = 1 LIMIT 1")
            .fetch_optional(db)
            .await?
            .unwrap_or_else(|| "en".to_string());

    let folder_slug_to_activate = blueprint
        .theme
        .as_ref()
        .and_then(|t| t.activate.as_deref())
        .map(|spec| spec.strip_prefix("folder:").unwrap_or(spec).to_string());

    if let Some(slug) = &folder_slug_to_activate {
        if !crate::storage::theme::valid_folder_slug(slug) {
            return Err(BlueprintApplyError::Validation(vec![BlueprintFieldError {
                path: "theme.activate".into(),
                message: "Invalid theme folder slug.".into(),
            }]));
        }
        let manifest_path = themes_root.join(slug).join("theme.json");
        if !manifest_path.is_file() {
            return Err(BlueprintApplyError::Validation(vec![BlueprintFieldError {
                path: "theme.activate".into(),
                message: format!("Theme folder '{slug}' was not found."),
            }]));
        }
    }

    let counts = BlueprintApplyCounts {
        content_types: blueprint.content_types.len(),
        field_groups: blueprint.field_groups.len(),
        taxonomies: blueprint.taxonomies.len(),
        terms: blueprint.terms.len(),
        entries: blueprint.entries.len(),
        menus: blueprint.menus.len(),
        media: blueprint.media.len(),
        contact_forms: blueprint.contact_forms.len(),
        commerce_products: blueprint.commerce.as_ref().map_or(0, |c| c.products.len()),
    };

    {
        let mut conn = db.acquire().await?;
        if mode == BlueprintApplyMode::CreateOnly {
            preflight::check_create_only_conflicts_in_conn(&mut conn, blueprint, &default_locale)
                .await?;
        }
        preflight::validate_reading_target_in_conn(&mut conn, blueprint, &default_locale).await?;
        let existing_forms = forms::load_existing_form_ids_in_conn(&mut conn).await?;
        let mut preview_forms = existing_forms.clone();
        for (idx, cf) in blueprint.contact_forms.iter().enumerate() {
            preview_forms
                .entry(cf.slug.clone())
                .or_insert_with(|| (idx as i64) + 1);
        }
        preflight::validate_dry_run_placeholders(blueprint, &ingested.media_map, &preview_forms)?;
        if dry_run {
            let form_ids =
                preflight::build_report_form_ids(&blueprint.contact_forms, &existing_forms);
            return Ok(BlueprintApplyReport {
                ok: true,
                dry_run: true,
                mode,
                counts,
                warnings,
                media_ids: ingested.media_map.clone(),
                form_ids,
            });
        }
    }

    if let Some(slug) = &folder_slug_to_activate {
        let current_ver: Option<i64> =
            sqlx::query_scalar("SELECT version FROM runtime_theme_selection WHERE id = 1")
                .fetch_optional(db)
                .await?;
        let ver = current_ver.unwrap_or(1);
        match activate_folder_theme(db, themes_root, slug, Some(ver)).await {
            Ok(RevisionActivationOutcome::Activated(_)) => {}
            Ok(other) => {
                warnings.push(format!("Theme activation outcome: {other:?}"));
            }
            Err(err) => {
                return Err(BlueprintApplyError::Validation(vec![BlueprintFieldError {
                    path: "theme.activate".into(),
                    message: err.1.to_string(),
                }]));
            }
        }
    }

    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    preflight::apply_media_metadata_patches_in_tx(&mut tx, &ingested.metadata_patches).await?;

    let form_map =
        forms::upsert_contact_forms_in_tx(&mut tx, &blueprint.contact_forms, mode).await?;

    if let Some(site) = &blueprint.site
        && (site.title.is_some() || site.tagline.is_some() || site.timezone.is_some())
    {
        sqlx::query(
            "UPDATE site_general_settings
             SET site_title = COALESCE(?, site_title),
                 tagline = COALESCE(?, tagline),
                 timezone = COALESCE(?, timezone),
                 version = version + 1
             WHERE id = 1",
        )
        .bind(site.title.as_deref())
        .bind(site.tagline.as_deref())
        .bind(site.timezone.as_deref())
        .execute(&mut *tx)
        .await?;
    }

    if let Some(theme) = &blueprint.theme {
        if let Some(tokens) = &theme.design_tokens_override {
            let val_json = serde_json::to_string(tokens)
                .map_err(|e| BlueprintApplyError::Internal(e.to_string()))?;
            sqlx::query(
                "INSERT INTO site_global_option_values (option_key, value_json, updated_at)
                 VALUES ('_design_tokens_override', ?, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
                 ON CONFLICT(option_key) DO UPDATE SET value_json = excluded.value_json, updated_at = excluded.updated_at",
            )
            .bind(&val_json)
            .execute(&mut *tx)
            .await?;
        }
        if let Some(opts) = &theme.options {
            let mut resolved = Value::Object(opts.clone().into_iter().collect());
            forms::resolve_blueprint_placeholders(
                &mut resolved,
                "theme.options",
                &ingested.media_map,
                &form_map,
            )
            .map_err(BlueprintApplyError::Validation)?;
            let active_theme_id: Option<String> =
                sqlx::query_scalar("SELECT theme_id FROM runtime_theme_selection WHERE id = 1")
                    .fetch_optional(&mut *tx)
                    .await?;
            if let (Some(tid), Value::Object(map)) = (active_theme_id, resolved) {
                let known_media: std::collections::BTreeSet<&str> =
                    ingested.media_map.values().map(String::as_str).collect();
                for (k, v) in map {
                    let vj = serde_json::to_string(&v)
                        .map_err(|e| BlueprintApplyError::Internal(e.to_string()))?;
                    sqlx::query(
                        "INSERT INTO theme_option_values (owner_kind, owner_id, option_key, value_json)
                         VALUES ('theme', ?, ?, ?)
                         ON CONFLICT(owner_kind, owner_id, option_key) DO UPDATE SET value_json = excluded.value_json",
                    )
                    .bind(&tid)
                    .bind(&k)
                    .bind(&vj)
                    .execute(&mut *tx)
                    .await?;
                    let mut opt_media_set = std::collections::BTreeSet::new();
                    forms::collect_known_media_ids(&v, &known_media, &mut opt_media_set);
                    if !opt_media_set.is_empty() {
                        crate::storage::settings::sync_theme_option_media_refs_in_conn(
                            &mut *tx,
                            &tid,
                            "theme",
                            &tid,
                            "",
                            &k,
                            &opt_media_set,
                        )
                        .await
                        .map_err(|e| BlueprintApplyError::Internal(e.1.to_string()))?;
                    }
                }
            }
        }
    }

    commerce::apply_commerce_setup_in_tx(&mut tx, blueprint).await?;

    schema::apply_schema_and_menus_in_tx(
        &mut tx,
        blueprint,
        &default_locale,
        &ingested.media_map,
        &form_map,
    )
    .await?;

    commerce::apply_commerce_products_in_tx(
        &mut tx,
        blueprint,
        &default_locale,
        &ingested.media_map,
        &form_map,
        mode,
    )
    .await?;

    tx.commit().await?;
    let form_ids = preflight::build_report_form_ids(&blueprint.contact_forms, &form_map);
    Ok(BlueprintApplyReport {
        ok: true,
        dry_run: false,
        mode,
        counts,
        warnings,
        media_ids: ingested.media_map.clone(),
        form_ids,
    })
}
