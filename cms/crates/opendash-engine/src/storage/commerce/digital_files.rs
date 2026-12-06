use opendash_core::commerce::{
    ExternalDigitalFileInput, MAX_DIGITAL_FILE_BYTES, MAX_SITE_DIGITAL_BLOB_BYTES,
    sanitize_digital_filename,
};
use serde::Serialize;
use sha2::{Digest, Sha256};
use sqlx::{Row, SqliteConnection, SqlitePool};

use crate::{
    auth::SessionContext,
    error::{ApiError, ApiResult},
};

#[derive(Debug, Clone, Serialize)]
pub struct DigitalFileDto {
    pub id: i64,
    pub entry_id: i64,
    pub variant_id: Option<i64>,
    pub title: String,
    pub delivery_kind: String,
    pub filename: String,
    pub mime_type: String,
    pub byte_size: i64,
    pub sha256_hex: Option<String>,
    pub external_url: Option<String>,
    pub max_downloads: Option<i64>,
    pub expires_days: Option<i64>,
    pub position: i64,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct DigitalFilesListResponse {
    pub items: Vec<DigitalFileDto>,
    pub total_blob_bytes: i64,
    pub max_site_blob_bytes: i64,
}

#[derive(Debug, Clone)]
pub struct UploadDigitalBlobInput {
    pub variant_id: Option<i64>,
    pub title: String,
    pub filename: String,
    pub mime_type: String,
    pub max_downloads: Option<i64>,
    pub expires_days: Option<i64>,
    pub payload: Vec<u8>,
}

fn sha256_hex_bytes(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(digest.len() * 2);
    for b in digest {
        let _ = write!(out, "{b:02x}");
    }
    out
}

fn map_digital_file_row(r: &sqlx::sqlite::SqliteRow) -> ApiResult<DigitalFileDto> {
    Ok(DigitalFileDto {
        id: r.try_get("id")?,
        entry_id: r.try_get("entry_id")?,
        variant_id: r.try_get("variant_id")?,
        title: r.try_get("title")?,
        delivery_kind: r.try_get("delivery_kind")?,
        filename: r.try_get("filename")?,
        mime_type: r.try_get("mime_type")?,
        byte_size: r.try_get("byte_size")?,
        sha256_hex: r.try_get("sha256_hex")?,
        external_url: r.try_get("external_url")?,
        max_downloads: r.try_get("max_downloads")?,
        expires_days: r.try_get("expires_days")?,
        position: r.try_get("position")?,
        created_at: r.try_get("created_at")?,
    })
}

async fn ensure_product_and_optional_variant(
    conn: &mut SqliteConnection,
    entry_id: i64,
    variant_id: Option<i64>,
) -> ApiResult<()> {
    let entry_row: Option<(String, Option<String>)> =
        sqlx::query_as("SELECT content_type_key, trashed_at FROM content_entries WHERE id = ?")
            .bind(entry_id)
            .fetch_optional(&mut *conn)
            .await?;
    let Some((ct_key, trashed_at)) = entry_row else {
        return Err(ApiError::not_found("Không tìm thấy sản phẩm."));
    };
    if ct_key != "product" {
        return Err(ApiError::bad_request(
            "Chỉ áp dụng tệp số cho CPT 'product'.",
        ));
    }
    if trashed_at.is_some() {
        return Err(ApiError::conflict(
            "entry_trashed: Sản phẩm đang trong Thùng rác.",
        ));
    }
    if let Some(vid) = variant_id {
        let owns: Option<i64> =
            sqlx::query_scalar("SELECT 1 FROM commerce_variants WHERE id = ? AND entry_id = ?")
                .bind(vid)
                .bind(entry_id)
                .fetch_optional(&mut *conn)
                .await?;
        if owns.is_none() {
            return Err(ApiError::unprocessable(
                "Biến thể không thuộc sản phẩm này.",
            ));
        }
    }
    Ok(())
}

pub async fn list_product_digital_files(
    db: &SqlitePool,
    entry_id: i64,
) -> ApiResult<DigitalFilesListResponse> {
    let exists: Option<String> =
        sqlx::query_scalar("SELECT content_type_key FROM content_entries WHERE id = ?")
            .bind(entry_id)
            .fetch_optional(db)
            .await?;
    if exists.as_deref() != Some("product") {
        return Err(ApiError::not_found("Không tìm thấy sản phẩm."));
    }
    let rows = sqlx::query(
        "SELECT id, entry_id, variant_id, title, delivery_kind, filename, mime_type, byte_size,
                sha256_hex, external_url, max_downloads, expires_days, position, created_at
           FROM commerce_digital_files WHERE entry_id = ? ORDER BY position ASC, id ASC",
    )
    .bind(entry_id)
    .fetch_all(db)
    .await?;
    let mut items = Vec::with_capacity(rows.len());
    for r in rows {
        items.push(map_digital_file_row(&r)?);
    }
    let total_blob_bytes: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(byte_size), 0) FROM commerce_digital_files WHERE delivery_kind = 'inline_blob'",
    )
    .fetch_one(db)
    .await?;
    Ok(DigitalFilesListResponse {
        items,
        total_blob_bytes,
        max_site_blob_bytes: MAX_SITE_DIGITAL_BLOB_BYTES,
    })
}

