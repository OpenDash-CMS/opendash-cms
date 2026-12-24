use std::collections::HashMap;

use opendash_core::import::{
    ImportWarningItem, ImportWarningSeverity, MAX_PREFLIGHT_SAMPLE_ITEMS, WxrParsedExport,
    WxrPreflightCounts, WxrPreflightReport, WxrPreflightSampleItem, has_meaningful_seo,
    normalize_entry_title, normalize_kebab_slug,
};
use sqlx::{SqliteConnection, SqlitePool};

use crate::error::{ApiError, ApiResult};
use crate::storage::settings::list_enabled_locales_in_conn;

use super::source_map::{entry_external_id, load_scope_source_map_in_conn};
use super::{
    ERR_LOCALE_UNAVAILABLE, ERR_SOURCE_SCOPE_REQUIRED, ERR_STAGED_QUOTA_EXCEEDED,
    MAX_STAGED_IMPORT_JOBS, STALE_STAGED_HOURS, compact_bounded_scope, push_warning_capped,
};

pub async fn check_wxr_preflight_eligibility(
    db: &SqlitePool,
    target_locale: &str,
) -> ApiResult<Vec<String>> {
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let enabled_locales = list_enabled_locales_in_conn(&mut tx).await?;
    if !enabled_locales.iter().any(|l| l.code == target_locale) {
        return Err(ApiError::unprocessable(ERR_LOCALE_UNAVAILABLE));
    }
    let stale_window = format!("-{STALE_STAGED_HOURS} hours");
    let stale_paths: Vec<String> = sqlx::query_scalar(
        "SELECT staged_rel_path
           FROM data_import_jobs
          WHERE state = 'staged'
            AND created_at < strftime('%Y-%m-%dT%H:%M:%fZ', 'now', ?)
            AND staged_rel_path IS NOT NULL",
    )
    .bind(&stale_window)
    .fetch_all(&mut *tx)
    .await?;
    sqlx::query(
        "DELETE FROM data_import_jobs
          WHERE state = 'staged'
            AND created_at < strftime('%Y-%m-%dT%H:%M:%fZ', 'now', ?)",
    )
    .bind(&stale_window)
    .execute(&mut *tx)
    .await?;
    let staged_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM data_import_jobs WHERE state = 'staged'")
            .fetch_one(&mut *tx)
            .await?;
    if staged_count >= MAX_STAGED_IMPORT_JOBS {
        return Err(ApiError::too_many_requests(ERR_STAGED_QUOTA_EXCEEDED));
    }
    tx.commit().await?;
    Ok(stale_paths)
}

pub fn resolve_wxr_source_scope(
    parsed: &WxrParsedExport,
    explicit_scope: Option<&str>,
) -> ApiResult<String> {
    if let Some(raw) = explicit_scope
        && let Some(scope) = compact_bounded_scope(raw)
    {
        return Ok(scope);
    }
    if let Some(raw) = parsed.base_site_url.as_deref()
        && let Some(scope) = compact_bounded_scope(raw)
    {
        return Ok(scope);
    }
    if let Some(raw) = parsed.site_link.as_deref()
        && let Some(scope) = compact_bounded_scope(raw)
    {
        return Ok(scope);
    }
    Err(ApiError::unprocessable(ERR_SOURCE_SCOPE_REQUIRED))
}

