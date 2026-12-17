use opendash_core::{contact::FormSchema, id::valid_kebab_segment_with_limit};
use sqlx::{SqliteConnection, SqlitePool};

use super::ContactFormRecord;
use crate::error::{ApiError, ApiResult};

#[derive(Debug, sqlx::FromRow)]
struct ContactFormRow {
    id: i64,
    slug: String,
    title: String,
    status: String,
    schema_json: String,
    version: i64,
    created_at: String,
    updated_at: String,
}

impl TryFrom<ContactFormRow> for ContactFormRecord {
    type Error = ApiError;
    fn try_from(row: ContactFormRow) -> Result<Self, Self::Error> {
        let schema: FormSchema = serde_json::from_str(&row.schema_json)
            .map_err(|e| ApiError::internal(format!("Schema form lỗi trong DB: {e}")))?;
        Ok(Self {
            id: row.id,
            slug: row.slug,
            title: row.title,
            status: row.status,
            schema,
            version: row.version,
            created_at: row.created_at,
            updated_at: row.updated_at,
        })
    }
}

pub async fn list_forms(db: &SqlitePool) -> ApiResult<Vec<ContactFormRecord>> {
    let rows: Vec<ContactFormRow> = sqlx::query_as(
        "SELECT id, slug, title, status, schema_json, version, created_at, updated_at
           FROM contact_forms
          ORDER BY id ASC",
    )
    .fetch_all(db)
    .await?;
    rows.into_iter().map(ContactFormRecord::try_from).collect()
}

pub async fn get_form_in_conn(
    conn: &mut SqliteConnection,
    id: i64,
) -> ApiResult<Option<ContactFormRecord>> {
    let row: Option<ContactFormRow> = sqlx::query_as(
        "SELECT id, slug, title, status, schema_json, version, created_at, updated_at
           FROM contact_forms
          WHERE id = ?1",
    )
    .bind(id)
    .fetch_optional(&mut *conn)
    .await?;
    row.map(ContactFormRecord::try_from).transpose()
}

pub async fn get_form_by_slug_in_conn(
    conn: &mut SqliteConnection,
    slug: &str,
) -> ApiResult<Option<ContactFormRecord>> {
    let trimmed = slug.trim();
    if !valid_kebab_segment_with_limit(trimmed, 64) {
        return Ok(None);
    }
    let row: Option<ContactFormRow> = sqlx::query_as(
        "SELECT id, slug, title, status, schema_json, version, created_at, updated_at
           FROM contact_forms
          WHERE slug = ?1",
    )
    .bind(trimmed)
    .fetch_optional(&mut *conn)
    .await?;
    row.map(ContactFormRecord::try_from).transpose()
}

pub async fn get_form(db: &SqlitePool, id: i64) -> ApiResult<ContactFormRecord> {
    let mut conn = db.acquire().await?;
    get_form_in_conn(&mut conn, id)
        .await?
        .ok_or_else(|| ApiError::not_found("Không tìm thấy form liên hệ."))
}
