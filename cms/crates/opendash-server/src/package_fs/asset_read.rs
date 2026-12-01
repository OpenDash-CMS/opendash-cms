use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::Read,
    path::Path,
};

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

/// Opens a regular file resolved from a trusted descriptor beneath its storage root.
pub(crate) fn open_owned_regular_file(root: &Path, file_path: &Path) -> Option<File> {
    if !file_path.starts_with(root) {
        return None;
    }
    for part in file_path
        .ancestors()
        .take_while(|part| part.starts_with(root))
    {
        crate::secrets::ensure_no_reparse_or_symlink(part).ok()?;
    }
    if !fs::symlink_metadata(file_path).ok()?.is_file() {
        return None;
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
    let file = options.open(file_path).ok()?;
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    Some(file)
}
