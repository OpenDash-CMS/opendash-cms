use std::collections::{HashMap, HashSet};

use serde_json::Value;
use sqlx::{Row, SqliteConnection};

use crate::{error::ApiResult, storage::media::valid_media_id};

#[derive(Debug, Clone)]
pub(super) struct ActiveCommerceMedia {
    pub id: String,
    pub version: i64,
    pub readable_path: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub(super) struct CommercePublicPolicy {
    pub commerce_enabled: bool,
    pub product_type_active: bool,
    pub product_cat_public: bool,
    pub product_brand_public: bool,
    pub product_collection_public: bool,
    pub public_locales: HashSet<String>,
}

impl CommercePublicPolicy {
    pub(super) fn can_expose_product_locale(&self, locale: &str) -> bool {
        self.commerce_enabled && self.product_type_active && self.public_locales.contains(locale)
    }

    pub(super) fn can_expose_product_taxonomy_locale(&self, taxonomy: &str, locale: &str) -> bool {
        let tax_public = match taxonomy {
            "product_brand" => self.product_brand_public,
            "product_collection" => self.product_collection_public,
            _ => self.product_cat_public,
        };
        self.commerce_enabled && tax_public && self.public_locales.contains(locale)
    }
}

pub(super) async fn load_commerce_public_policy_in_conn(
    conn: &mut SqliteConnection,
) -> ApiResult<CommercePublicPolicy> {
    let commerce_enabled = crate::storage::settings::is_commerce_enabled_in_conn(conn).await?;
    let product_type_active: i64 = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM content_types WHERE key = 'product' AND provider_status = 'active')",
    )
    .fetch_one(&mut *conn)
    .await?;
    let tax_keys: Vec<String> = sqlx::query_scalar(
        "SELECT key FROM taxonomy_definitions
          WHERE key IN ('product_cat', 'product_brand', 'product_collection')
            AND public = 1
            AND provider_status = 'active'
            AND declaration_state = 'declared'",
    )
    .fetch_all(&mut *conn)
    .await?;
    let locales: Vec<String> = sqlx::query_scalar(
        "SELECT sl.code
           FROM site_locales sl
          WHERE sl.deleted_at IS NULL
            AND sl.enabled = 1
            AND (
                sl.is_default = 1
                OR (SELECT multilingual_enabled FROM site_locales_state WHERE id = 1) = 1
            )",
    )
    .fetch_all(&mut *conn)
    .await?;
    Ok(CommercePublicPolicy {
        commerce_enabled,
        product_type_active: product_type_active != 0,
        product_cat_public: tax_keys.iter().any(|k| k == "product_cat"),
        product_brand_public: tax_keys.iter().any(|k| k == "product_brand"),
        product_collection_public: tax_keys.iter().any(|k| k == "product_collection"),
        public_locales: locales.into_iter().collect(),
    })
}

pub(super) fn extract_featured_image_id(values_json: &str) -> Option<String> {
    serde_json::from_str::<Value>(values_json)
        .ok()
        .and_then(|v| {
            v.get("featured_image")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| valid_media_id(s))
                .map(str::to_owned)
        })
}

pub(super) fn parse_gallery_media_ids(gallery_json: &str) -> Vec<String> {
    serde_json::from_str::<Vec<String>>(gallery_json)
        .unwrap_or_default()
        .into_iter()
        .map(|s| s.trim().to_owned())
        .filter(|s| valid_media_id(s))
        .collect()
}

pub(super) fn merge_product_media_ids(
    featured: Option<&str>,
    gallery: &[String],
    active_ids: &HashSet<String>,
) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let mut push = |raw: &str| {
        let id = raw.trim();
        if valid_media_id(id) && active_ids.contains(id) && seen.insert(id.to_owned()) {
            out.push(id.to_owned());
        }
    };
    if let Some(f) = featured {
        push(f);
    }
    for id in gallery {
        push(id);
    }
    out
}

pub(super) async fn filter_active_media_ids_in_conn(
    conn: &mut SqliteConnection,
    candidate_ids: &[String],
) -> ApiResult<HashSet<String>> {
    Ok(load_active_media_map_in_conn(conn, candidate_ids)
        .await?
        .into_keys()
        .collect())
}

