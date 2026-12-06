//! Automatic `.po` -> `.mo` compilation and sidecar sync for themes and plugins.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

use opendash_core::l10n::compile_po_to_mo;

use crate::{
    error::{ApiError, ApiResult},
    package_fs::{ensure_safe_parent_dirs, remove_file, write_file_atomic},
};

#[derive(Debug, Clone)]
pub struct L10nSyncError {
    pub file: String,
    pub code: &'static str,
    pub message: String,
}

#[derive(Debug, Clone, Default)]
pub struct L10nMapSyncPlan {
    pub sidecars_to_write: Vec<(String, Vec<u8>)>,
    pub sidecars_to_delete: Vec<String>,
}

impl L10nMapSyncPlan {
    pub fn is_empty(&self) -> bool {
        self.sidecars_to_write.is_empty() && self.sidecars_to_delete.is_empty()
    }
}

pub fn is_po_rel(rel: &str) -> Option<&str> {
    let rest = rel.strip_prefix("languages/")?;
    let stem = rest.strip_suffix(".po")?;
    (!stem.is_empty()
        && !stem.contains('/')
        && !stem.contains('\\')
        && !stem.starts_with('.')
        && rest.is_ascii())
    .then_some(stem)
}

pub fn is_mo_rel(rel: &str) -> Option<&str> {
    let rest = rel.strip_prefix("languages/")?;
    let stem = rest.strip_suffix(".mo")?;
    (!stem.is_empty()
        && !stem.contains('/')
        && !stem.contains('\\')
        && !stem.starts_with('.')
        && rest.is_ascii())
    .then_some(stem)
}

fn compile_po_bytes(rel: &str, bytes: &[u8]) -> Result<Vec<u8>, L10nSyncError> {
    let src = std::str::from_utf8(bytes).map_err(|_| L10nSyncError {
        file: rel.to_owned(),
        code: "invalid_utf8",
        message: "Localization .po file must be valid UTF-8.".to_owned(),
    })?;
    compile_po_to_mo(src).map_err(|err| L10nSyncError {
        file: rel.to_owned(),
        code: "invalid_po",
        message: format!("Invalid .po file '{rel}': {}", err.message),
    })
}

fn check_package_caps(
    files: &BTreeMap<String, Vec<u8>>,
    trigger_file: &str,
    max_l10n_files: usize,
    max_total_files: Option<usize>,
    max_total_bytes: Option<usize>,
) -> Result<(), L10nSyncError> {
    let l10n_count = files
        .keys()
        .filter(|k| k.starts_with("languages/"))
        .count();
    if l10n_count > max_l10n_files {
        return Err(L10nSyncError {
            file: trigger_file.to_owned(),
            code: "too_many_l10n_files",
            message: format!(
                "Localization files in languages/ would exceed limit of {max_l10n_files} files when generating compiled .mo sidecar."
            ),
        });
    }
    if let Some(max_files) = max_total_files
        && files.len() > max_files
    {
        return Err(L10nSyncError {
            file: trigger_file.to_owned(),
            code: "too_many_files",
            message: format!(
                "Total package file count would exceed limit of {max_files} files when generating compiled .mo sidecar."
            ),
        });
    }
    if let Some(max_bytes) = max_total_bytes {
        let total_bytes: usize = files.values().map(Vec::len).sum();
        if total_bytes > max_bytes {
            return Err(L10nSyncError {
                file: trigger_file.to_owned(),
                code: "package_too_large",
                message: format!(
                    "Total package size would exceed limit of {max_bytes} bytes when generating compiled .mo sidecar."
                ),
            });
        }
    }
    Ok(())
}

