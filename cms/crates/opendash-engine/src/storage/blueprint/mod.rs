mod activation_guard;
mod starter;
mod starter_tokens;
pub use starter::run_starter;
pub use starter_tokens::clear_starter_previews;
mod audit_input;
pub(in crate::storage) mod builder_preflight;
pub(in crate::storage) use audit_input::audit_input;
mod commerce;
pub mod demo;
mod demo_content;
mod demo_fields;
mod demo_layouts;
mod demo_media;
mod demo_term_write;
mod demo_terms;
mod entries;
mod entry_terms;
mod forms;
mod media;
mod ordered_writes;
mod permalinks;
mod preflight;
mod preflight_terms;
mod reading;
mod references;
mod schema;
mod site_and_menus;

pub use preflight::required_blueprint_scopes;
use schema::apply_schema_in_tx;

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

use crate::storage::theme::RevisionActivationOutcome;

#[derive(Debug, Default, Clone)]
pub struct BlueprintApplyOptions {
    pub assets_root: Option<PathBuf>,
    pub uploads_root: Option<PathBuf>,
    pub forbid_commerce_admin: bool,
}

#[derive(Debug)]
pub enum BlueprintApplyError {
    Builder(Vec<opendash_core::builder::BuilderDiagnostic>, bool),
    Validation(Vec<BlueprintFieldError>),
    Conflict(String),
    Forbidden(String),
    ServiceUnavailable(String),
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
    apply_blueprint_for_session(db, themes_root, blueprint, mode, dry_run, opts, None).await
}

pub async fn apply_blueprint_for_session(
    db: &SqlitePool,
    themes_root: &Path,
    blueprint: &SiteBlueprintV1,
    mode: BlueprintApplyMode,
    dry_run: bool,
    opts: &BlueprintApplyOptions,
    actor: Option<&crate::auth::SessionContext>,
) -> Result<BlueprintApplyReport, BlueprintApplyError> {
    apply_blueprint_with_coordinator(db, themes_root, blueprint, mode, dry_run, opts, actor, None)
        .await
}

#[allow(clippy::too_many_arguments)]
pub async fn apply_blueprint_with_coordinator(
    db: &SqlitePool,
    themes_root: &Path,
    blueprint: &SiteBlueprintV1,
    mode: BlueprintApplyMode,
    dry_run: bool,
    opts: &BlueprintApplyOptions,
    actor: Option<&crate::auth::SessionContext>,
    coordinator: Option<&crate::operations::SiteCoordinator>,
) -> Result<BlueprintApplyReport, BlueprintApplyError> {
    let allow_initial = actor.is_some_and(crate::storage::builder::policy_guard::admin_session);
    blueprint
        .validate()
        .map_err(BlueprintApplyError::Validation)?;
    if opts.forbid_commerce_admin && commerce::has_admin_commerce_fields(blueprint) {
        return Err(BlueprintApplyError::Forbidden(
            "Bearer tokens cannot modify commerce administrative configuration.".into(),
        ));
    }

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

    let candidate =
        builder_preflight::candidate(themes_root, folder_slug_to_activate.as_deref()).await?;

    let (locale_plan, existing_forms) = {
        let mut conn = db.acquire().await?;
        let locale_plan = preflight::prepare_blueprint_preflight_in_conn(
            &mut conn,
            blueprint,
            mode,
            candidate.as_ref(),
        )
        .await?;
        let existing_forms = forms::load_existing_form_ids_in_conn(&mut conn).await?;
        (locale_plan, existing_forms)
    };

    // Reject HTTP/MCP/remote media[].file and run media decode/preflight outside any MutationLease.
    let snapshot = activation_guard::Snapshot::read(&mut *db.acquire().await?).await?;
    let prepared = media::prepare_and_decode_media(db, themes_root, blueprint, opts).await?;

    let mut preview_forms = existing_forms;
    for (idx, cf) in blueprint.contact_forms.iter().enumerate() {
        preview_forms
            .entry(cf.slug.clone())
            .or_insert_with(|| (idx as i64) + 1);
    }

    let uploads_root = prepared.uploads_root.clone();

    let bindings = ordered_writes::preview(
        &mut *db.acquire().await?,
        blueprint,
        &locale_plan,
        &prepared.base,
        &preview_forms,
        candidate.as_ref(),
        allow_initial,
    )
    .await?;
    snapshot.verify(&mut *db.acquire().await?).await?;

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

    if dry_run {
        let form_ids = preflight::build_report_form_ids(&blueprint.contact_forms, &preview_forms);
        return Ok(BlueprintApplyReport {
            ok: true,
            dry_run: true,
            mode,
            counts,
            warnings: Vec::new(),
            media_ids: prepared.base.media_map,
            form_ids,
        });
    }

    let _lease = match coordinator {
        Some(coord) => Some(
            coord
                .admit_mutation()
                .map_err(|err| BlueprintApplyError::ServiceUnavailable(err.to_string()))?,
        ),
        None => None,
    };
    snapshot.verify(&mut *db.acquire().await?).await?;

    let ingested = media::commit_prepared_media(db, prepared).await?;
    let res = apply_with_ingested(
        &snapshot,
        candidate.as_ref(),
        db,
        themes_root,
        blueprint,
        mode,
        folder_slug_to_activate.as_deref(),
        &locale_plan.effective_default_locale,
        counts,
        &ingested,
        &bindings,
        allow_initial,
    )
    .await;
    if res.is_err() && !ingested.created_ids.is_empty() {
        media::cleanup_unreferenced_media(db, uploads_root, &ingested.created_ids).await;
    }
    res
}

