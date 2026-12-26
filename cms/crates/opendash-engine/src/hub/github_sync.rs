use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};

use opendash_core::{
    hub::{HubGitHubSyncReport, HubSyncEntryOutcome, valid_sha256_lower},
    updates::OfficialPackageKind,
};

use super::{
    cloud_import::{parse_cloud_import_zip_for_slug, resolve_parsed_cloud_import_draft},
    github_fetch::{
        download_archive_to_temp, extract_safe_inner_zip, resolve_download_url, validate_subpath,
    },
    now_utc_rfc3339_secs, random_hex_id,
    vault::{promote_staged_package_to_vault, try_parse_package_zip, vault_zip_path},
};
use crate::{
    error::ApiResult,
    state::AppState,
    storage::hub::{
        HubGitHubCandidateRow, HubSyncedPackageCommit, commit_synced_cloud_template_entry,
        commit_synced_package_entry, list_hub_github_candidates, record_hub_sync_failure,
    },
};

struct CycleArchiveCache(HashMap<(String, bool), PathBuf>);

impl Drop for CycleArchiveCache {
    fn drop(&mut self) {
        for path in self.0.values() {
            let _ = fs::remove_file(path);
        }
    }
}

async fn sync_single_candidate(
    state: &AppState,
    cand: &HubGitHubCandidateRow,
    site_root: &Path,
    cache: &mut CycleArchiveCache,
) -> Result<(String, Option<String>, String), String> {
    let _subpath_check = validate_subpath(cand.repo_subpath.as_deref())?;
    let allow_loopback = crate::updates::allow_updates_loopback(&state.runtime_config);
    let (url, owner) = resolve_download_url(cand, allow_loopback)?;
    let _permit = state
        .coordinator
        .hub_upload_sem()
        .acquire()
        .await
        .map_err(|_| "Hub sync queue closed.".to_owned())?;

    let is_published = cand.publication_status == "published";
    let cache_key = (url.as_str().to_owned(), is_published);
    let temp_path: PathBuf = if let Some(cached) = cache.0.get(&cache_key).filter(|p| p.is_file()) {
        cached.clone()
    } else {
        let tmp_dir = state.coordinator.paths().runtime_dir().join("hub-sync-tmp");
        fs::create_dir_all(&tmp_dir).map_err(|e| format!("Failed creating sync temp dir: {e}"))?;
        let rand = random_hex_id(8).map_err(|e| e.1.to_string())?;
        let path = tmp_dir.join(format!("gh-{}-{rand}.zip", cand.entry_id));
        if let Err(err) =
            download_archive_to_temp(url, &owner, is_published, allow_loopback, &path).await
        {
            let _ = fs::remove_file(&path);
            return Err(err);
        }
        cache.0.insert(cache_key, path.clone());
        path
    };
    let tp = temp_path;
    let sub = _subpath_check.clone();
    let is_rel_zip = cand.release_zip_url.is_some();
    let tpl_slug = (cand.type_key == "cloud_template").then(|| cand.slug.clone());
    let inner_zip = tokio::task::spawn_blocking(move || {
        extract_safe_inner_zip(&tp, sub.as_deref(), is_rel_zip, tpl_slug.as_deref())
    })
    .await
    .map_err(|_| "Archive extraction task panicked.".to_owned())??;

    let now = now_utc_rfc3339_secs();
    match cand.type_key.as_str() {
        "theme_package" | "plugin_package" => {
            let kind = if cand.type_key == "theme_package" {
                OfficialPackageKind::Theme
            } else {
                OfficialPackageKind::Plugin
            };
            let sr = site_root.to_path_buf();
            let staged = tokio::task::spawn_blocking(move || {
                try_parse_package_zip(&sr, Some(kind), inner_zip)
            })
            .await
            .map_err(|_| "Package validator task panicked.".to_owned())?
            .map_err(|e| e.1.to_string())?;
            let incoming_cleanup = staged.incoming_path.clone();
            let res: Result<(String, Option<String>, String), String> = async {
                let _lease = state
                    .coordinator
                    .admit_mutation()
                    .map_err(|e| e.to_string())?;
                let _hub = state.coordinator.lock_hub().await;
                promote_staged_package_to_vault(site_root, &staged).map_err(|e| e.1.to_string())?;
                let committed = commit_synced_package_entry(
                    &state.db,
                    cand,
                    &cand.expected_source_key,
                    &HubSyncedPackageCommit {
                        kind: staged.kind,
                        package_id: staged.package_id.clone(),
                        version: staged.version.clone(),
                        min_cms_version: staged.min_cms_version.clone(),
                        runtime_kind: staged.runtime_kind.clone(),
                        zip_sha256: staged.zip_sha256.clone(),
                        zip_size_bytes: staged.zip_size_bytes,
                        content_digest: staged.content_digest.clone(),
                        now_rfc3339: now.clone(),
                    },
                )
                .await
                .map_err(|e| e.1.to_string())?;
                if !committed {
                    return Ok((
                        "skipped".to_owned(),
                        Some(staged.version.clone()),
                        "Entry modified concurrently before sync commit.".to_owned(),
                    ));
                }
                Ok((
                    "synced".to_owned(),
                    Some(staged.version.clone()),
                    format!(
                        "Synced {} v{} from GitHub.",
                        staged.package_id, staged.version
                    ),
                ))
            }
            .await;
            if res.is_err() {
                let _ = fs::remove_file(incoming_cleanup);
            }
            res
        }
        "cloud_template" => {
            let exp_slug = cand.slug.clone();
            let parsed = tokio::task::spawn_blocking(move || {
                parse_cloud_import_zip_for_slug(&inner_zip, Some(&exp_slug))
            })
            .await
            .map_err(|_| "Cloud ZIP validator panicked.".to_owned())?
            .map_err(|e| e.1.to_string())?;
            let (draft_input, _, _) = resolve_parsed_cloud_import_draft(state, parsed)
                .await
                .map_err(|e| e.1.to_string())?;
            let _lease = state
                .coordinator
                .admit_mutation()
                .map_err(|e| e.to_string())?;
            let _hub = state.coordinator.lock_hub().await;
            let committed = commit_synced_cloud_template_entry(
                &state.db,
                &state.coordinator,
                &state.hooks,
                cand,
                &cand.expected_source_key,
                draft_input,
                &now,
            )
            .await
            .map_err(|e| e.1.to_string())?;
            if !committed {
                Ok((
                    "skipped".to_owned(),
                    None,
                    "Entry modified concurrently before sync commit.".to_owned(),
                ))
            } else {
                Ok((
                    "synced".to_owned(),
                    None,
                    format!("Synced cloud_template '{}' from GitHub.", cand.slug),
                ))
            }
        }
        other => Err(format!("Unsupported GitHub sync type_key: {other}")),
    }
}

