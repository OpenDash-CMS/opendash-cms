//! V2 crash recovery. Caller holds the Hub mutex while moving generation pointers.
use super::{ensure_safe_dir_tree, read_pointer_file, updates_feed};
use crate::{
    error::{ApiError, ApiResult},
    package_fs::{hash_file, io_error, sync_dir, sync_directory_chain, write_file_atomic},
    secrets::ensure_no_reparse_or_symlink,
    state::AppState,
    storage::hub::updates_v2::{self, Head, Journal, Pending},
    updates::{crypto_v2, transport::sha256_hex},
};
use opendash_core::updates::{
    MAX_UPDATE_INDEX_BYTES, MAX_UPDATE_SIG_BYTES, OfficialPackageReleaseV1, UpdatesIndexV2,
};
use std::{
    fs,
    path::{Path, PathBuf},
};
use url::Url;

pub(super) fn unavailable() -> ApiError {
    ApiError::service_unavailable("V2 publisher needs reconciliation")
}
pub(super) fn root(state: &AppState) -> PathBuf {
    state.coordinator.paths().site_root().join("updates/v2")
}
pub(super) fn base(state: &AppState) -> ApiResult<Url> {
    updates_feed::updates_base_url(&state.runtime_config)?
        .join("../v2/")
        .map_err(|_| unavailable())
}
pub(super) fn test_config(url: &Url) -> (bool, Option<String>) {
    let allowed = crate::cloud_library::transport::is_loopback_host(url)
        && std::env::var("OPENDASH_UPDATES_ALLOW_LOOPBACK")
            .is_ok_and(|s| matches!(s.trim(), "true" | "1"));
    (
        allowed,
        if allowed {
            std::env::var("OPENDASH_UPDATES_TEST_PUBKEY_HEX").ok()
        } else {
            None
        },
    )
}
fn generation(n: u64) -> String {
    format!("seq-{n}")
}
pub(super) fn pointer(dir: &Path, name: &str) -> ApiResult<Option<String>> {
    ensure_no_reparse_or_symlink(dir)?;
    if !dir.join(name).try_exists().map_err(io_error)?
        && fs::symlink_metadata(dir.join(name)).is_err()
    {
        return Ok(None);
    }
    read_pointer_file(dir, name)
        .map(Some)
        .ok_or_else(unavailable)
}
fn bounded(path: &Path, max: usize) -> ApiResult<Vec<u8>> {
    ensure_no_reparse_or_symlink(path)?;
    let meta = fs::symlink_metadata(path).map_err(io_error)?;
    if !meta.is_file() || meta.len() > max as u64 {
        return Err(unavailable());
    }
    fs::read(path).map_err(io_error)
}
pub(super) fn pair(dir: &Path) -> ApiResult<(Vec<u8>, Vec<u8>)> {
    ensure_no_reparse_or_symlink(dir)?;
    Ok((
        bounded(&dir.join("index.json"), MAX_UPDATE_INDEX_BYTES)?,
        bounded(&dir.join("index.json.sig"), MAX_UPDATE_SIG_BYTES)?,
    ))
}
pub(super) fn verified(dir: &Path, url: &Url) -> ApiResult<(UpdatesIndexV2, String)> {
    let (raw, sig) = pair(dir)?;
    let (allow, key) = test_config(url);
    let (doc, _) = crypto_v2::verify(
        &raw,
        &sig,
        url,
        allow,
        key.as_deref(),
        jiff::Timestamp::now(),
    )
    .map_err(updates_feed::map_verify_err)?;
    Ok((doc, sha256_hex(&raw)))
}
fn check_zips(dir: &Path, doc: &UpdatesIndexV2) -> ApiResult<()> {
    for pkg in &doc.packages {
        let path = dir.join(&pkg.download_url);
        ensure_no_reparse_or_symlink(&dir.join("packages"))?;
        ensure_no_reparse_or_symlink(path.parent().ok_or_else(unavailable)?)?;
        ensure_no_reparse_or_symlink(&path)?;
        let m = fs::symlink_metadata(&path).map_err(io_error)?;
        if !m.is_file() || m.len() != pkg.zip_size_bytes || hash_file(&path)? != pkg.zip_sha256 {
            return Err(unavailable());
        }
    }
    Ok(())
}
pub(super) fn live(dir: &Path, j: &Journal, url: &Url) -> ApiResult<Option<UpdatesIndexV2>> {
    ensure_no_reparse_or_symlink(dir.parent().ok_or_else(unavailable)?)?;
    let ptr = pointer(dir, "CURRENT")?;
    let Some(head) = &j.committed else {
        if ptr.is_some() || pointer(dir, "PREV")?.is_some() || dir.join("index.json").exists() {
            return Err(unavailable());
        }
        let releases = dir.join("releases");
        if releases.try_exists().map_err(io_error)? {
            ensure_no_reparse_or_symlink(&releases)?;
            for e in fs::read_dir(releases).map_err(io_error)? {
                if !e
                    .map_err(io_error)?
                    .file_name()
                    .to_string_lossy()
                    .starts_with(".staging-")
                {
                    return Err(unavailable());
                }
            }
        }
        return Ok(None);
    };
    if ptr.as_deref() != Some(&generation(head.sequence)) {
        return Err(unavailable());
    }
    let path = super::resolve_public_feed_root(dir).ok_or_else(unavailable)?;
    let (index, hash) = verified(&path, url)?;
    if hash != head.hash || index.sequence != head.sequence {
        return Err(unavailable());
    }
    Ok(Some(index))
}
pub(super) fn stage(
    site: &Path,
    dir: &Path,
    doc: &UpdatesIndexV2,
    raw: &[u8],
    sig: &[u8],
) -> ApiResult<String> {
    if !cfg!(unix) {
        return Err(ApiError::service_unavailable(
            "Durable V2 publication requires directory sync",
        ));
    }
    let name = format!(".staging-{}", super::random_hex_id(16)?);
    let dest = dir.join("releases").join(&name);
    ensure_safe_dir_tree(site, &dest)?;
    write_file_atomic(&dest.join("index.json"), raw)?;
    write_file_atomic(&dest.join("index.json.sig"), sig)?;
    for p in &doc.packages {
        let src = super::vault::vault_zip_path(site, p.kind, &p.zip_sha256);
        ensure_no_reparse_or_symlink(&src)?;
        let file = dest.join(&p.download_url);
        updates_feed::link_or_copy_public_zip(&src, &file, &dest)?;
        fs::File::open(&file)
            .and_then(|f| f.sync_all())
            .map_err(io_error)?;
        sync_directory_chain(file.parent().unwrap(), &dest)?;
    }
    check_zips(&dest, doc)?;
    sync_directory_chain(&dest, site)?;
    Ok(name)
}
fn finish(dir: &Path, url: &Url, previous: Option<&Head>, p: &Pending) -> ApiResult<()> {
    let n = p.next.sequence;
    if previous.map_or(0, |h| h.sequence).checked_add(1) != Some(n)
        || !p
            .stage
            .strip_prefix(".staging-")
            .is_some_and(|x| x.len() == 32 && x.bytes().all(|b| b.is_ascii_hexdigit()))
    {
        return Err(unavailable());
    }
    let current = pointer(dir, "CURRENT")?;
    let old = previous.map(|h| generation(h.sequence));
    let name = generation(n);
    if current != old && current.as_ref() != Some(&name) {
        return Err(unavailable());
    }
    let releases = dir.join("releases");
    ensure_no_reparse_or_symlink(&releases)?;
    let target = releases.join(&name);
    let stage = releases.join(&p.stage);
    let final_exists = target.try_exists().map_err(io_error)?;
    if final_exists == stage.try_exists().map_err(io_error)? {
        return Err(unavailable());
    }
    let path = if final_exists { &target } else { &stage };
    let (doc, hash) = verified(path, url)?;
    if doc.sequence != n || hash != p.next.hash {
        return Err(unavailable());
    }
    check_zips(path, &doc)?;
    if !final_exists {
        if fs::symlink_metadata(&target).is_ok() {
            return Err(unavailable());
        }
        fs::rename(stage, target).map_err(io_error)?;
    }
    sync_dir(&releases)?;
    if let Some(prev) = old {
        write_file_atomic(&dir.join("PREV"), prev.as_bytes())?;
        sync_dir(dir)?;
    }
    write_file_atomic(&dir.join("CURRENT"), name.as_bytes())?;
    sync_dir(dir)
}
pub(super) async fn reconcile(state: &AppState) -> ApiResult<Journal> {
    let journal = updates_v2::load(&state.db).await?;
    if let Some(p) = journal.pending.clone() {
        if state.recovery.is_safe_mode() {
            return Err(unavailable());
        }
        let dir = root(state);
        let url = base(state)?;
        let previous = journal.committed.clone();
        tokio::task::spawn_blocking(move || finish(&dir, &url, previous.as_ref(), &p))
            .await
            .map_err(|_| unavailable())??;
        return updates_v2::transition(&state.db, &journal, None).await;
    }
    Ok(journal)
}
pub async fn recover(state: &AppState) -> ApiResult<()> {
    let _lease = state.coordinator.admit_mutation()?;
    let _lock = state.coordinator.lock_hub().await;
    let j = reconcile(state).await?;
    live(&root(state), &j, &base(state)?)?;
    Ok(())
}

