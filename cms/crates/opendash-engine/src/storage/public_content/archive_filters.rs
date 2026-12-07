use std::collections::{BTreeMap, BTreeSet};

use sqlx::SqliteConnection;

use crate::{
    content_render::{ArchiveTaxonomyFilterBar, ArchiveTaxonomyFilterRequest, PublicTermView},
    error::ApiResult,
};

pub struct ArchiveFilterQueryContext<'a> {
    pub locale: &'a str,
    pub is_preview: bool,
    pub route_kind: &'a str,
    pub content_type_key: Option<&'a str>,
    pub term_kind: Option<&'a str>,
    pub active_term_id: Option<i64>,
    pub home_url: &'a str,
}

async fn active_taxonomy_label_in_conn(
    conn: &mut SqliteConnection,
    tax_key: &str,
    is_preview: bool,
) -> ApiResult<Option<String>> {
    sqlx::query_scalar(
        "SELECT label
           FROM taxonomy_definitions
          WHERE key = ?
            AND provider_status = 'active'
            AND declaration_state = 'declared'
            AND (? = 1 OR public = 1)",
    )
    .bind(tax_key)
    .bind(i64::from(is_preview))
    .fetch_optional(&mut *conn)
    .await
    .map_err(Into::into)
}

async fn resolve_default_taxonomy_for_cpt_in_conn(
    conn: &mut SqliteConnection,
    ct_key: &str,
    is_preview: bool,
) -> ApiResult<Option<String>> {
    let override_json: Option<String> = sqlx::query_scalar(
        "SELECT taxonomies_json
           FROM content_type_taxonomy_overrides
          WHERE content_type_key = ?",
    )
    .bind(ct_key)
    .fetch_optional(&mut *conn)
    .await?;
    if let Some(raw_json) = override_json {
        let keys: Vec<String> = serde_json::from_str(&raw_json).unwrap_or_default();
        for key in keys {
            if active_taxonomy_label_in_conn(conn, &key, is_preview)
                .await?
                .is_some()
            {
                return Ok(Some(key));
            }
        }
        return Ok(None);
    }

    sqlx::query_scalar(
        "SELECT e.taxonomy_kind
           FROM content_type_taxonomy_eligibility e
           JOIN taxonomy_definitions d ON d.key = e.taxonomy_kind
          WHERE e.content_type_key = ?
            AND e.provider_status = 'active'
            AND e.declaration_state = 'declared'
            AND d.provider_status = 'active'
            AND d.declaration_state = 'declared'
            AND (? = 1 OR d.public = 1)
          ORDER BY e.taxonomy_kind ASC
          LIMIT 1",
    )
    .bind(ct_key)
    .bind(i64::from(is_preview))
    .fetch_optional(&mut *conn)
    .await
    .map_err(Into::into)
}

async fn posts_reading_page_row_in_conn(
    conn: &mut SqliteConnection,
    locale: &str,
) -> ApiResult<Option<(Option<i64>, i64)>> {
    sqlx::query_as(
        "SELECT r.posts_page_id,
                EXISTS(
                    SELECT 1 FROM content_entries e
                    JOIN content_types t ON t.key = e.content_type_key
                   WHERE e.id = r.posts_page_id
                     AND e.locale = r.locale
                     AND e.content_type_key = 'page'
                     AND e.trashed_at IS NULL
                     AND e.publication_status = 'published'
                     AND t.provider_status = 'active'
                     AND COALESCE(json_extract(t.definition_json, '$.settings.public'), 1) = 1
                )
           FROM site_reading_settings r
           JOIN site_locales sl ON sl.code = r.locale
            AND sl.enabled = 1 AND sl.deleted_at IS NULL
            AND (sl.is_default = 1 OR (SELECT multilingual_enabled FROM site_locales_state WHERE id = 1) = 1)
          WHERE r.locale = ?",
    )
    .bind(locale)
    .fetch_optional(&mut *conn)
    .await
    .map_err(Into::into)
}

async fn canonical_live_post_archive_path_in_conn(
    conn: &mut SqliteConnection,
    locale: &str,
    home_when_unset: bool,
    home_url: &str,
) -> ApiResult<Option<String>> {
    let reading_row = posts_reading_page_row_in_conn(conn, locale).await?;
    match reading_row {
        Some((Some(_), 0)) => return Ok(None),
        Some((None, _)) | None if home_when_unset => return Ok(Some(home_url.to_owned())),
        _ => {}
    }
    crate::storage::permalinks::canonical_archive_path_in_tx(conn, "post", locale).await
}