pub(super) async fn load_active_media_map_in_conn(
    conn: &mut SqliteConnection,
    candidate_ids: &[String],
) -> ApiResult<HashMap<String, ActiveCommerceMedia>> {
    let mut dedup_seen = HashSet::new();
    let mut unique = Vec::new();
    for raw in candidate_ids {
        let id = raw.trim();
        if valid_media_id(id) && dedup_seen.insert(id.to_owned()) {
            unique.push(id.to_owned());
        }
    }
    if unique.is_empty() {
        return Ok(HashMap::new());
    }

    let mut active = HashMap::with_capacity(unique.len());
    for chunk in unique.chunks(500) {
        let ids_json = serde_json::to_string(chunk)?;
        let rows = sqlx::query(
            "SELECT id, kind, mime_type, extension, version, original_relative_path, thumbnail_relative_path
               FROM media_assets
              WHERE lifecycle_state = 'active'
                AND id IN (SELECT value FROM json_each(?))",
        )
        .bind(ids_json)
        .fetch_all(&mut *conn)
        .await?;
        for r in rows {
            let id: String = r.try_get("id")?;
            let kind: String = r.try_get("kind")?;
            let mime: String = r.try_get("mime_type")?;
            let ext: String = r.try_get("extension")?;
            let version: i64 = r.try_get("version")?;
            let orig_rel: Option<String> = r.try_get("original_relative_path")?;
            let thumb_rel: Option<String> = r.try_get("thumbnail_relative_path")?;
            let valid_type = matches!(
                (kind.as_str(), ext.as_str(), mime.as_str()),
                ("image", "jpg", "image/jpeg")
                    | ("image", "png", "image/png")
                    | ("image", "webp", "image/webp")
                    | ("video", "mp4", "video/mp4")
            );
            let readable_path = orig_rel
                .as_deref()
                .filter(|_| valid_type)
                .and_then(|orig| {
                    crate::storage::media::current_media_location(orig, thumb_rel, &ext)
                })
                .and_then(|loc| {
                    crate::storage::media::readable_media_url(&loc.original_relative_path)
                });
            active.insert(
                id.clone(),
                ActiveCommerceMedia {
                    id,
                    version: version.max(1),
                    readable_path,
                },
            );
        }
    }
    Ok(active)
}

pub(super) fn resolve_commerce_media_url(
    media: &ActiveCommerceMedia,
    allow_readable: bool,
    is_preview: bool,
) -> String {
    if is_preview {
        format!(
            "/api/admin/media/{}/file?v={}",
            media.id,
            media.version.max(1)
        )
    } else if allow_readable {
        media
            .readable_path
            .clone()
            .unwrap_or_else(|| format!("/media/{}/file", media.id))
    } else {
        format!("/media/{}/file", media.id)
    }
}

pub(super) fn media_url_from_map(
    map: &HashMap<String, ActiveCommerceMedia>,
    id: Option<&str>,
    allow_readable: bool,
    is_preview: bool,
) -> Option<String> {
    let trimmed = id.map(str::trim).filter(|s| valid_media_id(s))?;
    map.get(trimmed)
        .map(|media| resolve_commerce_media_url(media, allow_readable, is_preview))
}

pub(super) fn active_id_set_from_map(
    map: &HashMap<String, ActiveCommerceMedia>,
) -> HashSet<String> {
    map.keys().cloned().collect()
}

pub(super) fn resolve_summary_thumbnail_url_from_map(
    values_json: &str,
    gallery_json: &str,
    variant_thumb: Option<&str>,
    media_map: &HashMap<String, ActiveCommerceMedia>,
    allow_readable: bool,
    is_preview: bool,
) -> Option<String> {
    let active_ids = active_id_set_from_map(media_map);
    let id = resolve_summary_thumbnail_id(values_json, gallery_json, variant_thumb, &active_ids);
    media_url_from_map(media_map, id.as_deref(), allow_readable, is_preview)
}

pub(super) async fn resolve_category_thumbnails_in_conn(
    conn: &mut SqliteConnection,
    locale: &str,
    taxonomy: &str,
    candidate_ids: &[String],
    is_preview: bool,
) -> ApiResult<HashMap<String, String>> {
    let media_map = load_active_media_map_in_conn(conn, candidate_ids).await?;
    if media_map.is_empty() {
        return Ok(HashMap::new());
    }
    let allow_readable = if is_preview {
        false
    } else {
        load_commerce_public_policy_in_conn(conn)
            .await?
            .can_expose_product_taxonomy_locale(taxonomy, locale)
    };
    let out = media_map
        .iter()
        .map(|(id, media)| {
            (
                id.clone(),
                resolve_commerce_media_url(media, allow_readable, is_preview),
            )
        })
        .collect();
    Ok(out)
}

