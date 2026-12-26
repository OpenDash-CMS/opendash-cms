use std::{fs, path::Path};

use opendash_core::{
    hub::{
        HUB_DEFAULT_EXPIRES_DAYS, HUB_MAX_EXPIRES_DAYS, HUB_RELEASES_DIR,
        HubPreparedUpdatesResponse, HubPublishUpdatesInput, HubPublishUpdatesResult,
        valid_hub_package_id, valid_sha256_lower,
    },
    updates::{
        CoreReleaseChannelV1, MAX_FEED_LIFETIME_SECS, OFFICIAL_UPDATES_DEFAULT_URL,
        OfficialPackageKind, OfficialPackageReleaseV1, SemverVersion, UPDATES_SCHEMA_VERSION,
        UpdatesIndexV1, validate_updates_index,
    },
};
use serde_json::json;
use sha2::{Digest, Sha256};
use url::Url;

use super::{
    ensure_safe_dir_tree, inspect_updates_feed_health, random_hex_id, set_dir_permissions_public,
    set_file_permissions_public, swap_feed_generation_pointers, updates_feed_base_dir,
    vault::vault_zip_path,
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
use opendash_core::hub::HubPublisherStateV1;

pub(crate) const UPDATES_INPUT_SHA_FILE: &str = ".updates-input-sha256";

pub(crate) fn updates_base_url(runtime_config: &RuntimeConfigV1) -> ApiResult<Url> {
    let raw = runtime_config
        .trusted_origin_normalized()
        .map(|origin| format!("{}/updates/v1/", origin.trim_end_matches('/')))
        .unwrap_or_else(|| OFFICIAL_UPDATES_DEFAULT_URL.to_owned());
    Url::parse(&raw).map_err(|_| ApiError::internal("Invalid Updates Feed base URL."))
}

pub(crate) fn format_timestamp_secs(secs: i64) -> ApiResult<String> {
    jiff::Timestamp::from_second(secs)
        .map(|ts| ts.to_string())
        .map_err(|_| ApiError::internal("Invalid UTC timestamp."))
}

pub(crate) fn package_download_rel_and_url(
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

pub(crate) fn compute_updates_input_sha256(
    base_url: &Url,
    key_id: &str,
    core: &CoreReleaseChannelV1,
    packages: &[OfficialPackageReleaseV1],
) -> ApiResult<String> {
    let payload = serde_json::to_vec(&json!({
        "base_url": base_url.as_str(),
        "key_id": key_id,
        "core": core,
        "packages": packages,
    }))?;
    let mut hasher = Sha256::new();
    hasher.update(payload);
    Ok(format!("{:x}", hasher.finalize()))
}

pub(crate) async fn assemble_updates_index_candidate(
    state: &AppState,
    base_url: &Url,
    next_sequence: u64,
    days: u16,
    live_index: Option<&UpdatesIndexV1>,
) -> ApiResult<Option<(UpdatesIndexV1, Vec<String>)>> {
    let inputs = load_published_updates_inputs(&state.db).await?;
    let site_root = state.coordinator.paths().site_root().to_path_buf();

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

    let Some(core) = best_core
        .map(|(_, c)| c)
        .or_else(|| live_index.map(|idx| idx.core.clone()))
    else {
        return Ok(None);
    };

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
            package_download_rel_and_url(base_url, row.kind, &row.package_id, &row.version);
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
        expires_at,
        core,
        packages,
    };
    validate_updates_index(&index, base_url)
        .map_err(|e| ApiError::unprocessable(format!("Prepared updates feed invalid: {e}")))?;

    Ok(Some((index, skipped_packages)))
}

pub async fn prepare_updates_feed(
    state: &AppState,
    expires_days: Option<u16>,
) -> ApiResult<HubPreparedUpdatesResponse> {
    let days = expires_days
        .unwrap_or(HUB_DEFAULT_EXPIRES_DAYS)
        .clamp(1, HUB_MAX_EXPIRES_DAYS);
    let base_url = updates_base_url(&state.runtime_config)?;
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

    let (index, skipped_packages) = assemble_updates_index_candidate(
        state,
        &base_url,
        next_sequence,
        days,
        live_index.as_ref(),
    )
    .await?
    .ok_or_else(|| {
        ApiError::unprocessable(
            "Publish at least one core_release entry before preparing the Updates Feed.",
        )
    })?;

    let mut raw_index_json = serde_json::to_string_pretty(&index)?;
    raw_index_json.push('\n');

    Ok(HubPreparedUpdatesResponse {
        raw_index_json,
        sequence: index.sequence,
        expires_at: index.expires_at,
        package_count: index.packages.len(),
        core_version: index.core.latest_version,
        skipped_packages,
    })
}

pub(crate) fn map_verify_err(err: UpdatesVerifyError) -> ApiError {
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

pub(crate) fn link_or_copy_public_zip(src: &Path, dest: &Path, stage_root: &Path) -> ApiResult<()> {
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

pub use super::updates_rollback::rollback_feed;

pub(crate) async fn commit_verified_updates_feed_locked(
    state: &AppState,
    actor: Option<&SessionContext>,
    base_url: &Url,
    verified_index: UpdatesIndexV1,
    key_id: String,
    raw_index_bytes: Vec<u8>,
    raw_sig_bytes: Vec<u8>,
    now_ts: jiff::Timestamp,
    mut publisher_state: HubPublisherStateV1,
) -> ApiResult<HubPublishUpdatesResult> {
    let site_root = state.coordinator.paths().site_root().to_path_buf();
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

    let input_sha = compute_updates_input_sha256(
        base_url,
        &key_id,
        &verified_index.core,
        &verified_index.packages,
    )?;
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

    let pkgs = verified_index.packages.clone();
    let stage_cleanup = stage_dir.clone();
    let feed_dir_clone = feed_dir.clone();
    let releases_dir_clone = releases_dir.clone();
    let site_root_clone = site_root.clone();
    let base_url_clone = base_url.clone();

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

        let sha_dest = stage_dir.join(UPDATES_INPUT_SHA_FILE);
        write_file_atomic(&sha_dest, format!("{input_sha}\n").as_bytes())?;

        for pkg in &pkgs {
            let (_rel_expected, expected_url) = package_download_rel_and_url(
                &base_url_clone,
                pkg.kind,
                &pkg.package_id,
                &pkg.version,
            );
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
            let (rel, _) = package_download_rel_and_url(
                &base_url_clone,
                pkg.kind,
                &pkg.package_id,
                &pkg.version,
            );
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

    if let Some(a) = actor {
        let _ = record_hub_activity(
            &state.db,
            a,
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
    } else {
        let _ = crate::storage::activity_logs::insert_activity_log(
            &state.db,
            &crate::storage::activity_logs::NewActivityLog {
                actor_type: "system".to_owned(),
                actor_user_id: None,
                actor_label: "hub-auto-sign".to_owned(),
                token_id: None,
                token_prefix: None,
                channel: "system".to_owned(),
                category: "system".to_owned(),
                action: "hub.auto_sign_updates_feed".to_owned(),
                target_type: Some("updates_feed".to_owned()),
                target_id: Some(gen_id.clone()),
                target_title: Some(verified_index.core.latest_version.clone()),
                locale: None,
                outcome: "ok".to_owned(),
                http_status: 200,
                ip_address: None,
                meta_json: Some(
                    json!({
                        "sequence": verified_index.sequence,
                        "key_id": key_id,
                        "package_count": verified_index.packages.len(),
                    })
                    .to_string(),
                ),
            },
        )
        .await;
    }

    Ok(HubPublishUpdatesResult {
        generation: gen_id,
        sequence: verified_index.sequence,
        key_id,
        expires_at: verified_index.expires_at,
        package_count: verified_index.packages.len(),
    })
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
    let publisher_state = load_hub_publisher_state(&state.db).await?;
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
    let allow_loopback = crate::updates::allow_updates_loopback(&state.runtime_config)
        && crate::cloud_library::transport::is_loopback_host(&base_url);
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

    commit_verified_updates_feed_locked(
        state,
        Some(actor),
        &base_url,
        verified_index,
        key_id,
        input.raw_index_json.into_bytes(),
        raw_sig_bytes,
        now_ts,
        publisher_state,
    )
    .await
}
