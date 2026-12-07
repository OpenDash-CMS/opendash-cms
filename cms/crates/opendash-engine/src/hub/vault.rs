use std::{
    collections::BTreeSet,
    fs,
    io::Write as _,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use opendash_core::{
    hub::{
        HUB_CURRENT_POINTER_FILE, HUB_PREV_POINTER_FILE, HUB_RELEASES_DIR, HubPackageUploadResult,
        HubVaultGcReport, valid_hub_generation_id, valid_sha256_lower,
    },
    updates::{
        MAX_PLUGIN_UPDATE_ZIP_BYTES, MAX_THEME_UPDATE_ZIP_BYTES, OfficialPackageKind,
        SemverVersion, UpdatesIndexV1,
    },
};
use serde_json::json;
use sha2::{Digest, Sha256};

use super::{
    cloud_feed_base_dir, hub_vault_root, random_hex_id, read_pointer_file,
    set_dir_permissions_private, set_file_permissions_public, updates_feed_base_dir,
};
use crate::{
    auth::SessionContext,
    error::{ApiError, ApiResult},
    package_fs::{ensure_safe_parent_dirs, hash_file, io_error, rename, sync_dir},
    secrets::ensure_no_reparse_or_symlink,
    state::AppState,
    storage::hub::{HubPackageUpsertInput, upsert_uploaded_package_entry},
    storage::package_installations::{plugin_draft, plugin_files, theme_draft},
};

const STALE_TEMP_SECS: u64 = 15 * 60;

pub(crate) struct VaultStats {
    pub zip_count: usize,
    pub total_bytes: u64,
    pub unreferenced_zips: usize,
}

pub(crate) fn vault_zip_path(site_root: &Path, kind: OfficialPackageKind, sha256: &str) -> PathBuf {
    let folder = match kind {
        OfficialPackageKind::Theme => "themes",
        OfficialPackageKind::Plugin => "plugins",
    };
    hub_vault_root(site_root)
        .join("packages")
        .join(folder)
        .join(format!("{sha256}.zip"))
}

pub(crate) fn ensure_vault_dirs(site_root: &Path) -> ApiResult<PathBuf> {
    let vault = hub_vault_root(site_root);
    ensure_safe_parent_dirs(&vault, &vault)?;
    set_dir_permissions_private(&vault)?;
    for sub in ["packages", "packages/themes", "packages/plugins"] {
        let dir = vault.join(sub);
        ensure_safe_parent_dirs(&vault, &dir)?;
        set_dir_permissions_private(&dir)?;
    }
    Ok(vault)
}

pub(crate) fn inspect_vault_stats(
    site_root: &Path,
    db_refs: &BTreeSet<(OfficialPackageKind, String)>,
    live_index: Option<&UpdatesIndexV1>,
) -> VaultStats {
    let mut live_refs = db_refs.clone();
    if let Some(index) = live_index {
        for pkg in &index.packages {
            if valid_sha256_lower(&pkg.zip_sha256) {
                live_refs.insert((pkg.kind, pkg.zip_sha256.clone()));
            }
        }
    }
    let mut stats = VaultStats {
        zip_count: 0,
        total_bytes: 0,
        unreferenced_zips: 0,
    };
    for kind in [OfficialPackageKind::Theme, OfficialPackageKind::Plugin] {
        let dir = vault_zip_path(site_root, kind, "x")
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_default();
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
                continue;
            };
            let Some(sha) = name.strip_suffix(".zip") else {
                continue;
            };
            if !valid_sha256_lower(sha) {
                continue;
            }
            let Ok(meta) = fs::symlink_metadata(&path) else {
                continue;
            };
            if meta.file_type().is_file() {
                stats.zip_count += 1;
                stats.total_bytes = stats.total_bytes.saturating_add(meta.len());
                if !live_refs.contains(&(kind, sha.to_owned())) {
                    stats.unreferenced_zips += 1;
                }
            }
        }
    }
    stats
}

struct ParsedPackageStaged {
    kind: OfficialPackageKind,
    package_id: String,
    title: String,
    description: Option<String>,
    version: String,
    min_cms_version: Option<String>,
    runtime_kind: Option<String>,
    zip_sha256: String,
    zip_size_bytes: u64,
    content_digest: String,
    incoming_path: PathBuf,
}

