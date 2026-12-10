//! Existing unit-test fixtures use direct writes; production exposes only token-fenced writes.
use super::*;

/// Creates without an ETag, or updates only the exact typed target at If-Match
/// version. The AST, provenance and media projections commit atomically.
pub(in crate::storage) async fn save_typed_override(
    db: &SqlitePool,
    target: &TemplateCandidate,
    document: &BuilderDocument,
    expected_version: Option<i64>,
) -> ApiResult<TemplateOverrideRecord> {
    ensure_fixture_namespace(db).await;
    check_preview_images(db, document).await?;
    let mut tx = db.begin().await?;
    let saved = save_typed_override_in_tx(&mut tx, target, document, expected_version).await?;
    tx.commit().await?;
    crate::cache::SiteCacheEpoch::global().bump();
    Ok(saved)
}

pub(in crate::storage) async fn reset_typed_override(
    db: &SqlitePool,
    override_id: i64,
    expected_version: Option<i64>,
    candidates: &[TemplateCandidate],
    templates: Option<&BTreeMap<String, String>>,
    parts: Option<&BTreeMap<String, String>>,
    layouts: Option<&BTreeMap<String, String>>,
) -> ApiResult<ResetTemplateOutcome> {
    let expected_version = expected_version
        .ok_or_else(|| ApiError::precondition_required("If-Match required for reset."))?;
    let mut tx = db.begin().await?;
    let scope = active_theme_scope_in_conn(&mut tx).await?;
    let row: Option<OverrideRow> = sqlx::query_as(
        "SELECT id, target_kind, canonical_target_key, target_json, ast_json, version,
                base_theme_id, base_revision_digest, updated_at
           FROM template_overrides WHERE id = ? AND base_theme_scope = ? AND base_theme_scope <> ''",
    )
    .bind(override_id)
    .bind(&scope)
    .fetch_optional(&mut *tx)
    .await?;
    let existing = row
        .map(row_to_record)
        .transpose()?
        .ok_or_else(|| ApiError::not_found("Template override not found."))?;
    if existing.version != expected_version {
        return Err(ApiError::precondition_failed(
            "Template override changed before reset.",
        ));
    }
    if candidates
        .first()
        .and_then(|candidate| candidate.canonical_key().ok())
        .as_deref()
        != Some(existing.canonical_target_key.as_str())
    {
        return Err(ApiError::bad_request(
            "Reset candidate chain must begin with target.",
        ));
    }
    let affected = sqlx::query(
        "DELETE FROM template_overrides WHERE id = ? AND version = ? AND base_theme_scope = ?",
    )
    .bind(override_id)
    .bind(expected_version)
    .bind(&scope)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if affected != 1 {
        return Err(ApiError::precondition_failed(
            "Template override changed concurrently.",
        ));
    }
    let next = resolve_template_2axis_on_connection(&mut tx, candidates, templates, parts, layouts)
        .await?
        .effective_source();
    tx.commit().await?;
    crate::cache::SiteCacheEpoch::global().bump();
    Ok(ResetTemplateOutcome {
        reset_id: existing.id,
        canonical_target_key: existing.canonical_target_key,
        next_effective_source: next,
    })
}

/// Low-level storage fixtures have no running package directory. They still
/// use an explicit selected namespace, matching production SQL identity.
pub(in crate::storage) async fn ensure_fixture_namespace(db: &SqlitePool) {
    let mut conn = db.acquire().await.unwrap();
    if !active_theme_scope_in_conn(&mut conn)
        .await
        .unwrap()
        .is_empty()
    {
        return;
    }
    let digest = "a".repeat(64);
    sqlx::query("INSERT OR IGNORE INTO theme_packages(theme_id,display_name,source_format) VALUES ('layout-fixture','Layout Fixture','v1')").execute(&mut *conn).await.unwrap();
    sqlx::query("INSERT OR IGNORE INTO theme_revisions(revision_id,theme_id,version,revision_digest,source_format,manifest_json,file_digests_json,provenance_json) VALUES ('layout-fixture-r1','layout-fixture','1.0.0',?,'v1','{\"manifest_version\":1,\"theme_id\":\"layout-fixture\",\"name\":\"Layout Fixture\",\"version\":\"1.0.0\"}','{}','{}')").bind(&digest).execute(&mut *conn).await.unwrap();
    sqlx::query(
        "INSERT OR IGNORE INTO installed_packages(kind,package_id,folder_slug,display_version,source_origin,manifest_json,file_digests_json,blocks_json,content_digest,install_generation,availability,last_transaction_id)
         VALUES ('theme','layout-fixture','layout-fixture','1.0.0','folder','{\"manifest_version\":1,\"theme_id\":\"layout-fixture\",\"name\":\"Layout Fixture\",\"version\":\"1.0.0\"}','{}','{}',?,1,'ready','fixture-tx')",
    )
    .bind(&digest)
    .execute(&mut *conn)
    .await
    .unwrap();
    sqlx::query("UPDATE theme_active_selection SET revision_id='layout-fixture-r1', theme_id='layout-fixture' WHERE id=1")
        .execute(&mut *conn)
        .await
        .unwrap();
}
