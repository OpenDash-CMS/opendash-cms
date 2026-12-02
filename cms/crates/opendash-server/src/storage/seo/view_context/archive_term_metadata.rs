use super::*;

pub async fn build_archive_seo_view_for_locale(
    db: &SqlitePool,
    type_key: &str,
    locale: &str,
    page_title: &str,
    canonical_path: &str,
    query: &PublicQuery,
) -> ApiResult<SeoView> {
    let mut view =
        build_simple_seo_view_for_locale(db, Some(locale), page_title, Some(canonical_path), false)
            .await?;
    let general = settings::get_general_for_locale(db, Some(locale)).await?;
    let profile = crate::storage::seo::resolve_profile(
        db,
        locale,
        "cpt_archive",
        type_key,
        page_title,
        &general.site_title,
        "",
        type_key,
        query.page as i64,
        Default::default(),
    )
    .await?;
    if let Some(title) = profile.title {
        view.title = title.clone();
        view.og_title = title;
    }
    if let Some(description) = profile.description {
        view.description = Some(description.clone());
        view.og_description = Some(description);
    }
    let public_settings = settings::get_public(db).await?;
    let restricted = profile.robots.noindex == Some(true);
    view.robots = opendash_core::seo::render_robots(
        &profile.robots,
        !public_settings.indexing_enabled || restricted,
        !public_settings.indexing_enabled || restricted,
    );
    if restricted {
        return Ok(view);
    }
    if query.page > 1 || query.filters != PublicFilters::default() {
        return Ok(view);
    }
    let pub_settings = settings::get_public(db).await?;
    let mut tx = db.begin().await?;
    let Some(origin) = has_multilingual_alternates_prereq(&mut tx, &pub_settings, false).await?
    else {
        return Ok(view);
    };
    let rows: Vec<(String, i64, String)> = sqlx::query_as(
        "SELECT sl.bcp47_tag, sl.is_default, claims.path
           FROM content_types t
           JOIN site_locales sl ON sl.enabled = 1 AND sl.deleted_at IS NULL AND (sl.is_default = 1 OR (SELECT multilingual_enabled FROM site_locales_state WHERE id = 1) = 1)
           JOIN permalink_route_claims claims
             ON claims.target_kind = 'archive'
            AND claims.target_id = t.key
            AND claims.locale = sl.code
          WHERE t.key = ?
            AND t.provider_status = 'active'
            AND t.key != 'pattern'
            AND NOT EXISTS(SELECT 1 FROM seo_profiles p WHERE p.locale=sl.code AND (p.scope_kind='site' OR (p.scope_kind='cpt_archive' AND p.scope_key=t.key)) AND json_extract(p.robots_json,'$.noindex')=1)
            AND COALESCE(json_extract(t.definition_json, '$.settings.public'), 1) = 1
            AND COALESCE(json_extract(t.definition_json, '$.settings.has_archive'), 1) = 1
            AND NOT (t.key = 'post' AND EXISTS (
              SELECT 1 FROM site_reading_settings reading
                LEFT JOIN content_entries blog ON blog.id = reading.posts_page_id AND blog.locale = reading.locale
                LEFT JOIN content_types blog_type ON blog_type.key = blog.content_type_key
               WHERE reading.locale = sl.code
                 AND reading.posts_page_id IS NOT NULL
                 AND (blog.id IS NULL OR blog.content_type_key != 'page'
                   OR blog.trashed_at IS NOT NULL
                   OR blog.publication_status != 'published'
                   OR blog_type.provider_status IS NULL OR blog_type.provider_status != 'active'
                   OR COALESCE(json_extract(blog_type.definition_json, '$.settings.public'), 1) != 1)
            ))
            AND EXISTS (
                SELECT 1 FROM content_entries e
                 WHERE e.content_type_key = t.key
                   AND e.locale = sl.code
                   AND e.trashed_at IS NULL
                   AND e.publication_status = 'published'
            )
          ORDER BY sl.is_default DESC, sl.position ASC, sl.code ASC",
    )
    .bind(type_key)
    .fetch_all(&mut *tx)
    .await?;
    let current_is_indexable: i64 = sqlx::query_scalar(
        "SELECT EXISTS(
           SELECT 1 FROM content_entries e
            WHERE e.content_type_key = ? AND e.locale = ? AND e.trashed_at IS NULL AND e.publication_status = 'published'
         )",
    )
    .bind(type_key)
    .bind(locale)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    if current_is_indexable != 0 {
        let members: Vec<(String, bool, String)> = rows
            .into_iter()
            .map(|(bcp47, is_def, path)| (bcp47, is_def != 0, path))
            .collect();
        view.alternates = finalize_alternates_for_origin(&origin, &members);
    }
    Ok(view)
}