fn try_parse_package_zip(
    site_root: &Path,
    kind_override: Option<OfficialPackageKind>,
    raw_bytes: Vec<u8>,
) -> ApiResult<ParsedPackageStaged> {
    if raw_bytes.is_empty() {
        return Err(ApiError::bad_request("Package ZIP is empty."));
    }
    let zip_size_bytes = u64::try_from(raw_bytes.len())
        .map_err(|_| ApiError::bad_request("Package ZIP size overflow."))?;

    let mut is_theme = matches!(kind_override, Some(OfficialPackageKind::Theme));
    let mut is_plugin = matches!(kind_override, Some(OfficialPackageKind::Plugin));
    if kind_override.is_none() {
        let reader = std::io::Cursor::new(&raw_bytes);
        let archive = zip::ZipArchive::new(reader)
            .map_err(|_| ApiError::bad_request("Uploaded file is not a valid ZIP archive."))?;
        is_theme = archive.file_names().any(|res| {
            res.ok()
                .is_some_and(|n| n.strip_prefix("./").unwrap_or(&n) == "theme.json")
        });
        is_plugin = archive.file_names().any(|res| {
            res.ok()
                .is_some_and(|n| n.strip_prefix("./").unwrap_or(&n) == "manifest.json")
        });
        if is_theme && is_plugin {
            return Err(ApiError::bad_request(
                "Ambiguous package archive containing both theme.json and manifest.json.",
            ));
        }
        if !is_theme && !is_plugin {
            return Err(ApiError::bad_request(
                "Package ZIP must contain theme.json (theme) or manifest.json (plugin).",
            ));
        }
    }

    let zip_sha256 = format!("{:x}", Sha256::digest(&raw_bytes));
    let (kind, package_id, title, description, version, min_cms_version, runtime_kind, content_digest) =
        if is_theme {
            if zip_size_bytes > MAX_THEME_UPDATE_ZIP_BYTES {
                return Err(ApiError(
                    axum::http::StatusCode::PAYLOAD_TOO_LARGE,
                    "Theme ZIP exceeds 64 MiB limit.".into(),
                ));
            }
            let pkg = crate::theme::parse_theme_zip_detailed(&raw_bytes).map_err(|e| {
                match e.into_v2_zip_error() {
                    crate::package::V2ZipError::PayloadTooLarge(m) => {
                        ApiError(axum::http::StatusCode::PAYLOAD_TOO_LARGE, m.into())
                    }
                    crate::package::V2ZipError::BadRequest(m) => ApiError::bad_request(m),
                    crate::package::V2ZipError::SourceDiagnostic(m) => ApiError::bad_request(m),
                }
            })?;
            let _semver = SemverVersion::parse(&pkg.manifest.version).map_err(|_| {
                ApiError::unprocessable("Theme manifest version must be valid SemVer 2.0.0.")
            })?;
            let draft = theme_draft(&pkg, &pkg.manifest.theme_id, "zip")?;
            (
                OfficialPackageKind::Theme,
                pkg.manifest.theme_id.clone(),
                pkg.manifest.name.clone(),
                pkg.manifest.description.clone(),
                pkg.manifest.version.clone(),
                None,
                None,
                draft.content_digest,
            )
        } else if is_plugin {
            if zip_size_bytes > MAX_PLUGIN_UPDATE_ZIP_BYTES {
                return Err(ApiError(
                    axum::http::StatusCode::PAYLOAD_TOO_LARGE,
                    "Plugin ZIP exceeds 5 MiB limit.".into(),
                ));
            }
            let pkg = crate::plugin::PluginPackage::from_zip_default_engine(&raw_bytes)
                .map_err(ApiError::bad_request)?;
            if pkg.manifest.manifest_schema != 4 {
                return Err(ApiError::unprocessable(
                    "Hub plugins must declare manifest_schema == 4.",
                ));
            }
            let _semver = SemverVersion::parse(&pkg.manifest.version).map_err(|_| {
                ApiError::unprocessable("Plugin manifest version must be valid SemVer 2.0.0.")
            })?;
            let runtime_kind = if !pkg.wasm_bytes.is_empty() && !pkg.manifest.actions.is_empty() {
                "hybrid"
            } else if !pkg.wasm_bytes.is_empty() {
                "wasm"
            } else {
                "js"
            };
            let files = plugin_files(&pkg)?;
            let draft = plugin_draft(&pkg, "zip", &pkg.manifest.id, &files)?;
            (
                OfficialPackageKind::Plugin,
                pkg.manifest.id.clone(),
                pkg.manifest.name.clone(),
                (!pkg.manifest.description.trim().is_empty())
                    .then(|| pkg.manifest.description.clone()),
                pkg.manifest.version.clone(),
                pkg.manifest.min_host_version.clone(),
                Some(runtime_kind.to_owned()),
                draft.content_digest,
            )
        } else {
            return Err(ApiError::bad_request("Unsupported package kind."));
        };

    let vault = ensure_vault_dirs(site_root)?;
    let incoming_name = format!(".incoming-{}.zip", random_hex_id(8)?);
    let incoming_path = vault.join(incoming_name);
    {
        let mut f = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&incoming_path)
            .map_err(io_error)?;
        f.write_all(&raw_bytes).map_err(io_error)?;
        f.flush().map_err(io_error)?;
        f.sync_all().map_err(io_error)?;
    }
    set_file_permissions_public(&incoming_path)?;

    Ok(ParsedPackageStaged {
        kind,
        package_id,
        title,
        description,
        version,
        min_cms_version,
        runtime_kind,
        zip_sha256,
        zip_size_bytes,
        content_digest,
        incoming_path,
    })
}

