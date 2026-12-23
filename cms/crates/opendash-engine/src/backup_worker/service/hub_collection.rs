use std::collections::BTreeSet;

use opendash_core::backup::is_valid_sha256_hex;
use opendash_core::hub::{
    HUB_CURRENT_POINTER_FILE, HUB_PACKAGE_VAULT_DIR, HUB_PREV_POINTER_FILE, HUB_RELEASES_DIR,
    valid_hub_generation_id,
};

use super::*;

fn read_generation_pointer(path: &Path) -> ApiResult<Option<String>> {
    let meta = match fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => {
            return Err(ApiError::conflict(
                "Could not inspect Hub generation pointer.",
            ));
        }
    };
    ensure_no_reparse_or_symlink(path)?;
    if meta.file_type().is_symlink() || !meta.is_file() || meta.len() > 64 {
        return Err(ApiError::conflict("Invalid Hub generation pointer file."));
    }
    let raw = fs::read_to_string(path)
        .map_err(|_| ApiError::conflict("Could not read Hub generation pointer file."))?;
    let trimmed = raw.trim();
    if !valid_hub_generation_id(trimmed) {
        return Err(ApiError::conflict("Invalid Hub generation identifier."));
    }
    Ok(Some(trimmed.to_owned()))
}

fn collect_vault_packages(
    paths: &crate::paths::SitePaths,
    out: &mut Vec<PlannedCopy>,
) -> ApiResult<()> {
    let pkg_root = paths
        .site_root()
        .join(HUB_PACKAGE_VAULT_DIR)
        .join("packages");
    if !pkg_root.exists() {
        return Ok(());
    }
    ensure_no_reparse_or_symlink(paths.site_root().join(HUB_PACKAGE_VAULT_DIR).as_path())?;
    ensure_no_reparse_or_symlink(&pkg_root)?;
    for kind_dir in ["themes", "plugins"] {
        let dir = pkg_root.join(kind_dir);
        let meta = match fs::symlink_metadata(&dir) {
            Ok(m) => m,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(_) => return Err(ApiError::conflict("Could not inspect hub-vault directory.")),
        };
        ensure_no_reparse_or_symlink(&dir)?;
        if meta.file_type().is_symlink() || !meta.is_dir() {
            continue;
        }
        let rd = fs::read_dir(&dir)
            .map_err(|_| ApiError::conflict("Could not list hub-vault package files."))?;
        for entry in rd {
            let entry = entry.map_err(|_| ApiError::conflict("Error reading hub-vault entry."))?;
            let fname = entry.file_name().to_string_lossy().to_string();
            if fname.starts_with('.') {
                continue;
            }
            let Some(stem) = fname.strip_suffix(".zip") else {
                continue;
            };
            if !is_valid_sha256_hex(stem) {
                continue;
            }
            let path = entry.path();
            ensure_no_reparse_or_symlink(&path)?;
            let fmeta = fs::symlink_metadata(&path)
                .map_err(|_| ApiError::conflict("Could not stat hub-vault package file."))?;
            if fmeta.file_type().is_symlink() {
                return Err(ApiError::conflict("Symlink forbidden inside hub-vault."));
            }
            if fmeta.is_file() {
                out.push(PlannedCopy {
                    kind: BackupFileKind::HubVaultFile,
                    logical_key: format!("hub-vault/packages/{kind_dir}/{fname}"),
                    source_path: Some(path),
                    inline_bytes: None,
                });
            }
        }
    }
    Ok(())
}

