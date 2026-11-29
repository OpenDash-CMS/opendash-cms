//! Bounded indexed media provenance for the Admin details drawer.
use crate::error::ApiResult;
use serde::Serialize;
use sqlx::SqlitePool;
#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct MediaPinView {
    pub source_kind: String,
    pub entity_id: String,
    pub label: String,
    pub admin_hash: String,
}
pub async fn media_pin_views(db: &SqlitePool, id: &str) -> ApiResult<Vec<MediaPinView>> {
    let mut pins: Vec<MediaPinView> = sqlx::query_as("SELECT DISTINCT 'entry' AS source_kind, CAST(e.id AS TEXT) AS entity_id, e.title AS label, CASE e.content_type_key WHEN 'post' THEN '#/posts/' WHEN 'page' THEN '#/pages/' ELSE '#/cpt/' || e.content_type_key || '/' END || e.id || '/edit' AS admin_hash FROM entry_builder_media_refs r JOIN content_entries e ON e.id = r.entry_id WHERE r.media_id = ? LIMIT 50").bind(id).fetch_all(db).await?;
    let more: Vec<MediaPinView> = sqlx::query_as("SELECT DISTINCT 'entry_seo' AS source_kind, CAST(e.id AS TEXT) AS entity_id, e.title AS label, CASE e.content_type_key WHEN 'post' THEN '#/posts/' WHEN 'page' THEN '#/pages/' ELSE '#/cpt/' || e.content_type_key || '/' END || e.id || '/edit' AS admin_hash FROM seo_public_media_refs r JOIN content_entries e ON e.id = r.source_id WHERE r.source_kind = 'entry_seo' AND r.media_id = ? LIMIT 50").bind(id).fetch_all(db).await?;
    pins.extend(more);
    for (sql, kind, hash) in [
        (
            "SELECT CAST(override_id AS TEXT) FROM template_override_media_refs WHERE media_id = ? LIMIT 50",
            "template",
            "#/studio/templates",
        ),
        (
            "SELECT option_key FROM site_global_option_media_refs WHERE media_id = ? LIMIT 50",
            "site_option",
            "#/studio/options",
        ),
        (
            "SELECT option_key FROM theme_option_media_refs WHERE media_id = ? LIMIT 50",
            "theme_option",
            "#/studio/options",
        ),
        (
            "SELECT locale FROM site_home_seo WHERE og_image_id = ? LIMIT 50",
            "home_seo",
            "#/settings/seo",
        ),
        (
            "SELECT CAST(id AS TEXT) FROM taxonomy_terms WHERE featured_image_media_id = ? UNION SELECT CAST(source_id AS TEXT) FROM seo_public_media_refs WHERE source_kind = 'term_seo' AND media_id = ? LIMIT 50",
            "term",
            "#/content-structure/taxonomies",
        ),
    ] {
        let mut query = sqlx::QueryBuilder::<sqlx::Sqlite>::new(sql);
        // Every statement above is a fixed literal. QueryBuilder owns binding values.
        let ids: Vec<String> = if kind == "term" {
            query
                .build_query_scalar()
                .bind(id)
                .bind(id)
                .fetch_all(db)
                .await?
        } else {
            query.build_query_scalar().bind(id).fetch_all(db).await?
        };
        for entity_id in ids {
            pins.push(MediaPinView {
                source_kind: kind.into(),
                label: entity_id.clone(),
                entity_id,
                admin_hash: hash.into(),
            });
        }
    }
    pins.truncate(50);
    Ok(pins)
}