async fn cpt_accepts_taxonomy_in_conn(
    conn: &mut SqliteConnection,
    ct_key: &str,
    tax_key: &str,
) -> ApiResult<bool> {
    let override_json: Option<String> = sqlx::query_scalar(
        "SELECT taxonomies_json FROM content_type_taxonomy_overrides WHERE content_type_key = ?",
    )
    .bind(ct_key)
    .fetch_optional(&mut *conn)
    .await?;
    if let Some(raw_json) = override_json {
        let keys: Vec<String> = serde_json::from_str(&raw_json).unwrap_or_default();
        return Ok(keys.iter().any(|k| k == tax_key));
    }
    let eligible: Option<i64> = sqlx::query_scalar(
        "SELECT 1 FROM content_type_taxonomy_eligibility
          WHERE content_type_key = ? AND taxonomy_kind = ?
            AND provider_status = 'active' AND declaration_state = 'declared'
          LIMIT 1",
    )
    .bind(ct_key)
    .bind(tax_key)
    .fetch_optional(&mut *conn)
    .await?;
    Ok(eligible.is_some())
}

async fn default_all_url_for_context_in_conn(
    conn: &mut SqliteConnection,
    ctx: &ArchiveFilterQueryContext<'_>,
    resolved_tax: &str,
) -> ApiResult<String> {
    if ctx.route_kind == "archive" {
        let ct = ctx.content_type_key.unwrap_or("post");
        let path = if ct == "post" {
            canonical_live_post_archive_path_in_conn(conn, ctx.locale, false, ctx.home_url).await?
        } else {
            crate::storage::permalinks::canonical_archive_path_in_tx(conn, ct, ctx.locale).await?
        };
        return Ok(path.unwrap_or_else(|| ctx.home_url.to_owned()));
    }

    if ctx.route_kind == "taxonomy" {
        let candidate_cpts: Vec<String> = sqlx::query_scalar(
            "SELECT key FROM content_types
              WHERE key NOT IN ('pattern', 'section', 'page')
                AND provider_status = 'active'
                AND declaration_state = 'declared'
                AND COALESCE(json_extract(definition_json, '$.settings.public'), 1) = 1
                AND COALESCE(json_extract(definition_json, '$.settings.has_archive'), 1) = 1
              ORDER BY key ASC",
        )
        .fetch_all(&mut *conn)
        .await?;
        let mut attached = Vec::new();
        for ct in candidate_cpts {
            if cpt_accepts_taxonomy_in_conn(conn, &ct, resolved_tax).await? {
                attached.push(ct);
            }
        }
        if attached.iter().any(|ct| ct == "post")
            && let Some(path) =
                canonical_live_post_archive_path_in_conn(conn, ctx.locale, true, ctx.home_url)
                    .await?
        {
            return Ok(path);
        }
        for ct in attached.into_iter().filter(|ct| ct != "post") {
            if let Some(path) =
                crate::storage::permalinks::canonical_archive_path_in_tx(conn, &ct, ctx.locale)
                    .await?
            {
                return Ok(path);
            }
        }
        return Ok(ctx.home_url.to_owned());
    }

    Ok(
        canonical_live_post_archive_path_in_conn(conn, ctx.locale, true, ctx.home_url)
            .await?
            .unwrap_or_else(|| ctx.home_url.to_owned()),
    )
}