fn collect_feed_tree_skipping_temp(
    dir: &Path,
    prefix: &str,
    skip_top_dirs: bool,
    out: &mut Vec<PlannedCopy>,
) -> ApiResult<()> {
    ensure_no_reparse_or_symlink(dir)?;
    let rd = fs::read_dir(dir).map_err(|_| ApiError::conflict("Could not list feed directory."))?;
    for entry in rd {
        let entry = entry.map_err(|_| ApiError::conflict("Error reading feed directory."))?;
        let fname = entry.file_name().to_string_lossy().to_string();
        if fname.starts_with('.') {
            continue;
        }
        let path = entry.path();
        ensure_no_reparse_or_symlink(&path)?;
        let meta = fs::symlink_metadata(&path)
            .map_err(|_| ApiError::conflict("Could not stat feed entry."))?;
        if meta.file_type().is_symlink() {
            return Err(ApiError::conflict(
                "Symlink forbidden inside published feed.",
            ));
        }
        if meta.is_dir() {
            if skip_top_dirs && matches!(fname.as_str(), HUB_RELEASES_DIR | "v1.prev") {
                continue;
            }
            let next_prefix = format!("{prefix}/{fname}");
            collect_feed_tree_skipping_temp(&path, &next_prefix, false, out)?;
        } else if meta.is_file() {
            if matches!(
                fname.as_str(),
                HUB_CURRENT_POINTER_FILE | HUB_PREV_POINTER_FILE
            ) {
                continue;
            }
            out.push(PlannedCopy {
                kind: BackupFileKind::PublishedFeedFile,
                logical_key: format!("{prefix}/{fname}"),
                source_path: Some(path),
                inline_bytes: None,
            });
        }
    }
    Ok(())
}

fn collect_published_feed(
    feed_root: &Path,
    logical_root: &str,
    out: &mut Vec<PlannedCopy>,
) -> ApiResult<()> {
    let meta = match fs::symlink_metadata(feed_root) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(_) => return Err(ApiError::conflict("Could not inspect published feed root.")),
    };
    ensure_no_reparse_or_symlink(feed_root)?;
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return Ok(());
    }

    let current_path = feed_root.join(HUB_CURRENT_POINTER_FILE);
    if let Some(current_gen) = read_generation_pointer(&current_path)? {
        out.push(PlannedCopy {
            kind: BackupFileKind::PublishedFeedFile,
            logical_key: format!("{logical_root}/{HUB_CURRENT_POINTER_FILE}"),
            source_path: Some(current_path),
            inline_bytes: None,
        });
        let mut gens = BTreeSet::new();
        gens.insert(current_gen);
        let prev_path = feed_root.join(HUB_PREV_POINTER_FILE);
        if let Some(prev_gen) = read_generation_pointer(&prev_path)? {
            out.push(PlannedCopy {
                kind: BackupFileKind::PublishedFeedFile,
                logical_key: format!("{logical_root}/{HUB_PREV_POINTER_FILE}"),
                source_path: Some(prev_path),
                inline_bytes: None,
            });
            gens.insert(prev_gen);
        }
        let releases_dir = feed_root.join(HUB_RELEASES_DIR);
        ensure_no_reparse_or_symlink(&releases_dir)?;
        for gen_id in gens {
            let gen_dir = releases_dir.join(&gen_id);
            if gen_dir.exists() {
                collect_feed_tree_skipping_temp(
                    &gen_dir,
                    &format!("{logical_root}/{HUB_RELEASES_DIR}/{gen_id}"),
                    false,
                    out,
                )?;
            }
        }
    } else {
        collect_feed_tree_skipping_temp(feed_root, logical_root, true, out)?;
    }
    Ok(())
}

pub(super) fn collect_hub_files_for_snapshot(
    paths: &crate::paths::SitePaths,
    planned: &mut Vec<PlannedCopy>,
) -> ApiResult<()> {
    collect_vault_packages(paths, planned)?;
    collect_published_feed(&paths.site_root().join("updates/v2"), "updates/v2", planned)?;
    collect_published_feed(
        &paths.site_root().join("cloud-library").join("v1"),
        "cloud-library/v1",
        planned,
    )?;
    collect_published_feed(
        &paths.site_root().join("updates").join("v1"),
        "updates/v1",
        planned,
    )?;
    Ok(())
}
