//! Image grants are derived from public fields/body, never from arbitrary ids.
use crate::{
    error::{ApiError, ApiResult},
    storage::{media, sitemap::SitemapRoute},
};
use opendash_core::content::FieldRole;
use sqlx::SqliteConnection;
use std::collections::{BTreeMap, BTreeSet};

pub async fn load_sitemap_images_in_conn(
    conn: &mut SqliteConnection,
    origin: &str,
    routes: &mut [SitemapRoute],
) -> ApiResult<usize> {
    Ok(load_sitemap_images_with_dependencies(conn, origin, routes)
        .await?
        .0)
}

pub type SitemapImageGrants = BTreeMap<(i64, i64), BTreeSet<String>>;
pub async fn load_sitemap_images_with_dependencies(
    conn: &mut SqliteConnection,
    origin: &str,
    routes: &mut [SitemapRoute],
) -> ApiResult<(usize, SitemapImageGrants)> {
    let entry_ids: Vec<i64> = routes
        .iter()
        .filter(|r| matches!(r.cursor.route_kind, 1 | 2) && r.cursor.stable_id > 0)
        .map(|r| r.cursor.stable_id)
        .collect();
    let term_ids: Vec<i64> = routes
        .iter()
        .filter(|r| r.cursor.route_kind == 4)
        .map(|r| r.cursor.stable_id)
        .collect();
    let mut grants = BTreeMap::<(i64, i64), BTreeSet<String>>::new();
    let mut decoded = 0usize;
    for ids in entry_ids.chunks(256) {
        let input_bytes:i64=sqlx::query_scalar("SELECT COALESCE(SUM(length(CAST(values_json AS BLOB))),0) FROM content_entries WHERE id IN (SELECT value FROM json_each(?))").bind(serde_json::to_string(ids)?).fetch_one(&mut *conn).await?;
        // Reserve the remaining working set for parsed values, grants and URLs.
        if input_bytes > 1024 * 1024 {
            return Err(ApiError::service_unavailable(
                "sitemap_plan_budget_exceeded",
            ));
        }
        let rows:Vec<(i64,String,Option<String>,Option<String>,String)>=sqlx::query_as("SELECT id,content_type_key,page_layout_key,custom_template_key,CASE WHEN length(CAST(values_json AS BLOB))<=524288 THEN values_json ELSE '{}' END FROM content_entries WHERE id IN (SELECT value FROM json_each(?))")
            .bind(serde_json::to_string(ids)?).fetch_all(&mut *conn).await?;
        let meta = rows
            .iter()
            .map(|(id, k, l, t, _)| (*id, k.clone(), l.clone(), t.clone()))
            .collect::<Vec<_>>();
        let contexts = crate::storage::public_content::batch_load_entry_eval_contexts_in_conn(
            conn,
            &meta,
            FieldRole::Editor,
        )
        .await?;
        let mut schemas = BTreeMap::new();
        for (_, key, _, _, _) in &rows {
            if !schemas.contains_key(key) {
                schemas.insert(
                    key.clone(),
                    crate::storage::content::load_effective_content_schema_in_tx(conn, key).await?,
                );
            }
        }
        let refs:Vec<(i64,String,String)>=sqlx::query_as("SELECT entry_id,media_id,source_kind FROM entry_builder_media_refs WHERE entry_id IN (SELECT value FROM json_each(?)) UNION SELECT p.source_entry_id,r.media_id,r.source_kind FROM entry_pattern_refs p JOIN entry_builder_media_refs r ON r.entry_id=p.target_pattern_id WHERE p.source_entry_id IN (SELECT value FROM json_each(?)) AND r.source_kind='builder' LIMIT 8193")
            .bind(serde_json::to_string(ids)?).bind(serde_json::to_string(ids)?).fetch_all(&mut *conn).await?;
        if refs.len() > 8192 {
            return Err(ApiError::service_unavailable(
                "sitemap_plan_budget_exceeded",
            ));
        }
        let seo_refs:Vec<(i64,String)>=sqlx::query_as("SELECT source_id,media_id FROM seo_public_media_refs WHERE source_kind='entry_seo' AND source_id IN (SELECT value FROM json_each(?))").bind(serde_json::to_string(ids)?).fetch_all(&mut *conn).await?;
        for (id, key, _, _, raw) in rows {
            decoded += raw.len();
            if decoded > 8 * 1024 * 1024 {
                return Err(ApiError::service_unavailable(
                    "sitemap_plan_budget_exceeded",
                ));
            }
            let Some(Some(schema)) = schemas.get(&key) else {
                continue;
            };
            let context = contexts.get(&id).cloned().unwrap_or_default();
            let specs = crate::content_render::ordered_public_field_defs_for_entry(
                schema,
                FieldRole::Editor,
                &context,
            )
            .into_iter()
            .cloned()
            .collect::<Vec<_>>();
            let values = serde_json::from_str(&raw)?;
            let mut public_ids =
                opendash_core::field_schema::collect_public_media_ids(&specs, &values, false)
                    .all_ids();
            if crate::storage::page::body_can_grant_media(schema) {
                for (_, mid, _) in refs
                    .iter()
                    .filter(|(eid, _, kind)| *eid == id && kind == "builder")
                {
                    public_ids.insert(mid.clone());
                }
            }
            // SEO refs already pass the publication and media-ref authority gate.
            public_ids.extend(
                seo_refs
                    .iter()
                    .filter(|(eid, _)| *eid == id)
                    .map(|(_, mid)| mid.clone()),
            );
            grants.insert((2, id), public_ids.clone());
            grants.insert((1, id), public_ids);
        }
    }
    if !term_ids.is_empty() {
        let (terms, bytes) =
            super::sitemap_term_images::term_sitemap_image_grants(conn, &term_ids).await?;
        decoded += bytes;
        for (id, ids) in terms {
            grants.insert((4, id), ids);
        }
    }
    let ids: BTreeSet<String> = grants.values().flat_map(|v| v.iter().cloned()).collect();
    let mut urls = BTreeMap::new();
    for ids in ids.into_iter().collect::<Vec<_>>().chunks(256) {
        let rows:Vec<(String,Option<String>,Option<String>,String)>=sqlx::query_as("SELECT id,original_relative_path,thumbnail_relative_path,extension FROM media_assets WHERE id IN (SELECT value FROM json_each(?)) AND lifecycle_state='active' AND kind='image' AND extension IN ('jpg','png','webp')")
            .bind(serde_json::to_string(ids)?).fetch_all(&mut *conn).await?;
        for (id, path, thumb, ext) in rows {
            if let Some(location) =
                path.and_then(|p| media::current_media_location(&p, thumb, &ext))
            {
                if let Some(url) = media::readable_media_url(&location.original_relative_path) {
                    urls.insert(id, format!("{}{url}", origin.trim_end_matches('/')));
                }
            }
        }
    }
    let mut image_bytes = 0usize;
    for route in routes {
        if let Some(ids) = grants.get(&(route.cursor.route_kind, route.cursor.stable_id)) {
            let mut images = BTreeSet::new();
            for url in ids.iter().filter_map(|id| urls.get(id)) {
                if images.len() >= 1000 {
                    break;
                }
                image_bytes += url.len() + 32;
                if image_bytes > 4 * 1024 * 1024 {
                    return Err(ApiError::service_unavailable(
                        "sitemap_plan_budget_exceeded",
                    ));
                }
                images.insert(url.clone());
            }
            route.images = images.into_iter().collect();
        }
    }
    Ok((decoded, grants))
}
