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
pub(super) fn test_config(url: &Url, allow_loopback_env: bool) -> (bool, Option<String>) {
    let allowed = allow_loopback_env && crate::cloud_library::transport::is_loopback_host(url);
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
pub(super) fn verified(
    dir: &Path,
    url: &Url,
    allow_loopback_env: bool,
) -> ApiResult<(UpdatesIndexV2, String)> {
    let (raw, sig) = pair(dir)?;
    let (allow, key) = test_config(url, allow_loopback_env);
    verify_pair(raw, sig, url, allow, key.as_deref())
}
fn verify_pair(
    raw: Vec<u8>,
    sig: Vec<u8>,
    url: &Url,
    allow: bool,
    key: Option<&str>,
) -> ApiResult<(UpdatesIndexV2, String)> {
    let (doc, _) = crypto_v2::verify(&raw, &sig, url, allow, key, jiff::Timestamp::now(), 0)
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
pub(super) fn live(
    dir: &Path,
    j: &Journal,
    url: &Url,
    allow_loopback_env: bool,
) -> ApiResult<Option<UpdatesIndexV2>> {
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
    let prev = pointer(dir, "PREV")?;
    if prev != (head.sequence > 1).then(|| generation(head.sequence - 1)) {
        return Err(unavailable());
    }
    let path = super::resolve_public_feed_root(dir).ok_or_else(unavailable)?;
    let (index, hash) = verified(&path, url, allow_loopback_env)?;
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
fn finish(
    dir: &Path,
    url: &Url,
    allow_loopback_env: bool,
    previous: Option<&Head>,
    p: &Pending,
) -> ApiResult<()> {
    finish_with(
        dir,
        previous,
        p,
        |path| verified(path, url, allow_loopback_env),
        |_| Ok(()),
    )
}
fn finish_with(
    dir: &Path,
    previous: Option<&Head>,
    p: &Pending,
    verify: impl Fn(&Path) -> ApiResult<(UpdatesIndexV2, String)>,
    checkpoint: impl Fn(&str) -> ApiResult<()>,
) -> ApiResult<()> {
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
    let (doc, hash) = verify(path)?;
    if doc.sequence != n || hash != p.next.hash {
        return Err(unavailable());
    }
    check_zips(path, &doc)?;
    checkpoint("before rename")?;
    if !final_exists {
        if fs::symlink_metadata(&target).is_ok() {
            return Err(unavailable());
        }
        fs::rename(stage, target).map_err(io_error)?;
    }
    checkpoint("after rename")?;
    sync_dir(&releases)?;
    checkpoint("releases synced")?;
    if let Some(prev) = old {
        write_file_atomic(&dir.join("PREV"), prev.as_bytes())?;
        checkpoint("prev")?;
        sync_dir(dir)?;
        checkpoint("prev synced")?;
    }
    write_file_atomic(&dir.join("CURRENT"), name.as_bytes())?;
    checkpoint("current")?;
    sync_dir(dir)?;
    checkpoint("current synced")
}
pub(super) async fn reconcile(state: &AppState) -> ApiResult<Journal> {
    let journal = updates_v2::load(&state.db).await?;
    if let Some(p) = journal.pending.clone() {
        if state.recovery.is_safe_mode() {
            return Err(unavailable());
        }
        let dir = root(state);
        let url = base(state)?;
        let allow_loopback_env = crate::updates::allow_updates_loopback(&state.runtime_config);
        let previous = journal.committed.clone();
        tokio::task::spawn_blocking(move || {
            finish(&dir, &url, allow_loopback_env, previous.as_ref(), &p)
        })
            .await
            .map_err(|_| unavailable())??;
        return updates_v2::transition(&state.db, &journal, None).await;
    }
    if !state.recovery.is_safe_mode() {
        let dir = root(state);
        tokio::task::spawn_blocking(move || clean_orphans(&dir))
            .await
            .map_err(|_| unavailable())??;
    }
    Ok(journal)
}

// A reserved stage is only touched by finish(). Unknown entries are never removed.
fn clean_orphans(dir: &Path) -> ApiResult<()> {
    let releases = dir.join("releases");
    ensure_no_reparse_or_symlink(dir.parent().ok_or_else(unavailable)?)?;
    ensure_no_reparse_or_symlink(dir)?;
    ensure_no_reparse_or_symlink(&releases)?;
    if !releases.try_exists().map_err(io_error)? {
        return Ok(());
    }
    for entry in fs::read_dir(&releases).map_err(io_error)? {
        let entry = entry.map_err(io_error)?;
        if entry
            .file_name()
            .to_string_lossy()
            .strip_prefix(".staging-")
            .is_some_and(|id| id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit()))
        {
            ensure_no_reparse_or_symlink(&entry.path())?;
            if entry.file_type().map_err(io_error)?.is_dir() {
                fs::remove_dir_all(entry.path()).map_err(io_error)?;
                sync_dir(&releases)?;
            }
        }
    }
    Ok(())
}
pub async fn recover(state: &AppState) -> ApiResult<()> {
    let _lease = state.coordinator.admit_mutation()?;
    let _lock = state.coordinator.lock_hub().await;
    let j = reconcile(state).await?;
    let dir = root(state);
    let url = base(state)?;
    let allow_loopback_env = crate::updates::allow_updates_loopback(&state.runtime_config);
    tokio::task::spawn_blocking(move || -> ApiResult<()> {
        if let Some(doc) = live(&dir, &j, &url, allow_loopback_env)? {
            check_zips(&dir.join("releases").join(generation(doc.sequence)), &doc)?;
        }
        Ok(())
    })
    .await
    .map_err(|_| unavailable())??;
    Ok(())
}

// GC accepts an expired V1 index only as evidence to retain archives. It can
// never use an expired document as the bootstrap authority.
pub(super) fn retained(
    site: &Path,
    url: &Url,
    allow_loopback_env: bool,
) -> ApiResult<Vec<OfficialPackageReleaseV1>> {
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
                out.extend(verified(&path, url, allow_loopback_env)?.0.packages)
            } else {
                let (raw, sig) = pair(&path)?;
                let (allow, key) = test_config(url, allow_loopback_env);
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

// Pin public reads to a verified, committed generation even during a pointer swap.
pub async fn public_asset(state: &AppState, rel: String) -> ApiResult<Option<(PathBuf, String)>> {
    let j = updates_v2::load(&state.db).await?;
    if j.pending.is_some() {
        return Err(unavailable());
    }
    if j.committed.is_none() {
        return Ok(None);
    }
    let dir = root(state);
    let url = base(state)?;
    let allow_loopback_env = crate::updates::allow_updates_loopback(&state.runtime_config);
    tokio::task::spawn_blocking(move || {
        let doc = live(&dir, &j, &url, allow_loopback_env)?.ok_or_else(unavailable)?;
        let path = dir.join("releases").join(generation(doc.sequence));
        let hash = match rel.as_str() {
            "index.json" => j.committed.ok_or_else(unavailable)?.hash,
            "index.json.sig" => sha256_hex(&pair(&path)?.1),
            _ => match doc.packages.iter().find(|p| p.download_url == rel) {
                Some(pkg) => pkg.zip_sha256.clone(),
                None => return Ok(None),
            },
        };
        Ok(Some((path.join(rel), hash)))
    })
    .await
    .map_err(|_| unavailable())?
}

#[cfg(all(test, unix))]
#[test]
fn updates_v2_recover_each_durable_boundary() {
    let (key, _, public) = crate::updates::crypto::keygen_ed25519().unwrap();
    let url = Url::parse("http://127.0.0.1/updates/v2/").unwrap();
    let raw=br#"{"schema_version":2,"sequence":2,"generated_at":"2020-01-01T00:00:00Z","core":{"latest_version":"0.7.1","release_url":"https://example.org/release"},"packages":[]}"#;
    let (sig, doc) = crypto_v2::sign(raw, &key, "test", Some(&url)).unwrap();
    let verify = |path: &Path| {
        let (r, s) = pair(path)?;
        verify_pair(r, s, &url, true, Some(&public))
    };
    let head = Head {
        sequence: 2,
        hash: sha256_hex(raw),
        generated_at: doc.generated_at.clone(),
        packages: 0,
    };
    let old = Head {
        sequence: 1,
        ..head.clone()
    };
    for fail in [
        "before rename",
        "after rename",
        "releases synced",
        "prev",
        "prev synced",
        "current",
        "current synced",
    ] {
        let site = std::env::temp_dir().join(super::random_hex_id(16).unwrap());
        let dir = site.join("updates/v2");
        fs::create_dir_all(dir.join("releases/seq-1")).unwrap();
        write_file_atomic(&dir.join("CURRENT"), b"seq-1").unwrap();
        let orphan = stage(&site, &dir, &doc, raw, &sig).unwrap();
        clean_orphans(&dir).unwrap();
        assert!(!dir.join("releases").join(orphan).exists());
        let name = stage(&site, &dir, &doc, raw, &sig).unwrap();
        let pending = Pending {
            next: head.clone(),
            stage: name,
            actor: 1,
            at: doc.generated_at.clone(),
        };
        assert!(
            finish_with(&dir, Some(&old), &pending, verify, |step| if step == fail {
                Err(unavailable())
            } else {
                Ok(())
            })
            .is_err()
        );
        let cur = pointer(&dir, "CURRENT").unwrap().unwrap();
        assert!(dir.join("releases").join(cur).is_dir());
        finish_with(&dir, Some(&old), &pending, verify, |_| Ok(())).unwrap();
        assert_eq!(pointer(&dir, "CURRENT").unwrap().unwrap(), "seq-2");
        assert_eq!(pointer(&dir, "PREV").unwrap().unwrap(), "seq-1");
        fs::write(dir.join("releases/seq-2/index.json"), b"{}").unwrap();
        assert!(finish_with(&dir, Some(&old), &pending, verify, |_| Ok(())).is_err());
        fs::remove_dir_all(site).unwrap();
    }
}