pub async fn upload_digital_blob(
    db: &SqlitePool,
    actor: &SessionContext,
    entry_id: i64,
    input: UploadDigitalBlobInput,
) -> ApiResult<DigitalFileDto> {
    if input.payload.is_empty() || input.payload.len() > MAX_DIGITAL_FILE_BYTES {
        return Err(ApiError::bad_request(
            "Tệp số trống hoặc vượt quá giới hạn 8 MiB.",
        ));
    }
    let title = input.title.trim().to_owned();
    if title.is_empty() || title.chars().count() > 160 {
        return Err(ApiError::unprocessable(
            "Tiêu đề tệp số phải từ 1..=160 ký tự.",
        ));
    }
    if input
        .max_downloads
        .is_some_and(|v| !(1..=1000).contains(&v))
    {
        return Err(ApiError::unprocessable(
            "Giới hạn lượt tải phải trong khoảng 1..=1000.",
        ));
    }
    if input.expires_days.is_some_and(|v| !(1..=3650).contains(&v)) {
        return Err(ApiError::unprocessable(
            "Thời hạn tải phải trong khoảng 1..=3650 ngày.",
        ));
    }
    let filename = sanitize_digital_filename(&input.filename);
    let raw_mime = input
        .mime_type
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    let mime_type = if raw_mime.is_empty() || raw_mime.len() > 120 || !raw_mime.contains('/') {
        "application/octet-stream".to_owned()
    } else {
        raw_mime
    };
    let digest_hex = sha256_hex_bytes(&input.payload);
    let byte_size = input.payload.len() as i64;

    let mut tx = crate::storage::taxonomy::begin_admin_write(db, actor, false).await?;
    ensure_product_and_optional_variant(&mut tx, entry_id, input.variant_id).await?;
    let current_site_bytes: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(byte_size), 0) FROM commerce_digital_files WHERE delivery_kind = 'inline_blob'",
    )
    .fetch_one(&mut *tx)
    .await?;
    if current_site_bytes.saturating_add(byte_size) > MAX_SITE_DIGITAL_BLOB_BYTES {
        return Err(ApiError::unprocessable(
            "digital_quota_exceeded: Tổng dung lượng tệp số của site đã đạt trần 256 MiB.",
        ));
    }
    let next_pos: i64 = sqlx::query_scalar(
        "SELECT COALESCE(MAX(position) + 1, 0) FROM commerce_digital_files WHERE entry_id = ?",
    )
    .bind(entry_id)
    .fetch_one(&mut *tx)
    .await?;
    let file_id = sqlx::query(
        "INSERT INTO commerce_digital_files
         (entry_id, variant_id, title, delivery_kind, filename, mime_type, byte_size, sha256_hex, external_url, max_downloads, expires_days, position)
         VALUES (?, ?, ?, 'inline_blob', ?, ?, ?, ?, NULL, ?, ?, ?)",
    )
    .bind(entry_id)
    .bind(input.variant_id)
    .bind(&title)
    .bind(&filename)
    .bind(&mime_type)
    .bind(byte_size)
    .bind(&digest_hex)
    .bind(input.max_downloads)
    .bind(input.expires_days)
    .bind(next_pos)
    .execute(&mut *tx)
    .await?
    .last_insert_rowid();

    sqlx::query("INSERT INTO commerce_digital_blobs (file_id, payload) VALUES (?, ?)")
        .bind(file_id)
        .bind(&input.payload)
        .execute(&mut *tx)
        .await?;

    let row = sqlx::query(
        "SELECT id, entry_id, variant_id, title, delivery_kind, filename, mime_type, byte_size,
                sha256_hex, external_url, max_downloads, expires_days, position, created_at
           FROM commerce_digital_files WHERE id = ?",
    )
    .bind(file_id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    map_digital_file_row(&row)
}

pub async fn create_external_digital_file(
    db: &SqlitePool,
    actor: &SessionContext,
    entry_id: i64,
    mut input: ExternalDigitalFileInput,
) -> ApiResult<DigitalFileDto> {
    input
        .normalize_and_validate()
        .map_err(ApiError::unprocessable)?;
    let filename = input.filename.as_deref().unwrap_or("download.bin");
    let mut tx = crate::storage::taxonomy::begin_admin_write(db, actor, false).await?;
    ensure_product_and_optional_variant(&mut tx, entry_id, input.variant_id).await?;
    let next_pos: i64 = sqlx::query_scalar(
        "SELECT COALESCE(MAX(position) + 1, 0) FROM commerce_digital_files WHERE entry_id = ?",
    )
    .bind(entry_id)
    .fetch_one(&mut *tx)
    .await?;
    let file_id = sqlx::query(
        "INSERT INTO commerce_digital_files
         (entry_id, variant_id, title, delivery_kind, filename, mime_type, byte_size, sha256_hex, external_url, max_downloads, expires_days, position)
         VALUES (?, ?, ?, 'external_url', ?, 'application/octet-stream', 0, NULL, ?, ?, ?, ?)",
    )
    .bind(entry_id)
    .bind(input.variant_id)
    .bind(&input.title)
    .bind(filename)
    .bind(&input.external_url)
    .bind(input.max_downloads)
    .bind(input.expires_days)
    .bind(next_pos)
    .execute(&mut *tx)
    .await?
    .last_insert_rowid();
    let row = sqlx::query(
        "SELECT id, entry_id, variant_id, title, delivery_kind, filename, mime_type, byte_size,
                sha256_hex, external_url, max_downloads, expires_days, position, created_at
           FROM commerce_digital_files WHERE id = ?",
    )
    .bind(file_id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    map_digital_file_row(&row)
}

pub async fn delete_digital_file(
    db: &SqlitePool,
    actor: &SessionContext,
    file_id: i64,
) -> ApiResult<()> {
    let mut tx = crate::storage::taxonomy::begin_admin_write(db, actor, false).await?;
    let deleted = sqlx::query("DELETE FROM commerce_digital_files WHERE id = ?")
        .bind(file_id)
        .execute(&mut *tx)
        .await?;
    if deleted.rows_affected() == 0 {
        return Err(ApiError::not_found("Không tìm thấy tệp sản phẩm số."));
    }
    tx.commit().await?;
    Ok(())
}
