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
                binding: None,
                id,
                kind,
                name,
                slug,
                url: Some(resolved_url),
            })
        })
        .collect())
}

pub(crate) async fn resolve_single_archive_filter_bar_in_conn(
    conn: &mut SqliteConnection,
    ctx: &ArchiveFilterQueryContext<'_>,
    req: &ArchiveTaxonomyFilterRequest,
    all_url_override: Option<&str>,
    allow_empty_when_active: bool,
) -> ApiResult<Option<ArchiveTaxonomyFilterBar>> {
    let resolved_tax = if let Some(ref explicit) = req.taxonomy_override {
        explicit.clone()
    } else if let Some(kind) = ctx.term_kind {
        kind.to_owned()
    } else {
        let ct = ctx.content_type_key.unwrap_or("post");
        match resolve_default_taxonomy_for_cpt_in_conn(conn, ct, ctx.is_preview).await? {
            Some(k) => k,
            None => return Ok(None),
        }
    };
    let Some(tax_label) =
        active_taxonomy_label_in_conn(conn, &resolved_tax, ctx.is_preview).await?
    else {
        return Ok(None);
    };
    let custom_url = all_url_override
        .map(str::trim)
        .filter(|u| !u.is_empty() && opendash_core::field_schema::valid_safe_url(u))
        .map(str::to_owned);
    let all_url = match custom_url {
        Some(url) => url,
        None => default_all_url_for_context_in_conn(conn, ctx, &resolved_tax).await?,
    };
    let terms = query_filter_terms_in_conn(conn, ctx, &resolved_tax, req.hide_empty).await?;
    if terms.is_empty()
        && !(allow_empty_when_active
            && (ctx.route_kind == "taxonomy" || ctx.active_term_id.is_some()))
    {
        return Ok(None);
    }
    Ok(Some(ArchiveTaxonomyFilterBar {
        requested_taxonomy: req.taxonomy_override.clone(),
        hide_empty: req.hide_empty,
        taxonomy_key: resolved_tax,
        taxonomy_label: tax_label,
        all_url,
        terms,
    }))
}

