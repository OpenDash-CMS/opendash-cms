use std::collections::{BTreeMap, HashMap, HashSet};

use opendash_core::content::{EffectiveContentSchema, FieldRole, TaxonomySelectionMode};
use opendash_core::import::{
    ImportWarningItem, ImportWarningSeverity, WxrEntryRecord, fit_slug_with_suffix,
};
use serde_json::Value;
use sqlx::{SqliteConnection, Transaction};

use crate::error::ApiResult;

use super::push_warn;
use super::wxr_terms::{TaxonomyRuleInfo, TermResolutionCache};

pub(crate) struct ExistingEntryRow {
    pub(crate) id: i64,
    pub(crate) content_mode: String,
    pub(crate) trashed: bool,
    pub(crate) values_json: String,
}

pub(crate) async fn load_existing_entry_row_in_tx(
    conn: &mut SqliteConnection,
    entry_id: i64,
) -> ApiResult<Option<ExistingEntryRow>> {
    let row: Option<(i64, String, Option<String>, String)> = sqlx::query_as(
        "SELECT id, content_mode, trashed_at, values_json FROM content_entries WHERE id = ?",
    )
    .bind(entry_id)
    .fetch_optional(conn)
    .await?;
    Ok(row.map(
        |(id, content_mode, trashed_at, values_json)| ExistingEntryRow {
            id,
            content_mode,
            trashed: trashed_at.is_some(),
            values_json,
        },
    ))
}

#[allow(clippy::too_many_arguments)]
pub(crate) async fn finish_entry_side_effects_in_tx(
    tx: &mut Transaction<'_, sqlx::Sqlite>,
    entry_id: i64,
    type_key: &str,
    target_locale: &str,
    desired_status: &str,
    schema: &EffectiveContentSchema,
    values: &BTreeMap<String, Value>,
    prev_body: Option<&str>,
    term_ids: &[i64],
    seo: &opendash_core::import::WxrSeoFields,
    og_image_media_id: Option<&str>,
) -> ApiResult<()> {
    crate::storage::entries::replace_term_ids(tx, entry_id, term_ids).await?;
    if desired_status == "published" && type_key == "post" {
        crate::storage::entries::enforce_taxonomy_publish_rules_in_tx(
            tx,
            type_key,
            entry_id,
            target_locale,
            Some(schema),
            None,
        )
        .await?;
    }
    crate::storage::entries::sync_entry_body_refs_in_conn(
        &mut **tx,
        entry_id,
        schema,
        values,
        prev_body,
        FieldRole::Admin,
        true,
    )
    .await?;

    if opendash_core::import::has_meaningful_seo(seo) || og_image_media_id.is_some() {
        sqlx::query(
            "INSERT INTO entry_seo (entry_id, title, description, og_image_id, canonical_url, noindex)
             VALUES (?, ?, ?, ?, ?, ?)
             ON CONFLICT(entry_id) DO UPDATE SET
                title = excluded.title,
                description = excluded.description,
                og_image_id = COALESCE(excluded.og_image_id, entry_seo.og_image_id),
                canonical_url = COALESCE(excluded.canonical_url, entry_seo.canonical_url),
                noindex = excluded.noindex",
        )
        .bind(entry_id)
        .bind(&seo.title)
        .bind(&seo.description)
        .bind(og_image_media_id)
        .bind(&seo.canonical_url)
        .bind(i64::from(seo.noindex))
        .execute(&mut **tx)
        .await?;
        crate::storage::seo::sync_entry_seo_media_ref_in_tx(&mut **tx, entry_id).await?;
    }
    Ok(())
}

pub(crate) async fn allocate_unique_entry_slug_in_tx(
    conn: &mut SqliteConnection,
    type_key: &str,
    target_locale: &str,
    base_slug: &str,
    term_ids: &[i64],
    primary_cat: Option<i64>,
) -> ApiResult<String> {
    if let Ok(resolved) = crate::storage::entries::resolve_auto_unique_slug_for_locale_in_tx(
        &mut *conn,
        type_key,
        base_slug,
        Some(term_ids),
        primary_cat,
        false,
        Some(target_locale),
    )
    .await
    {
        return Ok(resolved);
    }
    for n in 1usize..=500 {
        let cand = if n == 1 {
            base_slug.to_owned()
        } else {
            fit_slug_with_suffix(base_slug, n, 64)
        };
        let exists: i64 = sqlx::query_scalar(
            "SELECT EXISTS(
                SELECT 1 FROM content_entries
                 WHERE content_type_key = ? AND locale = ? AND slug = ?
             )",
        )
        .bind(type_key)
        .bind(target_locale)
        .bind(&cand)
        .fetch_one(&mut *conn)
        .await?;
        if exists == 0 && !crate::seo::is_reserved_system_root(&cand) {
            return Ok(cand);
        }
    }
    Ok(fit_slug_with_suffix(base_slug, 9999, 64))
}

