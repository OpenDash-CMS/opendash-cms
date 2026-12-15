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
mod preflight;
mod reading;
mod references;
mod site_and_menus;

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

    let (locale_plan, existing_forms) = {
        let mut conn = db.acquire().await?;
        let locale_plan =
            preflight::prepare_blueprint_preflight_in_conn(&mut conn, blueprint, mode).await?;
        let existing_forms = forms::load_existing_form_ids_in_conn(&mut conn).await?;
        (locale_plan, existing_forms)
    };

    // Reject HTTP/MCP/remote media[].file and run media decode/ingest only after schema/conflict preflight passes.
    let snapshot = activation_guard::Snapshot::read(&mut *db.acquire().await?).await?;
    let candidate =
        builder_preflight::candidate(themes_root, folder_slug_to_activate.as_deref()).await?;
    let ingested =
        media::preflight_and_ingest_media(db, themes_root, blueprint, opts, true).await?;

    let mut preview_forms = existing_forms;
    for (idx, cf) in blueprint.contact_forms.iter().enumerate() {
        preview_forms
            .entry(cf.slug.clone())
            .or_insert_with(|| (idx as i64) + 1);
    }

    let uploads_root = opts.uploads_root.clone().unwrap_or_else(|| {
        themes_root
            .parent()
            .map(|p| p.join("uploads"))
            .unwrap_or_else(|| PathBuf::from("uploads"))
    });

    let bindings = ordered_writes::preview(
        &mut *db.acquire().await?,
        blueprint,
        &locale_plan,
        &ingested,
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
            media_ids: ingested.media_map.clone(),
            form_ids,
        });
    }

    let ingested =
        media::preflight_and_ingest_media(db, themes_root, blueprint, opts, false).await?;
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
    apply_schema_in_tx(&mut tx, blueprint, effective_default_locale, starter).await?;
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