pub async fn upload_package_zip(
    state: &AppState,
    actor: &SessionContext,
    kind_override: Option<OfficialPackageKind>,
    raw_bytes: Vec<u8>,
) -> ApiResult<HubPackageUploadResult> {
    let _permit = state
        .coordinator
        .hub_upload_sem()
        .acquire()
        .await
        .map_err(|_| ApiError::service_unavailable("Hub upload queue closed."))?;

    let site_root = state.coordinator.paths().site_root().to_path_buf();
    let staged = tokio::task::spawn_blocking(move || {
        try_parse_package_zip(&site_root, kind_override, raw_bytes)
    })
    .await
    .map_err(|_| ApiError::internal("Package inspection task panicked."))??;

    let incoming_cleanup = staged.incoming_path.clone();
    let promote_res = async {
        let _lease = state.coordinator.admit_mutation()?;
        let _hub_guard = state.coordinator.lock_hub().await;

        let target_path = vault_zip_path(
            state.coordinator.paths().site_root(),
            staged.kind,
            &staged.zip_sha256,
        );
        if target_path.exists() {
            ensure_no_reparse_or_symlink(&target_path)?;
            let existing_hash = hash_file(&target_path)?;
            if existing_hash == staged.zip_sha256 {
                let _ = fs::remove_file(&staged.incoming_path);
            } else {
                rename(&staged.incoming_path, &target_path).map_err(io_error)?;
                set_file_permissions_public(&target_path)?;
            }
        } else {
            rename(&staged.incoming_path, &target_path).map_err(io_error)?;
            set_file_permissions_public(&target_path)?;
        }
        if let Some(parent) = target_path.parent() {
            sync_dir(parent)?;
        }

        let outcome = upsert_uploaded_package_entry(
            &state.db,
            actor,
            HubPackageUpsertInput {
                kind: staged.kind,
                package_id: staged.package_id.clone(),
                title: staged.title.clone(),
                description: staged.description.clone(),
                version: staged.version.clone(),
                min_cms_version: staged.min_cms_version.clone(),
                runtime_kind: staged.runtime_kind.clone(),
                zip_sha256: staged.zip_sha256.clone(),
                zip_size_bytes: staged.zip_size_bytes,
                content_digest: staged.content_digest.clone(),
            },
        )
        .await?;

        let _ = crate::storage::hub::record_hub_activity(
            &state.db,
            actor,
            "hub_package_upload",
            Some(staged.kind.as_str()),
            Some(&staged.package_id),
            Some(&staged.title),
            Some(json!({
                "version": staged.version,
                "zip_sha256": staged.zip_sha256,
                "created": outcome.created,
            })),
        )
        .await;

        Ok(HubPackageUploadResult {
            kind: staged.kind,
            entry_id: outcome.entry_id,
            slug: outcome.slug,
            package_id: staged.package_id,
            version: staged.version,
            min_cms_version: staged.min_cms_version,
            zip_sha256: staged.zip_sha256,
            zip_size_bytes: staged.zip_size_bytes,
            content_digest: staged.content_digest,
            created: outcome.created,
            archived_previous_version: outcome.archived_previous_version,
        })
    }
    .await;

    if promote_res.is_err() {
        let _ = fs::remove_file(incoming_cleanup);
    }
    promote_res
}

fn is_older_than_cutoff(path: &Path, cutoff: Duration) -> bool {
    fs::symlink_metadata(path)
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|mtime| SystemTime::now().duration_since(mtime).ok())
        .is_some_and(|age| age >= cutoff)
}

