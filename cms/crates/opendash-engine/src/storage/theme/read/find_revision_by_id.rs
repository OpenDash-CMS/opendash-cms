use super::*;

pub async fn find_revision_by_id(
    db: &SqlitePool,
    revision_id: &str,
) -> ApiResult<Option<ThemeRevisionRecord>> {
    let row: Option<RevisionRow> = sqlx::query_as(
        "SELECT revision_id, theme_id, version, revision_digest, source_format,
                manifest_json, file_digests_json, provenance_json, created_at
         FROM runtime_theme_revisions
         WHERE revision_id = ?",
    )
    .bind(revision_id)
    .fetch_optional(db)
    .await?;
    row.map(row_to_revision).transpose()
}

pub(in crate::storage) async fn find_revision_by_digest(
    conn: &mut sqlx::SqliteConnection,
    digest: &str,
) -> ApiResult<Option<ThemeRevisionRecord>> {
    let row: Option<RevisionRow> = sqlx::query_as(
        "SELECT revision_id, theme_id, version, revision_digest, source_format,
                manifest_json, file_digests_json, provenance_json, created_at
         FROM runtime_theme_revisions
         WHERE revision_digest = ?",
    )
    .bind(digest)
    .fetch_optional(conn)
    .await?;
    row.map(row_to_revision).transpose()
}

/// Stage validated V1 theme files durably under `themes/.staging/<run_uuid>/`,
/// atomically publish to `themes/revisions/<revision_digest>/` with `.complete` marker,
/// and commit metadata to SQLite (`BEGIN IMMEDIATE`) without activating it.
#[allow(clippy::too_many_arguments)]
pub async fn stage_and_commit_revision(
    db: &SqlitePool,
    themes_root: &Path,
    _run_uuid: &str,
    theme_id: &str,
    _display_name: &str,
    _version: &str,
    _manifest_json: &str,
    _provenance_json: &str,
    files: &BTreeMap<String, Vec<u8>>,
) -> ApiResult<RevisionInstallOutcome> {
    let pkg = crate::theme::validate_theme_files(files.clone())
        .map_err(|_| ApiError::bad_request("Invalid theme package"))?;
    let existing = crate::storage::package_installations::find(db, "theme", theme_id).await?;
    let slug = existing
        .as_ref()
        .and_then(|p| p.folder_slug.clone())
        .unwrap_or_else(|| opendash_core::package_storage::package_slug(theme_id));
    let draft = crate::storage::package_installations::theme_draft(&pkg, &slug, "zip")?;
    let current = crate::storage::package_installations::publish_install(
        db,
        themes_root,
        &draft,
        files,
        existing.map(|p| p.install_generation),
    )
    .await?;
    let id = format!("current:{}:{}", theme_id, current.install_generation);
    let record = find_revision_by_id(db, &id)
        .await?
        .ok_or_else(|| ApiError::internal("Missing current theme"))?;
    Ok(RevisionInstallOutcome::Installed(record))
}

pub async fn get_active_selection(db: &SqlitePool) -> ApiResult<ActiveThemeSelection> {
    active_selection_on_connection(&mut *db.acquire().await?).await
}

pub(in crate::storage) async fn active_selection_on_connection(
    db: &mut sqlx::SqliteConnection,
) -> ApiResult<ActiveThemeSelection> {
    let row: (Option<String>, Option<String>, i64, Option<String>) = sqlx::query_as(
        "SELECT a.revision_id, r.theme_id, a.version, r.source_format
             FROM runtime_theme_selection a
             LEFT JOIN runtime_theme_revisions r ON r.revision_id = a.revision_id
             WHERE a.id = 1",
    )
    .fetch_one(db)
    .await?;
    let source_format = row
        .3
        .as_deref()
        .map(ThemeSourceFormat::from_db)
        .transpose()?;
    Ok(ActiveThemeSelection {
        revision_id: row.0,
        theme_id: row.1,
        version: row.2,
        source_format,
    })
}

pub async fn get_active_theme_l10n_source(
    db: &SqlitePool,
) -> ApiResult<Option<(String, String, String)>> {
    let row: Option<(String, String, String)> = sqlx::query_as(
        "SELECT r.revision_digest, r.provenance_json, r.manifest_json
         FROM runtime_theme_selection a
         JOIN runtime_theme_revisions r ON r.revision_id = a.revision_id
         WHERE a.id = 1",
    )
    .fetch_optional(db)
    .await?;
    Ok(row)
}

pub async fn list_packages(db: &SqlitePool) -> ApiResult<Vec<ThemePackageRecord>> {
    let rows: Vec<(String, String, String, String)> = sqlx::query_as(
        "SELECT theme_id, display_name, source_format, created_at
         FROM theme_packages
         ORDER BY theme_id ASC",
    )
    .fetch_all(db)
    .await?;
    rows.into_iter()
        .map(|(theme_id, display_name, source_format, created_at)| {
            Ok(ThemePackageRecord {
                theme_id,
                display_name,
                source_format: ThemeSourceFormat::from_db(&source_format)?,
                created_at,
            })
        })
        .collect()
}

pub async fn list_revisions(
    db: &SqlitePool,
    theme_id: &str,
) -> ApiResult<Vec<ThemeRevisionRecord>> {
    let rows: Vec<RevisionRow> = sqlx::query_as(
        "SELECT revision_id, theme_id, version, revision_digest, source_format,
                manifest_json, file_digests_json, provenance_json, created_at
         FROM runtime_theme_revisions
         WHERE theme_id = ?
         ORDER BY created_at ASC, revision_id ASC",
    )
    .bind(theme_id)
    .fetch_all(db)
    .await?;
    rows.into_iter().map(row_to_revision).collect()
}
