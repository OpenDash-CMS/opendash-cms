//! Metadata-only theme directory fingerprint helper (symlink checks run before ignore).

use std::{fs, path::Path};

use sha2::{Digest, Sha256};

use crate::error::{ApiError, ApiResult};

/// Computes a metadata-only fingerprint over all non-ignored files in a theme directory.
/// Always enforces `ensure_no_reparse_or_symlink` BEFORE ignoring entries.
pub(crate) fn compute_theme_dir_fingerprint(theme_dir: &Path) -> ApiResult<String> {
    crate::secrets::ensure_no_reparse_or_symlink(theme_dir)
        .map_err(|_| ApiError::bad_request("The theme folder contains an invalid symlink."))?;
    let mut records = Vec::new();
    collect_fingerprint_entries(theme_dir, theme_dir, 0, &mut records)?;
    records.sort();
    let mut h = Sha256::new();
    for line in records {
        h.update(line.as_bytes());
        h.update([0u8]);
    }
    let digest = h.finalize();
    Ok(digest.iter().map(|b| format!("{b:02x}")).collect())
}

fn collect_fingerprint_entries(
    root: &Path,
    dir: &Path,
    depth: usize,
    out: &mut Vec<String>,
) -> ApiResult<()> {
    if depth > crate::theme::MAX_THEME_DIR_DEPTH {
        return Err(ApiError::bad_request(
            "The theme directory exceeds the maximum depth.",
        ));
    }
    let rd =
        fs::read_dir(dir).map_err(|_| ApiError::conflict("Could not read the theme directory."))?;
    for entry in rd {
        let entry =
            entry.map_err(|_| ApiError::conflict("Could not read a theme directory entry."))?;
        let path = entry.path();
        crate::secrets::ensure_no_reparse_or_symlink(&path)
            .map_err(|_| ApiError::bad_request("The theme folder contains an invalid symlink."))?;
        let rel = path
            .strip_prefix(root)
            .ok()
            .and_then(|p| p.to_str())
            .map(|s| s.replace('\\', "/"))
            .ok_or_else(|| ApiError::bad_request("Invalid theme path."))?;
        let meta = fs::symlink_metadata(&path)
            .map_err(|_| ApiError::conflict("Could not read theme directory entry metadata."))?;
        if meta.file_type().is_symlink() {
            return Err(ApiError::bad_request(
                "The theme folder contains an invalid symlink.",
            ));
        }
        if crate::theme::is_ignored_theme_entry(&rel, meta.is_dir()) {
            continue;
        }
        if meta.is_dir() {
            collect_fingerprint_entries(root, &path, depth + 1, out)?;
        } else if meta.is_file() {
            out.push(metadata_signature(&rel, &meta));
        } else {
            return Err(ApiError::bad_request(
                "The theme directory contains a non-regular file.",
            ));
        }
    }
    Ok(())
}

fn metadata_signature(rel: &str, meta: &fs::Metadata) -> String {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        format!(
            "{}:{}:{}.{}:{}.{}:{}:{}",
            rel,
            meta.len(),
            meta.mtime(),
            meta.mtime_nsec(),
            meta.ctime(),
            meta.ctime_nsec(),
            meta.dev(),
            meta.ino()
        )
    }
    #[cfg(not(unix))]
    {
        let mtime = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        format!("{rel}:{}:{mtime}", meta.len())
    }
}
