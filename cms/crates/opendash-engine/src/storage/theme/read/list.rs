use super::*;

/// Source block ID is never overwritten or silently translated. NULL active
pub async fn list(db: &SqlitePool) -> ApiResult<ThemeList> {
    list_with_folders(db, None).await
}

pub async fn list_with_folders(
    db: &SqlitePool,
    themes_root: Option<&Path>,
) -> ApiResult<ThemeList> {
    let mut tx = db.begin().await?;
    let (revision_id, theme_id, version, source_format): (
        Option<String>,
        Option<String>,
        i64,
        Option<String>,
    ) = sqlx::query_as(
        "SELECT a.revision_id, r.theme_id, a.version, r.source_format
         FROM runtime_theme_selection a
         LEFT JOIN runtime_theme_revisions r ON r.revision_id = a.revision_id
         WHERE a.id = 1",
    )
    .fetch_one(&mut *tx)
    .await?;
    let selection = ActiveThemeSelection {
        revision_id,
        theme_id,
        version,
        source_format: source_format
            .as_deref()
            .map(ThemeSourceFormat::from_db)
            .transpose()?,
    };
    let raw_revisions: Vec<(String, String, String, String, String, String, String, String)> = sqlx::query_as(
        "SELECT revision_id, theme_id, version, revision_digest, source_format, provenance_json, manifest_json, created_at
         FROM runtime_theme_revisions ORDER BY theme_id ASC, version ASC, revision_id ASC",
    )
    .fetch_all(&mut *tx)
    .await?;
    let scanned = themes_root.map(scan_folder_themes).unwrap_or_default();
    let mut seen_rev_ids = std::collections::BTreeSet::new();
    let mut revisions = Vec::with_capacity(raw_revisions.len() + scanned.len());
    for (
        revision_id,
        theme_id,
        version,
        revision_digest,
        source_format,
        provenance_json,
        manifest_json,
        created_at,
    ) in raw_revisions
    {
        let folder_slug = parse_folder_provenance(&provenance_json);
        let source_kind = if folder_slug.is_some() {
            "folder"
        } else {
            "zip"
        };
        let display_version = if let Some(slug) = folder_slug.as_deref() {
            version
                .strip_suffix(&format!("@folder:{slug}"))
                .unwrap_or(&version)
                .to_owned()
        } else {
            version.clone()
        };
        let load_error = folder_slug.as_deref().and_then(|slug| {
            scanned
                .iter()
                .find(|s| s.slug == slug)
                .and_then(|s| s.load_error.clone())
        });
        let manifest = serde_json::from_str::<ThemeManifest>(&manifest_json).ok();
        let scanned_folder = folder_slug
            .as_deref()
            .and_then(|slug| scanned.iter().find(|f| f.slug == slug));
        let manifest = scanned_folder
            .and_then(|f| f.manifest.as_ref())
            .or(manifest.as_ref());
        let asset_digest = scanned_folder
            .map(|f| f.revision_digest.as_str())
            .unwrap_or(&revision_digest);
        let (name, description, screenshot_url) =
            theme_presentation(manifest, &theme_id, asset_digest, folder_slug.as_deref());
        seen_rev_ids.insert(revision_id.clone());
        revisions.push(ThemeRevisionSummary {
            name,
            description,
            screenshot_url,
            created_at: Some(created_at),
            revision_id,
            theme_id,
            version,
            display_version,
            revision_digest,
            source_format: ThemeSourceFormat::from_db(&source_format)?,
            source_kind,
            folder_slug,
            load_error,
        });
    }
    for folder in scanned {
        if seen_rev_ids.insert(folder.revision_id.clone()) {
            let (name, description, screenshot_url) = theme_presentation(
                folder.manifest.as_ref(),
                &folder.theme_id,
                &folder.revision_digest,
                Some(&folder.slug),
            );
            revisions.push(ThemeRevisionSummary {
                name,
                description,
                screenshot_url,
                created_at: None,
                revision_id: folder.revision_id,
                theme_id: folder.theme_id,
                version: format!("{}@folder:{}", folder.display_version, folder.slug),
                display_version: folder.display_version,
                revision_digest: folder.revision_digest,
                source_format: ThemeSourceFormat::V1,
                source_kind: "folder",
                folder_slug: Some(folder.slug),
                load_error: folder.load_error,
            });
        }
    }
    Ok(ThemeList {
        version,
        revisions,
        selection,
    })
}

fn theme_presentation(
    manifest: Option<&ThemeManifest>,
    id: &str,
    digest: &str,
    folder_slug: Option<&str>,
) -> (String, Option<String>, Option<String>) {
    let Some(manifest) = manifest.filter(|m| m.validate_structural().is_ok()) else {
        return (id.into(), None, None);
    };
    let screenshot = manifest.screenshot.as_ref().map(|path| {
        folder_slug
            .and_then(|slug| opendash_core::package_storage::readable_theme_asset_url(slug, path))
            .unwrap_or_else(|| {
                format!(
                    "/theme/package/{}/{}?v={digest}",
                    opendash_core::package_storage::id_key(&manifest.theme_id),
                    path
                )
            })
    });
    (
        manifest.name.clone(),
        manifest.description.clone(),
        screenshot,
    )
}
