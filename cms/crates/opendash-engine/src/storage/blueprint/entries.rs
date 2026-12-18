use std::collections::{BTreeMap, BTreeSet};

use opendash_core::{
    blueprint::{BlueprintApplyMode, BlueprintEntrySpec, BlueprintFieldError},
    builder::BuilderDocument,
};
use serde_json::{Value, json};
use sqlx::{Sqlite, Transaction};

use super::{BlueprintApplyError, forms::resolve_blueprint_placeholders};

pub(super) fn previous_builder_doc_from_prior(
    content_type: &str,
    prior: Option<&(Option<String>, Option<String>)>,
) -> Option<BuilderDocument> {
    let (body_opt, doc_opt) = prior?;
    if content_type == "pattern" {
        return doc_opt
            .as_deref()
            .and_then(|s| BuilderDocument::from_json(s.as_bytes()).ok());
    }
    if let Some(body) = body_opt.as_deref()
        && opendash_core::builder_blocks::contains_blocks(body)
    {
        return opendash_core::builder_blocks::parse_blocks_to_builder_document(body)
            .ok()
            .map(|p| p.document);
    }
    doc_opt
        .as_deref()
        .and_then(|s| BuilderDocument::from_json(s.as_bytes()).ok())
}

/// Ensures an uncommitted DB identity exists inside `tx` for a cyclic blueprint row.
/// Returns `true` when a brand-new `'draft'` stub was inserted; `false` when an
/// existing active row was reused without mutation under `Upsert`.
pub(super) async fn ensure_cyclic_stub_in_tx(
    tx: &mut Transaction<'_, Sqlite>,
    content_type: &str,
    slug: &str,
    title: &str,
    loc: &str,
    page_layout_key: Option<&str>,
    mode: BlueprintApplyMode,
) -> Result<bool, BlueprintApplyError> {
    let trashed_id: Option<i64> = sqlx::query_scalar(
        "SELECT id FROM content_entries WHERE content_type_key = ? AND slug = ? AND locale = ? AND trashed_at IS NOT NULL LIMIT 1",
    )
    .bind(content_type)
    .bind(slug)
    .bind(loc)
    .fetch_optional(&mut **tx)
    .await?;
    if trashed_id.is_some() {
        return Err(BlueprintApplyError::Conflict(format!(
            "Entry '{content_type}/{slug}' is currently in Trash for locale '{loc}'.",
        )));
    }
    let existing_id: Option<i64> = sqlx::query_scalar(
        "SELECT id FROM content_entries WHERE content_type_key = ? AND slug = ? AND locale = ? AND trashed_at IS NULL",
    )
    .bind(content_type)
    .bind(slug)
    .bind(loc)
    .fetch_optional(&mut **tx)
    .await?;
    if existing_id.is_some() {
        if mode == BlueprintApplyMode::CreateOnly {
            return Err(BlueprintApplyError::Conflict(format!(
                "Entry '{content_type}/{slug}' already exists.",
            )));
        }
        return Ok(false);
    }
    let tg = format!("bp-{content_type}-{slug}");
    sqlx::query(
        "INSERT INTO content_entries
            (content_type_key, locale, translation_group_id, slug, title, values_json, publication_status, content_mode, page_layout_key)
         VALUES (?, ?, ?, ?, ?, '{}', 'draft', 'editor', ?)",
    )
    .bind(content_type)
    .bind(loc)
    .bind(&tg)
    .bind(slug)
    .bind(title)
    .bind(page_layout_key)
    .execute(&mut **tx)
    .await?;
    Ok(true)
}

