//! Bounded retries for Windows sharing violations; never replace rename with a copy.
use std::{fs, io, io::Write, path::Path};

use crate::error::{ApiError, ApiResult};

#[cfg(any(windows, test))]
fn bounded_sharing_retry<T>(
    mut operation: impl FnMut() -> io::Result<T>,
    mut pause: impl FnMut(std::time::Duration),
) -> io::Result<T> {
    for attempt in 0..5 {
        match operation() {
            Err(error) if matches!(error.raw_os_error(), Some(32 | 33)) && attempt < 4 => {
                pause(std::time::Duration::from_millis(25 << attempt));
            }
            result => return result,
        }
    }
    unreachable!("the final attempt always returns")
}
#[cfg(windows)]
fn sharing_retry<T>(operation: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    bounded_sharing_retry(operation, std::thread::sleep)
}
#[cfg(not(windows))]
fn sharing_retry<T>(mut operation: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    operation()
}
pub(crate) fn rename(from: impl AsRef<Path>, to: impl AsRef<Path>) -> io::Result<()> {
    sharing_retry(|| fs::rename(from.as_ref(), to.as_ref()))
}
pub(crate) fn remove_dir_all(path: impl AsRef<Path>) -> io::Result<()> {
    sharing_retry(|| fs::remove_dir_all(path.as_ref()))
}

pub(crate) fn remove_file(path: impl AsRef<Path>) -> io::Result<()> {
    sharing_retry(|| fs::remove_file(path.as_ref()))
}

pub(crate) fn ensure_safe_parent_dirs(base_dir: &Path, target: &Path) -> ApiResult<()> {
    let parent = target
        .parent()
        .ok_or_else(|| ApiError::bad_request("Invalid file path."))?;
    let rel_parent = parent
        .strip_prefix(base_dir)
        .map_err(|_| ApiError::bad_request("The path escapes the package directory."))?;
    let mut cur = base_dir.to_path_buf();
    crate::secrets::ensure_no_reparse_or_symlink(&cur)
        .map_err(|_| ApiError::bad_request("The package folder contains an invalid symlink."))?;
    for comp in rel_parent.components() {
        cur.push(comp);
        if fs::symlink_metadata(&cur).is_ok() {
            crate::secrets::ensure_no_reparse_or_symlink(&cur).map_err(|_| {
                ApiError::bad_request("The parent directory contains an invalid symlink.")
            })?;
            if !cur.is_dir() {
                return Err(ApiError::conflict(
                    "The parent path conflicts with an existing file.",
                ));
            }
        } else {
            fs::create_dir(&cur).map_err(super::io_error)?;
        }
    }
    Ok(())
}

pub(crate) fn write_file_atomic(target: &Path, bytes: &[u8]) -> ApiResult<()> {
    let parent = target
        .parent()
        .ok_or_else(|| ApiError::bad_request("Invalid file path."))?;
    let tmp_name = format!(
        ".opendash-edit-{}.tmp",
        crate::auth::generate_random_token()
    );
    let tmp = parent.join(tmp_name);
    let mut file = fs::File::create(&tmp).map_err(super::io_error)?;
    file.write_all(bytes).map_err(super::io_error)?;
    super::maybe_sync_file(&file).map_err(super::io_error)?;
    drop(file);
    rename(&tmp, target).map_err(super::io_error)?;
    Ok(())
}

#[cfg(test)]
#[test]
fn sharing_retry_is_bounded_and_permanent_errors_fail_immediately() {
    let mut attempts = 0;
    let mut waits = vec![];
    let result: io::Result<()> = bounded_sharing_retry(
        || {
            attempts += 1;
            Err(io::Error::from_raw_os_error(32))
        },
        |d| waits.push(d.as_millis()),
    );
    assert_eq!(result.unwrap_err().raw_os_error(), Some(32));
    assert_eq!(attempts, 5);
    assert_eq!(waits, vec![25, 50, 100, 200]);
    let mut attempts = 0;
    let result: io::Result<()> = bounded_sharing_retry(
        || {
            attempts += 1;
            Err(io::Error::from_raw_os_error(5))
        },
        |_| panic!("permanent errors cannot retry"),
    );
    assert_eq!(result.unwrap_err().raw_os_error(), Some(5));
    assert_eq!(attempts, 1);
    let mut attempts = 0;
    let result = bounded_sharing_retry(
        || {
            attempts += 1;
            if attempts < 3 {
                Err(io::Error::from_raw_os_error(33))
            } else {
                Ok(7)
            }
        },
        |_| {},
    );
    assert_eq!(result.unwrap(), 7);
    assert_eq!(attempts, 3);
}
