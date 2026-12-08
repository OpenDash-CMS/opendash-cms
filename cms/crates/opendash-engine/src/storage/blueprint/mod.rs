mod commerce;
mod entries;
mod forms;
mod media;
mod preflight;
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
    let ingested =
        media::preflight_and_ingest_media(db, themes_root, blueprint, opts, dry_run).await?;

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

    if let Err(err) =
        preflight::validate_dry_run_placeholders(blueprint, &ingested.media_map, &preview_forms)
    {
        if !dry_run && !ingested.created_ids.is_empty() {
            media::cleanup_unreferenced_media(db, uploads_root, &ingested.created_ids).await;
        }
        return Err(err);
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

    let res = apply_with_ingested(
        db,
        themes_root,
        blueprint,
        mode,
        folder_slug_to_activate.as_deref(),
        &locale_plan.effective_default_locale,
        counts,
        &ingested,
    )
    .await;
    if res.is_err() && !ingested.created_ids.is_empty() {
        media::cleanup_unreferenced_media(db, uploads_root, &ingested.created_ids).await;
    }
    res
}

#[allow(clippy::too_many_arguments)]
async fn apply_with_ingested(
    db: &SqlitePool,
    themes_root: &Path,
    blueprint: &SiteBlueprintV1,
    mode: BlueprintApplyMode,
    folder_slug_to_activate: Option<&str>,
    effective_default_locale: &str,
    counts: BlueprintApplyCounts,
    ingested: &media::IngestedBlueprintMedia,
) -> Result<BlueprintApplyReport, BlueprintApplyError> {
    let mut warnings = Vec::new();
    let mut prev_theme_selection: Option<(Option<String>, Option<String>, i64)> = None;
    let mut activated_theme_slug: Option<&str> = None;
    if let Some(slug) = folder_slug_to_activate {
        prev_theme_selection = sqlx::query_as(
            "SELECT theme_id, revision_id, version FROM runtime_theme_selection WHERE id = 1",
        )
        .fetch_optional(db)
        .await?;
        let ver = prev_theme_selection.as_ref().map(|r| r.2).unwrap_or(1);
        match activate_folder_theme(db, themes_root, slug, Some(ver)).await {
            Ok(RevisionActivationOutcome::Activated(_)) => {
                activated_theme_slug = Some(slug);
            }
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

    let tx_result =
        apply_blueprint_tx(db, blueprint, mode, ingested, effective_default_locale).await;
    let form_map = match tx_result {
        Ok(form_map) => form_map,
        Err(err) => {
            if let Some(activated_slug) = activated_theme_slug {
                compensate_theme_selection_after_failed_tx(
                    db,
                    themes_root,
                    activated_slug,
                    prev_theme_selection,
                )
                .await;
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

async fn compensate_theme_selection_after_failed_tx(
    db: &SqlitePool,
    themes_root: &Path,
    activated_slug: &str,
    prev_theme_selection: Option<(Option<String>, Option<String>, i64)>,
) {
    let post_ver: Option<i64> =
        sqlx::query_scalar("SELECT version FROM runtime_theme_selection WHERE id = 1")
            .fetch_optional(db)
            .await
            .ok()
            .flatten();
    if let Some((prev_tid, Some(prev_rev), _prev_ver)) = prev_theme_selection {
        let outcome =
            crate::storage::theme::activate_revision(db, themes_root, &prev_rev, post_ver).await;
        if matches!(outcome, Ok(RevisionActivationOutcome::NotFound))
            && let Some(ref tid) = prev_tid
            && let Ok(Some(current_rev)) = sqlx::query_scalar::<_, String>(
                "SELECT revision_id FROM runtime_theme_revisions WHERE theme_id = ? ORDER BY created_at DESC LIMIT 1",
            )
            .bind(tid)
            .fetch_optional(db)
            .await
        {
            let _ = crate::storage::theme::activate_revision(
                db,
                themes_root,
                &current_rev,
                post_ver,
            )
            .await;
        }
    } else {
        let _ = sqlx::query(
            "UPDATE theme_active_selection
             SET theme_id = NULL, revision_id = NULL, version = version + 1
             WHERE id = 1",
        )
        .execute(db)
        .await;
        crate::storage::theme::live_cache::invalidate_live_theme_cache(
            Some(themes_root),
            Some(activated_slug),
        );
        crate::page::BlockTemplateCache::global().clear();
        crate::template_sec::ThemeCompositionCache::global().clear();
        crate::cache::SiteCacheEpoch::global().bump();
    }
}

async fn apply_blueprint_tx(
    db: &SqlitePool,
    blueprint: &SiteBlueprintV1,
    mode: BlueprintApplyMode,
    ingested: &media::IngestedBlueprintMedia,
    effective_default_locale: &str,
) -> Result<BTreeMap<String, i64>, BlueprintApplyError> {
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    preflight::apply_media_metadata_patches_in_tx(&mut tx, &ingested.metadata_patches).await?;

    let form_map =
        forms::upsert_contact_forms_in_tx(&mut tx, &blueprint.contact_forms, mode).await?;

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
            if let (Some(tid), Value::Object(map)) = (active_theme_id.as_deref(), resolved) {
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
                    .bind(tid)
                    .bind(&k)
                    .bind(&vj)
                    .execute(&mut *tx)
                    .await?;
                    let mut opt_media_set = std::collections::BTreeSet::new();
                    forms::collect_known_media_ids(&v, &known_media, &mut opt_media_set);
                    if !opt_media_set.is_empty() {
                        crate::storage::settings::sync_theme_option_media_refs_in_conn(
                            &mut *tx,
                            tid,
                            "theme",
                            tid,
                            effective_default_locale,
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

    apply_schema_and_menus_in_tx(
        &mut tx,
        blueprint,
        effective_default_locale,
        active_theme_id.as_deref(),
        &ingested.media_map,
        &form_map,
    )
    .await?;

    commerce::apply_commerce_products_in_tx(
        &mut tx,
        blueprint,
        effective_default_locale,
        &ingested.media_map,
        &form_map,
        mode,
    )
    .await?;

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

async fn apply_schema_and_menus_in_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    blueprint: &SiteBlueprintV1,
    effective_default_locale: &str,
    active_theme_id: Option<&str>,
    media_map: &BTreeMap<String, String>,
    form_map: &BTreeMap<String, i64>,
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
        sqlx::query(
            "INSERT INTO taxonomy_terms (kind, locale, translation_group_id, name, slug)
             VALUES (?, ?, ?, ?, ?)
             ON CONFLICT(kind, locale, slug) DO UPDATE SET name = excluded.name",
        )
        .bind(&term.taxonomy)
        .bind(loc)
        .bind(&tg)
        .bind(&term.name)
        .bind(&term.slug)
        .execute(&mut **tx)
        .await?;
    }
    entries::upsert_entries_in_tx(
        tx,
        &blueprint.entries,
        effective_default_locale,
        media_map,
        form_map,
    )
    .await?;
    site_and_menus::apply_menus_in_tx(
        tx,
        &blueprint.menus,
        effective_default_locale,
        active_theme_id,
    )
    .await?;
    site_and_menus::apply_reading_settings_in_tx(
        tx,
        blueprint.reading.as_ref(),
        effective_default_locale,
    )
    .await?;
    Ok(())
}