pub async fn resolve_archive_taxonomy_filters_in_conn(
    conn: &mut SqliteConnection,
    ctx: &ArchiveFilterQueryContext<'_>,
    requests: &BTreeSet<ArchiveTaxonomyFilterRequest>,
) -> ApiResult<Vec<ArchiveTaxonomyFilterBar>> {
    let mut bars = Vec::with_capacity(requests.len());
    for req in requests {
        if let Some(bar) =
            resolve_single_archive_filter_bar_in_conn(conn, ctx, req, None, true).await?
        {
            bars.push(bar);
        }
    }
    Ok(bars)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::SqlitePool;

    #[tokio::test]
    async fn resolve_archive_filters_respects_hide_empty_active_term_and_preview() {
        let db = SqlitePool::connect("sqlite::memory:").await.unwrap();
        crate::storage::migrator().run(&db).await.unwrap();

        let ct_def = opendash_core::content::ContentTypeDefinition {
            key: "service".into(),
            label: "Services".into(),
            singular_label: Some("Service".into()),
            description: None,
            settings: opendash_core::content::ContentTypeSettings {
                public: true,
                has_archive: true,
                ..Default::default()
            },
        };
        let mut conn = db.acquire().await.unwrap();
        sqlx::query(
            "INSERT INTO content_types(key, definition_json, owner_kind, provider_status, declaration_state, version)
             VALUES ('service', ?, 'user', 'active', 'declared', 1)",
        )
        .bind(serde_json::to_string(&ct_def).unwrap())
        .execute(&mut *conn)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO taxonomy_definitions(key, label, hierarchical, public, owner_kind, declaration_state, provider_status)
             VALUES ('service_type', 'Service Types', 1, 1, 'user', 'declared', 'active')",
        )
        .execute(&mut *conn)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO content_type_taxonomy_eligibility(content_type_key, taxonomy_kind, owner_kind, declaration_state, provider_status)
             VALUES ('service', 'service_type', 'user', 'declared', 'active')",
        )
        .execute(&mut *conn)
        .await
        .unwrap();
        let cleaning_id: i64 = sqlx::query_scalar(
            "INSERT INTO taxonomy_terms(kind, locale, translation_group_id, name, slug)
             VALUES ('service_type', 'vi', 'tg-clean', 'Cleaning', 'cleaning') RETURNING id",
        )
        .fetch_one(&mut *conn)
        .await
        .unwrap();
        let empty_id: i64 = sqlx::query_scalar(
            "INSERT INTO taxonomy_terms(kind, locale, translation_group_id, name, slug)
             VALUES ('service_type', 'vi', 'tg-empty', 'Empty Care', 'empty-care') RETURNING id",
        )
        .fetch_one(&mut *conn)
        .await
        .unwrap();
        let entry_id: i64 = sqlx::query_scalar(
            "INSERT INTO content_entries(content_type_key, slug, title, values_json, publication_status, locale, translation_group_id)
             VALUES ('service', 'deep-clean', 'Deep Clean', '{}', 'published', 'vi', 'tg-entry-1') RETURNING id",
        )
        .fetch_one(&mut *conn)
        .await
        .unwrap();
        sqlx::query("INSERT INTO entry_terms(entry_id, term_id) VALUES (?, ?)")
            .bind(entry_id)
            .bind(cleaning_id)
            .execute(&mut *conn)
            .await
            .unwrap();

        let preview_ctx = ArchiveFilterQueryContext {
            locale: "vi",
            is_preview: true,
            route_kind: "archive",
            content_type_key: Some("service"),
            term_kind: None,
            active_term_id: None,
            home_url: "/",
        };
        let reqs_empty = BTreeSet::new();
        assert!(
            resolve_archive_taxonomy_filters_in_conn(&mut conn, &preview_ctx, &reqs_empty)
                .await
                .unwrap()
                .is_empty()
        );

        let req_hide = BTreeSet::from([ArchiveTaxonomyFilterRequest {
            taxonomy_override: None,
            hide_empty: true,
        }]);
        let prev_bars =
            resolve_archive_taxonomy_filters_in_conn(&mut conn, &preview_ctx, &req_hide)
                .await
                .unwrap();
        assert_eq!(prev_bars[0].terms.len(), 1);
        assert_eq!(
            prev_bars[0].terms[0].url.as_deref(),
            Some("#preview-term-cleaning")
        );

        crate::storage::permalinks::sync_claims_in_tx(&mut conn)
            .await
            .unwrap();
        let live_ctx = ArchiveFilterQueryContext {
            is_preview: false,
            ..preview_ctx
        };
        let live_bars = resolve_archive_taxonomy_filters_in_conn(&mut conn, &live_ctx, &req_hide)
            .await
            .unwrap();
        assert_eq!(live_bars[0].all_url, "/service");
        assert_eq!(live_bars[0].terms.len(), 1);

        let req_all = BTreeSet::from([ArchiveTaxonomyFilterRequest {
            taxonomy_override: None,
            hide_empty: false,
        }]);
        let all_bars = resolve_archive_taxonomy_filters_in_conn(&mut conn, &live_ctx, &req_all)
            .await
            .unwrap();
        assert_eq!(all_bars[0].terms.len(), 2);

        let tax_ctx = ArchiveFilterQueryContext {
            route_kind: "taxonomy",
            term_kind: Some("service_type"),
            active_term_id: Some(empty_id),
            content_type_key: None,
            ..live_ctx
        };
        let tax_bars = resolve_archive_taxonomy_filters_in_conn(&mut conn, &tax_ctx, &req_hide)
            .await
            .unwrap();
        assert_eq!(tax_bars[0].terms.len(), 2);
        assert!(tax_bars[0].terms.iter().any(|t| t.id == empty_id));
    }
}