pub(super) async fn upsert_entries_in_tx(
    tx: &mut Transaction<'_, Sqlite>,
    entries: &[BlueprintEntrySpec],
    default_locale: &str,
    media_map: &BTreeMap<String, String>,
    form_map: &BTreeMap<String, i64>,
    package: bool,
) -> Result<(), BlueprintApplyError> {
    for (idx, entry) in entries.iter().enumerate() {
        let loc = entry.locale.as_deref().unwrap_or(default_locale);
        let status = entry.status.as_deref().unwrap_or("published");

        let mut fields_val = match &entry.fields {
            Some(map) => Value::Object(map.clone().into_iter().collect()),
            None => Value::Object(serde_json::Map::new()),
        };
        resolve_blueprint_placeholders(
            &mut fields_val,
            &format!("entries[{idx}].fields"),
            media_map,
            form_map,
        )
        .map_err(BlueprintApplyError::Validation)?;

        let mut fields_obj = match fields_val {
            Value::Object(obj) => obj,
            _ => unreachable!(),
        };
        if let Some(excerpt) = entry.excerpt.as_deref() {
            fields_obj.insert("excerpt".to_owned(), Value::String(excerpt.to_owned()));
        }

        let resolved_doc: Option<(BuilderDocument, String)> =
            if let Some(blocks) = &entry.builder_blocks {
                let mut blocks_val = Value::Array(blocks.clone());
                resolve_blueprint_placeholders(
                    &mut blocks_val,
                    &format!("entries[{idx}].builder_blocks"),
                    media_map,
                    form_map,
                )
                .map_err(BlueprintApplyError::Validation)?;

                let doc_val = json!({
                    "schema_version": 1,
                    "blocks": blocks_val,
                });
                let doc_json = serde_json::to_string(&doc_val)
                    .map_err(|e| BlueprintApplyError::Internal(e.to_string()))?;
                let doc: BuilderDocument = serde_json::from_value(doc_val).map_err(|e| {
                    BlueprintApplyError::Validation(vec![BlueprintFieldError {
                        path: format!("entries[{idx}].builder_blocks"),
                        message: format!("Invalid builder_blocks AST: {e}"),
                    }])
                })?;
                let serialized_body =
                    opendash_core::builder_blocks::serialize_builder_document_to_blocks(&doc)
                        .map_err(|e| {
                            BlueprintApplyError::Validation(vec![BlueprintFieldError {
                                path: format!("entries[{idx}].builder_blocks"),
                                message: e.to_string(),
                            }])
                        })?;
                fields_obj.insert("body".to_owned(), Value::String(serialized_body));
                Some((doc, doc_json))
            } else {
                None
            };

        let fields_map_for_media: std::collections::BTreeMap<String, Value> = fields_obj
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let fields_json = serde_json::to_string(&Value::Object(fields_obj))
            .map_err(|e| BlueprintApplyError::Internal(e.to_string()))?;
        let content_mode = if resolved_doc.is_some() {
            "builder"
        } else {
            "editor"
        };
        let tg = format!("bp-{}-{}", entry.content_type, entry.slug);

        let trashed_id: Option<i64> = sqlx::query_scalar(
            "SELECT id FROM content_entries WHERE content_type_key = ? AND slug = ? AND locale = ? AND trashed_at IS NOT NULL LIMIT 1",
        )
        .bind(&entry.content_type)
        .bind(&entry.slug)
        .bind(loc)
        .fetch_optional(&mut **tx)
        .await?;
        if trashed_id.is_some() {
            return Err(BlueprintApplyError::Conflict(format!(
                "Entry '{}/{}' is currently in Trash for locale '{loc}'.",
                entry.content_type, entry.slug
            )));
        }

        let existing_id: Option<i64> = sqlx::query_scalar(
            "SELECT id FROM content_entries WHERE content_type_key = ? AND slug = ? AND locale = ? AND trashed_at IS NULL",
        )
        .bind(&entry.content_type)
        .bind(&entry.slug)
        .bind(loc)
        .fetch_optional(&mut **tx)
        .await?;

        let entry_id = if let Some(eid) = existing_id {
            sqlx::query(
                "UPDATE content_entries
                 SET title = ?, values_json = ?, publication_status = ?, content_mode = ?,
                     page_layout_key = COALESCE(?, page_layout_key),
                     published_at = CASE WHEN ? = 'published' AND published_at IS NULL THEN strftime('%Y-%m-%dT%H:%M:%fZ', 'now') ELSE published_at END,
                     version = version + 1,
                     updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
                 WHERE id = ?",
            )
            .bind(&entry.title)
            .bind(&fields_json)
            .bind(status)
            .bind(content_mode)
            .bind(entry.page_layout_key.as_deref())
            .bind(status)
            .bind(eid)
            .execute(&mut **tx)
            .await?;
            eid
        } else {
            let new_id: i64 = sqlx::query_scalar(
                "INSERT INTO content_entries
                    (content_type_key, locale, translation_group_id, slug, title, values_json, publication_status, content_mode, page_layout_key)
                 VALUES (?, ?, ?, ?, ?, ?, 'draft', ?, ?)
                 RETURNING id",
            )
            .bind(&entry.content_type)
            .bind(loc)
            .bind(&tg)
            .bind(&entry.slug)
            .bind(&entry.title)
            .bind(&fields_json)
            .bind(content_mode)
            .bind(entry.page_layout_key.as_deref())
            .fetch_one(&mut **tx)
            .await?;
            if status == "published" {
                sqlx::query(
                    "UPDATE content_entries
                     SET publication_status = 'published',
                         published_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
                     WHERE id = ?",
                )
                .bind(new_id)
                .execute(&mut **tx)
                .await?;
            }
            new_id
        };

        let mut allow_builder_refs = false;
        if let Some(effective) = crate::storage::content::load_effective_content_schema_in_tx(
            &mut **tx,
            &entry.content_type,
        )
        .await
        .map_err(|e| BlueprintApplyError::Internal(e.1.to_string()))?
        {
            allow_builder_refs = crate::storage::builder::body_allows_public_refs(&effective);
            crate::storage::entries::sync_entry_field_media_refs_in_conn(
                &mut **tx,
                entry_id,
                &effective,
                &fields_map_for_media,
            )
            .await
            .map_err(|e| BlueprintApplyError::Internal(e.1.to_string()))?;
        }

        if let Some((doc, doc_json)) = resolved_doc {
            if entry.content_type == "pattern" {
                sqlx::query(
                    "INSERT INTO entry_builder_documents (entry_id, document_json, updated_at)
                     VALUES (?, ?, datetime('now'))
                     ON CONFLICT(entry_id) DO UPDATE SET document_json = excluded.document_json, updated_at = excluded.updated_at",
                )
                .bind(entry_id)
                .bind(&doc_json)
                .execute(&mut **tx)
                .await?;
            } else {
                sqlx::query("DELETE FROM entry_builder_documents WHERE entry_id = ?")
                    .bind(entry_id)
                    .execute(&mut **tx)
                    .await?;
            }
            let ref_doc = if entry.content_type == "pattern" || allow_builder_refs {
                Some(&doc)
            } else {
                None
            };
            crate::storage::builder::replace_entry_builder_refs(tx, entry_id, ref_doc)
                .await
                .map_err(|e| BlueprintApplyError::Internal(e.1.to_string()))?;
        } else {
            sqlx::query("DELETE FROM entry_builder_documents WHERE entry_id = ?")
                .bind(entry_id)
                .execute(&mut **tx)
                .await?;
            crate::storage::builder::replace_entry_builder_refs(tx, entry_id, None)
                .await
                .map_err(|e| BlueprintApplyError::Internal(e.1.to_string()))?;
        }

        if !entry.terms.is_empty() {
            let mut seen = BTreeSet::new();
            let mut term_ids = Vec::with_capacity(entry.terms.len());
            for (ti, tref) in entry.terms.iter().enumerate() {
                let term_id =
                    super::entry_terms::lookup(tx, &tref.taxonomy, loc, &tref.slug).await?;
                let Some(tid) = term_id else {
                    return Err(BlueprintApplyError::Validation(vec![BlueprintFieldError {
                        path: format!("entries[{idx}].terms[{ti}]"),
                        message: format!(
                            "Taxonomy term '{}:{}' not found for locale '{loc}'.",
                            tref.taxonomy, tref.slug
                        ),
                    }]));
                };
                if !package {
                    sqlx::query(
                    "INSERT INTO content_type_taxonomy_eligibility
                        (content_type_key, taxonomy_kind, owner_kind, owner_id, provider_status, declaration_state)
                     VALUES (?, ?, 'user', NULL, 'active', 'declared')
                     ON CONFLICT(content_type_key, taxonomy_kind) DO UPDATE SET
                        provider_status = 'active',
                        declaration_state = 'declared',
                        updated_at = datetime('now')",
                )
                .bind(&entry.content_type)
                .bind(&tref.taxonomy)
                .execute(&mut **tx)
                .await?;
                }
                if seen.insert(tid) {
                    term_ids.push(tid);
                }
            }
            crate::storage::entries::replace_term_ids(tx, entry_id, &term_ids)
                .await
                .map_err(|e| BlueprintApplyError::Internal(e.1.to_string()))?;
        }
    }
    Ok(())
}
