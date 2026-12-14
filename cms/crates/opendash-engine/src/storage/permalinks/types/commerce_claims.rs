use std::collections::{BTreeMap, HashSet};

use opendash_core::commerce::{StorefrontSlugRole, StorefrontSlugsV1};
use sqlx::SqliteConnection;

use super::{
    ConflictCollector, DynamicPattern, PermalinkPutError, ProposedClaim, archive_path,
    is_secondary_locale_root, pattern_for_locale, patterns_collide, prefix_for_locale,
    read_effective_settings,
};
use crate::error::{ApiError, ApiResult};

pub async fn load_active_commerce_storefront_paths_in_conn(
    conn: &mut SqliteConnection,
) -> ApiResult<BTreeMap<String, StorefrontSlugRole>> {
    if !crate::storage::settings::is_commerce_enabled_in_conn(conn).await? {
        return Ok(BTreeMap::new());
    }
    let (settings, _) = crate::storage::settings::get_commerce_settings_in_conn(conn).await?;
    load_storefront_paths_for_slugs_in_conn(conn, &settings.slugs).await
}

pub(in crate::storage) async fn load_storefront_paths_for_slugs_in_conn(
    conn: &mut SqliteConnection,
    slugs: &StorefrontSlugsV1,
) -> ApiResult<BTreeMap<String, StorefrontSlugRole>> {
    let default_locale = crate::storage::settings::get_default_locale_code_in_conn(conn).await?;
    let active_locales: Vec<String> = sqlx::query_scalar(
        "SELECT code
           FROM site_locales
          WHERE enabled = 1 AND deleted_at IS NULL
            AND (is_default = 1 OR (SELECT multilingual_enabled FROM site_locales_state WHERE id = 1) = 1)",
    )
    .fetch_all(&mut *conn)
    .await?;

    let mut paths = BTreeMap::new();
    for loc in active_locales {
        for (role, subpath) in slugs.all_subpaths() {
            let full = prefix_for_locale(&loc, &default_locale, &subpath);
            paths.insert(full, role);
        }
    }
    Ok(paths)
}

