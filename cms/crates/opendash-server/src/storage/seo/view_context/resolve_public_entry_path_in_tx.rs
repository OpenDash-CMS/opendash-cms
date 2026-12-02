use super::*;

/// Resolves the canonical public path ONLY if the entry is published and its CPT is active.
pub async fn resolve_public_entry_path_in_tx(
    conn: &mut SqliteConnection,
    entry_id: i64,
) -> ApiResult<Option<String>> {
    let visible: i64 = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM content_entries e
           JOIN content_types t ON t.key=e.content_type_key
           WHERE e.id=? AND e.trashed_at IS NULL AND e.publication_status='published'
             AND e.content_type_key NOT IN ('pattern', 'section')
             AND t.provider_status='active'
             AND COALESCE(json_extract(t.definition_json,'$.settings.public'),1)=1)",
    )
    .bind(entry_id)
    .fetch_one(&mut *conn)
    .await?;
    if visible == 0 {
        return Ok(None);
    }
    crate::storage::permalinks::canonical_entry_path_in_tx(conn, entry_id).await
}

pub async fn resolve_public_entry_paths_by_entry_ids_in_conn(
    conn: &mut SqliteConnection,
    ids: &[i64],
) -> ApiResult<BTreeMap<i64, String>> {
    resolve_public_entry_paths_by_entry_ids_for_locale_in_conn(conn, ids, None).await
}

pub async fn resolve_public_entry_paths_by_entry_ids_for_locale_in_conn(
    conn: &mut SqliteConnection,
    ids: &[i64],
    locale_filter: Option<&str>,
) -> ApiResult<BTreeMap<i64, String>> {
    let mut out = BTreeMap::new();
    if ids.is_empty() {
        return Ok(out);
    }
    for chunk in ids.chunks(500) {
        let ids_json = serde_json::to_string(chunk)?;
        let rows: Vec<(i64, String)> = sqlx::query_as(
            "SELECT e.id, c.path
               FROM content_entries e
               JOIN site_locales sl ON sl.code = e.locale AND sl.enabled = 1 AND sl.deleted_at IS NULL AND (sl.is_default = 1 OR (SELECT multilingual_enabled FROM site_locales_state WHERE id = 1) = 1)
               JOIN content_types t ON t.key = e.content_type_key
               JOIN permalink_route_claims c
                 ON c.target_kind = 'entry'
                AND c.target_id = CAST(e.id AS TEXT)
                AND c.locale = e.locale
              WHERE e.id IN (SELECT value FROM json_each(?))
                AND (? IS NULL OR e.locale = ?)
                AND e.trashed_at IS NULL
                AND e.publication_status = 'published'
                AND e.content_type_key NOT IN ('pattern', 'section')
                AND t.provider_status = 'active'
                AND COALESCE(json_extract(t.definition_json, '$.settings.public'), 1) = 1",
        )
        .bind(ids_json)
        .bind(locale_filter)
        .bind(locale_filter)
        .fetch_all(&mut *conn)
        .await?;
        for (eid, path) in rows {
            out.insert(eid, path);
        }
    }
    Ok(out)
}

pub async fn resolve_public_entry_paths_by_ids(
    db: &SqlitePool,
    entries: &[ContentEntryRecord],
) -> ApiResult<BTreeMap<i64, String>> {
    if entries.is_empty() {
        return Ok(BTreeMap::new());
    }
    let ids: Vec<i64> = entries.iter().map(|e| e.id).collect();
    let mut conn = db.acquire().await?;
    resolve_public_entry_paths_by_entry_ids_in_conn(&mut conn, &ids).await
}

