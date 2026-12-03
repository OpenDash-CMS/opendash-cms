//! Candidate-first queries. SQL literals below encode data as hex, never SQL text.
use super::{sitemap_index::*, sitemap_index_queue::dependency_versions};
use crate::{
    error::{ApiError, ApiResult},
    storage::{
        settings,
        sitemap::{SitemapSourceRow, hydrate_sitemap_rows},
    },
};
use sqlx::SqliteConnection;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone)]
pub struct PreparedIndexRow {
    pub key: IndexRouteKey,
    pub fragment: Option<String>,
    pub error: Option<String>,
    pub path: Option<String>,
    pub label: Option<String>,
    pub group: Option<String>,
    pub dependencies: Vec<(IndexScope, i64)>,
}
/// Hex data expressions also handle malformed historical keys safely.
fn data(value: &str) -> String {
    format!(
        "CAST(X'{}' AS TEXT)",
        value
            .as_bytes()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    )
}
fn numbers(ids: &BTreeSet<i64>) -> String {
    if ids.is_empty() {
        "-1".into()
    } else {
        ids.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
    }
}
fn strings(values: impl Iterator<Item = String>) -> String {
    let out = values.map(|s| data(&s)).collect::<Vec<_>>();
    if out.is_empty() {
        "NULL".into()
    } else {
        out.join(",")
    }
}
pub async fn scoped_sitemap_queries(
    conn: &mut SqliteConnection,
    keys: &[IndexRouteKey],
) -> ApiResult<(String, String)> {
    let ids: Vec<i64> = keys
        .iter()
        .filter(|k| k.kind == 2)
        .map(|k| k.numeric_id)
        .collect();
    let mut entries:BTreeSet<i64>=sqlx::query_scalar("SELECT sib.id FROM content_entries cur JOIN content_entries sib ON sib.content_type_key=cur.content_type_key AND sib.translation_group_id=cur.translation_group_id WHERE cur.id IN (SELECT value FROM json_each(?)) LIMIT 1025").bind(serde_json::to_string(&ids)?).fetch_all(&mut *conn).await?.into_iter().collect();
    if keys.iter().any(|k| matches!(k.kind, 1 | 3)) {
        let page_ids:Vec<i64>=sqlx::query_scalar("SELECT homepage_page_id FROM site_reading_settings WHERE homepage_page_id IS NOT NULL UNION SELECT posts_page_id FROM site_reading_settings WHERE posts_page_id IS NOT NULL").fetch_all(&mut *conn).await?;
        entries.extend(page_ids);
    }
    let tids: Vec<i64> = keys
        .iter()
        .filter(|k| k.kind == 4)
        .map(|k| k.numeric_id)
        .collect();
    let terms:BTreeSet<i64>=sqlx::query_scalar("SELECT sib.id FROM taxonomy_terms cur JOIN taxonomy_terms sib ON sib.kind=cur.kind AND sib.translation_group_id=cur.translation_group_id WHERE cur.id IN (SELECT value FROM json_each(?)) LIMIT 1025").bind(serde_json::to_string(&tids)?).fetch_all(&mut *conn).await?.into_iter().collect();
    if entries.len() > 1024 || terms.len() > 1024 {
        return Err(ApiError::service_unavailable("sitemap_dependency_limit"));
    }
    super::sitemap_index_limits::preflight_policy_sources(
        conn,
        &entries.iter().copied().collect::<Vec<_>>(),
        &terms.iter().copied().collect::<Vec<_>>(),
    )
    .await?;
    let eids = numbers(&entries);
    let tids = numbers(&terms);
    let policy=super::EFFECTIVE_POLICY_CTES
        .replace("WHERE (p.id IS NOT NULL",&format!("WHERE pep.entry_id IN ({eids}) AND (p.id IS NOT NULL"))
        .replace("FROM content_entries e LEFT JOIN entry_seo s ON s.entry_id=e.id",&format!("FROM content_entries e LEFT JOIN entry_seo s ON s.entry_id=e.id WHERE e.id IN ({eids})"))
        .replace("FROM taxonomy_terms tm",&format!("FROM taxonomy_terms tm WHERE tm.id IN ({tids})"));
    let primary_entries = numbers(
        &keys
            .iter()
            .filter(|k| k.kind == 2)
            .map(|k| k.numeric_id)
            .collect(),
    );
    let primary_terms = numbers(
        &keys
            .iter()
            .filter(|k| k.kind == 4)
            .map(|k| k.numeric_id)
            .collect(),
    );
    let locales = strings(
        keys.iter()
            .filter(|k| k.kind == 1)
            .map(|k| k.locale.clone()),
    );
    let archives = strings(
        keys.iter()
            .filter(|k| k.kind == 3)
            .map(|k| k.entity_key.clone()),
    );
    let routes = super::INDEXABLE_ROUTES_UNION
        .replace(
            "WHERE sl.enabled = 1",
            &format!("WHERE sl.code IN ({locales}) AND sl.enabled = 1"),
        )
        .replace(
            "WHERE e.trashed_at IS NULL",
            &format!("WHERE e.id IN ({primary_entries}) AND e.trashed_at IS NULL"),
        )
        .replace(
            "WHERE t.provider_status = 'active'",
            &format!("WHERE t.key IN ({archives}) AND t.provider_status = 'active'"),
        )
        .replace(
            "WHERE td.public = 1",
            &format!("WHERE tm.id IN ({primary_terms}) AND td.public = 1"),
        );
    Ok((policy, routes))
}