fn gc_feed_old_generations(feed_dir: &Path, report: &mut HubVaultGcReport) {
    let releases_dir = feed_dir.join(HUB_RELEASES_DIR);
    let Ok(entries) = fs::read_dir(&releases_dir) else {
        return;
    };
    let current = read_pointer_file(feed_dir, HUB_CURRENT_POINTER_FILE);
    let prev = read_pointer_file(feed_dir, HUB_PREV_POINTER_FILE);
    let cutoff = Duration::from_secs(STALE_TEMP_SECS);

    for entry in entries.flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        if current.as_deref() == Some(name) || prev.as_deref() == Some(name) {
            continue;
        }
        let should_remove = if name.starts_with(".staging-") {
            is_older_than_cutoff(&path, cutoff)
        } else {
            valid_hub_generation_id(name)
        };
        if should_remove {
            let bytes = dir_size(&path);
            if fs::remove_dir_all(&path).is_ok() {
                report.removed_feed_generations += 1;
                report.freed_bytes = report.freed_bytes.saturating_add(bytes);
            }
        }
    }
}

fn dir_size(root: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(root) else {
        return 0;
    };
    let mut sum = 0u64;
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.file_type().is_dir() {
            sum = sum.saturating_add(dir_size(&path));
        } else if meta.file_type().is_file() {
            sum = sum.saturating_add(meta.len());
        }
    }
    sum
}

pub async fn gc_unreferenced_vault_zips(
    state: &AppState,
    actor: &SessionContext,
) -> ApiResult<HubVaultGcReport> {
    let _lease = state.coordinator.admit_mutation()?;
    let _hub_guard = state.coordinator.lock_hub().await;

    let mut keep_refs = crate::storage::hub::load_referenced_vault_sha256s(&state.db).await?;
    let site_root = state.coordinator.paths().site_root().to_path_buf();

    let report = tokio::task::spawn_blocking(move || {
        let updates_dir = updates_feed_base_dir(&site_root);
        for pointer_file in [HUB_CURRENT_POINTER_FILE, HUB_PREV_POINTER_FILE] {
            if let Some(gen_id) = read_pointer_file(&updates_dir, pointer_file) {
                let idx_path = updates_dir
                    .join(HUB_RELEASES_DIR)
                    .join(gen_id)
                    .join("index.json");
                if let Ok(bytes) = fs::read(idx_path)
                    && let Ok(idx) = serde_json::from_slice::<UpdatesIndexV1>(&bytes)
                {
                    for pkg in idx.packages {
                        if valid_sha256_lower(&pkg.zip_sha256) {
                            keep_refs.insert((pkg.kind, pkg.zip_sha256));
                        }
                    }
                }
            }
        }

        let mut report = HubVaultGcReport {
            removed_vault_zips: 0,
            removed_feed_generations: 0,
            freed_bytes: 0,
        };

        let vault_root = hub_vault_root(&site_root);
        let cutoff = Duration::from_secs(STALE_TEMP_SECS);
        if let Ok(entries) = fs::read_dir(&vault_root) {
            for entry in entries.flatten() {
                let path = entry.path();
                if let Some(name) = path.file_name().and_then(|s| s.to_str())
                    && name.starts_with(".incoming-")
                    && is_older_than_cutoff(&path, cutoff)
                    && let Ok(meta) = fs::symlink_metadata(&path)
                {
                    let len = meta.len();
                    if fs::remove_file(&path).is_ok() {
                        report.freed_bytes = report.freed_bytes.saturating_add(len);
                    }
                }
            }
        }

        for kind in [OfficialPackageKind::Theme, OfficialPackageKind::Plugin] {
            let folder = match kind {
                OfficialPackageKind::Theme => "themes",
                OfficialPackageKind::Plugin => "plugins",
            };
            let dir = vault_root.join("packages").join(folder);
            let Ok(entries) = fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
                    continue;
                };
                let Some(sha) = name.strip_suffix(".zip") else {
                    continue;
                };
                if !valid_sha256_lower(sha) || keep_refs.contains(&(kind, sha.to_owned())) {
                    continue;
                }
                if let Ok(meta) = fs::symlink_metadata(&path)
                    && meta.file_type().is_file()
                {
                    let len = meta.len();
                    if fs::remove_file(&path).is_ok() {
                        report.removed_vault_zips += 1;
                        report.freed_bytes = report.freed_bytes.saturating_add(len);
                    }
                }
            }
        }

        gc_feed_old_generations(&cloud_feed_base_dir(&site_root), &mut report);
        gc_feed_old_generations(&updates_dir, &mut report);
        report
    })
    .await
    .map_err(|_| ApiError::internal("Vault GC task failed."))?;

    let _ = crate::storage::hub::record_hub_activity(
        &state.db,
        actor,
        "hub_vault_gc",
        None,
        None,
        None,
        serde_json::to_value(&report).ok(),
    )
    .await;

    Ok(report)
}
