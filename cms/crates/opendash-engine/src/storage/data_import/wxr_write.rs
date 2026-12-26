use std::collections::BTreeMap;

use opendash_core::content::ContentSupport;
use opendash_core::import::{
    ImportConflictMode, ImportExecutionSummary, ImportWarningItem, ImportWarningSeverity,
    WxrEntryRecord, WxrRunOptions, extract_wp_path, normalize_entry_title, normalize_excerpt,
    normalize_kebab_slug,
};
use serde_json::Value;
use sqlx::{SqliteConnection, Transaction};

use crate::config::RuntimeConfigV1;
use crate::error::{ApiError, ApiResult};
use crate::storage::settings::list_enabled_locales_in_conn;

use super::push_warn;
use super::source_map::{
    ScopeSourceMap, SourceMapTarget, entry_external_id, upsert_source_map_in_tx,
};
use super::wxr_entry_meta::{
    allocate_unique_entry_slug_in_tx, apply_entry_field_values, check_missing_required_tax_in_tx,
    collect_entry_term_ids, finish_entry_side_effects_in_tx, load_existing_entry_row_in_tx,
};
use super::wxr_redirects::apply_chunk_redirects_in_tx;
use super::wxr_terms::{TermResolutionCache, load_taxonomy_rules_in_tx};
use super::{ERR_ADMIN_NOT_FOUND, ERR_LOCALE_UNAVAILABLE};

#[derive(Debug, Clone)]
pub struct PreparedWxrEntry<'a> {
    pub entry: &'a WxrEntryRecord,
    pub rewritten_body_html: String,
    pub featured_media_id: Option<String>,
    pub og_image_media_id: Option<String>,
    pub resolved_date_utc: Option<String>,
}