async fn apply_schema_in_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    blueprint: &SiteBlueprintV1,
    effective_default_locale: &str,
    starter: bool,
) -> Result<(), BlueprintApplyError> {
    for ct in &blueprint.content_types {
        let def = json!({
            "key": ct.key,
            "label": ct.label,
            "singular_label": ct.singular_label.as_deref().unwrap_or(&ct.label),
            "settings": {
                "public": ct.public.unwrap_or(true),
                "has_archive": ct.has_archive.unwrap_or(true),
                "publication": ct.publication.as_deref().unwrap_or("draft_publish"),
                "supports": ["editor", "featured_image", "excerpt"],
            },
        })
        .to_string();
        sqlx::query(
            "INSERT INTO content_types (key, definition_json, owner_kind, provider_status, declaration_state, version)
             VALUES (?, ?, 'user', 'active', 'declared', 1)
             ON CONFLICT(key) DO UPDATE SET definition_json = excluded.definition_json, version = content_types.version + 1",
        )
        .bind(&ct.key)
        .bind(&def)
        .execute(&mut **tx)
        .await?;
    }
    for (fg_idx, fg) in blueprint.field_groups.iter().enumerate() {
        use opendash_core::content::{
            FieldGroupDomain, LocationRuleGroups, extract_materialized_targets,
            validate_location_rules_and_infer_domain,
        };
        let group_id = format!("user:{}", fg.key);
        let fields_json = serde_json::to_string(&fg.fields)
            .map_err(|e| BlueprintApplyError::Internal(e.to_string()))?;
        let rules_json = fg
            .location_rules
            .as_ref()
            .map(serde_json::to_string)
            .transpose()
            .map_err(|e| BlueprintApplyError::Internal(e.to_string()))?
            .unwrap_or_else(|| "[]".to_string());
        let (domain_str, targets): (&'static str, Vec<(String, String)>) =
            match fg.location_rules.as_ref() {
                Some(Value::Array(arr)) if !arr.is_empty() => {
                    let parsed: LocationRuleGroups =
                        serde_json::from_value(Value::Array(arr.clone())).map_err(|e| {
                            BlueprintApplyError::Validation(vec![BlueprintFieldError {
                                path: format!("field_groups[{fg_idx}].location_rules"),
                                message: format!("Invalid location_rules: {e}"),
                            }])
                        })?;
                    let dom = validate_location_rules_and_infer_domain(&parsed).map_err(|e| {
                        BlueprintApplyError::Validation(vec![BlueprintFieldError {
                            path: format!("field_groups[{fg_idx}].location_rules"),
                            message: e.message(),
                        }])
                    })?;
                    let tgts = extract_materialized_targets(&parsed).map_err(|e| {
                        BlueprintApplyError::Validation(vec![BlueprintFieldError {
                            path: format!("field_groups[{fg_idx}].location_rules"),
                            message: e.message(),
                        }])
                    })?;
                    let dom_str = match dom {
                        FieldGroupDomain::Content => "content",
                        FieldGroupDomain::Term => "term",
                        FieldGroupDomain::OptionsPage => "options_page",
                    };
                    (dom_str, tgts)
                }
                _ => ("content", Vec::new()),
            };
        sqlx::query(
            "INSERT INTO content_field_groups
                (group_id, owner_kind, owner_id, local_key, title, description, fields_json, domain, location_rules_json, default_region, default_order, collapsible, status, version)
             VALUES (?, 'user', NULL, ?, ?, ?, ?, ?, ?, 'main_bottom', 0, 1, 'active', 1)
             ON CONFLICT(group_id) DO UPDATE SET
                title = excluded.title,
                description = excluded.description,
                fields_json = excluded.fields_json,
                domain = excluded.domain,
                location_rules_json = excluded.location_rules_json,
                version = content_field_groups.version + 1",
        )
        .bind(&group_id)
        .bind(&fg.key)
        .bind(&fg.title)
        .bind(fg.description.as_deref().unwrap_or(""))
        .bind(&fields_json)
        .bind(domain_str)
        .bind(&rules_json)
        .execute(&mut **tx)
        .await?;
        sqlx::query("DELETE FROM content_field_group_targets WHERE group_id = ?")
            .bind(&group_id)
            .execute(&mut **tx)
            .await?;
        for (t_kind, t_key) in targets {
            sqlx::query(
                "INSERT INTO content_field_group_targets
                    (group_id, target_kind, target_key, association_state)
                 VALUES (?, ?, ?, 'declared')",
            )
            .bind(&group_id)
            .bind(&t_kind)
            .bind(&t_key)
            .execute(&mut **tx)
            .await?;
        }
    }
    for tax in &blueprint.taxonomies {
        sqlx::query(
            "INSERT INTO taxonomy_definitions (key, label, hierarchical, public, settings_json, rewrite_base, owner_kind)
             VALUES (?, ?, ?, ?, '{}', ?, 'user')
             ON CONFLICT(key) DO UPDATE SET label = excluded.label, hierarchical = excluded.hierarchical, public = excluded.public",
        )
        .bind(&tax.key)
        .bind(&tax.label)
        .bind(i64::from(tax.hierarchical.unwrap_or(false)))
        .bind(i64::from(tax.public.unwrap_or(true)))
        .bind(&tax.key)
        .execute(&mut **tx)
        .await?;
    }
    for term in &blueprint.terms {
        let loc = term.locale.as_deref().unwrap_or(effective_default_locale);
        let tg = format!("bp-{}-{}", term.taxonomy, term.slug);
        sqlx::query(if starter{"INSERT INTO taxonomy_terms (kind,locale,translation_group_id,name,slug) VALUES (?,?,?,?,?)"}else{
            "INSERT INTO taxonomy_terms (kind, locale, translation_group_id, name, slug)
             VALUES (?, ?, ?, ?, ?)
             ON CONFLICT(kind, locale, slug) DO UPDATE SET name = excluded.name"}
        )
        .bind(&term.taxonomy)
        .bind(loc)
        .bind(&tg)
        .bind(&term.name)
        .bind(&term.slug)
        .execute(&mut **tx)
        .await?;
    }
    Ok(())
}
