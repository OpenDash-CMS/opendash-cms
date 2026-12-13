use super::*;
use opendash_core::theme::TemplateDiagnostic;
use std::collections::BTreeMap;

pub fn valid_folder_slug(slug: &str) -> bool {
    !matches!(slug, ".staging" | "revisions" | "archives")
        && !slug.starts_with('.')
        && opendash_core::id::valid_kebab_segment_with_limit(slug, 64)
}

pub fn parse_folder_provenance(provenance_json: &str) -> Option<String> {
    let val: serde_json::Value = serde_json::from_str(provenance_json).ok()?;
    if val.get("source").and_then(|v| v.as_str()) != Some("folder") {
        return None;
    }
    let slug = val.get("folder_slug").and_then(|v| v.as_str())?;
    (valid_folder_slug(slug) || opendash_core::package_storage::valid_package_slug(slug))
        .then(|| slug.to_owned())
}

pub fn resolve_revision_source(
    themes_root: &Path,
    revision_digest: &str,
    provenance_json: &str,
) -> PathBuf {
    if let Some(slug) = parse_folder_provenance(provenance_json) {
        themes_root.join(slug)
    } else {
        themes_root.join("revisions").join(revision_digest)
    }
}

/// Reads and symlink-verifies raw files from a folder theme directory without running CPU-heavy validation.
pub fn read_folder_theme_files(
    themes_root: &Path,
    slug: &str,
) -> Result<BTreeMap<String, Vec<u8>>, ApiError> {
    if !valid_folder_slug(slug) {
        return Err(ApiError::bad_request("Invalid theme folder name."));
    }
    let theme_dir = themes_root.join(slug);
    crate::secrets::ensure_no_reparse_or_symlink(&theme_dir)
        .map_err(|_| ApiError::bad_request("The theme folder contains an invalid symlink."))?;
    crate::theme::load_theme_files_from_dir(&theme_dir).map_err(ApiError::bad_request)
}

/// Computes canonical digests and validates raw folder theme bytes in memory (no lock required).
pub fn validate_folder_theme_files(
    files: BTreeMap<String, Vec<u8>>,
) -> Result<(crate::theme::ThemePackage, BTreeMap<String, String>, String), ApiError> {
    let (content_digest, file_digests) = compute_canonical_file_map_digest(&files);
    let pkg = crate::theme::validate_theme_files(files).map_err(|e| match e {
        crate::package::V2ZipError::BadRequest(msg)
        | crate::package::V2ZipError::PayloadTooLarge(msg) => ApiError::bad_request(msg),
        crate::package::V2ZipError::SourceDiagnostic(msg) => ApiError::bad_request(msg),
    })?;
    Ok((pkg, file_digests, content_digest))
}

pub fn read_folder_theme_package(
    themes_root: &Path,
    slug: &str,
) -> Result<(crate::theme::ThemePackage, BTreeMap<String, String>, String), ApiError> {
    let files = read_folder_theme_files(themes_root, slug)?;
    validate_folder_theme_files(files)
}

#[derive(Debug, Clone)]
pub struct ScannedFolderTheme {
    pub manifest: Option<ThemeManifest>,
    pub slug: String,
    pub revision_id: String,
    pub theme_id: String,
    pub display_version: String,
    pub revision_digest: String,
    pub load_error: Option<TemplateDiagnostic>,
}

pub fn scan_folder_themes(themes_root: &Path) -> Vec<ScannedFolderTheme> {
    let Ok(entries) = fs::read_dir(themes_root) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if !meta.is_dir() {
            continue;
        }
        let Some(slug) = entry.file_name().to_str().map(ToOwned::to_owned) else {
            continue;
        };
        if !valid_folder_slug(&slug) {
            continue;
        }
        let revision_id = format!("folder:{slug}");
        match read_folder_theme_package(themes_root, &slug) {
            Ok((pkg, _, content_digest)) => {
                out.push(ScannedFolderTheme {
                    manifest: Some(pkg.manifest.clone()),
                    slug: slug.clone(),
                    revision_id,
                    theme_id: pkg.manifest.theme_id,
                    display_version: pkg.manifest.version,
                    revision_digest: format!("folder-{slug}-{}", &content_digest[..12]),
                    load_error: None,
                });
            }
            Err(ApiError(_, msg)) => {
                out.push(ScannedFolderTheme {
                    manifest: None,
                    slug: slug.clone(),
                    revision_id,
                    theme_id: slug.clone(),
                    display_version: "0.0.0".to_owned(),
                    revision_digest: format!("folder-{slug}"),
                    load_error: Some(TemplateDiagnostic::new(
                        format!("themes/{slug}/theme.json"),
                        "folder_theme_error",
                        msg.to_string(),
                    )),
                });
            }
        }
    }
    out.sort_by(|a, b| a.slug.cmp(&b.slug));
    out
}

