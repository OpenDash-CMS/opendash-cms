//! Site-owned private Pattern CPT and read-only active-theme Pattern Library.
//! Pattern AST uses the generic entry Builder storage and content_entries CAS.

mod theme_library;
pub use theme_library::*;

use opendash_core::{
    backup::PortableRuntimeConfigV1,
    builder::{BuilderContextTarget, BuilderDocument},
    id::valid_kebab_segment_with_limit,
    revisions::RevisionSource,
};
use serde::{Deserialize, Serialize};
use sqlx::{Sqlite, SqlitePool, Transaction};

use crate::{
    auth::{Role, SessionContext},
    cache::SiteCacheEpoch,
    error::{ApiError, ApiResult},
    storage::{
        builder as builder_storage, entries, fields, page,
        revisions::{
            RevisionActor, capture_baseline_if_missing_in_tx, capture_entry_revision_in_tx,
        },
        settings,
    },
};

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PatternInput {
    pub title: String,
    pub slug: String,
    #[serde(default)]
    pub document: Option<BuilderDocument>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PatternUpdateInput {
    pub title: String,
    pub slug: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ReferencingEntry {
    pub id: i64,
    pub type_key: String,
    pub title: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct PatternRecord {
    pub id: i64,
    pub title: String,
    pub slug: String,
    pub version: i64,
    pub referencing_count: i64,
    pub created_at: String,
    pub updated_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub referencing_entries: Option<Vec<ReferencingEntry>>,
}

type PatternRow = (i64, String, String, i64, i64, String, String);

fn decode(row: PatternRow) -> PatternRecord {
    PatternRecord {
        id: row.0,
        title: row.1,
        slug: row.2,
        version: row.3,
        referencing_count: row.4,
        created_at: row.5,
        updated_at: row.6,
        referencing_entries: None,
    }
}

fn validate_title_and_slug(title: &str, slug: &str) -> ApiResult<()> {
    if title.trim().is_empty() || title.chars().count() > 200 || title.chars().any(char::is_control)
    {
        return Err(ApiError::bad_request(
            "Tiêu đề Pattern không hợp lệ (1–200 ký tự).",
        ));
    }
    if !valid_kebab_segment_with_limit(slug, 64) {
        return Err(ApiError::bad_request("Slug Pattern không hợp lệ."));
    }
    Ok(())
}

async fn reserve_writer(tx: &mut Transaction<'_, Sqlite>) -> ApiResult<()> {
    sqlx::query("UPDATE bootstrap SET initialized=initialized WHERE id=1")
        .execute(&mut **tx)
        .await?;
    Ok(())
}

async fn get_in_tx(tx: &mut Transaction<'_, Sqlite>, id: i64) -> ApiResult<PatternRecord> {
    if id <= 0 {
        return Err(ApiError::bad_request("Pattern ID phải dương."));
    }
    let row: Option<PatternRow> = sqlx::query_as(
        "SELECT e.id,e.title,e.slug,e.version,
                (SELECT COUNT(*) FROM entry_pattern_refs r WHERE r.target_pattern_id=e.id),
                e.created_at,e.updated_at
           FROM content_entries e
          WHERE e.id=? AND e.content_type_key='pattern' AND e.publication_status='draft'",
    )
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?;
    row.map(decode)
        .ok_or_else(|| ApiError::not_found("Pattern không tồn tại."))
}

pub async fn list(db: &SqlitePool) -> ApiResult<Vec<PatternRecord>> {
    let rows: Vec<PatternRow> = sqlx::query_as(
        "SELECT e.id,e.title,e.slug,e.version,
                (SELECT COUNT(*) FROM entry_pattern_refs r WHERE r.target_pattern_id=e.id),
                e.created_at,e.updated_at
           FROM content_entries e
          WHERE e.content_type_key='pattern' AND e.publication_status='draft'
          ORDER BY e.id DESC",
    )
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(decode).collect())
}

async fn query_referencing_entries_in_tx(
    tx: &mut Transaction<'_, Sqlite>,
    id: i64,
) -> ApiResult<Vec<ReferencingEntry>> {
    let rows: Vec<(i64, String, String)> = sqlx::query_as(
        "SELECT e.id,e.content_type_key,e.title
           FROM entry_pattern_refs r
           JOIN content_entries e ON e.id=r.source_entry_id
          WHERE r.target_pattern_id=?
          ORDER BY e.id ASC LIMIT 50",
    )
    .bind(id)
    .fetch_all(&mut **tx)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, type_key, title)| ReferencingEntry {
            id,
            type_key,
            title,
        })
        .collect())
}