/// Synchronizes `.mo` sidecars in an in-memory file map for write/delete operations
/// before running full package validation.
pub fn sync_po_mo_in_sim_map(
    files: &mut BTreeMap<String, Vec<u8>>,
    written_paths: &BTreeSet<String>,
    deleted_paths: &BTreeSet<String>,
    max_l10n_files: usize,
    max_file_bytes: Option<usize>,
    max_total_files: Option<usize>,
    max_total_bytes: Option<usize>,
) -> Result<L10nMapSyncPlan, L10nSyncError> {
    let mut plan = L10nMapSyncPlan::default();

    for del in deleted_paths {
        let Some(stem) = is_po_rel(del) else {
            continue;
        };
        let canonical_mo = format!("languages/{stem}.mo");
        if written_paths
            .iter()
            .any(|w| w.eq_ignore_ascii_case(&canonical_mo))
        {
            continue;
        }
        let matching_keys: Vec<String> = files
            .keys()
            .filter(|k| k.eq_ignore_ascii_case(&canonical_mo))
            .cloned()
            .collect();
        for key in matching_keys {
            files.remove(&key);
            if !plan.sidecars_to_delete.contains(&key) {
                plan.sidecars_to_delete.push(key);
            }
        }
    }

    for rel in written_paths {
        let Some(stem) = is_po_rel(rel) else {
            continue;
        };
        let canonical_mo = format!("languages/{stem}.mo");
        let mo_explicitly_touched = written_paths
            .iter()
            .chain(deleted_paths.iter())
            .any(|p| p.eq_ignore_ascii_case(&canonical_mo));
        if mo_explicitly_touched {
            continue;
        }
        let Some(po_bytes) = files.get(rel).cloned() else {
            continue;
        };
        if let Some(cap) = max_file_bytes
            && po_bytes.len() > cap
        {
            return Err(L10nSyncError {
                file: rel.clone(),
                code: "l10n_file_too_large",
                message: format!("Localization file '{rel}' exceeds limit of {cap} bytes."),
            });
        }
        let mo_bytes = compile_po_bytes(rel, &po_bytes)?;
        if let Some(cap) = max_file_bytes
            && mo_bytes.len() > cap
        {
            return Err(L10nSyncError {
                file: rel.clone(),
                code: "compiled_mo_too_large",
                message: format!(
                    "Compiled .mo for '{rel}' exceeds limit of {cap} bytes."
                ),
            });
        }
        let existing_keys: Vec<String> = files
            .keys()
            .filter(|k| k.eq_ignore_ascii_case(&canonical_mo))
            .cloned()
            .collect();
        for key in existing_keys {
            files.remove(&key);
            if key != canonical_mo && !plan.sidecars_to_delete.contains(&key) {
                plan.sidecars_to_delete.push(key);
            }
        }
        files.insert(canonical_mo.clone(), mo_bytes.clone());
        plan.sidecars_to_write.push((canonical_mo, mo_bytes));
        check_package_caps(
            files,
            rel,
            max_l10n_files,
            max_total_files,
            max_total_bytes,
        )?;
    }

    Ok(plan)
}

/// Synchronizes every `.po` on disk with its compiled `.mo` during `reload_theme` / `reload_plugin`.
pub fn sync_po_mo_in_reload_map(
    files: &mut BTreeMap<String, Vec<u8>>,
    max_l10n_files: usize,
    max_file_bytes: Option<usize>,
    max_total_files: Option<usize>,
    max_total_bytes: Option<usize>,
) -> Result<L10nMapSyncPlan, L10nSyncError> {
    let mut plan = L10nMapSyncPlan::default();
    let po_entries: Vec<(String, String)> = files
        .keys()
        .filter_map(|k| is_po_rel(k).map(|stem| (k.clone(), stem.to_owned())))
        .collect();

    for (po_rel, stem) in po_entries {
        let Some(po_bytes) = files.get(&po_rel).cloned() else {
            continue;
        };
        if let Some(cap) = max_file_bytes
            && po_bytes.len() > cap
        {
            return Err(L10nSyncError {
                file: po_rel,
                code: "l10n_file_too_large",
                message: format!("Localization file exceeds limit of {cap} bytes."),
            });
        }
        let mo_bytes = compile_po_bytes(&po_rel, &po_bytes)?;
        if let Some(cap) = max_file_bytes
            && mo_bytes.len() > cap
        {
            return Err(L10nSyncError {
                file: po_rel,
                code: "compiled_mo_too_large",
                message: format!("Compiled .mo exceeds limit of {cap} bytes."),
            });
        }
        let canonical_mo = format!("languages/{stem}.mo");
        let existing_keys: Vec<String> = files
            .keys()
            .filter(|k| k.eq_ignore_ascii_case(&canonical_mo))
            .cloned()
            .collect();
        if existing_keys.len() == 1
            && existing_keys[0] == canonical_mo
            && files.get(&canonical_mo) == Some(&mo_bytes)
        {
            continue;
        }
        for key in existing_keys {
            files.remove(&key);
            if key != canonical_mo && !plan.sidecars_to_delete.contains(&key) {
                plan.sidecars_to_delete.push(key);
            }
        }
        files.insert(canonical_mo.clone(), mo_bytes.clone());
        plan.sidecars_to_write.push((canonical_mo, mo_bytes));
        check_package_caps(
            files,
            &po_rel,
            max_l10n_files,
            max_total_files,
            max_total_bytes,
        )?;
    }

    Ok(plan)
}

