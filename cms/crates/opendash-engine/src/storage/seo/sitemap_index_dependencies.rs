//! Sources that may change eligibility are retained even when not emitted today.
use super::{
    sitemap_images::SitemapImageGrants, sitemap_index::*,
    sitemap_index_candidates::PreparedIndexRow,
};
use crate::{
    error::{ApiError, ApiResult},
    storage::sitemap::SitemapSourceRow,
};
use sqlx::SqliteConnection;
use std::collections::{BTreeMap, BTreeSet};
type Entry = (i64, String, String, String, String);
type Term = (i64, String, String, String, String);
pub async fn prepare_dependencies(
    conn: &mut SqliteConnection,
    keys: &[IndexRouteKey],
    rows: &[SitemapSourceRow],
    grants: &SitemapImageGrants,
) -> ApiResult<Vec<PreparedIndexRow>> {
    let mut ids: Vec<i64> = keys
        .iter()
        .filter(|k| k.kind == 2)
        .map(|k| k.numeric_id)
        .collect();
    ids.extend(rows.iter().filter(|r| r.0 == 1 && r.1 > 0).map(|r| r.1));
    let pages: Vec<i64> = if keys.iter().any(|k| matches!(k.kind, 1 | 3)) {
        sqlx::query_scalar("SELECT homepage_page_id FROM site_reading_settings WHERE homepage_page_id IS NOT NULL UNION SELECT posts_page_id FROM site_reading_settings WHERE posts_page_id IS NOT NULL").fetch_all(&mut *conn).await?
    } else {
        vec![]
    };
    ids.extend(&pages);
    let id_json = serde_json::to_string(&ids)?;
    let entries:Vec<Entry>=sqlx::query_as("SELECT sib.id,sib.content_type_key,sib.title,sib.locale,sib.translation_group_id FROM content_entries cur JOIN content_entries sib ON sib.content_type_key=cur.content_type_key AND sib.translation_group_id=cur.translation_group_id WHERE cur.id IN(SELECT value FROM json_each(?)) GROUP BY sib.id LIMIT 1025").bind(&id_json).fetch_all(&mut *conn).await?;
    let tids: Vec<_> = keys
        .iter()
        .filter(|k| k.kind == 4)
        .map(|k| k.numeric_id)
        .collect();
    let terms:Vec<Term>=sqlx::query_as("SELECT sib.id,sib.kind,sib.name,sib.locale,sib.translation_group_id FROM taxonomy_terms cur JOIN taxonomy_terms sib ON sib.kind=cur.kind AND sib.translation_group_id=cur.translation_group_id WHERE cur.id IN(SELECT value FROM json_each(?)) GROUP BY sib.id LIMIT 1025").bind(serde_json::to_string(&tids)?).fetch_all(&mut *conn).await?;
    if entries.len() > 1024 || terms.len() > 1024 {
        return Err(ApiError::service_unavailable("sitemap_dependency_limit"));
    }
    let links:Vec<(i64,i64,String,String)>=sqlx::query_as("SELECT et.entry_id,t.id,t.kind,t.translation_group_id FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id IN(SELECT value FROM json_each(?)) LIMIT 8193").bind(&id_json).fetch_all(&mut *conn).await?;
    let patterns:Vec<(i64,i64)>=sqlx::query_as("WITH RECURSIVE refs(source,target,depth) AS (SELECT source_entry_id,target_pattern_id,1 FROM entry_pattern_refs WHERE source_entry_id IN(SELECT value FROM json_each(?)) UNION SELECT r.source,p.target_pattern_id,r.depth+1 FROM refs r JOIN entry_pattern_refs p ON p.source_entry_id=r.target WHERE r.depth<16) SELECT DISTINCT source,target FROM refs LIMIT 8193").bind(&id_json).fetch_all(&mut *conn).await?;
    if links.len() > 8192 || patterns.len() > 8192 {
        return Err(ApiError::service_unavailable("sitemap_dependency_limit"));
    }
    let archive_keys: Vec<_> = keys
        .iter()
        .filter(|k| k.kind == 3)
        .map(|k| k.entity_key.clone())
        .collect();
    let archive_labels:BTreeMap<String,String>=sqlx::query_as::<_,(String,String)>("SELECT key,COALESCE(json_extract(definition_json,'$.label'),key) FROM content_types WHERE key IN(SELECT value FROM json_each(?))").bind(serde_json::to_string(&archive_keys)?).fetch_all(&mut *conn).await?.into_iter().collect();
    let locales: Vec<String> = if archive_keys.is_empty() {
        vec![]
    } else {
        sqlx::query_scalar("SELECT code FROM site_locales LIMIT 65")
            .fetch_all(&mut *conn)
            .await?
    };
    if locales.len() > 64 {
        return Err(ApiError::service_unavailable("sitemap_dependency_limit"));
    }
    let mut out = vec![];
    for key in keys {
        let mut scopes = BTreeSet::from([IndexScope::new("global_policy", "")]);
        let source = rows.iter().find(|r| {
            r.0 == key.kind
                && r.5 == key.locale
                && (key.kind == 1
                    || if key.kind == 3 {
                        r.2 == key.entity_key
                    } else {
                        r.1 == key.numeric_id
                    })
        });
        let source_id = if key.kind == 1 {
            source.map_or(0, |r| r.1)
        } else {
            key.numeric_id
        };
        let mut label = if key.kind == 1 {
            "Home".to_string()
        } else {
            key.entity_key.clone()
        };
        let mut group = if key.kind == 1 {
            "Home".to_string()
        } else {
            key.entity_key.clone()
        };
        match key.kind {
            1 | 2 => {
                if source_id > 0 {
                    scopes.insert(IndexScope::new("entry", source_id.to_string()));
                }
                for e in &entries {
                    if e.0 == source_id || (key.kind == 1 && pages.contains(&e.0)) {
                        scopes.insert(IndexScope::new("entry", e.0.to_string()));
                        scopes.insert(IndexScope::new("translation_group", group_key(&e.1, &e.4)));
                    }
                    if e.0 == source_id {
                        label = e.2.clone();
                        if key.kind == 2 {
                            group = e.1.clone();
                        }
                    }
                }
                for (eid, tid, kind, gid) in &links {
                    if *eid == source_id {
                        scopes.insert(IndexScope::new("term", tid.to_string()));
                        scopes.insert(IndexScope::new("term_group", group_key(kind, gid)));
                    }
                }
                for (eid, pid) in &patterns {
                    if *eid == source_id {
                        scopes.insert(IndexScope::new("pattern", pid.to_string()));
                    }
                }
            }
            3 => {
                for locale in &locales {
                    scopes.insert(IndexScope::new(
                        "archive",
                        group_key(&key.entity_key, locale),
                    ));
                }
                label = archive_labels
                    .get(&key.entity_key)
                    .cloned()
                    .unwrap_or(label);
                for id in &pages {
                    scopes.insert(IndexScope::new("entry", id.to_string()));
                }
            }
            4 => {
                scopes.insert(IndexScope::new("term", key.entity_key.clone()));
                if let Some(t) = terms.iter().find(|t| t.0 == key.numeric_id) {
                    label = t.2.clone();
                    group = t.1.clone();
                    scopes.insert(IndexScope::new("term_group", group_key(&t.1, &t.4)));
                }
            }
            _ => {}
        }
        if let Some(r) = source {
            if let Some(media) = grants.get(&(r.0, r.1)) {
                for id in media {
                    scopes.insert(IndexScope::new("media", id.clone()));
                }
            }
        }
        // A source key also fences a brand-new/missing route without any
        // previously persisted reverse dependencies.
        if key.kind == 2 {
            scopes.insert(IndexScope::new("entry", key.entity_key.clone()));
        }
        out.push(PreparedIndexRow {
            key: key.clone(),
            fragment: None,
            error: None,
            path: None,
            label: Some(label),
            group: Some(group),
            dependencies: scopes.into_iter().map(|s| (s, 0)).collect(),
        });
    }
    Ok(out)
}
