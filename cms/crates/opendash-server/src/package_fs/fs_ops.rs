//! Bounded retries for Windows sharing violations; never replace rename with a copy.
use std::{fs, io, path::Path};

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
