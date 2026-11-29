//! Metadata edits use an independent CAS counter, preserving encoded variants.
use super::{MediaAsset, find};
use crate::error::{ApiError, ApiResult};
use sqlx::{QueryBuilder, Sqlite, SqlitePool};

pub async fn update_metadata(
    db: &SqlitePool,
    id: &str,
    expected: i64,
    title: Option<&str>,
    alt: Option<&str>,
) -> ApiResult<MediaAsset> {
    let result = sqlx::query("UPDATE media_assets SET title = COALESCE(?, title), alt_text = COALESCE(?, alt_text), metadata_version = metadata_version + 1 WHERE id = ? AND metadata_version = ? AND lifecycle_state = 'active'")
        .bind(title).bind(alt).bind(id).bind(expected).execute(db).await?;
    if result.rows_affected() != 1 {
        return Err(ApiError::precondition_failed(
            "Media metadata changed; reload before saving.",
        ));
    }
    find(db, id)
        .await?
        .ok_or_else(|| ApiError::not_found("Media not found."))
}

pub async fn search(
    db: &SqlitePool,
    kind: Option<&str>,
    q: &str,
    sort: &str,
    limit: i64,
    offset: i64,
) -> ApiResult<(Vec<MediaAsset>, i64)> {
    let order = match sort {
        "oldest" => "created_at ASC, id ASC",
        "largest" => "byte_size DESC, id ASC",
        "name" => "filename COLLATE NOCASE ASC, id ASC",
        _ => "created_at DESC, id DESC",
    };
    let mut tx = db.begin().await?;
    let total: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM media_assets WHERE lifecycle_state = 'active' AND (? IS NULL OR kind = ?) AND (? = '' OR instr(lower(filename || ' ' || title || ' ' || alt_text), lower(?)) > 0)").bind(kind).bind(kind).bind(q).bind(q).fetch_one(&mut *tx).await?;
    let mut query: QueryBuilder<Sqlite> = QueryBuilder::new(
        "SELECT id, COALESCE(content_sha256, id) AS content_sha256, kind, filename, title, alt_text, metadata_version, mime_type, extension, byte_size, width, height, thumb_width, thumb_height, duration_ms, video_codec, audio_codec, lifecycle_state, generation, version, variants_ready_version, created_at, COALESCE(updated_at, created_at) AS updated_at FROM media_assets WHERE lifecycle_state = 'active'",
    );
    if let Some(kind) = kind {
        query.push(" AND kind = ").push_bind(kind);
    }
    if !q.is_empty() {
        query
            .push(" AND instr(lower(filename || ' ' || title || ' ' || alt_text), lower(")
            .push_bind(q)
            .push(")) > 0");
    }
    query
        .push(" ORDER BY ")
        .push(order)
        .push(" LIMIT ")
        .push_bind(limit)
        .push(" OFFSET ")
        .push_bind(offset);
    let items = query
        .build_query_as::<MediaAsset>()
        .fetch_all(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok((items, total))
}