// GC accepts an expired V1 index only as evidence to retain archives. It can
// never use an expired document as the bootstrap authority.
pub(super) fn retained(site: &Path, url: &Url) -> ApiResult<Vec<OfficialPackageReleaseV1>> {
    let mut out = vec![];
    for v2 in [false, true] {
        let dir = site.join(if v2 { "updates/v2" } else { "updates/v1" });
        ensure_no_reparse_or_symlink(&dir)?;
        let cur = pointer(&dir, "CURRENT")?;
        let prev = pointer(&dir, "PREV")?;
        if cur.is_none()
            && (prev.is_some() || dir.join("releases").exists() && !dir.join("index.json").exists())
        {
            return Err(unavailable());
        }
        if cur
            .as_deref()
            .and_then(|s| s.strip_prefix("seq-")?.parse::<u64>().ok())
            .is_some_and(|n| n > 1)
            && prev.is_none()
        {
            return Err(unavailable());
        }
        let mut paths = Vec::new();
        for name in [cur, prev].into_iter().flatten() {
            ensure_no_reparse_or_symlink(&dir.join("releases"))?;
            paths.push(dir.join("releases").join(name));
        }
        if paths.is_empty() && dir.join("index.json").exists() {
            if v2 {
                return Err(unavailable());
            }
            paths.push(dir)
        }
        for path in paths {
            if v2 {
                out.extend(verified(&path, url)?.0.packages)
            } else {
                let (raw, sig) = pair(&path)?;
                let (allow, key) = test_config(url);
                let generation =
                    serde_json::from_slice::<opendash_core::updates::UpdatesIndexV1>(&raw)?
                        .generated_at
                        .parse()
                        .map_err(|_| unavailable())?;
                out.extend(
                    crate::updates::crypto::verify_signed_updates_index(
                        &raw,
                        &sig,
                        url,
                        allow,
                        key.as_deref(),
                        generation,
                        0,
                    )
                    .map_err(updates_feed::map_verify_err)?
                    .0
                    .packages,
                );
            }
        }
    }
    Ok(out)
}