async fn pattern_slug_exists_in_tx(
    tx: &mut Transaction<'_, Sqlite>,
    slug: &str,
) -> ApiResult<bool> {
    let found: Option<i64> = sqlx::query_scalar(
        "SELECT 1 FROM content_entries WHERE content_type_key='pattern' AND slug=? LIMIT 1",
    )
    .bind(slug)
    .fetch_optional(&mut **tx)
    .await?;
    Ok(found.is_some())
}

async fn next_available_pattern_slug_in_tx(
    tx: &mut Transaction<'_, Sqlite>,
    base_slug: &str,
) -> ApiResult<String> {
    if !pattern_slug_exists_in_tx(tx, base_slug).await? {
        return Ok(base_slug.to_owned());
    }
    for suffix in 2..=99 {
        let tag = format!("-{suffix}");
        let trimmed: String = base_slug
            .chars()
            .take(64_usize.saturating_sub(tag.len()))
            .collect();
        let prefix = trimmed.trim_end_matches('-');
        if prefix.is_empty() {
            break;
        }
        let candidate = format!("{prefix}{tag}");
        if !pattern_slug_exists_in_tx(tx, &candidate).await? {
            return Ok(candidate);
        }
    }
    Err(ApiError::conflict("Slug Pattern đã tồn tại."))
}

async fn insert_pattern_row_in_tx(
    tx: &mut Transaction<'_, Sqlite>,
    default_locale: &str,
    slug: &str,
    title: &str,
    actor: Option<&SessionContext>,
    document: Option<&BuilderDocument>,
) -> ApiResult<PatternRecord> {
    let group_id = settings::generate_translation_group_id("eg");
    let result = sqlx::query(
        "INSERT INTO content_entries
            (content_type_key,locale,translation_group_id,slug,title,values_json,publication_status,content_mode,author_user_id,created_at,updated_at)
         VALUES('pattern', ?, ?, ?, ?, '{}', 'draft', 'builder', ?, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))",
    )
    .bind(default_locale)
    .bind(&group_id)
    .bind(slug)
    .bind(title)
    .bind(actor.map(|a| a.user.id))
    .execute(&mut **tx)
    .await;
    let id = match result {
        Err(sqlx::Error::Database(e)) if e.is_unique_violation() => {
            return Err(ApiError::conflict("Slug Pattern đã tồn tại."));
        }
        other => other?.last_insert_rowid(),
    };
    let doc_json = serde_json::to_string(document.unwrap_or(&BuilderDocument::empty()))?;
    sqlx::query(
        "INSERT INTO entry_builder_documents(entry_id,document_json,updated_at)
         VALUES(?,?,strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))",
    )
    .bind(id)
    .bind(doc_json)
    .execute(&mut **tx)
    .await?;
    if let Some(doc) = document {
        builder_storage::replace_entry_builder_refs(tx, id, Some(doc)).await?;
    }
    let rev_actor = actor
        .map(RevisionActor::User)
        .unwrap_or(RevisionActor::System);
    capture_entry_revision_in_tx(&mut **tx, id, RevisionSource::PatternSave, None, rev_actor)
        .await?;
    let mut created = get_in_tx(tx, id).await?;
    created.referencing_entries = Some(Vec::new());
    Ok(created)
}

pub async fn get(db: &SqlitePool, id: i64) -> ApiResult<PatternRecord> {
    let mut tx = db.begin().await?;
    let mut record = get_in_tx(&mut tx, id).await?;
    record.referencing_entries = Some(query_referencing_entries_in_tx(&mut tx, id).await?);
    tx.commit().await?;
    Ok(record)
}

pub async fn create(db: &SqlitePool, input: &PatternInput) -> ApiResult<PatternRecord> {
    create_for_actor(db, input, None).await
}

pub async fn create_for_actor(
    db: &SqlitePool,
    input: &PatternInput,
    actor: Option<&SessionContext>,
) -> ApiResult<PatternRecord> {
    create_for_actor_with_html_policy(db, input, actor, &PortableRuntimeConfigV1::default(), false)
        .await
}