pub(in crate::storage) fn check_dynamic_pattern_collisions(
    patterns: &[DynamicPattern],
    collector: &mut ConflictCollector,
) -> Result<(), PermalinkPutError> {
    for (i, lhs) in patterns.iter().enumerate() {
        for rhs in patterns.iter().skip(i + 1) {
            if patterns_collide(lhs, rhs) {
                collector.record(
                    lhs.describe(),
                    format!("{}:{}", lhs.kind, lhs.family),
                    format!("{}:{}", rhs.kind, rhs.family),
                    format!(
                        "permalink_pattern_collision:{}:{} and {}:{} at {}",
                        lhs.kind,
                        lhs.family,
                        rhs.kind,
                        rhs.family,
                        lhs.describe(),
                    ),
                )?;
            }
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub(in crate::storage) async fn validate_sync_claims_against_commerce_in_conn(
    conn: &mut SqliteConnection,
    default_locale: &str,
    enabled_locales: &[(String, i64)],
    secondary_roots: &HashSet<String>,
    post_structure: &str,
    patterns: &[DynamicPattern],
    proposed: &BTreeMap<String, ProposedClaim>,
    collector: &mut ConflictCollector,
) -> Result<(), PermalinkPutError> {
    if !crate::storage::settings::is_commerce_enabled_in_conn(conn)
        .await
        .map_err(PermalinkPutError::Api)?
    {
        return Ok(());
    }
    let (commerce_settings, _) = crate::storage::settings::get_commerce_settings_in_conn(conn)
        .await
        .map_err(PermalinkPutError::Api)?;
    let slugs = &commerce_settings.slugs;
    let first_segs = slugs.first_segments();

    for seg0 in &first_segs {
        if is_secondary_locale_root(seg0, secondary_roots) {
            let path = prefix_for_locale(seg0, default_locale, "/");
            collector.record(
                path.clone(),
                "commerce:storefront",
                format!("locale:{seg0}"),
                format!("permalink_commerce_locale_collision:path={path} locale={seg0}"),
            )?;
        }
    }

    let mut active_paths = BTreeMap::new();
    for (loc, _) in enabled_locales {
        for (role, subpath) in slugs.all_subpaths() {
            active_paths.insert(prefix_for_locale(loc, default_locale, &subpath), role);
        }
    }

    for (path, proposed_claim) in proposed {
        if proposed_claim.kind == "home" {
            continue;
        }
        if let Some(role) = active_paths.get(path) {
            collector.record(
                path,
                format!("{}:{}", proposed_claim.kind, proposed_claim.id),
                format!("commerce:{}", role.as_str()),
                format!(
                    "permalink_commerce_collision:path={path} target={}:{}",
                    proposed_claim.kind, proposed_claim.id
                ),
            )?;
        }
    }

    for (cpath, role) in &active_paths {
        for pattern in patterns {
            if pattern.matches(cpath) {
                collector.record(
                    cpath,
                    format!("{}:{}", pattern.kind, pattern.family),
                    format!("commerce:{}", role.as_str()),
                    format!(
                        "permalink_commerce_pattern_collision:path={cpath} pattern={}:{}",
                        pattern.kind, pattern.family
                    ),
                )?;
            }
        }
    }

    if post_structure.starts_with("/%category%/") {
        let mut category_rows: Vec<(String, String)> = sqlx::query_as(
            "SELECT t.slug, t.locale
               FROM taxonomy_terms t
               JOIN site_locales sl ON sl.code = t.locale AND sl.enabled = 1 AND sl.deleted_at IS NULL
                AND (sl.is_default = 1 OR (SELECT multilingual_enabled FROM site_locales_state WHERE id = 1) = 1)
              WHERE t.kind = 'category'",
        )
        .fetch_all(&mut *conn)
        .await
        .map_err(ApiError::from)?;
        for (loc, _) in enabled_locales {
            category_rows.push(("uncategorized".to_owned(), loc.clone()));
        }
        for (cat_slug, loc) in category_rows {
            if first_segs.contains(&cat_slug) {
                let cat_path = prefix_for_locale(&loc, default_locale, &format!("/{cat_slug}"));
                collector.record(
                    cat_path.clone(),
                    "post_structure:%category%",
                    "commerce:storefront",
                    format!("permalink_commerce_category_collision:path={cat_path}"),
                )?;
            }
        }
    }

    Ok(())
}

pub(crate) async fn check_commerce_slugs_collisions_in_conn(
    conn: &mut SqliteConnection,
    slugs: &StorefrontSlugsV1,
) -> Result<(), PermalinkPutError> {
    let settings = read_effective_settings(conn).await?;
    let enabled_locales: Vec<(String, i64)> = sqlx::query_as(
        "SELECT code, is_default
           FROM site_locales
          WHERE enabled = 1 AND deleted_at IS NULL
            AND (is_default = 1 OR (SELECT multilingual_enabled FROM site_locales_state WHERE id = 1) = 1)
          ORDER BY is_default DESC, position ASC, code ASC",
    )
    .fetch_all(&mut *conn)
    .await
    .map_err(ApiError::from)?;
    let default_locale = crate::storage::settings::get_default_locale_code_in_conn(conn).await?;
    let secondary_roots: HashSet<String> = enabled_locales
        .iter()
        .filter(|(c, is_def)| *is_def == 0 && c != &default_locale)
        .map(|(c, _)| c.clone())
        .collect();
    let reading_rows: Vec<(String, Option<i64>, Option<i64>)> =
        sqlx::query_as("SELECT locale, homepage_page_id, posts_page_id FROM site_reading_settings")
            .fetch_all(&mut *conn)
            .await
            .map_err(ApiError::from)?;
    let reading_by_locale: BTreeMap<String, (Option<i64>, Option<i64>)> = reading_rows
        .into_iter()
        .map(|(loc, home, posts)| (loc, (home, posts)))
        .collect();

    let cpts: Vec<(String,)> = sqlx::query_as(
        "SELECT key
           FROM content_types
          WHERE key NOT IN ('pattern', 'section', 'page', 'post')
            AND provider_status = 'active'
            AND COALESCE(json_extract(definition_json,'$.settings.public'),1)=1",
    )
    .fetch_all(&mut *conn)
    .await
    .map_err(ApiError::from)?;
    let taxonomies: Vec<(String,)> = sqlx::query_as(
        "SELECT key FROM taxonomy_definitions
          WHERE public = 1 AND provider_status = 'active' AND declaration_state = 'declared'",
    )
    .fetch_all(&mut *conn)
    .await
    .map_err(ApiError::from)?;

    let mut patterns = Vec::<DynamicPattern>::new();
    for (loc, _) in &enabled_locales {
        if let Some(p) = pattern_for_locale(
            &settings.post_structure,
            loc,
            &default_locale,
            "entry",
            "post",
        ) {
            patterns.push(p);
        }
        for (key,) in &cpts {
            let generated = format!("{}/%postname%", archive_path(&settings, key));
            if let Some(p) = pattern_for_locale(&generated, loc, &default_locale, "entry", key) {
                patterns.push(p);
            }
        }
        for (key,) in &taxonomies {
            let template = match settings.taxonomy_bases.get(key) {
                Some(Some(base)) => format!("/{base}/%term%"),
                _ => format!("/{key}/%term%"),
            };
            if let Some(p) = pattern_for_locale(&template, loc, &default_locale, "term", key) {
                patterns.push(p);
            }
        }
    }

    let mut collector = ConflictCollector::new(true);
    let mut candidate_paths = Vec::new();
    let mut candidate_meta = BTreeMap::<String, StorefrontSlugRole>::new();

    for (loc, _) in &enabled_locales {
        let posts_page_id = reading_by_locale.get(loc).and_then(|(_, p)| *p);
        let default_posts = prefix_for_locale(loc, &default_locale, "/posts");
        for (role, subpath) in slugs.all_subpaths() {
            let full = prefix_for_locale(loc, &default_locale, &subpath);
            let seg0 = subpath
                .trim_start_matches('/')
                .split('/')
                .next()
                .unwrap_or("");
            if loc == &default_locale && is_secondary_locale_root(seg0, &secondary_roots) {
                collector.record(
                    full.clone(),
                    format!("commerce:{}", role.as_str()),
                    format!("locale:{seg0}"),
                    format!("permalink_commerce_locale_collision:path={full} locale={seg0}"),
                )?;
            }
            if posts_page_id.is_none() && full == default_posts {
                collector.record(
                    full.clone(),
                    format!("commerce:{}", role.as_str()),
                    "archive:post",
                    format!("permalink_commerce_collision:path={full} existing=archive:post"),
                )?;
            }
            for pattern in &patterns {
                if pattern.matches(&full) {
                    collector.record(
                        full.clone(),
                        format!("commerce:{}", role.as_str()),
                        format!("{}:{}", pattern.kind, pattern.family),
                        format!(
                            "permalink_commerce_pattern_collision:path={full} pattern={}:{}",
                            pattern.kind, pattern.family
                        ),
                    )?;
                }
            }
            candidate_paths.push(full.clone());
            candidate_meta.insert(full, role);
        }
    }

    let paths_json = serde_json::to_string(&candidate_paths).map_err(ApiError::from)?;
    let claimed_rows: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT c.path, c.target_kind, c.target_id
           FROM permalink_route_claims c
           JOIN site_locales sl
             ON sl.code = c.locale
            AND sl.enabled = 1
            AND sl.deleted_at IS NULL
            AND (sl.is_default = 1 OR (SELECT multilingual_enabled FROM site_locales_state WHERE id = 1) = 1)
          WHERE c.path IN (SELECT value FROM json_each(?))",
    )
    .bind(&paths_json)
    .fetch_all(&mut *conn)
    .await
    .map_err(ApiError::from)?;

    for (path, kind, id) in claimed_rows {
        if let Some(role) = candidate_meta.get(&path) {
            collector.record(
                path.clone(),
                format!("commerce:{}", role.as_str()),
                format!("{kind}:{id}"),
                format!("permalink_commerce_collision:path={path} existing={kind}:{id}"),
            )?;
        }
    }

    let redirect_rows: Vec<String> = sqlx::query_scalar(
        "SELECT source_path
           FROM manual_redirects
          WHERE enabled = 1
            AND source_path IN (SELECT value FROM json_each(?))",
    )
    .bind(&paths_json)
    .fetch_all(&mut *conn)
    .await
    .map_err(ApiError::from)?;

    for path in redirect_rows {
        if let Some(role) = candidate_meta.get(&path) {
            collector.record(
                path.clone(),
                format!("commerce:{}", role.as_str()),
                "redirect",
                format!("permalink_commerce_redirect_collision:path={path}"),
            )?;
        }
    }

    if settings.post_structure.starts_with("/%category%/") {
        let first_segs = slugs.first_segments();
        let mut category_rows: Vec<(String, String)> = sqlx::query_as(
            "SELECT t.slug, t.locale
               FROM taxonomy_terms t
               JOIN site_locales sl ON sl.code = t.locale AND sl.enabled = 1 AND sl.deleted_at IS NULL
                AND (sl.is_default = 1 OR (SELECT multilingual_enabled FROM site_locales_state WHERE id = 1) = 1)
              WHERE t.kind = 'category'",
        )
        .fetch_all(&mut *conn)
        .await
        .map_err(ApiError::from)?;
        for (loc, _) in &enabled_locales {
            category_rows.push(("uncategorized".to_owned(), loc.clone()));
        }
        for (cat_slug, loc) in category_rows {
            if first_segs.contains(&cat_slug) {
                let cat_path = prefix_for_locale(&loc, &default_locale, &format!("/{cat_slug}"));
                let role = candidate_meta
                    .get(&cat_path)
                    .copied()
                    .unwrap_or(StorefrontSlugRole::Shop);
                collector.record(
                    cat_path.clone(),
                    format!("commerce:{}", role.as_str()),
                    "taxonomy_term:category",
                    format!("permalink_commerce_category_collision:path={cat_path}"),
                )?;
            }
        }
    }

    collector.finish()
}
