use std::collections::BTreeMap;

use opendash_core::blueprint::{BlueprintFieldError, SiteBlueprintV1};
use serde_json::{Value, json};
use sqlx::{Sqlite, Transaction};

use super::{BlueprintApplyError, entries};

pub(super) async fn apply_schema_and_menus_in_tx(
    tx: &mut Transaction<'_, Sqlite>,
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
        let provenance = format!("blueprint:{}", menu.key);
        let menu_id: i64 = sqlx::query_scalar(
            "INSERT INTO site_menus (menu_key, title, version, origin_provenance)
             VALUES (?, ?, 1, ?)
             ON CONFLICT(menu_key) DO UPDATE SET title = excluded.title, version = site_menus.version + 1
             RETURNING id",
        )
        .bind(&menu.key)
        .bind(&menu.title)
        .bind(&provenance)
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