pub async fn activate_folder_theme(
    db: &SqlitePool,
    themes_root: &Path,
    slug: &str,
    expected_version: Option<i64>,
) -> ApiResult<RevisionActivationOutcome> {
    activate_verified_folder(db, themes_root, slug, expected_version, None).await
}
pub(in crate::storage) async fn activate_verified_folder(
    db: &SqlitePool,
    themes_root: &Path,
    slug: &str,
    expected_version: Option<i64>,
    expected_digest: Option<&str>,
) -> ApiResult<RevisionActivationOutcome> {
    let Some(version) = expected_version else {
        return Ok(RevisionActivationOutcome::MissingExpectedVersion);
    };
    let files = {
        let _read_guard = crate::package_fs::gate().read().await;
        read_folder_theme_files(themes_root, slug)?
    };
    let (pkg, file_digests, content_digest) = validate_folder_theme_files(files)?;
    if expected_digest.is_some_and(|d| d != content_digest) {
        return Ok(RevisionActivationOutcome::Stale);
    }
    if crate::storage::storage_layout::is_calendar(db).await? {
        let package_guard = crate::package_fs::gate().write().await;
        crate::package_fs::require_no_pending_transaction(
            themes_root,
            "theme",
            &pkg.manifest.theme_id,
        )?;
        if get_active_selection(db).await?.version != version
            || compute_canonical_file_map_digest(&read_folder_theme_files(themes_root, slug)?).0
                != content_digest
        {
            return Ok(RevisionActivationOutcome::Stale);
        }
        let previous =
            crate::storage::package_installations::find(db, "theme", &pkg.manifest.theme_id)
                .await?;
        // Registering the selected package would itself advance the CAS token.
        // Reload the existing selection in the activation transaction instead.
        if let Some(current) = &previous
            && current.availability == "ready"
            && current.folder_slug.as_deref() == Some(slug)
            && get_active_selection(db).await?.theme_id.as_deref()
                == Some(pkg.manifest.theme_id.as_str())
        {
            let revision_id = format!(
                "current:{}:{}",
                current.package_id, current.install_generation
            );
            drop(package_guard);
            return activate_verified_revision(
                db,
                themes_root,
                &revision_id,
                Some(version),
                Some(&file_digests),
            )
            .await;
        }
        let matches_builtin = crate::builtin_themes::builtin_theme_files(&pkg.manifest.theme_id)
            .is_some_and(|f| compute_canonical_file_map_digest(&f).0 == content_digest);
        let origin = if previous
            .as_ref()
            .is_some_and(|p| p.source_origin == "builtin")
            && matches_builtin
        {
            "builtin"
        } else {
            "folder"
        };
        let draft = crate::storage::package_installations::theme_draft(&pkg, slug, origin)?;
        let current = crate::storage::package_installations::register(
            db,
            &draft,
            previous.map(|p| p.install_generation),
            &crate::auth::generate_random_token(),
        )
        .await?;
        drop(package_guard);
        return activate_verified_revision(
            db,
            themes_root,
            &format!(
                "current:{}:{}",
                current.package_id, current.install_generation
            ),
            Some(version),
            Some(&file_digests),
        )
        .await;
    }
    let revision_id = format!("folder:{slug}");
    let db_version = format!("{}@folder:{slug}", pkg.manifest.version);
    let revision_digest = format!("folder-{slug}");
    let provenance_json = serde_json::json!({
        "source": "folder",
        "folder_slug": slug,
    })
    .to_string();
    let file_digests_json = serde_json::to_string(&file_digests)?;

    let mut conn = db.begin_with("BEGIN IMMEDIATE").await?;
    if active_selection_on_connection(&mut conn).await?.version != version {
        conn.rollback().await?;
        return Ok(RevisionActivationOutcome::Stale);
    }
    sqlx::query(
        "INSERT INTO theme_packages (theme_id, display_name, source_format)
             VALUES (?, ?, 'v1')
             ON CONFLICT(theme_id) DO UPDATE SET display_name = excluded.display_name",
    )
    .bind(&pkg.manifest.theme_id)
    .bind(&pkg.manifest.name)
    .execute(&mut *conn)
    .await?;

    sqlx::query(
        "INSERT INTO theme_revisions (
                revision_id, theme_id, version, revision_digest, source_format,
                manifest_json, file_digests_json, provenance_json
             ) VALUES (?, ?, ?, ?, 'v1', ?, ?, ?)
             ON CONFLICT(revision_id) DO UPDATE SET
                theme_id = excluded.theme_id,
                version = excluded.version,
                revision_digest = excluded.revision_digest,
                manifest_json = excluded.manifest_json,
                file_digests_json = excluded.file_digests_json,
                provenance_json = excluded.provenance_json",
    )
    .bind(&revision_id)
    .bind(&pkg.manifest.theme_id)
    .bind(&db_version)
    .bind(&revision_digest)
    .bind(&pkg.manifest_json)
    .bind(&file_digests_json)
    .bind(&provenance_json)
    .execute(&mut *conn)
    .await?;
    conn.commit().await?;
    activate_verified_revision(
        db,
        themes_root,
        &revision_id,
        Some(version),
        Some(&file_digests),
    )
    .await
}