pub(crate) fn collect_entry_term_ids(
    entry: &WxrEntryRecord,
    ext_id: &str,
    eligible: &[String],
    rules: &HashMap<String, TaxonomyRuleInfo>,
    term_cache: &TermResolutionCache,
    warnings: &mut Vec<ImportWarningItem>,
    warnings_total: &mut usize,
) -> (Vec<i64>, Option<i64>) {
    let mut ids = Vec::new();
    let mut seen = HashSet::new();
    let mut cat_ids = Vec::new();

    for (tax, refs, max_count) in [
        ("category", &entry.category_refs, 32usize),
        ("post_tag", &entry.tag_refs, 64usize),
    ] {
        if !eligible.iter().any(|k| k == tax) || !rules.contains_key(tax) {
            continue;
        }
        let single_only = rules
            .get(tax)
            .is_some_and(|r| r.settings.selection_mode == TaxonomySelectionMode::Single);
        let cap = if single_only { 1 } else { max_count };
        let mut tax_count = 0usize;
        for (raw_slug, _) in refs {
            let norm = opendash_core::import::normalize_kebab_slug(raw_slug, raw_slug, "t-", 64);
            let Some(tid) = term_cache
                .slug_to_id
                .get(&(tax.to_owned(), raw_slug.clone()))
                .or_else(|| term_cache.slug_to_id.get(&(tax.to_owned(), norm)))
                .copied()
            else {
                continue;
            };
            if tax_count >= cap {
                if single_only {
                    push_warn(
                        warnings,
                        warnings_total,
                        "taxonomy_single_clamped",
                        ImportWarningSeverity::Info,
                        Some(ext_id),
                        format!("Clamped '{tax}' terms to 1 (single-selection mode)."),
                    );
                }
                break;
            }
            if seen.insert(tid) && ids.len() < 96 {
                ids.push(tid);
                tax_count += 1;
                if tax == "category" {
                    cat_ids.push(tid);
                }
            }
        }
    }
    (ids, cat_ids.first().copied())
}

pub(crate) async fn check_missing_required_tax_in_tx(
    conn: &mut SqliteConnection,
    locale: &str,
    eligible: &[String],
    rules: &HashMap<String, TaxonomyRuleInfo>,
    term_ids: &[i64],
) -> ApiResult<Option<String>> {
    for tax_key in eligible {
        let Some(rule) = rules.get(tax_key) else {
            continue;
        };
        if !rule.settings.required_on_publish {
            continue;
        }
        let ids_json = serde_json::to_string(term_ids)?;
        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM taxonomy_terms WHERE kind = ? AND id IN (SELECT value FROM json_each(?))",
        )
        .bind(tax_key)
        .bind(ids_json)
        .fetch_one(&mut *conn)
        .await?;
        if count > 0 {
            continue;
        }
        if let Some(def_id) = rule.settings.default_term_id {
            let has_default: i64 = sqlx::query_scalar(
                "SELECT EXISTS(
                    SELECT 1 FROM taxonomy_terms
                     WHERE kind = ?1 AND locale = ?2
                       AND (id = ?3 OR translation_group_id = (
                           SELECT translation_group_id FROM taxonomy_terms WHERE id = ?3 AND kind = ?1
                       ))
                 )",
            )
            .bind(tax_key)
            .bind(locale)
            .bind(def_id)
            .fetch_one(&mut *conn)
            .await?;
            if has_default != 0 {
                continue;
            }
        }
        return Ok(Some(tax_key.clone()));
    }
    Ok(None)
}

pub(crate) fn apply_entry_field_values(
    values: &mut BTreeMap<String, Value>,
    schema: &EffectiveContentSchema,
    body_html: &str,
    excerpt: Option<&str>,
    featured_media_id: Option<&str>,
) {
    if schema.effective_fields.contains_key("body") {
        values.insert("body".to_owned(), Value::String(body_html.to_owned()));
    }
    if let Some(ex) = excerpt
        && schema.effective_fields.contains_key("excerpt")
    {
        if ex.is_empty() {
            values.remove("excerpt");
        } else {
            values.insert("excerpt".to_owned(), Value::String(ex.to_owned()));
        }
    }
    if let Some(mid) = featured_media_id
        && schema.effective_fields.contains_key("featured_image")
    {
        values.insert("featured_image".to_owned(), Value::String(mid.to_owned()));
    }
}
