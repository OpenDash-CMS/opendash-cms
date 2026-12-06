use std::{
    collections::BTreeSet,
    env,
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
};

use super::{absolutize, take_flag_value};
use crate::{
    paths::{SitePaths, reject_reparse_or_symlink_ancestors, reject_reparse_or_symlink_entry},
    paths_resolve::validate_site_paths_read_only,
    secrets::ensure_no_reparse_or_symlink,
    strip_os_prefix,
};

pub fn run_check_migration_subcommand(args: &[OsString]) -> i32 {
    match check_migration_inner(args) {
        Ok(canon_copy) => {
            println!(
                "{}",
                serde_json::json!({ "ok": true, "db": canon_copy.display().to_string() })
            );
            0
        }
        Err(err) => {
            println!("{}", serde_json::json!({ "ok": false, "error": err }));
            1
        }
    }
}

fn check_migration_inner(args: &[OsString]) -> Result<PathBuf, String> {
    let mut db_arg: Option<PathBuf> = None;
    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        if arg == "--db" {
            db_arg = Some(PathBuf::from(take_flag_value(args, &mut i, "--db")?));
        } else if let Some(rest) = strip_os_prefix(arg, "--db=") {
            if rest.is_empty() {
                return Err("Missing path after '--db='.".to_owned());
            }
            db_arg = Some(PathBuf::from(rest));
            i += 1;
        } else {
            return Err(format!(
                "Unknown argument '{}'. Usage: opendash check migration --db <temp_sqlite_path>",
                arg.to_string_lossy()
            ));
        }
    }
    let raw_copy = db_arg
        .ok_or_else(|| "Usage: opendash check migration --db <temp_sqlite_path>".to_owned())?;
    let abs_copy = absolutize(&raw_copy)?;

    reject_reparse_or_symlink_ancestors(&abs_copy).map_err(|e| e.to_string())?;
    reject_reparse_or_symlink_entry(&abs_copy).map_err(|e| e.to_string())?;
    let meta = fs::symlink_metadata(&abs_copy).map_err(|_| {
        format!(
            "Migration check requires an existing SQLite copy (not found: '{}').",
            abs_copy.display()
        )
    })?;
    if !meta.is_file() || meta.file_type().is_symlink() {
        return Err(format!(
            "'{}' must be a regular non-symlink SQLite file.",
            abs_copy.display()
        ));
    }
    for suffix in ["-wal", "-shm"] {
        let mut sibling = abs_copy.as_os_str().to_os_string();
        sibling.push(suffix);
        reject_reparse_or_symlink_entry(Path::new(&sibling)).map_err(|e| e.to_string())?;
    }

    let canon_copy = fs::canonicalize(&abs_copy)
        .map_err(|e| format!("Failed to canonicalize '{}': {e}", abs_copy.display()))?;

    if let Ok(paths) = SitePaths::from_env() {
        if let Ok(canon_root) = fs::canonicalize(paths.site_root())
            && canon_copy.starts_with(&canon_root)
        {
            return Err(format!(
                "Refusing migration dry-run inside configured site_root '{}'. Copy DB outside site_root.",
                canon_root.display()
            ));
        }
        if let Ok(canon_db) = fs::canonicalize(paths.db_path())
            && canon_copy == canon_db
        {
            return Err("Refusing migration dry-run against live database path.".to_owned());
        }
    }
    if let Some(env_db) = env::var_os("OPENDASH_DB_PATH")
        && let Ok(canon_env_db) = fs::canonicalize(Path::new(&env_db))
        && canon_copy == canon_env_db
    {
        return Err("Refusing migration dry-run against OPENDASH_DB_PATH.".to_owned());
    }

    crate::storage::upgrade_checks::dry_run_migration_on_copy(&canon_copy)?;
    Ok(canon_copy)
}

pub fn run_check_db_compat_subcommand(args: &[OsString]) -> i32 {
    match check_db_compat_inner(args) {
        Ok(report) => {
            println!(
                "{}",
                serde_json::json!({
                    "ok": true,
                    "checked_versions": report.checked_versions,
                    "max_applied_version": report.max_applied_version
                })
            );
            0
        }
        Err(err) => {
            println!("{}", serde_json::json!({ "ok": false, "error": err }));
            1
        }
    }
}

fn parse_manifest_migration_versions(manifest_path: &Path) -> Result<BTreeSet<i64>, String> {
    ensure_no_reparse_or_symlink(manifest_path).map_err(|e| e.1)?;
    let raw = fs::read(manifest_path)
        .map_err(|e| format!("Failed to read manifest '{}': {e}", manifest_path.display()))?;
    let json: serde_json::Value = serde_json::from_slice(&raw).map_err(|e| {
        format!(
            "Invalid JSON in manifest '{}': {e}",
            manifest_path.display()
        )
    })?;
    let map = json
        .get("migration_checksums")
        .and_then(|v| v.as_object())
        .ok_or_else(|| "Manifest missing 'migration_checksums' object.".to_owned())?;

    let mut versions = BTreeSet::new();
    for key in map.keys() {
        let digits: String = key.chars().take_while(char::is_ascii_digit).collect();
        if digits.is_empty() {
            return Err(format!(
                "Invalid migration filename key '{key}' in manifest migration_checksums."
            ));
        }
        let ver: i64 = digits
            .parse()
            .map_err(|_| format!("Invalid migration version number in key '{key}'."))?;
        versions.insert(ver);
    }
    if versions.is_empty() {
        return Err("Manifest 'migration_checksums' is empty.".to_owned());
    }
    Ok(versions)
}

fn check_db_compat_inner(
    args: &[OsString],
) -> Result<crate::storage::upgrade_checks::DbCompatReport, String> {
    let mut manifest_arg: Option<PathBuf> = None;
    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        if arg == "--manifest" {
            manifest_arg = Some(PathBuf::from(take_flag_value(args, &mut i, "--manifest")?));
        } else if let Some(rest) = strip_os_prefix(arg, "--manifest=") {
            if rest.is_empty() {
                return Err("Missing path after '--manifest='.".to_owned());
            }
            manifest_arg = Some(PathBuf::from(rest));
            i += 1;
        } else {
            return Err(format!(
                "Unknown argument '{}'. Usage: opendash check db-compat --manifest <release-manifest.json>",
                arg.to_string_lossy()
            ));
        }
    }

    let manifest_path = manifest_arg.ok_or_else(|| {
        "Usage: opendash check db-compat --manifest <release-manifest.json>".to_owned()
    })?;
    let expected_versions = parse_manifest_migration_versions(&manifest_path)?;
    let paths = SitePaths::from_env().map_err(|e| e.to_string())?;
    validate_site_paths_read_only(&paths).map_err(|e| e.to_string())?;
    let db_meta = fs::symlink_metadata(paths.db_path()).map_err(|_| {
        format!(
            "Site database does not exist yet at '{}'.",
            paths.db_path().display()
        )
    })?;
    if !db_meta.is_file() || db_meta.file_type().is_symlink() {
        return Err("Site database must be a regular non-symlink file.".to_owned());
    }
    crate::storage::upgrade_checks::verify_db_compat_with_manifest_versions(
        paths.db_path(),
        &expected_versions,
    )
}