pub async fn create_for_actor_with_html_policy(
    db: &SqlitePool,
    input: &PatternInput,
    actor: Option<&SessionContext>,
    cfg: &PortableRuntimeConfigV1,
    safe_mode: bool,
) -> ApiResult<PatternRecord> {
    if let Some(a) = actor
        && !matches!(a.user.role, Role::Admin)
    {
        return Err(ApiError::forbidden("Pattern Builder requires Admin."));
    }
    validate_title_and_slug(&input.title, &input.slug)?;
    let mut tx = db.begin().await?;
    reserve_writer(&mut tx).await?;
    let default_locale = settings::get_default_locale_code_in_conn(&mut tx).await?;
    let normalized_doc = match input.document.as_ref() {
        Some(raw_doc) => {
            let role = actor.map(|a| a.user.role).unwrap_or(Role::Admin);
            let allow =
                entries::resolve_caller_unfiltered_html_in_conn(&mut tx, cfg, safe_mode, role)
                    .await;
            let mut clean_doc = raw_doc.clone();
            entries::sanitize_disallowed_builder_doc(&mut clean_doc, None, allow);
            let catalog = page::load_unified_block_catalog_in_conn(&mut tx).await?;
            clean_doc
                .validate_for_save_with_html_policy(
                    &catalog,
                    &BuilderContextTarget::Pattern,
                    None,
                    allow,
                )
                .map_err(|err| ApiError::bad_request(err.to_string()))?;
            if builder_storage::has_nested_pattern_or_list_with_schemas(&clean_doc, &catalog) {
                return Err(ApiError::bad_request(
                    "Pattern cannot contain PatternRef or ContentList (depth = 1).",
                ));
            }
            let normalized = builder_storage::strip_document_default_props(&clean_doc, &catalog);
            fields::validate_document_block_refs_in_conn(
                &mut tx,
                &normalized,
                None,
                &catalog,
                Some(&default_locale),
                Some(&[]),
            )
            .await?;
            Some(normalized)
        }
        None => None,
    };
    let created = insert_pattern_row_in_tx(
        &mut tx,
        &default_locale,
        &input.slug,
        &input.title,
        actor,
        normalized_doc.as_ref(),
    )
    .await?;
    tx.commit().await?;
    SiteCacheEpoch::global().bump();
    Ok(created)
}

