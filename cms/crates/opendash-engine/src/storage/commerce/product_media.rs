use std::collections::HashSet;

use serde_json::Value;
use sqlx::{Row, SqliteConnection};

use crate::{error::ApiResult, storage::media::valid_media_id};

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
    let mut dedup_seen = HashSet::new();
    let mut unique = Vec::new();
    for raw in candidate_ids {
        let id = raw.trim();
        if valid_media_id(id) && dedup_seen.insert(id.to_owned()) {
            unique.push(id.to_owned());
        }
    }
    if unique.is_empty() {
        return Ok(HashSet::new());
    }

    let mut active = HashSet::with_capacity(unique.len());
    for chunk in unique.chunks(500) {
        let ids_json = serde_json::to_string(chunk)?;
        let found: Vec<String> = sqlx::query_scalar(
            "SELECT id FROM media_assets WHERE lifecycle_state = 'active' AND id IN (SELECT value FROM json_each(?))",
        )
        .bind(ids_json)
        .fetch_all(&mut *conn)
        .await?;
        active.extend(found);
    }
    Ok(active)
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

pub(super) fn resolve_summary_thumbnail_url(
    values_json: &str,
    gallery_json: &str,
    variant_thumb: Option<&str>,
    active_ids: &HashSet<String>,
) -> Option<String> {
    let id = resolve_summary_thumbnail_id(values_json, gallery_json, variant_thumb, active_ids);
    super::media_url_for_id(id.as_deref())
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