pub(super) async fn resolve_cart_entry_media_urls_in_conn(
    conn: &mut SqliteConnection,
    pairs: &[(i64, String)],
) -> ApiResult<HashMap<(i64, String), String>> {
    if pairs.is_empty() {
        return Ok(HashMap::new());
    }
    let entry_ids: Vec<i64> = pairs
        .iter()
        .map(|(eid, _)| *eid)
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    let media_ids: Vec<String> = pairs.iter().map(|(_, mid)| mid.clone()).collect();
    let ids_json = serde_json::to_string(&entry_ids)?;
    let locale_rows: Vec<(i64, String)> = sqlx::query_as(
        "SELECT id, locale FROM content_entries WHERE id IN (SELECT value FROM json_each(?))",
    )
    .bind(ids_json)
    .fetch_all(&mut *conn)
    .await?;
    let entry_locales: HashMap<i64, String> = locale_rows.into_iter().collect();
    let policy = load_commerce_public_policy_in_conn(conn).await?;
    let media_map = load_active_media_map_in_conn(conn, &media_ids).await?;

    let mut out = HashMap::with_capacity(pairs.len());
    for (eid, mid) in pairs {
        let trimmed = mid.trim();
        if !valid_media_id(trimmed) {
            continue;
        }
        let allow_readable = entry_locales
            .get(eid)
            .is_some_and(|loc| policy.can_expose_product_locale(loc));
        let url = media_url_from_map(&media_map, Some(trimmed), allow_readable, false)
            .unwrap_or_else(|| format!("/media/{trimmed}/file"));
        out.insert((*eid, mid.clone()), url);
    }
    Ok(out)
}

pub(super) async fn resolve_publicly_referenced_media_urls_in_conn(
    conn: &mut SqliteConnection,
    candidate_ids: &[String],
) -> ApiResult<HashMap<String, String>> {
    let media_map = load_active_media_map_in_conn(conn, candidate_ids).await?;
    if media_map.is_empty() {
        return Ok(HashMap::new());
    }
    let mut out = HashMap::with_capacity(media_map.len());
    for (id, media) in &media_map {
        let is_referenced = if media.readable_path.is_some() {
            crate::storage::public_content::media_is_referenced_in_conn(conn, id).await?
        } else {
            false
        };
        out.insert(
            id.clone(),
            resolve_commerce_media_url(media, is_referenced, false),
        );
    }
    Ok(out)
}

pub(super) fn collect_summary_row_media_candidates(
    rows: &[sqlx::sqlite::SqliteRow],
) -> Vec<String> {
    let mut out = Vec::new();
    for r in rows {
        if let Ok(vals) = r.try_get::<String, _>("values_json")
            && let Some(id) = extract_featured_image_id(&vals)
        {
            out.push(id);
        }
        if let Ok(gal) = r.try_get::<String, _>("gallery_json") {
            out.extend(parse_gallery_media_ids(&gal));
        }
        if let Ok(Some(vt)) = r.try_get::<Option<String>, _>("variant_thumb") {
            let trimmed = vt.trim();
            if valid_media_id(trimmed) {
                out.push(trimmed.to_owned());
            }
        }
    }
    out
}

pub(super) fn resolve_summary_thumbnail_id(
    values_json: &str,
    gallery_json: &str,
    variant_thumb: Option<&str>,
    active_ids: &HashSet<String>,
) -> Option<String> {
    let featured = extract_featured_image_id(values_json);
    let gallery = parse_gallery_media_ids(gallery_json);
    merge_product_media_ids(featured.as_deref(), &gallery, active_ids)
        .into_iter()
        .next()
        .or_else(|| {
            variant_thumb
                .map(str::trim)
                .filter(|id| valid_media_id(id) && active_ids.contains(*id))
                .map(str::to_owned)
        })
}

pub(super) struct CategoryCardRow {
    pub id: i64,
    pub name: String,
    pub slug: String,
    pub description: String,
    pub product_count: i64,
    pub active_media_id: Option<String>,
    pub active_media_alt: String,
}

