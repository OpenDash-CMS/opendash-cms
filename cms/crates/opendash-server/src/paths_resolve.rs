use std::ffi::OsStr;
use std::io;
use std::path::{Path, PathBuf};

/// Resolves an OpenDash site root when neither `--site` nor `OPENDASH_SITE_ROOT`
/// was supplied explicitly, guarding shared binary install directories against
/// accidental state writes.
pub(crate) fn resolve_auto_site_root(
    executable_dir: &Path,
    invoked_arg0: Option<&OsStr>,
    cwd: &Path,
) -> io::Result<PathBuf> {
    if let Some(workspace_root) = workspace_dev_site_root(executable_dir) {
        return Ok(workspace_root.to_path_buf());
    }
    if is_initialized_site_dir(cwd) {
        return Ok(cwd.to_path_buf());
    }
    let invoked_dir = invoked_arg0
        .map(Path::new)
        .and_then(Path::parent)
        .filter(|p| !p.as_os_str().is_empty());
    if is_shared_bin_dir(executable_dir) || invoked_dir.is_some_and(is_shared_bin_dir) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "No OpenDash site found in the current directory. Run 'opendash init <dir>' or pass '--site <dir>' / set OPENDASH_SITE_ROOT.",
        ));
    }
    Ok(executable_dir.to_path_buf())
}

pub(crate) fn is_initialized_site_dir(dir: &Path) -> bool {
    dir.join("config").join("site.json").is_file()
        || dir.join("database").join("opendash.sqlite").is_file()
}

pub(crate) fn workspace_dev_site_root(executable_dir: &Path) -> Option<&Path> {
    for directory in executable_dir.ancestors() {
        if directory.ends_with("cms/target")
            && let Some(cms) = directory.parent()
            && cms.join("Cargo.toml").is_file()
            && let Some(site) = cms.parent()
        {
            return Some(site);
        }
    }
    None
}

pub(crate) fn is_shared_bin_dir(dir: &Path) -> bool {
    let raw = dir.to_string_lossy();
    let stripped = raw.strip_prefix(r"\\?\").unwrap_or(&raw);
    let mut norm = stripped.replace('\\', "/");
    while norm.len() > 1 && norm.ends_with('/') {
        norm.pop();
    }
    let lower = norm.to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        "/bin" | "/usr/bin" | "/usr/local/bin" | "/opt/homebrew/bin" | "/usr/local/lib/opendash"
    ) {
        return true;
    }
    if lower.starts_with("/usr/local/lib/opendash/") || lower.ends_with("/.local/bin") {
        return true;
    }
    if lower
        .split('/')
        .any(|segment| segment.starts_with(".cargo-target-"))
    {
        return true;
    }
    lower.ends_with("/opendash/bin")
        || lower.ends_with("/programs/opendash/bin")
        || lower.ends_with("/program files/opendash")
        || lower.ends_with("/program files/opendash/bin")
}

pub(crate) fn validate_site_paths_read_only(paths: &crate::paths::SitePaths) -> io::Result<()> {
    let cwd = std::env::current_dir()?;
    let abs_site_root = if paths.site_root().is_absolute() {
        paths.site_root().to_path_buf()
    } else {
        cwd.join(paths.site_root())
    };
    let abs_db_path = if paths.db_path().is_absolute() {
        paths.db_path().to_path_buf()
    } else {
        cwd.join(paths.db_path())
    };
    crate::paths::reject_reparse_or_symlink_ancestors(&abs_site_root)?;
    crate::paths::reject_reparse_or_symlink_ancestors(&abs_db_path)?;
    crate::paths::reject_reparse_or_symlink_entry(&abs_site_root)?;
    crate::paths::reject_reparse_or_symlink_entry(&abs_db_path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(label: &str) -> Self {
            let unique = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let p = std::env::temp_dir().join(format!(
                "od-paths-res-{label}-{}-{unique}",
                std::process::id()
            ));
            fs::create_dir_all(&p).unwrap();
            Self(p)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn resolves_initialized_cwd_and_guards_shared_bin_dirs() {
        assert!(is_shared_bin_dir(Path::new("/usr/local/bin")));
        assert!(is_shared_bin_dir(Path::new("/home/alice/.local/bin/")));
        assert!(is_shared_bin_dir(Path::new(
            "/usr/local/lib/opendash/v0.1.1"
        )));
        assert!(is_shared_bin_dir(Path::new(
            r"\\?\C:\Users\Alice\AppData\Local\OpenDash\bin"
        )));
        assert!(is_shared_bin_dir(Path::new(
            "/worktrees/.cargo-target-orion/debug"
        )));
        assert!(is_shared_bin_dir(Path::new(
            r"\\?\C:\worktrees\.cargo-target-forge\debug\deps"
        )));
        assert!(!is_shared_bin_dir(Path::new("/opt/my-portable-site")));

        let cache_dir = Path::new("/worktrees/.cargo-target-orion/debug");
        let cache_err = resolve_auto_site_root(cache_dir, None, &empty_cwd.0).unwrap_err();
        assert_eq!(cache_err.kind(), io::ErrorKind::InvalidInput);

        let bin_dir = Path::new("/usr/local/bin");
        let empty_cwd = TempDir::new("empty-cwd");
        let err = resolve_auto_site_root(bin_dir, None, &empty_cwd.0).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidInput);

        let site_cwd = TempDir::new("init-cwd");
        fs::create_dir_all(site_cwd.0.join("config")).unwrap();
        fs::write(site_cwd.0.join("config/site.json"), "{}").unwrap();
        assert_eq!(
            resolve_auto_site_root(bin_dir, None, &site_cwd.0).unwrap(),
            site_cwd.0
        );

        let portable = TempDir::new("portable");
        assert_eq!(
            resolve_auto_site_root(&portable.0, None, &empty_cwd.0).unwrap(),
            portable.0
        );
    }
}