pub async fn duplicate_for_actor(
    db: &SqlitePool,
    id: i64,
    actor: Option<&SessionContext>,
) -> ApiResult<PatternRecord> {
    if let Some(a) = actor
        && !matches!(a.user.role, Role::Admin)
    {
        return Err(ApiError::forbidden("Pattern Builder requires Admin."));
    }
    if id <= 0 {
        return Err(ApiError::bad_request("Pattern ID phải dương."));
    }
    let mut tx = db.begin().await?;
    reserve_writer(&mut tx).await?;
    let source: Option<(String, String, Option<String>)> = sqlx::query_as(
        "SELECT e.title,e.slug,d.document_json
           FROM content_entries e
           LEFT JOIN entry_builder_documents d ON d.entry_id=e.id
          WHERE e.id=? AND e.content_type_key='pattern' AND e.publication_status='draft'",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    let (source_title, source_slug, raw_doc) =
        source.ok_or_else(|| ApiError::not_found("Pattern không tồn tại."))?;
    let mut doc = match raw_doc.filter(|raw| !raw.trim().is_empty()) {
        Some(raw) => BuilderDocument::from_json(raw.as_bytes())
            .map_err(|_| ApiError::internal("Dữ liệu block không hợp lệ."))?,
        None => BuilderDocument::empty(),
    };
    let schemas = crate::storage::page::load_unified_block_catalog_in_conn(&mut *tx).await?;
    opendash_core::block_schema::normalize_document_with_catalog(&mut doc, &schemas);
    let default_locale = settings::get_default_locale_code_in_conn(&mut tx).await?;
    let copy_title = format!(
        "{} (Copy)",
        source_title
            .chars()
            .take(193)
            .collect::<String>()
            .trim_end()
    );
    let raw_prefix: String = source_slug.chars().take(54).collect();
    let prefix = raw_prefix.trim_end_matches('-');
    let base_slug = if prefix.is_empty() {
        "pattern-copy".to_owned()
    } else {
        format!("{prefix}-copy")
    };
    let copy_slug = next_available_pattern_slug_in_tx(&mut tx, &base_slug).await?;
    let created = insert_pattern_row_in_tx(
        &mut tx,
        &default_locale,
        &copy_slug,
        &copy_title,
        actor,
        Some(&doc),
    )
    .await?;
    tx.commit().await?;
    SiteCacheEpoch::global().bump();
    Ok(created)
}

pub async fn update(
    db: &SqlitePool,
    id: i64,
    version: i64,
    input: &PatternUpdateInput,
) -> ApiResult<PatternRecord> {
    update_for_actor(db, id, version, input, None).await
}

pub async fn update_for_actor(
    db: &SqlitePool,
    id: i64,
    version: i64,
    input: &PatternUpdateInput,
    actor: Option<&SessionContext>,
) -> ApiResult<PatternRecord> {
    validate_title_and_slug(&input.title, &input.slug)?;
    let mut tx = db.begin().await?;
    reserve_writer(&mut tx).await?;
    let existing = get_in_tx(&mut tx, id).await?;
    if existing.version != version {
        return Err(ApiError::precondition_failed(
            "Pattern đã thay đổi; nháp chưa lưu.",
        ));
    }
    capture_baseline_if_missing_in_tx(&mut *tx, id).await?;
    let result = sqlx::query(
        "UPDATE content_entries
            SET title=?,slug=?,version=version+1,updated_at=strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
          WHERE id=? AND content_type_key='pattern'
            AND publication_status='draft' AND version=?",
    )
    .bind(&input.title)
    .bind(&input.slug)
    .bind(id)
    .bind(version)
    .execute(&mut *tx)
    .await;
    let updated = match result {
        Err(sqlx::Error::Database(e)) if e.is_unique_violation() => {
            return Err(ApiError::conflict("Slug Pattern đã tồn tại."));
        }
        other => other?,
    };
    if updated.rows_affected() != 1 {
        return Err(ApiError::precondition_failed("Pattern đã thay đổi."));
    }
    let rev_actor = actor
        .map(RevisionActor::User)
        .unwrap_or(RevisionActor::System);
    capture_entry_revision_in_tx(&mut *tx, id, RevisionSource::PatternSave, None, rev_actor)
        .await?;
    let mut record = get_in_tx(&mut tx, id).await?;
    record.referencing_entries = Some(query_referencing_entries_in_tx(&mut tx, id).await?);
    tx.commit().await?;
    SiteCacheEpoch::global().bump();
    Ok(record)
}

#[derive(Debug)]
pub enum DeleteOutcome {
    Deleted,
    Referenced {
        referencing_count: i64,
        referencing_entries: Vec<ReferencingEntry>,
    },
}

pub async fn delete(
    db: &SqlitePool,
    id: i64,
    version: i64,
    force: bool,
) -> ApiResult<DeleteOutcome> {
    let mut tx = db.begin().await?;
    reserve_writer(&mut tx).await?;
    let existing = get_in_tx(&mut tx, id).await?;
    if existing.version != version {
        return Err(ApiError::precondition_failed(
            "Pattern đã thay đổi; tải lại trước khi xóa.",
        ));
    }
    if existing.referencing_count > 0 && !force {
        let referencing_entries = query_referencing_entries_in_tx(&mut tx, id).await?;
        return Ok(DeleteOutcome::Referenced {
            referencing_count: existing.referencing_count,
            referencing_entries,
        });
    }
    let affected = sqlx::query(
        "DELETE FROM content_entries
          WHERE id=? AND content_type_key='pattern'
            AND publication_status='draft' AND version=?",
    )
    .bind(id)
    .bind(version)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if affected != 1 {
        return Err(ApiError::precondition_failed("Pattern đã thay đổi."));
    }
    // Builder AST, media pins and backlink projections cascade with the entry.
    // Callers still retain their original AST with a now-missing pattern_id.
    tx.commit().await?;
    crate::cache::SiteCacheEpoch::global().bump();
    Ok(DeleteOutcome::Deleted)
}

pub async fn delete_pattern(
    db: &SqlitePool,
    id: i64,
    version: i64,
    force: bool,
) -> ApiResult<DeleteOutcome> {
    delete(db, id, version, force).await
}
