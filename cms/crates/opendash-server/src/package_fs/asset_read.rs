use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::Read,
    path::Path,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AssetReadError {
    NotFound,
    Forbidden,
    TooLarge,
    Io,
}

pub(crate) fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

/// Reads an owned package file under `root/<slug>/<rel_path>` without comparing a DB SHA-256 digest.
/// Used for live-editable folder themes; plugins MUST keep calling `read_verified_package_asset`.
pub(crate) fn read_unhashed_theme_asset(
    root: &Path,
    slug: &str,
    rel_path: &str,
    max_bytes: usize,
) -> Result<Vec<u8>, AssetReadError> {
    if !opendash_core::package_storage::valid_package_slug(slug)
        || opendash_core::backup::validate_safe_relative_key(rel_path).is_err()
    {
        return Err(AssetReadError::Forbidden);
    }
    let file_path = root.join(slug).join(rel_path);
    let file = open_owned_regular_file_err(root, &file_path)?;
    let mut bytes = Vec::new();
    file.take(max_bytes as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| AssetReadError::Io)?;
    if bytes.len() > max_bytes {
        return Err(AssetReadError::TooLarge);
    }
    Ok(bytes)
}

/// Callers hold the package read gate while loading the descriptor and owning file.
pub(crate) fn read_verified_package_asset(
    root: &Path,
    slug: &str,
    relative_path: &str,
    expected: &str,
    max_bytes: usize,
) -> Option<Vec<u8>> {
    if !opendash_core::package_storage::valid_package_slug(slug)
        || opendash_core::backup::validate_safe_relative_key(relative_path).is_err()
        || !opendash_core::backup::is_valid_sha256_hex(expected)
    {
        return None;
    }
    let file_path = root.join(slug).join(relative_path);
    let file = open_owned_regular_file(root, &file_path)?;
    let mut bytes = Vec::new();
    file.take(max_bytes as u64 + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    (bytes.len() <= max_bytes && format!("{:x}", Sha256::digest(&bytes)) == expected)
        .then_some(bytes)
}

fn open_owned_regular_file_err(root: &Path, file_path: &Path) -> Result<File, AssetReadError> {
    if !file_path.starts_with(root) {
        return Err(AssetReadError::Forbidden);
    }
    for part in file_path
        .ancestors()
        .take_while(|part| part.starts_with(root))
    {
        if let Err(_err) = crate::secrets::ensure_no_reparse_or_symlink(part) {
            if matches!(fs::symlink_metadata(part), Err(e) if e.kind() == std::io::ErrorKind::NotFound)
            {
                continue;
            }
            return Err(AssetReadError::Forbidden);
        }
    }
    let meta = match fs::symlink_metadata(file_path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(AssetReadError::NotFound),
        Err(_) => return Err(AssetReadError::Io),
    };
    if meta.file_type().is_symlink() || !meta.is_file() {
        return Err(AssetReadError::Forbidden);
    }
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem::FILE_FLAG_OPEN_REPARSE_POINT;
        options.custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
    }
    let file = options.open(file_path).map_err(|err| {
        if err.kind() == std::io::ErrorKind::NotFound {
            AssetReadError::NotFound
        } else {
            #[cfg(unix)]
            if err.raw_os_error() == Some(libc::ELOOP) {
                return AssetReadError::Forbidden;
            }
            AssetReadError::Io
        }
    })?;
    let opened_meta = file.metadata().map_err(|_| AssetReadError::Io)?;
    if !opened_meta.is_file() {
        return Err(AssetReadError::Forbidden);
    }
    Ok(file)
}

/// Opens a regular file resolved from a trusted descriptor beneath its storage root.
pub(crate) fn open_owned_regular_file(root: &Path, file_path: &Path) -> Option<File> {
    open_owned_regular_file_err(root, file_path).ok()
}

pub(crate) fn read_bounded_owned_file(
    root: &Path,
    file_path: &Path,
    max_bytes: usize,
) -> Option<Vec<u8>> {
    let file = open_owned_regular_file(root, file_path)?;
    let mut bytes = Vec::new();
    file.take(max_bytes as u64 + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    (bytes.len() <= max_bytes).then_some(bytes)
}