/// Ensures creating a new CPT key does not collide with any existing custom path, claim, or live redirect.
pub async fn check_cpt_root_claim_in_tx(
    conn: &mut SqliteConnection,
    type_key: &str,
) -> ApiResult<()> {
    let locale_conflict: Option<String> = sqlx::query_scalar(
        "SELECT code FROM site_locales WHERE code = ? AND enabled = 1 AND deleted_at IS NULL AND is_default = 0 LIMIT 1",
    )
    .bind(type_key)
    .fetch_optional(&mut *conn)
    .await?;
    if locale_conflict.is_some() {
        return Err(ApiError::conflict(
            "Khóa loại nội dung trùng với tiền tố ngôn ngữ đang hoạt động.",
        ));
    }
    let exact = format!("/{type_key}");
    let prefix = format!("/{type_key}/%");
    let custom_hit: Option<i64> = sqlx::query_scalar(
        "SELECT p.entry_id FROM entry_public_paths p
           JOIN site_locales sl ON sl.code = p.locale AND sl.deleted_at IS NULL
          WHERE p.path = ? OR p.path LIKE ? LIMIT 1",
    )
    .bind(&exact)
    .bind(&prefix)
    .fetch_optional(&mut *conn)
    .await?;
    if custom_hit.is_some() {
        return Err(ApiError::conflict(
            "Khóa loại nội dung trùng với đường dẫn tùy chỉnh đang tồn tại.",
        ));
    }
    let claim_hit: Option<String> = sqlx::query_scalar(
        "SELECT path FROM permalink_route_claims WHERE path = ? OR path LIKE ? LIMIT 1",
    )
    .bind(&exact)
    .bind(&prefix)
    .fetch_optional(&mut *conn)
    .await?;
    if claim_hit.is_some() {
        return Err(ApiError::conflict(
            "Khóa loại nội dung trùng với đường dẫn công khai đang tồn tại.",
        ));
    }
    // Only live-target redirects block new CPT namespaces; orphan redirects whose target
    // row was deleted remain exact-path redirects without blocking new namespaces.
    let redirect_hit: Option<i64> = sqlx::query_scalar(
        "SELECT r.entry_id FROM entry_redirects r
           JOIN content_entries e ON e.id = r.entry_id
           JOIN site_locales sl ON sl.code = r.locale AND sl.deleted_at IS NULL
          WHERE r.source_path = ? OR r.source_path LIKE ? LIMIT 1",
    )
    .bind(&exact)
    .bind(&prefix)
    .fetch_optional(&mut *conn)
    .await?;
    if redirect_hit.is_some() {
        return Err(ApiError::conflict(
            "Khóa loại nội dung trùng với redirect đang tồn tại.",
        ));
    }
    let route_redirect_hit: Option<String> = sqlx::query_scalar(
        crate::storage::seo::effective_policy_query("SELECT r.target_id FROM permalink_route_redirects r
           JOIN site_locales sl ON sl.code = r.locale AND sl.deleted_at IS NULL
          WHERE (r.source_path = ? OR r.source_path LIKE ?)
            AND r.origin != 'locale_swap'
            AND (
                (r.target_kind = 'entry' AND EXISTS (SELECT 1 FROM content_entries e WHERE CAST(e.id AS TEXT) = r.target_id))
                OR (r.target_kind = 'term' AND EXISTS (SELECT 1 FROM taxonomy_terms t WHERE CAST(t.id AS TEXT) = r.target_id))
                OR r.target_kind = 'archive'
            )
          LIMIT 1"),
    )
    .bind(&exact)
    .bind(&prefix)
    .fetch_optional(&mut *conn)
    .await?;
    if route_redirect_hit.is_some() {
        return Err(ApiError::conflict(
            "Khóa loại nội dung trùng với redirect đang tồn tại.",
        ));
    }
    Ok(())
}

pub async fn sync_entry_seo_media_ref_in_tx(
    conn: &mut SqliteConnection,
    entry_id: i64,
) -> ApiResult<()> {
    sqlx::query(
        "DELETE FROM seo_public_media_refs WHERE source_kind = 'entry_seo' AND source_id = ?",
    )
    .bind(entry_id)
    .execute(&mut *conn)
    .await?;
    let media_id: Option<String> = sqlx::query_scalar(
        "SELECT s.og_image_id
           FROM entry_seo s
           JOIN content_entries e ON e.id = s.entry_id
           JOIN content_types t ON t.key = e.content_type_key
          WHERE s.entry_id = ?
            AND e.trashed_at IS NULL
            AND e.publication_status = 'published'
            AND t.provider_status = 'active'
            AND e.content_type_key != 'pattern'
            AND s.og_image_id IS NOT NULL",
    )
    .bind(entry_id)
    .fetch_optional(&mut *conn)
    .await?
    .flatten();
    if let Some(mid) = media_id {
        sqlx::query(
            "INSERT OR IGNORE INTO seo_public_media_refs (source_kind, source_id, media_id)
             VALUES ('entry_seo', ?, ?)",
        )
        .bind(entry_id)
        .bind(mid)
        .execute(&mut *conn)
        .await?;
    }
    Ok(())
}

pub async fn get_entry_seo(
    db: &SqlitePool,
    type_key: &str,
    entry_id: i64,
) -> ApiResult<EntrySeoSnapshot> {
    let entry_version: Option<i64> = sqlx::query_scalar(
        "SELECT version FROM content_entries WHERE content_type_key = ? AND id = ? AND trashed_at IS NULL",
    )
    .bind(type_key)
    .bind(entry_id)
    .fetch_optional(db)
    .await?;
    let Some(entry_version) = entry_version else {
        return Err(ApiError::not_found("Không tìm thấy nội dung."));
    };
    let row: Option<(
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
        i64,
    )> = sqlx::query_as(crate::storage::seo::effective_policy_query(
        "SELECT title, description, og_image_id, canonical_url, noindex
               FROM entry_seo_effective WHERE entry_id = ?",
    ))
    .bind(entry_id)
    .fetch_optional(db)
    .await?;
    let (title, description, og_image_id, canonical_url, noindex) =
        row.unwrap_or((None, None, None, None, 0));
    Ok(EntrySeoSnapshot {
        entry_version,
        title,
        description,
        og_image_id,
        canonical_url,
        noindex: noindex != 0,
    })
}

pub(crate) fn join_origin_and_path(origin: &str, path: &str) -> String {
    let base = origin.trim_end_matches('/');
    if path.is_empty() || path == "/" {
        format!("{base}/")
    } else if path.starts_with('/') {
        format!("{base}{path}")
    } else {
        format!("{base}/{path}")
    }
}

pub(crate) fn is_self_canonical_for_origin(
    custom_canonical: Option<&str>,
    origin: &str,
    path: &str,
) -> bool {
    match custom_canonical {
        None => true,
        Some(c) => {
            let expected = join_origin_and_path(origin, path);
            c == expected || (path == "/" && c == origin.trim_end_matches('/'))
        }
    }
}

pub(crate) fn finalize_alternates_for_origin(
    origin: &str,
    members: &[(String, bool, String)],
) -> Vec<HreflangAlternate> {
    if members.len() < 2 {
        return Vec::new();
    }
    let mut out: Vec<HreflangAlternate> = members
        .iter()
        .map(|(bcp47, _, path)| HreflangAlternate {
            hreflang: bcp47.clone(),
            href: join_origin_and_path(origin, path),
        })
        .collect();
    if let Some((_, _, default_path)) = members.iter().find(|(_, is_def, _)| *is_def) {
        out.push(HreflangAlternate {
            hreflang: "x-default".to_owned(),
            href: join_origin_and_path(origin, default_path),
        });
    }
    out
}

pub(in crate::storage) async fn has_multilingual_alternates_prereq(
    conn: &mut SqliteConnection,
    pub_settings: &settings::PublicSiteSettings,
    noindex: bool,
) -> ApiResult<Option<String>> {
    if noindex || !pub_settings.indexing_enabled {
        return Ok(None);
    }
    let Some(origin) = pub_settings.public_origin.as_deref() else {
        return Ok(None);
    };
    let enabled = settings::list_enabled_locales_in_conn(conn).await?;
    if enabled.len() < 2 {
        return Ok(None);
    }
    Ok(Some(origin.to_owned()))
}

pub enum ThemeLocaleTarget<'a> {
    Home,
    Entry { entry_id: i64 },
    Archive { type_key: &'a str },
    Term { term_id: i64 },
    Search { raw_search_query: Option<&'a str> },
    None,
}

/// Builds the public `locale` template context (`code`, `bcp47_tag`, `label`,
/// `direction`, `home_url`, `alternates`) independently of `public_origin`.
pub async fn build_theme_locale_context(
    db: &SqlitePool,
    current_locale: Option<&str>,
    target: ThemeLocaleTarget<'_>,
) -> ApiResult<serde_json::Value> {
    let mut conn = db.acquire().await?;
    build_theme_locale_context_in_conn(&mut conn, current_locale, target).await
}

pub async fn build_locale_render_context(
    db: &SqlitePool,
    current_locale: Option<&str>,
    target: ThemeLocaleTarget<'_>,
) -> ApiResult<crate::content_render::LocaleRenderContext> {
    let mut conn = db.acquire().await?;
    build_locale_render_context_in_conn(&mut conn, current_locale, target).await
}
