use super::*;

pub(crate) fn collect_dir_files_recursive(
    dir: &Path,
    prefix_key: &str,
    kind: BackupFileKind,
    ignore_dev_files: bool,
    out: &mut Vec<PlannedCopy>,
) -> ApiResult<()> {
    collect_dir_files_inner(dir, dir, prefix_key, kind, ignore_dev_files, out)
}

fn collect_dir_files_inner(
    pkg_root: &Path,
    dir: &Path,
    prefix_key: &str,
    kind: BackupFileKind,
    ignore_dev_files: bool,
    out: &mut Vec<PlannedCopy>,
) -> ApiResult<()> {
    ensure_no_reparse_or_symlink(dir)?;
    let rd = fs::read_dir(dir).map_err(|_| ApiError::conflict("Không đọc được thư mục gói."))?;
    for entry in rd {
        let entry = entry.map_err(|_| ApiError::conflict("Lỗi đọc mục trong thư mục gói."))?;
        let fname = entry.file_name().to_string_lossy().to_string();
        let path = entry.path();
        ensure_no_reparse_or_symlink(&path)?;
        let meta = fs::symlink_metadata(&path)
            .map_err(|_| ApiError::conflict("Could not read package directory entry metadata."))?;
        if meta.file_type().is_symlink() {
            return Err(ApiError::conflict(
                "Symlinks are not allowed in package directories.",
            ));
        }
        let rel = path
            .strip_prefix(pkg_root)
            .map(|p| p.to_string_lossy().replace('\\', "/"))
            .unwrap_or_else(|_| fname.clone());
        if ignore_dev_files && crate::theme::is_ignored_theme_entry(&rel, meta.is_dir()) {
            continue;
        }
        let key = format!("{prefix_key}/{fname}");
        if meta.is_dir() {
            collect_dir_files_inner(pkg_root, &path, &key, kind, ignore_dev_files, out)?;
        } else if meta.is_file() {
            out.push(PlannedCopy {
                kind,
                logical_key: key,
                source_path: Some(path),
                inline_bytes: None,
            });
        }
    }
    Ok(())
}

pub(super) fn collect_language_packs_for_snapshot(
    paths: &SitePaths,
    out: &mut Vec<PlannedCopy>,
) -> ApiResult<()> {
    let lang_root = paths.languages_dir();
    if !lang_root.exists() {
        return Ok(());
    }
    ensure_no_reparse_or_symlink(&lang_root)?;
    let mut count = 0usize;
    for scope in ["core", "themes", "plugins"] {
        let dir = lang_root.join(scope);
        if !dir.exists() {
            continue;
        }
        ensure_no_reparse_or_symlink(&dir)?;
        let rd = fs::read_dir(&dir).map_err(|_| {
            ApiError::conflict(String::from(
                "Could not read languages/ directory for snapshot.",
            ))
        })?;
        for entry in rd {
            let entry = entry.map_err(|_| {
                ApiError::conflict(String::from("Error reading entry in languages/ directory."))
            })?;
            let fname = entry.file_name().to_string_lossy().to_string();
            if fname.starts_with(".tmp-") {
                continue;
            }
            let path = entry.path();
            ensure_no_reparse_or_symlink(&path)?;
            if !path.is_file() || !(fname.ends_with(".po") || fname.ends_with(".mo")) {
                continue;
            }
            count += 1;
            if count > opendash_core::l10n::MAX_SITE_LANGUAGE_FILES {
                return Err(ApiError::conflict(String::from(
                    "The number of files in languages/ exceeds the limit of 128.",
                )));
            }
            out.push(PlannedCopy {
                kind: BackupFileKind::LanguagePack,
                logical_key: format!("languages/{scope}/{fname}"),
                source_path: Some(path),
                inline_bytes: None,
            });
        }
    }
    Ok(())
}

/// Discovered packages have no DB row, but are still user-managed site files.
pub(crate) fn collect_discovered_direct_packages(
    paths: &SitePaths,
    planned: &mut Vec<PlannedCopy>,
    verified: &mut std::collections::BTreeMap<String, String>,
) -> ApiResult<()> {
    let known: std::collections::BTreeSet<String> = planned
        .iter()
        .filter_map(|p| {
            let mut parts = p.logical_key.split('/');
            let kind = parts.next()?;
            let slug = parts.next()?;
            Some(format!("{kind}/{slug}"))
        })
        .collect();
    for folder in crate::storage::theme::scan_folder_themes(&paths.themes_dir()) {
        let prefix = format!("themes/{}", folder.slug);
        if folder.manifest.is_some() && !known.contains(&prefix) {
            collect_dir_files_recursive(
                &paths.themes_dir().join(&folder.slug),
                &prefix,
                BackupFileKind::ThemePackageFile,
                true,
                planned,
            )?;
        }
    }
    for folder in crate::storage::plugin::scan_folder_plugins(&paths.plugins_dir()) {
        let prefix = format!("plugins/{}", folder.slug);
        let Some(manifest) = folder.manifest.filter(|_| !known.contains(&prefix)) else {
            continue;
        };
        let dir = paths.plugins_dir().join(&folder.slug);
        if manifest.manifest_schema == 4 {
            let package = crate::plugin::PluginPackage::from_dir(&dir, &wasmi::Engine::default())
                .map_err(ApiError::conflict)?;
            let files = package
                .accepted_files
                .ok_or_else(|| ApiError::conflict("Package changed during backup"))?;
            let (_, hashes) = crate::storage::theme::compute_canonical_file_map_digest(&files);
            plan_verified_plugin_files(&folder.slug, hashes, verified, planned);
        } else {
            collect_dir_files_recursive(
                &dir,
                &prefix,
                BackupFileKind::PluginPackageFile,
                false,
                planned,
            )?;
        }
    }
    Ok(())
}

pub(super) fn plan_verified_plugin_files(
    slug: &str,
    hashes: std::collections::BTreeMap<String, String>,
    verified: &mut std::collections::BTreeMap<String, String>,
    planned: &mut Vec<PlannedCopy>,
) {
    for (path, hash) in hashes {
        let logical_key = format!("plugins/{slug}/{path}");
        verified.insert(logical_key.clone(), hash);
        planned.push(PlannedCopy {
            kind: BackupFileKind::PluginPackageFile,
            logical_key,
            source_path: None,
            inline_bytes: None,
        });
    }
}