#[allow(clippy::too_many_arguments)]
async fn apply_with_ingested(
    before: &activation_guard::Snapshot,
    candidate: Option<&builder_preflight::Candidate>,
    db: &SqlitePool,
    themes_root: &Path,
    blueprint: &SiteBlueprintV1,
    mode: BlueprintApplyMode,
    folder_slug_to_activate: Option<&str>,
    effective_default_locale: &str,
    counts: BlueprintApplyCounts,
    ingested: &media::IngestedBlueprintMedia,
    bindings: &references::Bindings,
    allow_initial: bool,
) -> Result<BlueprintApplyReport, BlueprintApplyError> {
    let warnings = Vec::new();
    let activated = if let (Some(slug), Some(next)) = (folder_slug_to_activate, candidate) {
        Some(before.activate(db, themes_root, slug, next).await?)
    } else {
        None
    };
    let form_map = match apply_blueprint_tx(
        db,
        blueprint,
        mode,
        ingested,
        effective_default_locale,
        activated.as_ref().unwrap_or(before),
        bindings,
        allow_initial,
        None,
    )
    .await
    {
        Ok(v) => v,
        Err(err) => {
            if let Some(ref snapshot) = activated {
                before.restore(db, themes_root, snapshot).await?;
            }
            return Err(err);
        }
    };
    crate::cache::SiteCacheEpoch::global().bump();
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

async fn apply_blueprint_tx(
    db: &SqlitePool,
    blueprint: &SiteBlueprintV1,
    mode: BlueprintApplyMode,
    ingested: &media::IngestedBlueprintMedia,
    effective_default_locale: &str,
    snapshot: &activation_guard::Snapshot,
    bindings: &references::Bindings,
    allow_initial: bool,
    guard: Option<&starter::Guard<'_>>,
) -> Result<BTreeMap<String, i64>, BlueprintApplyError> {
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    snapshot.verify(&mut tx).await?;
    if let Some(g) = guard {
        g.recheck(&mut tx, blueprint, ingested).await?;
    }
    let starter = guard.is_some();
    preflight::apply_media_metadata_patches_in_tx(&mut tx, &ingested.metadata_patches).await?;

    let form_map =
        forms::upsert_contact_forms_in_tx(&mut tx, &blueprint.contact_forms, mode).await?;

    let mut all_forms = forms::load_existing_form_ids_in_conn(&mut tx).await?;
    all_forms.extend(form_map.clone());
    site_and_menus::apply_site_settings_in_tx(
        &mut tx,
        blueprint.site.as_ref(),
        effective_default_locale,
    )
    .await?;

    let active_theme_id: Option<String> = sqlx::query_scalar::<_, Option<String>>(
        "SELECT theme_id FROM runtime_theme_selection WHERE id = 1",
    )
    .fetch_optional(&mut *tx)
    .await?
    .flatten();

    commerce::apply_commerce_setup_in_tx(&mut tx, blueprint).await?;
    apply_schema_in_tx(
        &mut tx,
        blueprint,
        effective_default_locale,
        mode,
        &ingested.media_map,
        starter,
    )
    .await?;
    permalinks::apply_in_tx(&mut tx, blueprint, starter).await?;
    let resolved = ordered_writes::write(
        &mut tx,
        blueprint,
        effective_default_locale,
        ingested,
        &all_forms,
        mode,
        bindings,
        false,
        allow_initial,
    )
    .await?;
    site_and_menus::apply_menus_in_tx(
        &mut tx,
        &blueprint.menus,
        effective_default_locale,
        active_theme_id.as_deref(),
        starter,
    )
    .await?;
    reading::apply_reading_settings_in_tx(
        &mut tx,
        blueprint.reading.as_ref(),
        effective_default_locale,
        starter,
    )
    .await?;
    if let Some(theme) = &resolved.theme {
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
            if let Some(tid) = active_theme_id.as_deref().filter(|id| !id.is_empty()) {
                let scoped_key = crate::storage::settings::theme_design_tokens_option_key(tid);
                sqlx::query(
                    "INSERT INTO site_global_option_values (option_key, value_json, updated_at)
                     VALUES (?, ?, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
                     ON CONFLICT(option_key) DO UPDATE SET value_json = excluded.value_json, updated_at = excluded.updated_at",
                )
                .bind(scoped_key)
                .bind(&val_json)
                .execute(&mut *tx)
                .await?;
            }
        }
        if let Some(opts) = &theme.options {
            let mut resolved = Value::Object(opts.clone().into_iter().collect());
            forms::resolve_blueprint_placeholders(
                &mut resolved,
                "theme.options",
                &ingested.media_map,
                &all_forms,
            )
            .map_err(BlueprintApplyError::Validation)?;
            if let (Some(tid), Value::Object(map)) = (active_theme_id.as_deref(), resolved) {
                let specs = builder_preflight::option_specs(&mut tx, None).await?;
                let values = map.into_iter().collect::<BTreeMap<_, _>>();
                crate::storage::fields::validate_relational_refs_in_conn(
                    &mut tx, &specs, &values, None, None,
                )
                .await
                .map_err(|_| {
                    references::invalid("theme.options", "Invalid theme option reference")
                })?;
                for (k, v) in values {
                    let vj = serde_json::to_string(&v)
                        .map_err(|e| BlueprintApplyError::Internal(e.to_string()))?;
                    sqlx::query(
                        "INSERT INTO theme_option_values (owner_kind, owner_id, option_key, value_json)
                         VALUES ('theme', ?, ?, ?)
                         ON CONFLICT(owner_kind, owner_id, option_key) DO UPDATE SET value_json = excluded.value_json",
                    )
                    .bind(tid)
                    .bind(&k)
                    .bind(&vj)
                    .execute(&mut *tx)
                    .await?;
                    let ids = builder_preflight::option_media(&specs, &k, &v);
                    crate::storage::fields::verify_collected_media_ids_in_conn(&mut tx, &ids)
                        .await
                        .map_err(|_| builder_preflight::invalid_option(&k))?;
                    crate::storage::settings::sync_theme_option_media_refs_in_conn(
                        &mut tx,
                        tid,
                        "theme",
                        tid,
                        "",
                        &k,
                        &ids.all_ids(),
                    )
                    .await
                    .map_err(|e| BlueprintApplyError::Internal(e.1.to_string()))?;
                }
            }
        }
    }

    crate::storage::permalinks::sync_claims_in_tx(&mut tx)
        .await
        .map_err(|crate::error::ApiError(status, msg)| {
            if status == axum::http::StatusCode::CONFLICT {
                BlueprintApplyError::Conflict(msg.into_owned())
            } else if status.is_client_error() {
                BlueprintApplyError::Validation(vec![BlueprintFieldError {
                    path: "permalinks".into(),
                    message: msg.into_owned(),
                }])
            } else {
                BlueprintApplyError::Internal(msg.into_owned())
            }
        })?;

    crate::storage::search::rebuild_search_index_in_conn(&mut tx)
        .await
        .map_err(|e| BlueprintApplyError::Internal(e.1.to_string()))?;

    tx.commit().await?;
    Ok(form_map)
}