pub async fn sync_hub_github_entries(
    state: &AppState,
    force: bool,
) -> ApiResult<HubGitHubSyncReport> {
    let candidates = list_hub_github_candidates(&state.db).await?;
    let site_root = state.coordinator.paths().site_root().to_path_buf();
    let mut report = HubGitHubSyncReport::default();
    let mut archive_cache = CycleArchiveCache(HashMap::new());

    for cand in candidates {
        report.checked += 1;
        let vault_ok = match cand.type_key.as_str() {
            "theme_package" | "plugin_package" => {
                let kind = if cand.type_key == "theme_package" {
                    OfficialPackageKind::Theme
                } else {
                    OfficialPackageKind::Plugin
                };
                cand.existing_zip_sha256.as_deref().is_some_and(|sha| {
                    valid_sha256_lower(sha) && vault_zip_path(&site_root, kind, sha).is_file()
                })
            }
            _ => true,
        };
        if !force
            && vault_ok
            && cand.synced_source_key.as_deref() == Some(cand.expected_source_key.as_str())
        {
            report.skipped += 1;
            report.outcomes.push(HubSyncEntryOutcome {
                entry_id: cand.entry_id,
                type_key: cand.type_key,
                slug: cand.slug,
                status: "skipped".to_owned(),
                version: None,
                message: "Already synced for current source_key.".to_owned(),
            });
            continue;
        }
        if !force && cand.failed_source_key.as_deref() == Some(cand.expected_source_key.as_str()) {
            report.skipped += 1;
            report.outcomes.push(HubSyncEntryOutcome {
                entry_id: cand.entry_id,
                type_key: cand.type_key,
                slug: cand.slug,
                status: "skipped".to_owned(),
                version: None,
                message: "Skipped previously failed source_key until modified or forced."
                    .to_owned(),
            });
            continue;
        }

        match sync_single_candidate(state, &cand, &site_root, &mut archive_cache).await {
            Ok((status, version, msg)) => {
                if status == "synced" {
                    report.synced += 1;
                } else {
                    report.skipped += 1;
                }
                report.outcomes.push(HubSyncEntryOutcome {
                    entry_id: cand.entry_id,
                    type_key: cand.type_key,
                    slug: cand.slug,
                    status,
                    version,
                    message: msg,
                });
            }
            Err(err_msg) => {
                report.failed += 1;
                let now = now_utc_rfc3339_secs();
                if let Ok(_lease) = state.coordinator.admit_mutation() {
                    let _ = record_hub_sync_failure(
                        &state.db,
                        &cand,
                        &cand.expected_source_key,
                        &err_msg,
                        &now,
                    )
                    .await;
                }
                report.outcomes.push(HubSyncEntryOutcome {
                    entry_id: cand.entry_id,
                    type_key: cand.type_key,
                    slug: cand.slug,
                    status: "error".to_owned(),
                    version: None,
                    message: err_msg,
                });
            }
        }
    }
    Ok(report)
}
