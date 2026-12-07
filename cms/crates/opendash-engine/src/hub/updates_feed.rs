use std::{fs, path::Path};

use opendash_core::{
    hub::{
        HUB_DEFAULT_EXPIRES_DAYS, HUB_MAX_EXPIRES_DAYS, HUB_PREV_POINTER_FILE, HUB_RELEASES_DIR,
        HubPreparedUpdatesResponse, HubPublishUpdatesInput, HubPublishUpdatesResult,
        HubRollbackResponse, valid_hub_package_id, valid_sha256_lower,
    },
    updates::{
        CoreReleaseChannelV1, MAX_FEED_LIFETIME_SECS, OFFICIAL_UPDATES_DEFAULT_URL,
        OfficialPackageKind, OfficialPackageReleaseV1, SemverVersion, UPDATES_SCHEMA_VERSION,
        UpdatesIndexV1, validate_updates_index,
    },
};
use serde_json::json;
use url::Url;

use super::{
    cloud_feed_base_dir, ensure_safe_dir_tree, inspect_updates_feed_health, random_hex_id,
    read_pointer_file, set_dir_permissions_public, set_file_permissions_public,
    swap_feed_generation_pointers, updates_feed_base_dir, vault::vault_zip_path,
};
use crate::{
    auth::SessionContext,
    config::RuntimeConfigV1,
    error::{ApiError, ApiResult},
    package_fs::{
        ensure_safe_parent_dirs, hash_file, io_error, rename, sync_directory_chain,
        write_file_atomic,
    },
    secrets::ensure_no_reparse_or_symlink,
    state::AppState,
    storage::hub::{
        load_hub_publisher_state, load_published_updates_inputs, record_hub_activity,
        save_hub_publisher_state,
    },
    updates::crypto::{UpdatesVerifyError, verify_signed_updates_index},
};

fn updates_base_url(runtime_config: &RuntimeConfigV1) -> ApiResult<Url> {
    let raw = runtime_config
        .trusted_origin_normalized()
        .map(|origin| format!("{}/updates/v1/", origin.trim_end_matches('/')))
        .unwrap_or_else(|| OFFICIAL_UPDATES_DEFAULT_URL.to_owned());
    Url::parse(&raw).map_err(|_| ApiError::internal("Invalid Updates Feed base URL."))
}

fn format_timestamp_secs(secs: i64) -> ApiResult<String> {
    jiff::Timestamp::from_second(secs)
        .map(|ts| ts.to_string())
        .map_err(|_| ApiError::internal("Invalid UTC timestamp."))
}

fn package_download_rel_and_url(
    base_url: &Url,
    kind: OfficialPackageKind,
    package_id: &str,
    version: &str,
) -> (String, String) {
    let folder = match kind {
        OfficialPackageKind::Theme => "themes",
        OfficialPackageKind::Plugin => "plugins",
    };
    let rel = format!("packages/{folder}/{package_id}-{version}.zip");
    let url = format!("{base_url}{rel}");
    (rel, url)
}

