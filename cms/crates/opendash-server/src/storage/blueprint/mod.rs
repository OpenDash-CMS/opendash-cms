use std::path::Path;

use opendash_core::blueprint::{
    BlueprintApplyCounts, BlueprintApplyMode, BlueprintApplyReport, BlueprintFieldError,
    SiteBlueprintV1,
};
use serde_json::json;
use sqlx::SqlitePool;

use crate::storage::theme::{RevisionActivationOutcome, activate_folder_theme};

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
    blueprint
        .validate()
        .map_err(BlueprintApplyError::Validation)?;

    let mut warnings = Vec::new();
    let default_locale: String =
        sqlx::query_scalar("SELECT code FROM site_locales WHERE is_default = 1 LIMIT 1")
            .fetch_optional(db)
            .await?
            .unwrap_or_else(|| "en".to_string());

    // Pre-validate theme folder existence if requested.
    let folder_slug_to_activate = blueprint
        .theme
        .as_ref()
        .and_then(|t| t.activate.as_deref())
        .map(|spec| spec.strip_prefix("folder:").unwrap_or(spec).to_string());

    if let Some(slug) = &folder_slug_to_activate {
        let manifest_path = themes_root.join(slug).join("theme.json");
        if !manifest_path.is_file() {
            return Err(BlueprintApplyError::Validation(vec![BlueprintFieldError {
                path: "theme.activate".into(),
                message: format!(
                    "Theme folder '{slug}' not found at {}",
                    manifest_path.display()
                ),
            }]));
        }
    }

    if mode == BlueprintApplyMode::CreateOnly {
        for ct in &blueprint.content_types {
            let exists: i64 =
                sqlx::query_scalar("SELECT COUNT(*) FROM content_types WHERE key = ?")
                    .bind(&ct.key)
                    .fetch_one(db)
                    .await?;
            if exists > 0 {
                return Err(BlueprintApplyError::Conflict(format!(
                    "Content type '{}' already exists.",
                    ct.key
                )));
            }
        }
        for entry in &blueprint.entries {
            let loc = entry.locale.as_deref().unwrap_or(&default_locale);
            let exists: i64 = sqlx::query_scalar(
                "SELECT COUNT(*) FROM content_entries WHERE content_type_key = ? AND slug = ? AND locale = ?",
            )
            .bind(&entry.content_type)
            .bind(&entry.slug)
            .bind(loc)
            .fetch_one(db)
            .await?;
            if exists > 0 {
                return Err(BlueprintApplyError::Conflict(format!(
                    "Entry '{}/{}' already exists.",
                    entry.content_type, entry.slug
                )));
            }
        }
    }

    let counts = BlueprintApplyCounts {
        content_types: blueprint.content_types.len(),
        field_groups: blueprint.field_groups.len(),
        taxonomies: blueprint.taxonomies.len(),
        terms: blueprint.terms.len(),
        entries: blueprint.entries.len(),
        menus: blueprint.menus.len(),
    };

    if dry_run {
        return Ok(BlueprintApplyReport {
            ok: true,
            dry_run: true,
            mode,
            counts,
            warnings,
        });
    }

    // Activate folder theme outside the write transaction (uses its own BEGIN IMMEDIATE).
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

    let mut tx = db.begin().await?;

    if let Some(site) = &blueprint.site {
        if site.title.is_some() || site.tagline.is_some() || site.timezone.is_some() {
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
            let active_theme_id: Option<String> =
                sqlx::query_scalar("SELECT theme_id FROM runtime_theme_selection WHERE id = 1")
                    .fetch_optional(&mut *tx)
                    .await?;
            if let Some(tid) = active_theme_id {
                for (k, v) in opts {
                    let vj = serde_json::to_string(v)
                        .map_err(|e| BlueprintApplyError::Internal(e.to_string()))?;
                    sqlx::query(
                        "INSERT INTO theme_option_values (owner_kind, owner_id, option_key, value_json)
                         VALUES ('theme', ?, ?, ?)
                         ON CONFLICT(owner_kind, owner_id, option_key) DO UPDATE SET value_json = excluded.value_json",
                    )
                    .bind(&tid)
                    .bind(k)
                    .bind(&vj)
                    .execute(&mut *tx)
                    .await?;
                }
            }
        }
    }

    for ct in &blueprint.content_types {
        let def = json!({
            "key": ct.key,
            "label": ct.label,
            "singular_label": ct.singular_label.as_deref().unwrap_or(&ct.label),
            "public": ct.public.unwrap_or(true),
            "has_archive": ct.has_archive.unwrap_or(true),
            "publication": ct.publication.as_deref().unwrap_or("draft_publish"),
        })
        .to_string();
        sqlx::query(
            "INSERT INTO content_types (key, definition_json, owner_kind, provider_status, declaration_state, version)
             VALUES (?, ?, 'user', 'active', 'declared', 1)
             ON CONFLICT(key) DO UPDATE SET definition_json = excluded.definition_json, version = content_types.version + 1",
        )
        .bind(&ct.key)
        .bind(&def)
        .execute(&mut *tx)
        .await?;
    }

    for fg in &blueprint.field_groups {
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
        sqlx::query(
            "INSERT INTO content_field_groups
                (group_id, owner_kind, owner_id, local_key, title, description, fields_json, domain, location_rules_json, default_region, default_order, collapsible, status, version)
             VALUES (?, 'user', '', ?, ?, ?, ?, 'post', ?, 'main', 0, 1, 'active', 1)
             ON CONFLICT(group_id) DO UPDATE SET title = excluded.title, description = excluded.description, fields_json = excluded.fields_json, location_rules_json = excluded.location_rules_json, version = content_field_groups.version + 1",
        )
        .bind(&group_id)
        .bind(&fg.key)
        .bind(&fg.title)
        .bind(fg.description.as_deref().unwrap_or(""))
        .bind(&fields_json)
        .bind(&rules_json)
        .execute(&mut *tx)
        .await?;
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
        .execute(&mut *tx)
        .await?;
    }

    for term in &blueprint.terms {
        let loc = term.locale.as_deref().unwrap_or(&default_locale);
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
        .execute(&mut *tx)
        .await?;
    }

    for entry in &blueprint.entries {
        let loc = entry.locale.as_deref().unwrap_or(&default_locale);
        let status = entry.status.as_deref().unwrap_or("published");
        let fields_json = entry
            .fields
            .as_ref()
            .map(serde_json::to_string)
            .transpose()
            .map_err(|e| BlueprintApplyError::Internal(e.to_string()))?
            .unwrap_or_else(|| "{}".to_string());
        let content_mode = if entry.builder_blocks.is_some() {
            "builder"
        } else {
            "editor"
        };
        let tg = format!("bp-{}-{}", entry.content_type, entry.slug);
        let pub_at = if status == "published" {
            Some("strftime('%Y-%m-%dT%H:%M:%fZ', 'now')")
        } else {
            None
        };

        let existing_id: Option<i64> = sqlx::query_scalar(
            "SELECT id FROM content_entries WHERE content_type_key = ? AND slug = ? AND locale = ?",
        )
        .bind(&entry.content_type)
        .bind(&entry.slug)
        .bind(loc)
        .fetch_optional(&mut *tx)
        .await?;

        let entry_id = if let Some(eid) = existing_id {
            sqlx::query(
                "UPDATE content_entries
                 SET title = ?, values_json = ?, publication_status = ?, content_mode = ?,
                     published_at = CASE WHEN ? = 'published' AND published_at IS NULL THEN strftime('%Y-%m-%dT%H:%M:%fZ', 'now') ELSE published_at END
                 WHERE id = ?",
            )
            .bind(&entry.title)
            .bind(&fields_json)
            .bind(status)
            .bind(content_mode)
            .bind(status)
            .bind(eid)
            .execute(&mut *tx)
            .await?;
            eid
        } else {
            let _ = pub_at;
            let new_id: i64 = sqlx::query_scalar(
                "INSERT INTO content_entries
                    (content_type_key, locale, translation_group_id, slug, title, values_json, publication_status, content_mode)
                 VALUES (?, ?, ?, ?, ?, ?, 'draft', ?)
                 RETURNING id",
            )
            .bind(&entry.content_type)
            .bind(loc)
            .bind(&tg)
            .bind(&entry.slug)
            .bind(&entry.title)
            .bind(&fields_json)
            .bind(content_mode)
            .fetch_one(&mut *tx)
            .await?;
            if status == "published" {
                sqlx::query(
                    "UPDATE content_entries
                     SET publication_status = 'published',
                         published_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
                     WHERE id = ?",
                )
                .bind(new_id)
                .execute(&mut *tx)
                .await?;
            }
            new_id
        };

        if let Some(blocks) = &entry.builder_blocks {
            let doc_json = json!({
                "schema_version": 1,
                "blocks": blocks,
            })
            .to_string();
            sqlx::query(
                "INSERT INTO entry_builder_documents (entry_id, document_json, updated_at)
                 VALUES (?, ?, datetime('now'))
                 ON CONFLICT(entry_id) DO UPDATE SET document_json = excluded.document_json, updated_at = excluded.updated_at",
            )
            .bind(entry_id)
            .bind(&doc_json)
            .execute(&mut *tx)
            .await?;
        }
    }

    for menu in &blueprint.menus {
        let menu_id: i64 = sqlx::query_scalar(
            "INSERT INTO site_menus (menu_key, title, version, origin_provenance)
             VALUES (?, ?, 1, 'blueprint')
             ON CONFLICT(menu_key) DO UPDATE SET title = excluded.title, version = site_menus.version + 1
             RETURNING id",
        )
        .bind(&menu.key)
        .bind(&menu.title)
        .fetch_one(&mut *tx)
        .await?;

        sqlx::query("DELETE FROM site_menu_items WHERE menu_id = ?")
            .bind(menu_id)
            .execute(&mut *tx)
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
            .execute(&mut *tx)
            .await?;
        }

        if let Some(slot) = &menu.slot {
            let active_theme_id: Option<String> =
                sqlx::query_scalar("SELECT theme_id FROM runtime_theme_selection WHERE id = 1")
                    .fetch_optional(&mut *tx)
                    .await?;
            if let Some(tid) = active_theme_id {
                sqlx::query(
                    "INSERT INTO site_menu_slot_assignments (theme_id, locale, slot_key, menu_id)
                     VALUES (?, ?, ?, ?)
                     ON CONFLICT(theme_id, locale, slot_key) DO UPDATE SET menu_id = excluded.menu_id",
                )
                .bind(&tid)
                .bind(&default_locale)
                .bind(slot)
                .bind(menu_id)
                .execute(&mut *tx)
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
        .bind(&default_locale)
        .fetch_optional(&mut *tx)
        .await?;
        if let Some(pid) = page_id {
            sqlx::query(
                "UPDATE site_reading_settings
                 SET homepage_page_id = ?, version = version + 1, updated_at = datetime('now')
                 WHERE locale = ?",
            )
            .bind(pid)
            .bind(&default_locale)
            .execute(&mut *tx)
            .await?;
        } else {
            return Err(BlueprintApplyError::Validation(vec![BlueprintFieldError {
                path: "reading.home_page_slug".into(),
                message: format!("Page with slug '{home_slug}' not found."),
            }]));
        }
    }

    tx.commit().await?;
    Ok(BlueprintApplyReport {
        ok: true,
        dry_run: false,
        mode,
        counts,
        warnings,
    })
}
