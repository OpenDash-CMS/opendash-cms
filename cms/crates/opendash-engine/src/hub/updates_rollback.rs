use std::fs;

use opendash_core::{
    hub::{
        HUB_DEFAULT_EXPIRES_DAYS, HUB_PREV_POINTER_FILE, HUB_RELEASES_DIR,
        HubPreparedUpdatesResponse, HubRollbackResponse,
    },
    updates::{UpdatesIndexV1, validate_updates_index},
};

use super::{
    cloud_feed_base_dir, inspect_updates_feed_health, read_pointer_file,
    set_file_permissions_public, swap_feed_generation_pointers,
    updates_feed::{format_timestamp_secs, package_download_rel_and_url, updates_base_url},
    updates_feed_base_dir,
    vault::vault_zip_path,
};
use crate::{
    auth::SessionContext,
    error::{ApiError, ApiResult},
    package_fs::io_error,
    state::AppState,
    storage::hub::{load_hub_publisher_state, record_hub_activity},
};

pub async fn rollback_feed(
    state: &AppState,
    actor: &SessionContext,
    feed: &str,
) -> ApiResult<HubRollbackResponse> {
    let _lease = state.coordinator.admit_mutation()?;
    let _hub_guard = state.coordinator.lock_hub().await;
    let site_root = state.coordinator.paths().site_root().to_path_buf();

    match feed.trim() {
        "cloud_library" | "cloud-library" => {
            let feed_dir = cloud_feed_base_dir(&site_root);
            let prev = read_pointer_file(&feed_dir, HUB_PREV_POINTER_FILE).ok_or_else(|| {
                ApiError::conflict(
                    "No previous Cloud Library generation is available for rollback.",
                )
            })?;
            let prev_dir = feed_dir.join(HUB_RELEASES_DIR).join(&prev);
            if !prev_dir.is_dir() {
                return Err(ApiError::conflict(
                    "Previous Cloud Library generation directory no longer exists.",
                ));
            }
            swap_feed_generation_pointers(&site_root, &feed_dir, &prev)?;
            let _ = record_hub_activity(
                &state.db,
                actor,
                "hub_cloud_rollback",
                Some("cloud_feed"),
                Some(&prev),
                None,
                None,
            )
            .await;
            Ok(HubRollbackResponse::Swapped {
                feed: "cloud_library".to_owned(),
                active_generation: prev,
            })
        }
        "updates" | "updates_v1" => {
            let feed_dir = updates_feed_base_dir(&site_root);
            let prev = read_pointer_file(&feed_dir, HUB_PREV_POINTER_FILE).ok_or_else(|| {
                ApiError::conflict("No previous Updates Feed generation is available for rollback.")
            })?;
            let prev_idx_path = feed_dir
                .join(HUB_RELEASES_DIR)
                .join(&prev)
                .join("index.json");
            let bytes = fs::read(&prev_idx_path).map_err(|_| {
                ApiError::conflict("Previous Updates Feed index.json could not be read.")
            })?;
            let mut prev_idx: UpdatesIndexV1 = serde_json::from_slice(&bytes).map_err(|_| {
                ApiError::unprocessable("Previous Updates Feed index.json is malformed.")
            })?;

            let publisher_state = load_hub_publisher_state(&state.db).await?;
            let (_h, live_idx) = inspect_updates_feed_health(
                &site_root,
                publisher_state.last_updates_published_at,
                publisher_state.max_updates_sequence,
            );
            let max_seq = live_idx
                .map_or(0, |i| i.sequence)
                .max(publisher_state.max_updates_sequence);
            let next_sequence = max_seq
                .checked_add(1)
                .ok_or_else(|| ApiError::unprocessable("Sequence overflow."))?;

            let base_url = updates_base_url(&state.runtime_config)?;
            for pkg in &mut prev_idx.packages {
                let vault_path = vault_zip_path(&site_root, pkg.kind, &pkg.zip_sha256);
                if !vault_path.exists() {
                    let prev_pkg_rel = package_download_rel_and_url(
                        &base_url,
                        pkg.kind,
                        &pkg.package_id,
                        &pkg.version,
                    )
                    .0;
                    let fallback_zip = feed_dir
                        .join(HUB_RELEASES_DIR)
                        .join(&prev)
                        .join(prev_pkg_rel);
                    if !fallback_zip.is_file() {
                        return Err(ApiError::conflict(format!(
                            "Cannot rollback Updates Feed: archive missing for '{}' ({}).",
                            pkg.package_id, pkg.version
                        )));
                    }
                    super::vault::ensure_vault_dirs(&site_root)?;
                    fs::copy(&fallback_zip, &vault_path).map_err(io_error)?;
                    set_file_permissions_public(&vault_path)?;
                }
                pkg.download_url = package_download_rel_and_url(
                    &base_url,
                    pkg.kind,
                    &pkg.package_id,
                    &pkg.version,
                )
                .1;
            }

            let now_secs = jiff::Timestamp::now().as_second();
            let exp_secs = now_secs + i64::from(HUB_DEFAULT_EXPIRES_DAYS) * 86_400;
            prev_idx.sequence = next_sequence;
            prev_idx.generated_at = format_timestamp_secs(now_secs)?;
            prev_idx.expires_at = format_timestamp_secs(exp_secs)?;
            validate_updates_index(&prev_idx, &base_url).map_err(|e| {
                ApiError::unprocessable(format!("Rollback Updates candidate invalid: {e}"))
            })?;

            let mut raw_index_json = serde_json::to_string_pretty(&prev_idx)?;
            raw_index_json.push('\n');

            Ok(HubRollbackResponse::PreparedCandidate {
                feed: "updates".to_owned(),
                candidate: HubPreparedUpdatesResponse {
                    raw_index_json,
                    sequence: prev_idx.sequence,
                    expires_at: prev_idx.expires_at,
                    package_count: prev_idx.packages.len(),
                    core_version: prev_idx.core.latest_version,
                    skipped_packages: Vec::new(),
                },
            })
        }
        _ => Err(ApiError::bad_request(
            "Unsupported feed name; expected 'cloud_library' or 'updates'.",
        )),
    }
}
