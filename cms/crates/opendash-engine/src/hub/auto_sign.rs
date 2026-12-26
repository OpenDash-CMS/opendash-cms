use std::{
    fs,
    io::Read as _,
    path::{Path, PathBuf},
};

use opendash_core::{
    hub::{HUB_DEFAULT_EXPIRES_DAYS, HUB_EXPIRY_WARNING_SECS},
    updates::valid_update_key_id,
};
use ring::signature::{Ed25519KeyPair, KeyPair as _};
use url::Url;

use super::{
    inspect_updates_feed_health, resolve_public_feed_root,
    updates_feed::{
        UPDATES_INPUT_SHA_FILE, assemble_updates_index_candidate,
        commit_verified_updates_feed_locked, compute_updates_input_sha256, map_verify_err,
        updates_base_url,
    },
    updates_feed_base_dir,
};
use crate::{
    error::{ApiError, ApiResult},
    paths::SitePaths,
    secrets::{ensure_no_reparse_or_symlink, verify_secret_file_acl},
    state::AppState,
    storage::hub::load_hub_publisher_state,
    updates::crypto::{
        OFFICIAL_UPDATE_PUBKEYS, REVOKED_UPDATE_KEY_IDS, decode_pubkey_hex,
        sign_updates_index_bytes, verify_signed_updates_index,
    },
};

const MAX_SIGNING_KEY_FILE_BYTES: u64 = 4096;

fn is_path_inside_site_paths(canon_key: &Path, raw_key: &Path, paths: &SitePaths) -> bool {
    let mut dirs: Vec<PathBuf> = vec![
        paths.site_root().to_path_buf(),
        paths.database_dir(),
        paths.backups_dir(),
        paths.secrets_dir(),
        paths.staging_dir(),
        paths.config_dir(),
    ];
    if let Some(db_parent) = paths.db_path().parent() {
        dirs.push(db_parent.to_path_buf());
    }
    for dir in dirs {
        if let Ok(canon_dir) = fs::canonicalize(&dir)
            && canon_key.starts_with(&canon_dir)
        {
            return true;
        }
        if canon_key.starts_with(&dir) || raw_key.starts_with(&dir) {
            return true;
        }
    }
    false
}

/// Validates an external Ed25519 PKCS#8 signing key file outside all `SitePaths` directories.
pub(crate) fn validate_external_signing_key_file(
    paths: &SitePaths,
    key_path: &Path,
    key_id: &str,
    base_url: &Url,
    allow_loopback_env: bool,
) -> ApiResult<(Vec<u8>, bool, Option<String>)> {
    if !valid_update_key_id(key_id) {
        return Err(ApiError::unprocessable(format!(
            "Invalid OPENDASH_HUB_SIGNING_KEY_ID '{key_id}'."
        )));
    }
    if REVOKED_UPDATE_KEY_IDS.contains(&key_id) {
        return Err(ApiError::unprocessable(format!(
            "Hub signing key_id '{key_id}' is revoked."
        )));
    }

    ensure_no_reparse_or_symlink(key_path).map_err(|_| {
        ApiError::unprocessable("Hub signing key file must not be a symlink or reparse point.")
    })?;
    let meta = fs::symlink_metadata(key_path).map_err(|e| {
        ApiError::unprocessable(format!("Cannot inspect Hub signing key file: {e}"))
    })?;
    if !meta.file_type().is_file() || meta.len() == 0 || meta.len() > MAX_SIGNING_KEY_FILE_BYTES {
        return Err(ApiError::unprocessable(
            "Hub signing key file must be a non-empty regular file <= 4096 bytes.",
        ));
    }
    verify_secret_file_acl(key_path).map_err(|e| {
        ApiError::unprocessable(format!(
            "Insecure permissions on Hub signing key file: {}",
            e.1
        ))
    })?;

    let canon_key = fs::canonicalize(key_path).map_err(|e| {
        ApiError::unprocessable(format!("Cannot canonicalize Hub signing key path: {e}"))
    })?;
    if is_path_inside_site_paths(&canon_key, key_path, paths) {
        return Err(ApiError::unprocessable(
            "Hub signing key file must reside outside all OpenDash SitePaths directories.",
        ));
    }

    let mut file = fs::File::open(&canon_key).map_err(|e| {
        ApiError::unprocessable(format!("Failed opening Hub signing key file: {e}"))
    })?;
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    (&mut file)
        .take(MAX_SIGNING_KEY_FILE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| {
            ApiError::unprocessable(format!("Failed reading Hub signing key file: {e}"))
        })?;
    if bytes.is_empty() || bytes.len() as u64 > MAX_SIGNING_KEY_FILE_BYTES {
        return Err(ApiError::unprocessable(
            "Hub signing key file exceeds size bound.",
        ));
    }

    let pair = Ed25519KeyPair::from_pkcs8(&bytes).map_err(|_| {
        ApiError::unprocessable("Hub signing key file is not valid Ed25519 PKCS#8 DER.")
    })?;
    let actual_pub = pair.public_key().as_ref();

    let loopback_allowed =
        allow_loopback_env && crate::cloud_library::transport::is_loopback_host(base_url);
    let test_pubkey_env = if loopback_allowed {
        std::env::var("OPENDASH_UPDATES_TEST_PUBKEY_HEX")
            .ok()
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
    } else {
        None
    };

    let expected_pub: [u8; 32] = if let Some(ref hex) = test_pubkey_env {
        decode_pubkey_hex(hex).map_err(|e| ApiError::unprocessable(e.to_string()))?
    } else {
        OFFICIAL_UPDATE_PUBKEYS
            .iter()
            .find(|(id, pk)| *id == key_id && pk.is_some())
            .and_then(|(_, pk)| *pk)
            .ok_or_else(|| {
                ApiError::unprocessable(format!(
                    "Unknown or unconfigured Hub signing key_id '{key_id}'."
                ))
            })?
    };

    if actual_pub != expected_pub {
        return Err(ApiError::unprocessable(format!(
            "Hub signing key public key does not match expected key for '{key_id}'."
        )));
    }

    Ok((bytes, loopback_allowed, test_pubkey_env))
}