pub async fn verify_import_actor_and_locale_in_conn(
    conn: &mut SqliteConnection,
    actor_user_id: Option<i64>,
    target_locale: &str,
) -> ApiResult<()> {
    if let Some(uid) = actor_user_id {
        let role: Option<String> = sqlx::query_scalar("SELECT role FROM users WHERE id = ?")
            .bind(uid)
            .fetch_optional(&mut *conn)
            .await?;
        if role.as_deref() != Some("admin") {
            return Err(ApiError::forbidden(ERR_ADMIN_NOT_FOUND));
        }
    }
    let enabled = list_enabled_locales_in_conn(&mut *conn).await?;
    if !enabled.iter().any(|l| l.code == target_locale) {
        return Err(ApiError::unprocessable(ERR_LOCALE_UNAVAILABLE));
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub async fn upsert_wxr_entry_chunk_in_tx(
    tx: &mut Transaction<'_, sqlx::Sqlite>,
    job_id: &str,
    source_scope: &str,
    base_site_url: Option<&str>,
    target_locale: &str,
    actor_user_id: Option<i64>,
    runtime_cfg: &RuntimeConfigV1,
    safe_mode: bool,
    options: &WxrRunOptions,
    prepared: &[PreparedWxrEntry<'_>],
    source_map: &mut ScopeSourceMap,
    term_cache: &TermResolutionCache,
    summary: &mut ImportExecutionSummary,
    warnings: &mut Vec<ImportWarningItem>,
    warnings_total: &mut usize,
) -> ApiResult<()> {
    verify_import_actor_and_locale_in_conn(&mut *tx, actor_user_id, target_locale).await?;
    let post_schema =
        crate::storage::content::load_effective_content_schema_in_tx(&mut *tx, "post").await?;
    let page_schema =
        crate::storage::content::load_effective_content_schema_in_tx(&mut *tx, "page").await?;
    let allow_unfiltered_html = crate::storage::entries::resolve_caller_unfiltered_html_in_conn(
        &mut *tx,
        &runtime_cfg.portable,
        safe_mode,
        crate::auth::Role::Admin,
    )
    .await;
    let block_catalog = if allow_unfiltered_html {
        None
    } else {
        Some(crate::storage::page::load_unified_block_catalog_in_conn(&mut *tx).await?)
    };

    let eligible_post_tax =
        crate::storage::content::load_effective_taxonomies_in_tx(&mut *tx, "post").await?;
    let tax_rules = load_taxonomy_rules_in_tx(&mut *tx, &["category", "tag"]).await?;

    let mut touched_ids: Vec<i64> = Vec::with_capacity(prepared.len());
    let mut redirect_candidates: Vec<(i64, String, String)> = Vec::new();

    for item in prepared {
        let e = item.entry;
        let Some(schema) = (match e.post_type.as_str() {
            "post" => post_schema.as_ref(),
            "page" => page_schema.as_ref(),
            _ => None,
        }) else {
            continue;
        };

        let ext_id = entry_external_id(&e.post_type, &e.post_id);
        let (title, title_clamped) = normalize_entry_title(&e.title, &e.post_id);
        if title_clamped {
            push_warn(
                warnings,
                warnings_total,
                "entry_title_clamped",
                ImportWarningSeverity::Info,
                Some(&ext_id),
                "Entry title exceeded 200 characters and was clamped.",
            );
        }

        let (excerpt, excerpt_clamped) = normalize_excerpt(&e.excerpt);
        let settings = &schema.base.descriptor.settings;
        let supports_excerpt = settings.supports(ContentSupport::Excerpt);
        if e.post_type == "page" && !supports_excerpt && !excerpt.is_empty() {
            push_warn(
                warnings,
                warnings_total,
                "page_excerpt_ignored",
                ImportWarningSeverity::Info,
                Some(&ext_id),
                "Excerpt omitted because built-in Page does not support Excerpt.",
            );
        } else if excerpt_clamped && supports_excerpt {
            push_warn(
                warnings,
                warnings_total,
                "entry_excerpt_clamped",
                ImportWarningSeverity::Info,
                Some(&ext_id),
                "Entry excerpt exceeded 2,000 characters and was clamped.",
            );
        }
        if e.post_type == "page" && !settings.hierarchical && e.parent_post_id.is_some() {
            push_warn(
                warnings,
                warnings_total,
                "page_hierarchy_flattened",
                ImportWarningSeverity::Info,
                Some(&ext_id),
                "Parent page flattened because built-in Page hierarchy is disabled.",
            );
        }

        let (term_ids, primary_cat) = if e.post_type == "post" {
            collect_entry_term_ids(
                e,
                &ext_id,
                &eligible_post_tax,
                &tax_rules,
                term_cache,
                warnings,
                warnings_total,
            )
        } else {
            (Vec::new(), None)
        };

        let mut desired_status = if options.force_draft || e.raw_status != "publish" {
            "draft"
        } else {
            "published"
        };
        if desired_status == "published"
            && e.post_type == "post"
            && let Some(tax_key) = check_missing_required_tax_in_tx(
                &mut *tx,
                target_locale,
                &eligible_post_tax,
                &tax_rules,
                &term_ids,
            )
            .await?
        {
            desired_status = "draft";
            push_warn(
                warnings,
                warnings_total,
                "entry_downgraded_to_draft",
                ImportWarningSeverity::Warning,
                Some(&ext_id),
                format!(
                    "Entry saved as draft because required taxonomy '{tax_key}' had no mapped term."
                ),
            );
        }

        let existing_mapped = match source_map.entries.get(&ext_id).copied() {
            Some(eid) => load_existing_entry_row_in_tx(&mut *tx, eid).await?,
            None => None,
        };

        let target_entry_id = if let Some(existing) = existing_mapped {
            if existing.trashed {
                summary.entries_skipped += 1;
                push_warn(
                    warnings,
                    warnings_total,
                    "mapped_entry_in_trash_skipped",
                    ImportWarningSeverity::Warning,
                    Some(&ext_id),
                    "Mapped entry is currently in Trash and was skipped.",
                );
                continue;
            }
            if options.conflict_mode == ImportConflictMode::Skip {
                summary.entries_skipped += 1;
                continue;
            }
            if existing.content_mode == "builder" {
                summary.entries_skipped += 1;
                push_warn(
                    warnings,
                    warnings_total,
                    "entry_in_builder_mode_skipped",
                    ImportWarningSeverity::Warning,
                    Some(&ext_id),
                    "Entry uses Studio Builder mode and was preserved untouched.",
                );
                continue;
            }

            crate::storage::revisions::capture_baseline_if_missing_in_tx(&mut *tx, existing.id)
                .await?;
            crate::storage::revisions::clear_all_entry_autosaves_in_tx(&mut *tx, existing.id)
                .await?;

            let prev_values: BTreeMap<String, Value> =
                serde_json::from_str(&existing.values_json).unwrap_or_default();
            let prev_body = prev_values
                .get("body")
                .and_then(Value::as_str)
                .map(str::to_owned);
            let mut next_values = prev_values.clone();
            apply_entry_field_values(
                &mut next_values,
                schema,
                &item.rewritten_body_html,
                supports_excerpt.then_some(excerpt.as_str()),
                item.featured_media_id.as_deref(),
            );
            crate::storage::entries::sanitize_disallowed_entry_values(
                schema,
                &mut next_values,
                Some(&prev_values),
                allow_unfiltered_html,
                block_catalog.as_ref(),
            )?;
            let values_json = serde_json::to_string(&next_values)?;
            let pub_date = options
                .preserve_publish_dates
                .then_some(item.resolved_date_utc.as_deref())
                .flatten();

            sqlx::query(
                "UPDATE content_entries
                    SET title = ?,
                        values_json = ?,
                        publication_status = ?,
                        published_at = CASE
                            WHEN ? = 'published' THEN COALESCE(?, published_at, datetime('now'))
                            ELSE published_at
                        END,
                        primary_category_term_id = ?,
                        menu_order = ?,
                        version = version + 1,
                        updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
                  WHERE id = ?",
            )
            .bind(&title)
            .bind(&values_json)
            .bind(desired_status)
            .bind(desired_status)
            .bind(pub_date)
            .bind(primary_cat)
            .bind(e.menu_order)
            .bind(existing.id)
            .execute(&mut **tx)
            .await?;

            finish_entry_side_effects_in_tx(
                tx,
                existing.id,
                &e.post_type,
                target_locale,
                desired_status,
                schema,
                &next_values,
                prev_body.as_deref(),
                &term_ids,
                &e.seo,
                item.og_image_media_id.as_deref(),
            )
            .await?;

            upsert_source_map_in_tx(
                &mut *tx,
                "wordpress_wxr",
                source_scope,
                target_locale,
                &ext_id,
                SourceMapTarget::Entry(existing.id),
                None,
                job_id,
            )
            .await?;
            summary.entries_updated += 1;
            existing.id
        } else {
            let base_slug = normalize_kebab_slug(&e.raw_slug, &title, "p-", 64);
            let active_collision: i64 = sqlx::query_scalar(
                "SELECT EXISTS(
                    SELECT 1 FROM content_entries
                     WHERE content_type_key = ? AND locale = ? AND slug = ? AND trashed_at IS NULL
                 )",
            )
            .bind(&e.post_type)
            .bind(target_locale)
            .bind(&base_slug)
            .fetch_one(&mut **tx)
            .await?;

            if active_collision != 0 && options.conflict_mode == ImportConflictMode::Skip {
                summary.entries_skipped += 1;
                push_warn(
                    warnings,
                    warnings_total,
                    "entry_slug_conflict_skipped",
                    ImportWarningSeverity::Warning,
                    Some(&ext_id),
                    format!(
                        "Skipped unmapped entry because slug '{base_slug}' already exists in locale '{target_locale}'."
                    ),
                );
                continue;
            }

            let resolved_slug = allocate_unique_entry_slug_in_tx(
                &mut *tx,
                &e.post_type,
                target_locale,
                &base_slug,
                &term_ids,
                primary_cat,
            )
            .await?;
            if resolved_slug != base_slug {
                push_warn(
                    warnings,
                    warnings_total,
                    "entry_slug_suffixed",
                    ImportWarningSeverity::Info,
                    Some(&ext_id),
                    format!(
                        "Entry slug '{base_slug}' adjusted to '{resolved_slug}' to avoid collision."
                    ),
                );
            }

            let mut next_values = BTreeMap::new();
            apply_entry_field_values(
                &mut next_values,
                schema,
                &item.rewritten_body_html,
                supports_excerpt.then_some(excerpt.as_str()),
                item.featured_media_id.as_deref(),
            );
            crate::storage::entries::sanitize_disallowed_entry_values(
                schema,
                &mut next_values,
                None,
                allow_unfiltered_html,
                block_catalog.as_ref(),
            )?;
            let values_json = serde_json::to_string(&next_values)?;
            let group_id = crate::storage::settings::generate_translation_group_id("eg");
            let custom_date = options
                .preserve_publish_dates
                .then_some(item.resolved_date_utc.as_deref())
                .flatten();

            let new_id = sqlx::query(
                "INSERT INTO content_entries (
                    content_type_key, locale, translation_group_id, slug, title, values_json,
                    publication_status, content_mode, primary_category_term_id, parent_id,
                    menu_order, author_user_id, created_at, updated_at, published_at
                 ) VALUES (
                    ?, ?, ?, ?, ?, ?, 'draft', 'editor', ?, NULL, ?, ?,
                    COALESCE(?, datetime('now')), COALESCE(?, datetime('now')), NULL
                 )",
            )
            .bind(&e.post_type)
            .bind(target_locale)
            .bind(&group_id)
            .bind(&resolved_slug)
            .bind(&title)
            .bind(&values_json)
            .bind(primary_cat)
            .bind(e.menu_order)
            .bind(actor_user_id)
            .bind(custom_date)
            .bind(custom_date)
            .execute(&mut **tx)
            .await?
            .last_insert_rowid();

            finish_entry_side_effects_in_tx(
                tx,
                new_id,
                &e.post_type,
                target_locale,
                desired_status,
                schema,
                &next_values,
                None,
                &term_ids,
                &e.seo,
                item.og_image_media_id.as_deref(),
            )
            .await?;

            if desired_status == "published" {
                sqlx::query(
                    "UPDATE content_entries
                        SET publication_status = 'published',
                            published_at = COALESCE(?, datetime('now'))
                      WHERE id = ? AND content_type_key = ? AND publication_status = 'draft'",
                )
                .bind(custom_date)
                .bind(new_id)
                .bind(&e.post_type)
                .execute(&mut **tx)
                .await?;
            }

            upsert_source_map_in_tx(
                &mut *tx,
                "wordpress_wxr",
                source_scope,
                target_locale,
                &ext_id,
                SourceMapTarget::Entry(new_id),
                Some(job_id),
                job_id,
            )
            .await?;
            source_map.entries.insert(ext_id.clone(), new_id);
            summary.entries_created += 1;
            new_id
        };

        touched_ids.push(target_entry_id);
        if options.generate_redirects
            && desired_status == "published"
            && let Some(raw_link) = e.link.as_deref()
            && let Ok(wp_path) = extract_wp_path(raw_link, base_site_url)
        {
            redirect_candidates.push((target_entry_id, ext_id, wp_path));
        }
    }

    if !touched_ids.is_empty() {
        crate::storage::revisions::capture_import_revisions_in_conn(&mut **tx, &touched_ids)
            .await?;
        for &eid in &touched_ids {
            crate::storage::search::sync_entry_search_index_in_conn(&mut **tx, eid).await?;
        }
        crate::storage::permalinks::sync_claims_in_tx(&mut **tx).await?;
    }

    if !redirect_candidates.is_empty() {
        apply_chunk_redirects_in_tx(
            tx,
            job_id,
            source_scope,
            target_locale,
            &redirect_candidates,
            summary,
            warnings,
            warnings_total,
        )
        .await?;
    }
    Ok(())
}