pub async fn prepare_updates_feed(
    state: &AppState,
    expires_days: Option<u16>,
) -> ApiResult<HubPreparedUpdatesResponse> {
    let days = expires_days
        .unwrap_or(HUB_DEFAULT_EXPIRES_DAYS)
        .clamp(1, HUB_MAX_EXPIRES_DAYS);
    let base_url = updates_base_url(&state.runtime_config)?;
    let inputs = load_published_updates_inputs(&state.db).await?;
    let publisher_state = load_hub_publisher_state(&state.db).await?;
    let site_root = state.coordinator.paths().site_root().to_path_buf();

    let (_health, live_index) = inspect_updates_feed_health(
        &site_root,
        publisher_state.last_updates_published_at.clone(),
        publisher_state.max_updates_sequence,
    );
    let current_max_seq = live_index
        .as_ref()
        .map_or(0, |idx| idx.sequence)
        .max(publisher_state.max_updates_sequence);
    let next_sequence = current_max_seq
        .checked_add(1)
        .ok_or_else(|| ApiError::unprocessable("Updates feed sequence overflow."))?;

    let mut best_core: Option<(SemverVersion, CoreReleaseChannelV1)> = None;
    for core in &inputs.cores {
        let Ok(ver) = SemverVersion::parse(&core.version) else {
            continue;
        };
        let replace = best_core.as_ref().is_none_or(|(best_v, _)| ver > *best_v);
        if replace {
            best_core = Some((
                ver,
                CoreReleaseChannelV1 {
                    latest_version: core.version.clone(),
                    released_at: core.released_at.clone(),
                    security_advisory: core.security_advisory,
                    release_url: core.release_url.clone(),
                    changelog_highlights: core.changelog_highlights.clone(),
                },
            ));
        }
    }

    let core = best_core
        .map(|(_, c)| c)
        .or_else(|| live_index.as_ref().map(|idx| idx.core.clone()))
        .ok_or_else(|| {
            ApiError::unprocessable(
                "Publish at least one core_release entry before preparing the Updates Feed.",
            )
        })?;

    let mut packages = Vec::new();
    let mut skipped_packages = Vec::new();

    for row in inputs.packages {
        if !valid_hub_package_id(&row.package_id)
            || SemverVersion::parse(&row.version).is_err()
            || !valid_sha256_lower(&row.zip_sha256)
            || row.zip_size_bytes == 0
            || !valid_sha256_lower(&row.content_digest)
        {
            skipped_packages.push(format!("{}: invalid package release metadata", row.slug));
            continue;
        }
        let vault_path = vault_zip_path(&site_root, row.kind, &row.zip_sha256);
        let expected_sha = row.zip_sha256.clone();
        let disk_ok = tokio::task::spawn_blocking(move || {
            ensure_no_reparse_or_symlink(&vault_path).ok()?;
            let meta = fs::symlink_metadata(&vault_path).ok()?;
            if !meta.file_type().is_file() || meta.len() != row.zip_size_bytes {
                return None;
            }
            hash_file(&vault_path).ok().filter(|h| h == &expected_sha)
        })
        .await
        .ok()
        .flatten()
        .is_some();

        if !disk_ok {
            skipped_packages.push(format!(
                "{} ({}): vault archive missing or checksum mismatch",
                row.package_id, row.version
            ));
            continue;
        }

        let (_rel, download_url) =
            package_download_rel_and_url(&base_url, row.kind, &row.package_id, &row.version);
        packages.push(OfficialPackageReleaseV1 {
            kind: row.kind,
            package_id: row.package_id,
            slug: row.slug,
            name: row.name,
            version: row.version,
            min_cms_version: row.min_cms_version,
            released_at: row.released_at,
            security_advisory: row.security_advisory,
            changelog_summary: row.changelog_summary,
            release_url: row.release_url,
            download_url,
            zip_sha256: row.zip_sha256,
            zip_size_bytes: row.zip_size_bytes,
            content_digest: row.content_digest,
            known_version_digests: row.known_version_digests,
        });
    }

    let now_secs = jiff::Timestamp::now().as_second();
    let exp_secs = now_secs + i64::from(days) * 86_400;
    let generated_at = format_timestamp_secs(now_secs)?;
    let expires_at = format_timestamp_secs(exp_secs)?;

    let index = UpdatesIndexV1 {
        schema_version: UPDATES_SCHEMA_VERSION,
        sequence: next_sequence,
        generated_at,
        expires_at: expires_at.clone(),
        core,
        packages,
    };
    validate_updates_index(&index, &base_url)
        .map_err(|e| ApiError::unprocessable(format!("Prepared updates feed invalid: {e}")))?;

    let mut raw_index_json = serde_json::to_string_pretty(&index)?;
    raw_index_json.push('\n');

    Ok(HubPreparedUpdatesResponse {
        raw_index_json,
        sequence: index.sequence,
        expires_at,
        package_count: index.packages.len(),
        core_version: index.core.latest_version,
        skipped_packages,
    })
}

fn map_verify_err(err: UpdatesVerifyError) -> ApiError {
    match err {
        UpdatesVerifyError::InvalidTestKeyConfig => ApiError::internal(err.to_string()),
        UpdatesVerifyError::RollbackDetected => ApiError::conflict(err.to_string()),
        UpdatesVerifyError::InvalidSignature(_)
        | UpdatesVerifyError::UnknownKey(_)
        | UpdatesVerifyError::KeyRevoked(_)
        | UpdatesVerifyError::StaleFeed
        | UpdatesVerifyError::InvalidFeedPayload(_) => ApiError::unprocessable(err.to_string()),
    }
}

