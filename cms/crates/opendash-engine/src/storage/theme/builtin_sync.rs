//! Dual built-in theme seeding, upgrade, edit-preservation, and orphan adoption.

use std::collections::BTreeMap;
use std::path::Path;

use sqlx::SqlitePool;

use super::*;
use crate::builtin_themes::{BUILTIN_THEMES, BuiltinThemeSpec};
use crate::error::{ApiError, ApiResult};
use crate::storage::package_installations as packages;

async fn adopt_or_publish_required_builtin(
    db: &SqlitePool,
    themes_root: &Path,
    folder_path: &Path,
    theme_id: &str,
    pkg: &crate::theme::ThemePackage,
    files: &BTreeMap<String, Vec<u8>>,
    expected_gen: Option<i64>,
) -> ApiResult<packages::InstalledPackage> {
    let draft = packages::theme_draft(pkg, theme_id, "builtin")?;
    let gate = crate::package_fs::gate().write().await;
    if let Ok(meta) = std::fs::symlink_metadata(folder_path)
        && (meta.file_type().is_symlink() || !meta.is_dir())
    {
        std::fs::remove_file(folder_path).map_err(crate::package_fs::io_error)?;
    }
    packages::publish_checked_with_gate(
        db,
        themes_root,
        &draft,
        files,
        expected_gen,
        false,
        &packages::PublishPackageOptions {
            allow_adopt_existing_folder: true,
            ..Default::default()
        },
        &gate,
    )
    .await
}

async fn sync_single_builtin_theme(
    db: &SqlitePool,
    themes_root: &Path,
    spec: &BuiltinThemeSpec,
) -> ApiResult<Option<(packages::InstalledPackage, crate::theme::ThemePackage)>> {
    let files = (spec.files)();
    let embedded_pkg = crate::theme::validate_theme_files(files.clone()).map_err(|error| {
        eprintln!(
            "Built-in theme '{}' validation failed: {error:?}",
            spec.theme_id
        );
        ApiError::internal(format!("Invalid built-in theme {}", spec.theme_id))
    })?;
    let (embedded_digest, _) = compute_canonical_file_map_digest(&files);
    let existing = packages::find(db, "theme", spec.theme_id).await?;

    let outcome = match existing {
        Some(ref cur)
            if cur.availability == "ready"
                && (cur.source_origin != "builtin"
                    || cur.content_digest.as_deref() == Some(embedded_digest.as_str())) =>
        {
            let mut conn = db.acquire().await?;
            super::live_cache::note_themes_root_in_conn(&mut conn, themes_root).await;
            drop(conn);
            let cache_pkg = if cur.source_origin != "builtin" {
                let slug = cur.folder_slug.as_deref().unwrap_or(spec.theme_id);
                read_folder_theme_files(themes_root, slug)
                    .and_then(validate_folder_theme_files)
                    .map(|(disk_pkg, _, _)| disk_pkg)
                    .unwrap_or_else(|_| embedded_pkg.clone())
            } else {
                embedded_pkg
            };
            (cur.clone(), cache_pkg)
        }
        Some(cur) if cur.availability == "removed" => {
            if !spec.required_fallback {
                return Ok(None);
            }
            let folder_path = themes_root.join(spec.theme_id);
            let installed = adopt_or_publish_required_builtin(
                db,
                themes_root,
                &folder_path,
                spec.theme_id,
                &embedded_pkg,
                &files,
                Some(cur.install_generation),
            )
            .await?;
            (installed, embedded_pkg)
        }
        Some(cur) => {
            let slug = cur.folder_slug.as_deref().unwrap_or(spec.theme_id);
            let draft = packages::theme_draft(&embedded_pkg, slug, "builtin")?;
            let installed = packages::publish(
                db,
                themes_root,
                &draft,
                &files,
                Some(cur.install_generation),
            )
            .await?;
            (installed, embedded_pkg)
        }
        None => {
            let folder_path = themes_root.join(spec.theme_id);
            match std::fs::symlink_metadata(&folder_path) {
                Ok(meta) => {
                    let disk_candidate = if !meta.file_type().is_symlink() && meta.is_dir() {
                        read_folder_theme_files(themes_root, spec.theme_id)
                            .and_then(validate_folder_theme_files)
                            .ok()
                    } else {
                        None
                    };
                    if let Some((disk_pkg, _, disk_digest)) = disk_candidate
                        && disk_pkg.manifest.theme_id == spec.theme_id
                    {
                        let origin = if disk_digest == embedded_digest {
                            "builtin"
                        } else {
                            "folder"
                        };
                        let draft = packages::theme_draft(&disk_pkg, spec.theme_id, origin)?;
                        let _gate = crate::package_fs::gate().write().await;
                        crate::package_fs::require_no_pending_transaction(
                            themes_root,
                            "theme",
                            spec.theme_id,
                        )?;
                        let installed = packages::register(
                            db,
                            &draft,
                            None,
                            &crate::auth::generate_random_token(),
                        )
                        .await?;
                        (installed, disk_pkg)
                    } else if spec.required_fallback {
                        let installed = adopt_or_publish_required_builtin(
                            db,
                            themes_root,
                            &folder_path,
                            spec.theme_id,
                            &embedded_pkg,
                            &files,
                            None,
                        )
                        .await?;
                        (installed, embedded_pkg)
                    } else {
                        eprintln!(
                            "Skipping invalid or mismatched pre-existing folder '{}' for optional built-in theme '{}'.",
                            folder_path.display(),
                            spec.theme_id
                        );
                        return Ok(None);
                    }
                }
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                    let draft = packages::theme_draft(&embedded_pkg, spec.theme_id, "builtin")?;
                    let installed =
                        packages::publish(db, themes_root, &draft, &files, None).await?;
                    (installed, embedded_pkg)
                }
                Err(err) => return Err(crate::package_fs::io_error(err)),
            }
        }
    };
    Ok(Some(outcome))
}

pub async fn ensure_builtin_themes(
    db: &SqlitePool,
    themes_root: &Path,
) -> ApiResult<ThemeRevisionRecord> {
    if !crate::storage::storage_layout::is_calendar(db).await? {
        return super::types::ensure_legacy_format1_starter_theme(db, themes_root).await;
    }

    let mut starter_rev: Option<ThemeRevisionRecord> = None;
    for spec in BUILTIN_THEMES {
        let Some((current, cache_pkg)) = sync_single_builtin_theme(db, themes_root, spec).await?
        else {
            continue;
        };
        let slug = current.folder_slug.as_deref().unwrap_or(spec.theme_id);
        let id = format!("current:{}:{}", spec.theme_id, current.install_generation);
        if spec.default_active {
            let selection = get_active_selection(db).await?;
            if selection.theme_id.is_none() || selection.revision_id.is_none() {
                activate_revision(db, themes_root, &id, Some(selection.version)).await?;
            }
            starter_rev = find_revision_by_id(db, &id).await?;
        }
        super::live_cache::seed_live_folder_theme_cache(themes_root, slug, cache_pkg);
    }

    starter_rev.ok_or_else(|| ApiError::internal("Fallback theme unavailable"))
}