pub async fn evaluate_sitemap_candidates(
    conn: &mut SqliteConnection,
    keys: &[IndexRouteKey],
) -> ApiResult<Vec<PreparedIndexRow>> {
    let settings = settings::get_public_in_conn(conn).await?;
    let origin = settings.public_origin.as_deref().unwrap_or("");
    let (policy, route_ctes) = scoped_sitemap_queries(conn, keys).await?;
    let query = format!(
        "WITH {policy},{route_ctes} SELECT ix.route_kind,ix.stable_id,ix.archive_key,ix.canonical_path,ix.lastmod,ix.locale FROM indexable ix WHERE ix.canonical_path IS NOT NULL AND ix.sitemap_included=1 AND EXISTS(SELECT 1 FROM json_each(?2) wanted WHERE json_extract(wanted.value,'$.kind')=ix.route_kind AND json_extract(wanted.value,'$.locale')=ix.locale AND json_extract(wanted.value,'$.entity_key')=CASE ix.route_kind WHEN 1 THEN 'home' WHEN 3 THEN ix.archive_key ELSE CAST(ix.stable_id AS TEXT) END)"
    );
    let mut rows: Vec<SitemapSourceRow> = if settings.indexing_enabled && !origin.is_empty() {
        sqlx::query_as(sqlx::AssertSqlSafe(query))
            .bind(origin)
            .bind(serde_json::to_string(keys)?)
            .fetch_all(&mut *conn)
            .await?
    } else {
        Vec::new()
    };
    let mut oversized = BTreeSet::new();
    let mut raw_bytes = 0i64;
    // Lengths only: no raw JSON crosses the boundary until its allocation fits.
    let eids: Vec<_> = rows
        .iter()
        .filter(|r| matches!(r.0, 1 | 2) && r.1 > 0)
        .map(|r| r.1)
        .collect();
    let tids: Vec<_> = rows.iter().filter(|r| r.0 == 4).map(|r| r.1).collect();
    let sizes:Vec<(i64,i64,i64)>=sqlx::query_as("SELECT 2,id,length(CAST(values_json AS BLOB)) FROM content_entries WHERE id IN(SELECT value FROM json_each(?)) UNION ALL SELECT 4,id,length(CAST(values_json AS BLOB)) FROM taxonomy_terms WHERE id IN(SELECT value FROM json_each(?))").bind(serde_json::to_string(&eids)?).bind(serde_json::to_string(&tids)?).fetch_all(&mut *conn).await?;
    for (kind, id, size) in sizes {
        if size > SOURCE_LIMIT {
            oversized.insert((kind, id));
        } else {
            raw_bytes += size;
        }
    }
    if raw_bytes > CHUNK_INPUT_LIMIT {
        return Err(ApiError::service_unavailable("sitemap_split_batch"));
    }
    let all_rows = rows.clone();
    rows.retain(|r| !oversized.contains(&(if r.0 == 1 { 2 } else { r.0 }, r.1)));
    super::sitemap_index_limits::preflight_annotations(conn, &rows).await?;
    super::sitemap_index_limits::preflight_value_nodes(conn, &rows).await?;
    // Bound relation expansion before context/schema/image hydration, including
    // failed/withdrawn identities that still need tombstones or retry fences.
    let mut prepared = super::sitemap_index_dependencies::prepare_dependencies(
        conn,
        keys,
        &all_rows,
        &BTreeMap::new(),
    )
    .await?;
    let mut batch = hydrate_sitemap_rows(conn, origin, rows, &policy, &route_ctes).await?;
    let (_, grants) = super::sitemap_images::load_sitemap_images_with_dependencies(
        conn,
        origin,
        &mut batch.routes,
    )
    .await?;
    for p in &mut prepared {
        if let Some(source) = all_rows.iter().find(|r| {
            r.0 == p.key.kind
                && r.5 == p.key.locale
                && (p.key.kind == 1
                    || if p.key.kind == 3 {
                        r.2 == p.key.entity_key
                    } else {
                        r.1 == p.key.numeric_id
                    })
        }) {
            if let Some(ids) = grants.get(&(source.0, source.1)) {
                for id in ids {
                    p.dependencies
                        .push((IndexScope::new("media", id.clone()), 0));
                }
                p.dependencies.sort();
                p.dependencies.dedup();
            }
        }
    }
    let all_scopes: Vec<_> = prepared
        .iter()
        .flat_map(|p| p.dependencies.iter().map(|(k, _)| k.clone()))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let versions: BTreeMap<_, _> = dependency_versions(conn, &all_scopes)
        .await?
        .into_iter()
        .collect();
    let mut output_bytes = 0;
    for p in &mut prepared {
        for (key, version) in &mut p.dependencies {
            *version = *versions.get(key).unwrap_or(&0);
        }
        let source = all_rows.iter().find(|r| {
            r.0 == p.key.kind
                && r.5 == p.key.locale
                && (r.0 == 1
                    || if r.0 == 3 {
                        r.2 == p.key.entity_key
                    } else {
                        r.1 == p.key.numeric_id
                    })
        });
        if let Some(r) = source {
            if oversized.contains(&(if r.0 == 1 { 2 } else { r.0 }, r.1)) {
                p.error = Some("sitemap_source_too_large".into());
                continue;
            }
        }
        let route = batch.routes.iter().find(|r| {
            r.cursor.route_kind == p.key.kind
                && r.cursor.locale == p.key.locale
                && (p.key.kind == 1
                    || if p.key.kind == 3 {
                        source.is_some_and(|s| s.1 == r.cursor.stable_id)
                    } else {
                        r.cursor.stable_id == p.key.numeric_id
                    })
        });
        if let Some(route) = route {
            let xml = match crate::seo::render_sitemap_part(
                &settings,
                &crate::storage::sitemap::SitemapRouteList {
                    routes: vec![route.clone()],
                    decoded_bytes: 0,
                },
            ) {
                Ok(xml) => xml,
                Err(error) if error.0.is_client_error() => {
                    p.error = Some("sitemap_url_invalid".into());
                    continue;
                }
                Err(error) => return Err(error),
            };
            let start = xml
                .find("  <url>")
                .ok_or_else(|| ApiError::internal("Missing sitemap fragment"))?;
            let end = xml
                .rfind("</urlset>")
                .ok_or_else(|| ApiError::internal("Missing sitemap envelope"))?;
            let fragment = &xml[start..end];
            if fragment.len() > FRAGMENT_LIMIT {
                p.error = Some("sitemap_fragment_too_large".into());
                continue;
            }
            output_bytes += fragment.len();
            if output_bytes > CHUNK_OUTPUT_LIMIT {
                return Err(ApiError::service_unavailable("sitemap_split_batch"));
            }
            p.fragment = Some(fragment.into());
            p.path = Some(route.path.clone());
        }
    }
    Ok(prepared)
}