fn link_or_copy_public_zip(src: &Path, dest: &Path, stage_root: &Path) -> ApiResult<()> {
    ensure_safe_parent_dirs(stage_root, dest)?;
    match fs::hard_link(src, dest) {
        Ok(()) => {}
        Err(_) => {
            fs::copy(src, dest).map_err(io_error)?;
            let f = fs::File::open(dest).map_err(io_error)?;
            f.sync_all().map_err(io_error)?;
        }
    }
    set_file_permissions_public(dest)?;
    Ok(())
}

pub async fn publish_signed_updates_feed(
    state: &AppState,
    actor: &SessionContext,
    input: HubPublishUpdatesInput,
) -> ApiResult<HubPublishUpdatesResult> {
    let base_url = updates_base_url(&state.runtime_config)?;

    let _lease = state.coordinator.admit_mutation()?;
    let _hub_guard = state.coordinator.lock_hub().await;

    let site_root = state.coordinator.paths().site_root().to_path_buf();
    let mut publisher_state = load_hub_publisher_state(&state.db).await?;
    let (_health, live_index) = inspect_updates_feed_health(
        &site_root,
        publisher_state.last_updates_published_at.clone(),
        publisher_state.max_updates_sequence,
    );
    let min_sequence = live_index
        .as_ref()
        .map_or(0, |idx| idx.sequence)
        .max(publisher_state.max_updates_sequence)
        .saturating_add(1);

    let raw_sig_bytes = serde_json::to_vec_pretty(&input.signature)?;
    let allow_loopback = crate::cloud_library::transport::is_loopback_host(&base_url);
    let test_pubkey_env = if allow_loopback {
        std::env::var("OPENDASH_UPDATES_TEST_PUBKEY_HEX").ok()
    } else {
        None
    };

    let now_ts = jiff::Timestamp::now();
    let (verified_index, key_id) = verify_signed_updates_index(
        input.raw_index_json.as_bytes(),
        &raw_sig_bytes,
        &base_url,
        allow_loopback,
        test_pubkey_env.as_deref(),
        now_ts,
        min_sequence,
    )
    .map_err(map_verify_err)?;

    let generated_ts = verified_index
        .generated_at
        .parse::<jiff::Timestamp>()
        .map_err(|e| ApiError::unprocessable(format!("Invalid generated_at: {e}")))?;
    let expires_ts = verified_index
        .expires_at
        .parse::<jiff::Timestamp>()
        .map_err(|e| ApiError::unprocessable(format!("Invalid expires_at: {e}")))?;
    let now_secs = now_ts.as_second();
    if generated_ts.as_second() > now_secs + 300 {
        return Err(ApiError::unprocessable(
            "Feed generated_at timestamp is too far in the future (>300s).",
        ));
    }
    if expires_ts.as_second() < now_secs + 60 {
        return Err(ApiError::unprocessable(
            "Feed expires_at must be at least 60 seconds in the future.",
        ));
    }
    if expires_ts.as_second() - generated_ts.as_second() > MAX_FEED_LIFETIME_SECS {
        return Err(ApiError::unprocessable("Feed validity exceeds 30 days."));
    }

    let gen_id = format!("seq-{}", verified_index.sequence);
    let feed_dir = updates_feed_base_dir(&site_root);
    let releases_dir = feed_dir.join(HUB_RELEASES_DIR);
    let stage_dir = releases_dir.join(format!(".staging-{}", random_hex_id(6)?));
    let final_gen_dir = releases_dir.join(&gen_id);
    if final_gen_dir.exists() {
        return Err(ApiError::conflict(format!(
            "Generation '{gen_id}' already exists."
        )));
    }

    let raw_index_bytes = input.raw_index_json.into_bytes();
    let pkgs = verified_index.packages.clone();
    let stage_cleanup = stage_dir.clone();
    let feed_dir_clone = feed_dir.clone();
    let releases_dir_clone = releases_dir.clone();
    let site_root_clone = site_root.clone();

    let stage_res = tokio::task::spawn_blocking(move || -> ApiResult<()> {
        ensure_safe_dir_tree(&site_root_clone, &stage_dir)?;
        if let Some(updates_root) = feed_dir_clone.parent() {
            set_dir_permissions_public(updates_root)?;
        }
        set_dir_permissions_public(&feed_dir_clone)?;
        set_dir_permissions_public(&releases_dir_clone)?;
        set_dir_permissions_public(&stage_dir)?;

        let idx_dest = stage_dir.join("index.json");
        write_file_atomic(&idx_dest, &raw_index_bytes)?;
        set_file_permissions_public(&idx_dest)?;

        let mut sig_out = raw_sig_bytes;
        sig_out.push(b'\n');
        let sig_dest = stage_dir.join("index.json.sig");
        write_file_atomic(&sig_dest, &sig_out)?;
        set_file_permissions_public(&sig_dest)?;

        for pkg in &pkgs {
            let (_rel_expected, expected_url) =
                package_download_rel_and_url(&base_url, pkg.kind, &pkg.package_id, &pkg.version);
            if pkg.download_url != expected_url {
                return Err(ApiError::unprocessable(format!(
                    "Package '{}' download_url mismatch.",
                    pkg.package_id
                )));
            }
            let src_zip = vault_zip_path(&site_root_clone, pkg.kind, &pkg.zip_sha256);
            ensure_no_reparse_or_symlink(&src_zip).map_err(|_| {
                ApiError::unprocessable(format!(
                    "Vault archive missing for '{}' ({}).",
                    pkg.package_id, pkg.version
                ))
            })?;
            let meta = fs::symlink_metadata(&src_zip).map_err(|_| {
                ApiError::unprocessable(format!(
                    "Vault archive missing for '{}' ({}).",
                    pkg.package_id, pkg.version
                ))
            })?;
            if !meta.file_type().is_file() || meta.len() != pkg.zip_size_bytes {
                return Err(ApiError::unprocessable(format!(
                    "Vault archive size mismatch for '{}'.",
                    pkg.package_id
                )));
            }
            if hash_file(&src_zip)? != pkg.zip_sha256 {
                return Err(ApiError::unprocessable(format!(
                    "Vault archive SHA-256 mismatch for '{}'.",
                    pkg.package_id
                )));
            }
            let (rel, _) =
                package_download_rel_and_url(&base_url, pkg.kind, &pkg.package_id, &pkg.version);
            link_or_copy_public_zip(&src_zip, &stage_dir.join(&rel), &stage_dir)?;
        }

        sync_directory_chain(&stage_dir, &releases_dir_clone)?;
        Ok(())
    })
    .await
    .map_err(|_| ApiError::internal("Updates feed staging failed."))?;

    if let Err(err) = stage_res {
        let _ = fs::remove_dir_all(&stage_cleanup);
        return Err(err);
    }

    rename(&stage_cleanup, &final_gen_dir).map_err(io_error)?;
    set_dir_permissions_public(&final_gen_dir)?;
    swap_feed_generation_pointers(&site_root, &feed_dir, &gen_id)?;

    publisher_state.max_updates_sequence = publisher_state
        .max_updates_sequence
        .max(verified_index.sequence);
    publisher_state.last_updates_published_at = Some(verified_index.generated_at.clone());
    publisher_state.last_updates_key_id = Some(key_id.clone());
    publisher_state.last_updates_expires_at = Some(verified_index.expires_at.clone());
    save_hub_publisher_state(&state.db, &publisher_state).await?;

    let _ = record_hub_activity(
        &state.db,
        actor,
        "hub_updates_publish",
        Some("updates_feed"),
        Some(&gen_id),
        Some(&verified_index.core.latest_version),
        Some(json!({
            "sequence": verified_index.sequence,
            "key_id": key_id,
            "package_count": verified_index.packages.len(),
        })),
    )
    .await;

    Ok(HubPublishUpdatesResult {
        generation: gen_id,
        sequence: verified_index.sequence,
        key_id,
        expires_at: verified_index.expires_at,
        package_count: verified_index.packages.len(),
    })
}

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
