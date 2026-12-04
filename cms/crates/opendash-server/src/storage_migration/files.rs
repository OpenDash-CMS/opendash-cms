use super::*;
use crate::package_fs::{hash_file, io_error, sync_dir};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
};

pub fn scan_site(paths: &SitePaths) -> ApiResult<Vec<FileEntry>> {
    fn scan(root: &Path, dir: &Path, out: &mut Vec<FileEntry>) -> ApiResult<()> {
        crate::secrets::ensure_no_reparse_or_symlink(dir)?;
        for item in fs::read_dir(dir).map_err(io_error)? {
            let path = item.map_err(io_error)?.path();
            crate::secrets::ensure_no_reparse_or_symlink(&path)?;
            let m = fs::symlink_metadata(&path).map_err(io_error)?;
            if m.is_dir() {
                scan(root, &path, out)?;
            } else if m.is_file() {
                if out.len() >= 100000 {
                    return Err(ApiError::conflict("Inventory exceeds 100000 files"));
                }
                let key = path
                    .strip_prefix(root)
                    .map_err(io_error)?
                    .to_str()
                    .ok_or_else(|| io_error("Non-UTF8 source path"))?
                    .replace('\\', "/");
                opendash_core::backup::validate_safe_relative_key(&key)
                    .map_err(ApiError::conflict)?;
                out.push(FileEntry {
                    key,
                    sha256: hash_file(&path)?,
                    size: m.len(),
                });
            } else {
                return Err(ApiError::conflict("Unexpected source filesystem object"));
            }
        }
        Ok(())
    }
    let mut files = Vec::new();
    for name in [
        "themes",
        "plugins",
        "uploads",
        "database/secrets",
        "config",
        "languages",
    ] {
        let dir = paths.site_root().join(name);
        if dir.exists() {
            scan(paths.site_root(), &dir, &mut files)?;
        }
    }
    files.sort_by(|a, b| a.key.cmp(&b.key));
    Ok(files)
}
pub fn validate_key(key: &str) -> ApiResult<()> {
    opendash_core::backup::validate_safe_relative_key(key).map_err(ApiError::bad_request)
}
pub fn copy_verified(source: &Path, target: &Path, expected: &str, size: u64) -> ApiResult<()> {
    crate::secrets::ensure_no_reparse_or_symlink(source)?;
    crate::secrets::ensure_no_reparse_or_symlink(target)?;
    if target.exists() {
        if hash_file(target)? == expected && fs::metadata(target).map_err(io_error)?.len() == size {
            return Ok(());
        }
        return Err(ApiError::conflict(format!(
            "Destination differs: {}",
            target.display()
        )));
    }
    if fs::metadata(source).map_err(io_error)?.len() != size || hash_file(source)? != expected {
        return Err(ApiError::conflict("Source changed since plan"));
    }
    let parent = target
        .parent()
        .ok_or_else(|| io_error("Missing destination parent"))?;
    let durable_parent = crate::package_fs::nearest_existing_directory(parent)?;
    crate::secrets::ensure_private_directory_tree(parent)?;
    let temp = copy_temp_path(target, expected)?;
    crate::secrets::ensure_no_reparse_or_symlink(&temp)?;
    if temp.exists() {
        fs::remove_file(&temp).map_err(io_error)?;
    }
    let result: ApiResult<()> = (|| {
        let mut src = File::open(source).map_err(io_error)?;
        let mut dst = crate::secrets::create_private_file(&temp)?;
        let mut buffer = [0u8; 65536];
        loop {
            let n = src.read(&mut buffer).map_err(io_error)?;
            if n == 0 {
                break;
            }
            dst.write_all(&buffer[..n]).map_err(io_error)?;
        }
        dst.sync_all().map_err(io_error)?;
        drop(dst);
        if hash_file(&temp)? != expected {
            return Err(ApiError::conflict("Copy verification failed"));
        }
        crate::package_fs::rename(&temp, target).map_err(io_error)?;
        crate::package_fs::sync_directory_chain(parent, &durable_parent)
    })();
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}
pub fn verify_entries(root: &Path, entries: &[FileEntry]) -> ApiResult<()> {
    for entry in entries {
        validate_key(&entry.key)?;
        let p = root.join(&entry.key);
        if hash_file(&p)? != entry.sha256 || fs::metadata(p).map_err(io_error)?.len() != entry.size
        {
            return Err(ApiError::conflict(format!(
                "File verification mismatch: {}",
                entry.key
            )));
        }
    }
    Ok(())
}
pub fn write_private<T: Serialize>(path: &Path, value: &T) -> ApiResult<()> {
    crate::package_fs::write_json(path, value)
}
pub fn read_private<T: serde::de::DeserializeOwned>(path: &Path) -> ApiResult<T> {
    crate::package_fs::read_json(path)
}
pub fn ensure_external_destination(paths: &SitePaths, target: &Path) -> ApiResult<()> {
    let target = if target.exists() {
        fs::canonicalize(target).map_err(io_error)?
    } else {
        let parent = target
            .parent()
            .ok_or_else(|| io_error("Destination needs parent"))?;
        fs::canonicalize(parent).map_err(io_error)?.join(
            target
                .file_name()
                .ok_or_else(|| io_error("Invalid destination"))?,
        )
    };
    let site_root = fs::canonicalize(paths.site_root()).map_err(io_error)?;
    for name in ["themes", "plugins", "uploads", "database", "runtime"] {
        if target.starts_with(site_root.join(name)) {
            return Err(ApiError::bad_request(
                "Recovery destination overlaps managed data",
            ));
        }
    }
    if target == site_root {
        return Err(ApiError::bad_request("Destination is the source site"));
    }
    Ok(())
}

pub fn copy_temp_path(target: &Path, expected: &str) -> ApiResult<PathBuf> {
    use sha2::{Digest, Sha256};
    let parent = target
        .parent()
        .ok_or_else(|| io_error("Missing copy parent"))?;
    let identity = format!(
        "{}:{expected}",
        target
            .file_name()
            .ok_or_else(|| io_error("Missing copy filename"))?
            .to_string_lossy()
    );
    Ok(parent.join(format!(".copy-{:x}", Sha256::digest(identity.as_bytes()))))
}

/// Normalize an existing parent before overlap checks; lexical `..` is not an ownership boundary.
pub fn canonical_destination(target: &Path) -> ApiResult<PathBuf> {
    if target.exists() {
        return fs::canonicalize(target).map_err(io_error);
    }
    let parent = target
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    Ok(fs::canonicalize(parent).map_err(io_error)?.join(
        target
            .file_name()
            .ok_or_else(|| io_error("Invalid destination"))?,
    ))
}