fn live_feed_needs_renewal(
    site_root: &Path,
    expected_sha: &str,
    live_index: Option<&opendash_core::updates::UpdatesIndexV1>,
    now_secs: i64,
    force: bool,
) -> bool {
    if force {
        return true;
    }
    let Some(live) = live_index else {
        return true;
    };
    let feed_dir = updates_feed_base_dir(site_root);
    let Some(resolved_root) = resolve_public_feed_root(&feed_dir) else {
        return true;
    };
    let sha_path = resolved_root.join(UPDATES_INPUT_SHA_FILE);
    let Ok(live_sha_raw) = fs::read_to_string(sha_path) else {
        return true;
    };
    if live_sha_raw.trim() != expected_sha {
        return true;
    }
    let Ok(gen_ts) = live.generated_at.parse::<jiff::Timestamp>() else {
        return true;
    };
    let Ok(exp_ts) = live.expires_at.parse::<jiff::Timestamp>() else {
        return true;
    };
    let lifetime = exp_ts.as_second() - gen_ts.as_second();
    if lifetime <= 0 {
        return true;
    }
    let threshold = i64::from(HUB_EXPIRY_WARNING_SECS).min(lifetime / 3);
    let remaining = exp_ts.as_second() - now_secs;
    remaining < threshold
}

/// Automatically signs/renews `/updates/v1/` when `OPENDASH_HUB_SIGNING_KEY_FILE` is set.
pub async fn maybe_auto_sign_updates_feed(
    state: &AppState,
    force: bool,
) -> ApiResult<(Option<u64>, Option<String>)> {
    let Some(key_path) = crate::config::env_hub_signing_key_file() else {
        return Ok((None, None));
    };
    let key_id = crate::config::env_hub_signing_key_id();
    let base_url = updates_base_url(&state.runtime_config)?;
    let paths = state.coordinator.paths().clone();
    let base_clone = base_url.clone();
    let key_id_clone = key_id.clone();

    let allow_loopback_env = crate::updates::allow_updates_loopback(&state.runtime_config);
    let (pkcs8_bytes, allow_loopback, test_pubkey_env) = tokio::task::spawn_blocking(move || {
        validate_external_signing_key_file(
            &paths,
            &key_path,
            &key_id_clone,
            &base_clone,
            allow_loopback_env,
        )
    })
    .await
    .map_err(|_| ApiError::internal("Signing key validation task failed."))??;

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
        .checked_add(1)
        .ok_or_else(|| ApiError::unprocessable("Updates feed sequence overflow."))?;

    let Some((candidate, _skipped)) = assemble_updates_index_candidate(
        state,
        &base_url,
        min_sequence,
        HUB_DEFAULT_EXPIRES_DAYS,
        live_index.as_ref(),
    )
    .await?
    else {
        return Ok((
            None,
            Some("No published core_release entry; skipping UpdatesV1 auto-sign.".to_owned()),
        ));
    };

    let input_sha =
        compute_updates_input_sha256(&base_url, &key_id, &candidate.core, &candidate.packages)?;
    let now_ts = jiff::Timestamp::now();
    let site_root_chk = site_root.clone();
    let live_clone = live_index.clone();
    let input_sha_chk = input_sha.clone();
    let needs_renew = tokio::task::spawn_blocking(move || {
        live_feed_needs_renewal(
            &site_root_chk,
            &input_sha_chk,
            live_clone.as_ref(),
            now_ts.as_second(),
            force,
        )
    })
    .await
    .map_err(|_| ApiError::internal("Failed inspecting live UpdatesV1 renewal state."))?;

    if !needs_renew {
        return Ok((
            None,
            Some("UpdatesV1 feed is up-to-date and within renewal window.".to_owned()),
        ));
    }

    let mut raw_index_bytes = serde_json::to_string_pretty(&candidate)?;
    raw_index_bytes.push('\n');
    let raw_index_vec = raw_index_bytes.into_bytes();

    let (raw_sig_bytes, _) =
        sign_updates_index_bytes(&raw_index_vec, &pkcs8_bytes, &key_id, Some(&base_url))
            .map_err(ApiError::unprocessable)?;

    let (verified_index, verified_key_id) = verify_signed_updates_index(
        &raw_index_vec,
        &raw_sig_bytes,
        &base_url,
        allow_loopback,
        test_pubkey_env.as_deref(),
        now_ts,
        min_sequence,
    )
    .map_err(map_verify_err)?;

    let res = commit_verified_updates_feed_locked(
        state,
        None,
        &base_url,
        verified_index,
        verified_key_id,
        raw_index_vec,
        raw_sig_bytes,
        now_ts,
        publisher_state,
    )
    .await?;

    Ok((Some(res.sequence), None))
}
