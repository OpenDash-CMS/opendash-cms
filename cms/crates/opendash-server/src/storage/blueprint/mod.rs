mod entries;
mod forms;
mod media;

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

use opendash_core::blueprint::{
    BlueprintApplyCounts, BlueprintApplyMode, BlueprintApplyReport, BlueprintFieldError,
    SiteBlueprintV1,
};
use serde_json::{Value, json};
use sqlx::{SqliteConnection, SqlitePool};

use crate::storage::theme::{RevisionActivationOutcome, activate_folder_theme};

#[derive(Debug, Default, Clone)]
pub struct BlueprintApplyOptions {
    pub assets_root: Option<PathBuf>,
    pub uploads_root: Option<PathBuf>,
}

#[derive(Debug)]
pub enum BlueprintApplyError {
    Validation(Vec<BlueprintFieldError>),
    Conflict(String),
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

    // Reject HTTP/MCP/remote media[].file before dry_run or DB; offline ingests outside tx.
    let ingested =
        media::preflight_and_ingest_media(db, themes_root, blueprint, opts, dry_run).await?;

    let res = apply_with_ingested(db, themes_root, blueprint, mode, dry_run, &ingested).await;
    if res.is_err() && !dry_run && !ingested.created_ids.is_empty() {
        media::cleanup_unreferenced_media(db, &ingested.created_ids).await;
    }
    res
}

async fn check_create_only_conflicts_in_conn(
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
    Ok(())
}

fn validate_dry_run_placeholders(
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
    Ok(())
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
    };

    if dry_run {
        let mut conn = db.acquire().await?;
        if mode == BlueprintApplyMode::CreateOnly {
            check_create_only_conflicts_in_conn(&mut conn, blueprint, &default_locale).await?;
        }
        let mut dry_forms = forms::load_existing_form_ids_in_conn(&mut conn).await?;
        for (idx, cf) in blueprint.contact_forms.iter().enumerate() {
            dry_forms
                .entry(cf.slug.clone())
                .or_insert_with(|| (idx as i64) + 1);
        }
        validate_dry_run_placeholders(blueprint, &ingested.media_map, &dry_forms)?;
        return Ok(BlueprintApplyReport {
            ok: true,
            dry_run: true,
            mode,
            counts,
            warnings,
        });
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
    if mode == BlueprintApplyMode::CreateOnly {
        check_create_only_conflicts_in_conn(&mut tx, blueprint, &default_locale).await?;
    }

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

    apply_schema_and_menus_in_tx(
        &mut tx,
        blueprint,
        &default_locale,
        &ingested.media_map,
        &form_map,
    )
    .await?;

    tx.commit().await?;
    Ok(BlueprintApplyReport {
        ok: true,
        dry_run: false,
        mode,
        counts,
        warnings,
    })
}

async fn apply_schema_and_menus_in_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    blueprint: &SiteBlueprintV1,
    default_locale: &str,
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
        let loc = term.locale.as_deref().unwrap_or(default_locale);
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
    entries::upsert_entries_in_tx(tx, &blueprint.entries, default_locale, media_map, form_map)
        .await?;
    for menu in &blueprint.menus {
        let menu_id: i64 = sqlx::query_scalar(
            "INSERT INTO site_menus (menu_key, title, version, origin_provenance)
             VALUES (?, ?, 1, 'blueprint')
             ON CONFLICT(menu_key) DO UPDATE SET title = excluded.title, version = site_menus.version + 1
             RETURNING id",
        )
        .bind(&menu.key)
        .bind(&menu.title)
        .fetch_one(&mut **tx)
        .await?;
        sqlx::query("DELETE FROM site_menu_items WHERE menu_id = ?")
            .bind(menu_id)
            .execute(&mut **tx)
            .await?;
        for (idx, item) in menu.items.iter().enumerate() {
            sqlx::query(
                "INSERT INTO site_menu_items (menu_id, parent_id, position, label, target_kind, external_url)
                 VALUES (?, NULL, ?, ?, 'external', ?)",
            )
            .bind(menu_id)
            .bind(idx as i64)
            .bind(&item.label)
            .bind(&item.url)
            .execute(&mut **tx)
            .await?;
        }
        if let Some(slot) = &menu.slot {
            let active_theme_id: Option<String> =
                sqlx::query_scalar("SELECT theme_id FROM runtime_theme_selection WHERE id = 1")
                    .fetch_optional(&mut **tx)
                    .await?;
            if let Some(tid) = active_theme_id {
                sqlx::query(
                    "INSERT INTO site_menu_slot_assignments (theme_id, locale, slot_key, menu_id)
                     VALUES (?, ?, ?, ?)
                     ON CONFLICT(theme_id, locale, slot_key) DO UPDATE SET menu_id = excluded.menu_id",
                )
                .bind(&tid)
                .bind(default_locale)
                .bind(slot)
                .bind(menu_id)
                .execute(&mut **tx)
                .await?;
            }
        }
    }
    if let Some(reading) = &blueprint.reading
        && let Some(home_slug) = &reading.home_page_slug
    {
        let page_id: Option<i64> = sqlx::query_scalar(
            "SELECT id FROM content_entries WHERE content_type_key = 'page' AND slug = ? AND locale = ? LIMIT 1",
        )
        .bind(home_slug)
        .bind(default_locale)
        .fetch_optional(&mut **tx)
        .await?;
        let Some(pid) = page_id else {
            return Err(BlueprintApplyError::Validation(vec![BlueprintFieldError {
                path: "reading.home_page_slug".into(),
                message: format!("Page with slug '{home_slug}' not found."),
            }]));
        };
        sqlx::query(
            "INSERT INTO site_reading_settings (locale, homepage_page_id, version, updated_at)
             VALUES (?1, ?2, 1, datetime('now'))
             ON CONFLICT(locale) DO UPDATE SET
                 homepage_page_id = excluded.homepage_page_id,
                 version = site_reading_settings.version + 1,
                 updated_at = excluded.updated_at",
        )
        .bind(default_locale)
        .bind(pid)
        .execute(&mut **tx)
        .await?;
    }
    Ok(())
}
