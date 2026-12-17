use std::collections::BTreeMap;

use opendash_core::blueprint::{BlueprintApplyMode, BlueprintFieldError, SiteBlueprintV1};
use serde_json::{Value, json};
use sqlx::{Sqlite, Transaction};

use super::BlueprintApplyError;

pub(super) async fn apply_schema_in_tx(
    tx: &mut Transaction<'_, Sqlite>,
    blueprint: &SiteBlueprintV1,
    effective_default_locale: &str,
    mode: BlueprintApplyMode,
    media_map: &BTreeMap<String, String>,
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
                            BlueprintApplyError::Validation(vec![
                                opendash_core::blueprint::BlueprintFieldError {
                                    path: format!("field_groups[{fg_idx}].location_rules"),
                                    message: format!("Invalid location_rules: {e}"),
                                },
                            ])
                        })?;
                    let dom = validate_location_rules_and_infer_domain(&parsed).map_err(|e| {
                        BlueprintApplyError::Validation(vec![
                            opendash_core::blueprint::BlueprintFieldError {
                                path: format!("field_groups[{fg_idx}].location_rules"),
                                message: e.message(),
                            },
                        ])
                    })?;
                    let tgts = extract_materialized_targets(&parsed).map_err(|e| {
                        BlueprintApplyError::Validation(vec![
                            opendash_core::blueprint::BlueprintFieldError {
                                path: format!("field_groups[{fg_idx}].location_rules"),
                                message: e.message(),
                            },
                        ])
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
    for (term_idx, term) in blueprint.terms.iter().enumerate() {
        let loc = term.locale.as_deref().unwrap_or(effective_default_locale);
        let mut tg = opendash_core::blueprint::blueprint_term_translation_group_id(
            &term.taxonomy,
            &term.slug,
        );
        let tg_taken: bool = sqlx::query_scalar(
            "SELECT EXISTS(
                SELECT 1 FROM taxonomy_terms
                 WHERE kind = ? AND translation_group_id = ? AND locale = ? AND slug != ?
            )",
        )
        .bind(&term.taxonomy)
        .bind(&tg)
        .bind(loc)
        .bind(&term.slug)
        .fetch_one(&mut **tx)
        .await?;
        if tg_taken {
            let mut suffix = 2u32;
            loop {
                let candidate = opendash_core::blueprint::blueprint_term_translation_group_id(
                    &term.taxonomy,
                    &format!("{}-{suffix}", term.slug),
                );
                let taken: bool = sqlx::query_scalar(
                    "SELECT EXISTS(
                        SELECT 1 FROM taxonomy_terms
                         WHERE kind = ? AND translation_group_id = ? AND locale = ? AND slug != ?
                    )",
                )
                .bind(&term.taxonomy)
                .bind(&candidate)
                .bind(loc)
                .bind(&term.slug)
                .fetch_one(&mut **tx)
                .await?;
                if !taken {
                    tg = candidate;
                    break;
                }
                suffix += 1;
            }
        }
        let desc_norm = term.description.as_deref().map(|d| d.trim().to_owned());
        let values_desc = desc_norm.as_deref().unwrap_or("");
        let feat_id = if let Some(raw) = term.featured_image.as_deref() {
            let path = format!("terms[{term_idx}].featured_image");
            let resolved = super::preflight_terms::resolve_term_featured_image_placeholder(
                raw, &path, media_map,
            )?;
            let valid = crate::storage::taxonomy::validate_featured_image_in_tx(tx, &resolved)
                .await
                .map_err(|err| {
                    if err.0.is_client_error() {
                        BlueprintApplyError::Validation(vec![BlueprintFieldError {
                            path,
                            message: err.1.into_owned(),
                        }])
                    } else {
                        BlueprintApplyError::Internal(err.1.into_owned())
                    }
                })?;
            Some(valid)
        } else {
            None
        };
        if starter || mode == BlueprintApplyMode::CreateOnly {
            sqlx::query(
                "INSERT INTO taxonomy_terms
                    (kind, locale, translation_group_id, name, slug, featured_image_media_id, description)
                 VALUES (?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(&term.taxonomy)
            .bind(loc)
            .bind(&tg)
            .bind(&term.name)
            .bind(&term.slug)
            .bind(feat_id.as_deref())
            .bind(values_desc)
            .execute(&mut **tx)
            .await?;
        } else {
            sqlx::query(
                "INSERT INTO taxonomy_terms
                    (kind, locale, translation_group_id, name, slug, featured_image_media_id, description)
                 VALUES (?, ?, ?, ?, ?, ?, ?)
                 ON CONFLICT(kind, locale, slug) DO UPDATE SET
                    name = excluded.name,
                    description = COALESCE(?, taxonomy_terms.description),
                    featured_image_media_id = COALESCE(?, taxonomy_terms.featured_image_media_id),
                    version = taxonomy_terms.version + 1",
            )
            .bind(&term.taxonomy)
            .bind(loc)
            .bind(&tg)
            .bind(&term.name)
            .bind(&term.slug)
            .bind(feat_id.as_deref())
            .bind(values_desc)
            .bind(desc_norm.as_deref())
            .bind(feat_id.as_deref())
            .execute(&mut **tx)
            .await?;
        }
    }
    Ok(())
}