fn map_category_card_row(r: &sqlx::sqlite::SqliteRow) -> ApiResult<CategoryCardRow> {
    Ok(CategoryCardRow {
        id: r.try_get("id")?,
        name: r.try_get("name")?,
        slug: r.try_get("slug")?,
        description: r.try_get("description")?,
        product_count: r.try_get("product_count")?,
        active_media_id: r
            .try_get::<Option<String>, _>("active_media_id")?
            .filter(|s| !s.is_empty()),
        active_media_alt: r.try_get("active_media_alt")?,
    })
}

pub(super) async fn load_product_category_card_rows_in_conn(
    conn: &mut SqliteConnection,
    locale: &str,
    taxonomy: &str,
    manual_ids: Option<&[i64]>,
    parent_only: bool,
    limit: usize,
    hide_empty: bool,
) -> ApiResult<Vec<CategoryCardRow>> {
    let mut qb = sqlx::QueryBuilder::<sqlx::Sqlite>::new(
        "SELECT tt.id, tt.name, tt.slug, COALESCE(tt.description, '') AS description,
                m.id AS active_media_id, COALESCE(m.alt_text, '') AS active_media_alt,
                (SELECT COUNT(*) FROM entry_terms ett JOIN content_entries e ON e.id = ett.entry_id
                  WHERE ett.term_id = tt.id AND e.content_type_key = 'product'
                    AND e.publication_status = 'published' AND e.trashed_at IS NULL
                    AND e.locale = tt.locale) AS product_count
           FROM taxonomy_terms tt
           LEFT JOIN media_assets m
             ON m.id = tt.featured_image_media_id AND m.kind = 'image' AND m.lifecycle_state = 'active'
          WHERE tt.kind = ",
    );
    qb.push_bind(taxonomy)
        .push(" AND tt.locale = ")
        .push_bind(locale);
    if let Some(ids) = manual_ids {
        let ids_json = serde_json::to_string(ids)?;
        qb.push(" AND tt.id IN (SELECT value FROM json_each(")
            .push_bind(ids_json)
            .push("))");
    } else {
        qb.push(" AND (").push_bind(i64::from(parent_only)).push(
            " = 0 OR tt.parent_id IS NULL) ORDER BY product_count DESC, tt.name ASC, tt.id ASC",
        );
    }
    let rows = qb.build().fetch_all(&mut *conn).await?;
    let mut items = Vec::with_capacity(limit.min(rows.len()));
    for r in rows {
        let row = map_category_card_row(&r)?;
        if manual_ids.is_none() && hide_empty && row.product_count <= 0 {
            continue;
        }
        items.push(row);
        if manual_ids.is_none() && items.len() >= limit {
            break;
        }
    }
    Ok(items)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mid(ch: char) -> String {
        std::iter::repeat_n(ch, 64).collect()
    }

    #[test]
    fn merge_respects_featured_first_order_dedup_and_active_filter() {
        let f = mid('f');
        let g = mid('9');
        let a = mid('a');
        let b = mid('b');
        let active: HashSet<String> = [f.clone(), g.clone(), a.clone(), b.clone()]
            .into_iter()
            .collect();

        assert_eq!(
            merge_product_media_ids(Some(&f), &[a.clone(), b.clone()], &active),
            vec![f.clone(), a.clone(), b.clone()]
        );
        assert_eq!(
            merge_product_media_ids(Some(&f), &[a.clone(), f.clone(), b.clone()], &active),
            vec![f.clone(), a.clone(), b.clone()]
        );
        assert_eq!(
            merge_product_media_ids(Some(&f), &[], &active),
            vec![f.clone()]
        );
        assert_eq!(
            merge_product_media_ids(None, &[a.clone(), b.clone()], &active),
            vec![a.clone(), b.clone()]
        );
        assert_eq!(
            merge_product_media_ids(Some(&g), &[a.clone(), b.clone()], &active),
            vec![g.clone(), a.clone(), b.clone()]
        );

        let without_f: HashSet<String> = [a.clone(), b.clone()].into_iter().collect();
        assert_eq!(
            merge_product_media_ids(Some(&f), &[a.clone(), b.clone()], &without_f),
            vec![a.clone(), b.clone()]
        );
        let without_a: HashSet<String> = [f.clone(), b.clone()].into_iter().collect();
        assert_eq!(
            merge_product_media_ids(Some(&f), &[a, b.clone()], &without_a),
            vec![f, b]
        );
        assert!(merge_product_media_ids(None, &[], &active).is_empty());
    }
}
