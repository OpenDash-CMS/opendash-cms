//! Conservative preflight on the destination volume. Copy errors still leave sources intact.
use super::*;
use crate::package_fs::io_error;

pub fn require_capacity(destination: &Path, bytes: u64) -> ApiResult<()> {
    let mut ancestor = destination;
    while !ancestor.exists() {
        ancestor = ancestor
            .parent()
            .ok_or_else(|| io_error("Missing destination volume"))?;
    }
    let available = available_bytes(ancestor)?;
    let required = bytes
        .checked_add(64 * 1024 * 1024)
        .ok_or_else(|| io_error("Capacity overflow"))?;
    if available < required {
        return Err(ApiError::conflict(format!(
            "Insufficient destination space: need {required} bytes, available {available}"
        )));
    }
    Ok(())
}

#[cfg(unix)]
fn available_bytes(path: &Path) -> ApiResult<u64> {
    use std::os::unix::ffi::OsStrExt;
    let path = std::ffi::CString::new(path.as_os_str().as_bytes()).map_err(io_error)?;
    let mut stat = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    // SAFETY: NUL-terminated path and writable correctly sized out-parameter.
    if unsafe { libc::statvfs(path.as_ptr(), stat.as_mut_ptr()) } != 0 {
        return Err(io_error(std::io::Error::last_os_error()));
    }
    let stat = unsafe { stat.assume_init() };
    Ok((stat.f_bavail as u64).saturating_mul(stat.f_frsize as u64))
}

#[cfg(windows)]
fn available_bytes(path: &Path) -> ApiResult<u64> {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetDiskFreeSpaceExW(
            path: *const u16,
            available: *mut u64,
            total: *mut u64,
            free: *mut u64,
        ) -> i32;
    }
    let path: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut available = 0;
    // SAFETY: NUL-terminated UTF-16 path and valid output pointer; optional outputs are NULL.
    if unsafe {
        GetDiskFreeSpaceExW(
            path.as_ptr(),
            &mut available,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    } == 0
    {
        return Err(io_error(std::io::Error::last_os_error()));
    }
    Ok(available)
}