/// Applies sidecar deletions and atomic writes inside the package write lock with best-effort rollback.
pub fn apply_l10n_plan_on_disk(dir: &Path, plan: &L10nMapSyncPlan) -> ApiResult<()> {
    if plan.is_empty() {
        return Ok(());
    }
    let mut backups: Vec<(String, Option<Vec<u8>>)> = Vec::new();
    for rel in &plan.sidecars_to_delete {
        let p = dir.join(rel);
        if p.exists() {
            backups.push((rel.clone(), fs::read(&p).ok()));
        }
    }
    for (rel, _) in &plan.sidecars_to_write {
        let p = dir.join(rel);
        backups.push((rel.clone(), if p.exists() { fs::read(&p).ok() } else { None }));
    }

    let apply_res: ApiResult<()> = (|| {
        for rel in &plan.sidecars_to_delete {
            let p = dir.join(rel);
            if p.exists() {
                remove_file(&p).map_err(crate::package_fs::io_error)?;
            }
        }
        for (rel, bytes) in &plan.sidecars_to_write {
            let p = dir.join(rel);
            ensure_safe_parent_dirs(dir, &p)?;
            write_file_atomic(&p, bytes)?;
        }
        Ok(())
    })();

    if apply_res.is_err() {
        for (rel, prev) in backups.into_iter().rev() {
            let p = dir.join(&rel);
            match prev {
                Some(old_bytes) => {
                    let _ = ensure_safe_parent_dirs(dir, &p);
                    let _ = write_file_atomic(&p, &old_bytes);
                }
                None => {
                    if p.exists() {
                        let _ = remove_file(&p);
                    }
                }
            }
        }
    }
    apply_res
}

/// Atomically writes `primary_rel` and applies compiled `.mo` sidecars with rollback on failure.
pub fn write_primary_and_l10n_sidecars(
    dir: &Path,
    primary_rel: &str,
    primary_bytes: &[u8],
    plan: &L10nMapSyncPlan,
) -> ApiResult<()> {
    let target = dir.join(primary_rel);
    let prev_primary = if target.exists() {
        fs::read(&target).ok()
    } else {
        None
    };
    ensure_safe_parent_dirs(dir, &target)?;
    write_file_atomic(&target, primary_bytes)?;
    if let Err(err) = apply_l10n_plan_on_disk(dir, plan) {
        match prev_primary {
            Some(old) => {
                let _ = write_file_atomic(&target, &old);
            }
            None => {
                let _ = remove_file(&target);
            }
        }
        return Err(err);
    }
    Ok(())
}

/// Removes `primary_rel` and any paired `.mo` sidecars on disk.
pub fn remove_primary_and_l10n_sidecars(
    dir: &Path,
    primary_rel: &str,
    plan: &L10nMapSyncPlan,
) -> ApiResult<()> {
    let target = dir.join(primary_rel);
    let prev_primary = if target.exists() {
        fs::read(&target).ok()
    } else {
        None
    };
    remove_file(&target).map_err(crate::package_fs::io_error)?;
    if let Err(err) = apply_l10n_plan_on_disk(dir, plan) {
        if let Some(old) = prev_primary {
            let _ = ensure_safe_parent_dirs(dir, &target);
            let _ = write_file_atomic(&target, &old);
        }
        return Err(err);
    }
    Ok(())
}