pub async fn build_term_seo_view_for_locale(
    db: &SqlitePool,
    term_id: i64,
    locale: &str,
    page_title: &str,
    canonical_path: &str,
    query: &PublicQuery,
) -> ApiResult<SeoView> {
    let general = settings::get_general_for_locale(db, Some(locale)).await?;
    let pub_settings = settings::get_public(db).await?;
    let (_resolved_locale, lang, dir) =
        settings::get_locale_bcp47_and_dir(db, Some(locale)).await?;
    let row: Option<(
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
        i64,
    )> = sqlx::query_as(crate::storage::seo::effective_policy_query(
        "SELECT seo_title, seo_description, seo_og_image_id, seo_canonical_url, seo_noindex
           FROM taxonomy_terms WHERE id = ?",
    ))
    .bind(term_id)
    .fetch_optional(db)
    .await?;
    let (custom_title, description, og_image_id, custom_canonical, term_noindex) =
        row.unwrap_or((None, None, None, None, 0));
    let (kind, raw_robots, stored_noindex): (String, String, i64) =
        sqlx::query_as("SELECT kind,seo_robots_json,seo_noindex FROM taxonomy_terms WHERE id=?")
            .bind(term_id)
            .fetch_one(db)
            .await?;
    let profile = crate::storage::seo::resolve_profile(
        db,
        locale,
        "taxonomy",
        &kind,
        page_title,
        &general.site_title,
        "",
        &kind,
        query.page as i64,
        serde_json::from_str(&raw_robots)?,
    )
    .await?;
    let custom_title = custom_title.or(profile.title);
    let description = description.or(profile.description);
    let title = custom_title.unwrap_or_else(|| format!("{page_title} — {}", general.site_title));
    let canonical_url = custom_canonical
        .clone()
        .or_else(|| absolute_public_url(&pub_settings, canonical_path));
    let og_image_url = if og_image_id.is_some() {
        let public_mid: Option<String> = sqlx::query_scalar(
            "SELECT media_id FROM seo_public_media_refs
              WHERE source_kind = 'term_seo' AND source_id = ? LIMIT 1",
        )
        .bind(term_id)
        .fetch_optional(db)
        .await?;
        project_og_image_url_versioned(db, &pub_settings, public_mid).await?
    } else {
        None
    };
    let noindex = term_noindex != 0 || stored_noindex != 0 || profile.robots.noindex == Some(true);
    let robots = opendash_core::seo::render_robots(
        &profile.robots,
        !pub_settings.indexing_enabled || noindex,
        !pub_settings.indexing_enabled || noindex,
    );
    let mut view = SeoView {
        lang,
        dir,
        title: title.clone(),
        description: description.clone(),
        canonical_url: canonical_url.clone(),
        alternates: Vec::new(),
        robots,
        og_title: title,
        og_description: description,
        og_url: canonical_url,
        og_image_url,
        json_ld: Vec::new(),
    };
    if query.page > 1 || query.filters != PublicFilters::default() {
        return Ok(view);
    }
    let mut tx = db.begin().await?;
    let Some(origin) = has_multilingual_alternates_prereq(&mut tx, &pub_settings, noindex).await?
    else {
        return Ok(view);
    };
    if !is_self_canonical_for_origin(custom_canonical.as_deref(), &origin, canonical_path) {
        return Ok(view);
    }
    let rows: Vec<(String, String, i64, String, Option<String>)> = sqlx::query_as(
        crate::storage::seo::effective_policy_query("SELECT sib.locale, sib_sl.bcp47_tag, sib_sl.is_default, claims.path, sib.seo_canonical_url
           FROM taxonomy_terms cur
           JOIN taxonomy_terms sib
             ON sib.kind = cur.kind
            AND sib.translation_group_id = cur.translation_group_id
           JOIN site_locales sib_sl ON sib_sl.code = sib.locale AND sib_sl.enabled = 1 AND sib_sl.deleted_at IS NULL AND (sib_sl.is_default = 1 OR (SELECT multilingual_enabled FROM site_locales_state WHERE id = 1) = 1)
           JOIN taxonomy_definitions td ON td.key = sib.kind
           JOIN permalink_route_claims claims
             ON claims.target_kind = 'term'
            AND claims.target_id = CAST(sib.id AS TEXT)
            AND claims.locale = sib.locale
          WHERE cur.id = ?
            AND td.public = 1
            AND td.provider_status = 'active'
            AND td.declaration_state = 'declared'
            AND (SELECT noindex FROM taxonomy_policy WHERE id=sib.id)=0
            AND EXISTS (
              SELECT 1
                FROM entry_terms et
                JOIN content_entries e ON e.id = et.entry_id
                JOIN content_types ct ON ct.key = e.content_type_key
               WHERE et.term_id = sib.id
                 AND e.locale = sib.locale
                 AND e.trashed_at IS NULL
                 AND e.publication_status = 'published'
                 AND ct.provider_status = 'active'
                 AND e.content_type_key != 'pattern'
                 AND COALESCE(json_extract(ct.definition_json, '$.settings.public'), 1) = 1
                 AND (
                   EXISTS (
                     SELECT 1 FROM content_type_taxonomy_overrides ov
                     JOIN json_each(ov.taxonomies_json) selected
                       ON selected.value = sib.kind
                    WHERE ov.content_type_key = e.content_type_key
                   )
                   OR (
                     NOT EXISTS (
                       SELECT 1 FROM content_type_taxonomy_overrides ov
                        WHERE ov.content_type_key = e.content_type_key
                     )
                     AND EXISTS (
                       SELECT 1 FROM content_type_taxonomy_eligibility eligible
                        WHERE eligible.content_type_key = e.content_type_key
                          AND eligible.taxonomy_kind = sib.kind
                          AND eligible.provider_status = 'active'
                          AND eligible.declaration_state = 'declared'
                     )
                   )
                 )
            )
          ORDER BY sib_sl.is_default DESC, sib_sl.position ASC, sib_sl.code ASC"),
    )
    .bind(term_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    let members: Vec<(String, String, bool, String)> = rows
        .into_iter()
        .filter(|(_, _, _, path, sib_canonical)| {
            is_self_canonical_for_origin(sib_canonical.as_deref(), &origin, path)
        })
        .map(|(loc, bcp47, is_def, path, _)| (loc, bcp47, is_def != 0, path))
        .collect();
    if members.iter().any(|(loc, ..)| loc == locale) {
        let finalized_input: Vec<(String, bool, String)> = members
            .into_iter()
            .map(|(_, bcp47, is_def, path)| (bcp47, is_def, path))
            .collect();
        view.alternates = finalize_alternates_for_origin(&origin, &finalized_input);
    }
    Ok(view)
}