pub async fn analyze_wxr_preflight(
    conn: &mut SqliteConnection,
    parsed: &WxrParsedExport,
    target_locale: &str,
    explicit_scope: Option<&str>,
) -> ApiResult<WxrPreflightReport> {
    let enabled_locales = list_enabled_locales_in_conn(&mut *conn).await?;
    if !enabled_locales.iter().any(|l| l.code == target_locale) {
        return Err(ApiError::unprocessable(ERR_LOCALE_UNAVAILABLE));
    }
    let resolved_source_scope = resolve_wxr_source_scope(parsed, explicit_scope)?;
    let source_map = load_scope_source_map_in_conn(
        &mut *conn,
        "wordpress_wxr",
        &resolved_source_scope,
        target_locale,
    )
    .await?;

    let existing_rows: Vec<(String, String, i64, bool)> = sqlx::query_as(
        "SELECT content_type_key, slug, id, trashed_at IS NOT NULL
           FROM content_entries
          WHERE locale = ? AND content_type_key IN ('post', 'page')",
    )
    .bind(target_locale)
    .fetch_all(&mut *conn)
    .await?;

    let mut slug_lookup: HashMap<(String, String), (i64, bool)> =
        HashMap::with_capacity(existing_rows.len());
    let mut id_trashed: HashMap<i64, bool> = HashMap::with_capacity(existing_rows.len());
    for (type_key, slug, id, is_trashed) in existing_rows {
        id_trashed.insert(id, is_trashed);
        slug_lookup.insert((type_key, slug), (id, is_trashed));
    }

    let mut counts = WxrPreflightCounts {
        attachments: parsed.attachments.len(),
        ..WxrPreflightCounts::default()
    };
    for term in &parsed.terms {
        match term.taxonomy.as_str() {
            "category" => counts.categories += 1,
            "post_tag" => counts.tags += 1,
            _ => {}
        }
    }

    let mut warnings = Vec::new();
    let mut total_warnings = 0usize;
    for (ignored_type, count) in &parsed.ignored_post_types {
        push_warning_capped(
            &mut warnings,
            &mut total_warnings,
            ImportWarningItem {
                code: "ignored_post_type".to_owned(),
                severity: ImportWarningSeverity::Info,
                external_id: Some(ignored_type.clone()),
                message: format!(
                    "Ignored {count} item(s) with unsupported post_type '{ignored_type}'."
                ),
            },
        );
    }

    let mut sample_items = Vec::with_capacity(MAX_PREFLIGHT_SAMPLE_ITEMS);
    for entry in &parsed.entries {
        match entry.post_type.as_str() {
            "post" => counts.posts += 1,
            "page" => counts.pages += 1,
            _ => continue,
        }
        if has_meaningful_seo(&entry.seo) {
            counts.seo_entries += 1;
        }
        let ext_id = entry_external_id(&entry.post_type, &entry.post_id);
        let (title, _) = normalize_entry_title(&entry.title, &entry.post_id);
        let slug = normalize_kebab_slug(&entry.raw_slug, &title, "p-", 64);

        let action = if let Some(&mapped_id) = source_map.entries.get(&ext_id) {
            if let Some(&is_trashed) = id_trashed.get(&mapped_id) {
                counts.existing_mapped_entries += 1;
                if is_trashed {
                    counts.trashed_slug_collisions += 1;
                    "skip_trashed"
                } else {
                    "update_mapped"
                }
            } else {
                "create"
            }
        } else if let Some(&(_, is_trashed)) =
            slug_lookup.get(&(entry.post_type.clone(), slug.clone()))
        {
            if is_trashed {
                counts.trashed_slug_collisions += 1;
                "suffix_trashed_slug"
            } else {
                counts.unmapped_slug_collisions += 1;
                "collision_unmapped"
            }
        } else {
            "create"
        };

        if sample_items.len() < MAX_PREFLIGHT_SAMPLE_ITEMS {
            sample_items.push(WxrPreflightSampleItem {
                external_id: ext_id,
                post_type: entry.post_type.clone(),
                title,
                slug,
                status: entry.raw_status.clone(),
                action: action.to_owned(),
            });
        }
    }

    Ok(WxrPreflightReport {
        site_title: parsed.site_title.clone(),
        base_site_url: parsed.base_site_url.clone(),
        resolved_source_scope,
        target_locale: target_locale.to_owned(),
        counts,
        ignored_post_types: parsed.ignored_post_types.clone(),
        sample_items,
        warnings,
        total_warnings,
    })
}