async fn query_filter_terms_in_conn(
    conn: &mut SqliteConnection,
    ctx: &ArchiveFilterQueryContext<'_>,
    tax_key: &str,
    hide_empty: bool,
) -> ApiResult<Vec<PublicTermView>> {
    let preview_flag = i64::from(ctx.is_preview);
    let cpt_scope = (ctx.route_kind == "archive")
        .then_some(ctx.content_type_key)
        .flatten();
    let mut rows: Vec<(i64, String, String, String)> = sqlx::query_as(
        "SELECT tt.id, tt.kind, tt.name, tt.slug
           FROM taxonomy_terms tt
           JOIN site_locales sl ON sl.code = tt.locale
            AND sl.deleted_at IS NULL
            AND (? = 1 OR (sl.enabled = 1 AND (sl.is_default = 1 OR (SELECT multilingual_enabled FROM site_locales_state WHERE id = 1) = 1)))
          WHERE tt.kind = ? AND tt.locale = ?
            AND (? = 0 OR EXISTS (
                  SELECT 1 FROM entry_terms et
                  JOIN content_entries e ON e.id = et.entry_id
                  JOIN content_types ct ON ct.key = e.content_type_key
                 WHERE et.term_id = tt.id
                   AND e.locale = tt.locale
                   AND e.trashed_at IS NULL
                   AND e.content_type_key NOT IN ('pattern', 'section')
                   AND (? IS NULL OR e.content_type_key = ?)
                   AND (? = 1 OR (
                         e.publication_status = 'published'
                     AND ct.provider_status = 'active'
                     AND ct.declaration_state = 'declared'
                     AND COALESCE(json_extract(ct.definition_json, '$.settings.public'), 1) = 1
                   ))
            ))
          ORDER BY tt.name ASC, tt.id ASC
          LIMIT 50",
    )
    .bind(preview_flag)
    .bind(tax_key)
    .bind(ctx.locale)
    .bind(i64::from(hide_empty))
    .bind(cpt_scope)
    .bind(cpt_scope)
    .bind(preview_flag)
    .fetch_all(&mut *conn)
    .await?;

    if let Some(active_id) = ctx.active_term_id
        && !rows.iter().any(|(id, ..)| *id == active_id)
        && let Some(active_row) = sqlx::query_as::<_, (i64, String, String, String)>(
            "SELECT id, kind, name, slug FROM taxonomy_terms WHERE id = ? AND kind = ? AND locale = ?",
        )
        .bind(active_id)
        .bind(tax_key)
        .bind(ctx.locale)
        .fetch_optional(&mut *conn)
        .await?
    {
        rows.push(active_row);
        rows.sort_by(|a, b| a.2.cmp(&b.2).then_with(|| a.0.cmp(&b.0)));
    }

    let term_ids: Vec<i64> = rows.iter().map(|(id, ..)| *id).collect();
    let urls: BTreeMap<i64, String> =
        crate::storage::permalinks::batch_canonical_term_paths_for_locale_in_tx(
            conn,
            &term_ids,
            Some(ctx.locale),
        )
        .await?;

    Ok(rows
        .into_iter()
        .filter_map(|(id, kind, name, slug)| {
            let url = urls
                .get(&id)
                .cloned()
                .or_else(|| ctx.is_preview.then(|| format!("#preview-term-{slug}")));
            url.map(|resolved_url| PublicTermView {
                id,
                kind,
                name,
                slug,
                url: Some(resolved_url),
            })
        })
        .collect())
}

pub async fn resolve_archive_taxonomy_filters_in_conn(
    conn: &mut SqliteConnection,
    ctx: &ArchiveFilterQueryContext<'_>,
    requests: &BTreeSet<ArchiveTaxonomyFilterRequest>,
) -> ApiResult<Vec<ArchiveTaxonomyFilterBar>> {
    let mut bars = Vec::with_capacity(requests.len());
    for req in requests {
        let resolved_tax = if let Some(ref explicit) = req.taxonomy_override {
            explicit.clone()
        } else if let Some(kind) = ctx.term_kind {
            kind.to_owned()
        } else {
            let ct = ctx.content_type_key.unwrap_or("post");
            match resolve_default_taxonomy_for_cpt_in_conn(conn, ct, ctx.is_preview).await? {
                Some(k) => k,
                None => continue,
            }
        };
        let Some(tax_label) =
            active_taxonomy_label_in_conn(conn, &resolved_tax, ctx.is_preview).await?
        else {
            continue;
        };
        let all_url = default_all_url_for_context_in_conn(conn, ctx, &resolved_tax).await?;
        let terms = query_filter_terms_in_conn(conn, ctx, &resolved_tax, req.hide_empty).await?;
        if terms.is_empty() && ctx.route_kind != "taxonomy" && ctx.active_term_id.is_none() {
            continue;
        }
        bars.push(ArchiveTaxonomyFilterBar {
            requested_taxonomy: req.taxonomy_override.clone(),
            hide_empty: req.hide_empty,
            taxonomy_key: resolved_tax,
            taxonomy_label: tax_label,
            all_url,
            terms,
        });
    }
    Ok(bars)
}
