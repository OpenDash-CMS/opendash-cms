//! Operator-approved, release-only updates. No server-side signing keys.
use super::{
    reconcile_v2::*,
    updates_feed::{map_verify_err, updates_base_url},
    updates_feed_base_dir,
};
use crate::{
    auth::SessionContext,
    error::{ApiError, ApiResult},
    package_fs::hash_file,
    state::AppState,
    storage::hub::{
        load_published_updates_inputs,
        updates_v2::{self, Head, Journal, Pending},
    },
    updates::{crypto, crypto_v2, transport::sha256_hex},
};
use opendash_core::updates::{
    CoreReleaseChannelV1, MAX_UPDATE_INDEX_BYTES, OfficialPackageReleaseV1 as Package,
    SemverVersion, UpdatesIndexSignatureV1, UpdatesIndexV2 as Index, package_path,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::BTreeSet, path::Path};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub expected_sequence: u64,
    pub expected_sha256: Option<String>,
    pub bootstrap_v1_sha256: Option<String>,
    pub delta: Delta,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Delta {
    pub core: Option<CoreReleaseChannelV1>,
    pub packages: Vec<Package>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Publish {
    pub request: Request,
    pub raw_index_json: String,
    pub signature: UpdatesIndexSignatureV1,
}
fn version(v: &str) -> ApiResult<SemverVersion> {
    SemverVersion::parse(v).map_err(|_| ApiError::unprocessable("Invalid release version"))
}
fn merge(doc: &mut Index, delta: &Delta) -> ApiResult<()> {
    if let Some(c) = &delta.core {
        if version(&c.latest_version)? < version(&doc.core.latest_version)?
            || (version(&c.latest_version)? == version(&doc.core.latest_version)?
                && (c.latest_version != doc.core.latest_version
                    || c.released_at != doc.core.released_at))
        {
            return Err(ApiError::unprocessable("Invalid Core transition"));
        }
        doc.core = c.clone();
    }
    let mut seen = BTreeSet::new();
    for p in &delta.packages {
        if !seen.insert((p.kind.as_str(), &p.package_id)) {
            return Err(ApiError::unprocessable("Duplicate package delta"));
        }
        if let Some(old) = doc
            .packages
            .iter_mut()
            .find(|o| o.kind == p.kind && o.package_id == p.package_id)
        {
            if version(&p.version)? < version(&old.version)?
                || p.slug != old.slug
                || (version(&p.version)? == version(&old.version)?
                    && (p.version != old.version
                        || p.zip_sha256 != old.zip_sha256
                        || p.zip_size_bytes != old.zip_size_bytes
                        || p.content_digest != old.content_digest
                        || p.released_at != old.released_at
                        || p.min_cms_version != old.min_cms_version
                        || p.known_version_digests != old.known_version_digests))
            {
                return Err(ApiError::unprocessable(
                    "Package downgrade or same-version replacement",
                ));
            }
            if old
                .known_version_digests
                .iter()
                .any(|(k, v)| p.known_version_digests.get(k) != Some(v))
                || (p.version != old.version
                    && [
                        (&old.version, &old.content_digest),
                        (&p.version, &p.content_digest),
                    ]
                    .iter()
                    .any(|(k, v)| p.known_version_digests.get(*k) != Some(*v)))
            {
                return Err(ApiError::unprocessable("Release history missing"));
            }
            *old = p.clone();
        } else {
            doc.packages.push(p.clone())
        }
    }
    doc.packages
        .sort_by(|a, b| (a.kind.as_str(), &a.package_id).cmp(&(b.kind.as_str(), &b.package_id)));
    Ok(())
}
fn bootstrap(state: &AppState, r: &Request) -> ApiResult<Index> {
    let site = state.coordinator.paths().site_root();
    let v1 = updates_feed_base_dir(site);
    let path = super::resolve_public_feed_root(&v1).ok_or_else(unavailable)?;
    let (raw, sig) = pair(&path)?;
    if r.bootstrap_v1_sha256.as_ref() != Some(&sha256_hex(&raw)) {
        return Err(ApiError::conflict("Bootstrap V1 changed"));
    }
    let url = updates_base_url(&state.runtime_config)?;
    let (allow, key) = test_config(
        &url,
        crate::updates::allow_updates_loopback(&state.runtime_config),
    );
    let floor = super::read_pointer_file(&v1, "CURRENT")
        .and_then(|s| s.strip_prefix("seq-")?.parse().ok())
        .unwrap_or(1);
    let (mut old, _) = crypto::verify_signed_updates_index(
        &raw,
        &sig,
        &url,
        allow,
        key.as_deref(),
        jiff::Timestamp::now(),
        floor,
    )
    .map_err(map_verify_err)?;
    for p in &mut old.packages {
        p.download_url = package_path(p)
    }
    Ok(Index {
        schema_version: 2,
        sequence: 1,
        generated_at: super::now_utc_rfc3339_secs(),
        core: old.core,
        packages: old.packages,
    })
}
async fn candidate(
    state: &AppState,
    j: &Journal,
    r: &Request,
) -> ApiResult<(Index, Vec<String>, Vec<String>)> {
    let url = base(state)?;
    let seq = j.committed.as_ref().map_or(0, |h| h.sequence);
    if r.expected_sequence != seq
        || j.committed.as_ref().map(|h| &h.hash) != r.expected_sha256.as_ref()
    {
        return Err(ApiError::conflict("Expected V2 base changed"));
    }
    let allow_loopback_env = crate::updates::allow_updates_loopback(&state.runtime_config);
    let old = live(&root(state), j, &url, allow_loopback_env)?;
    let mut doc = match old.as_ref() {
        Some(i) => i.clone(),
        None => bootstrap(state, r)?,
    };
    merge(&mut doc, &r.delta)?;
    let mut diff = vec![];
    if old.as_ref().is_none_or(|o| o.core != doc.core) {
        diff.push("core".to_string())
    }
    for p in &doc.packages {
        if old.as_ref().is_none_or(|i| !i.packages.contains(p)) {
            diff.push(format!("{}:{}", p.kind.as_str(), p.package_id))
        }
    }
    if !diff.is_empty() {
        doc.sequence = seq
            .checked_add(1)
            .ok_or_else(|| ApiError::unprocessable("Sequence exhausted"))?;
        doc.generated_at = super::now_utc_rfc3339_secs();
    }
    doc.validate(&url)
        .map_err(|e| ApiError::unprocessable(e.to_string()))?;
    let inputs = load_published_updates_inputs(&state.db).await?;
    if !inputs.cores.iter().any(|c| {
        c.version == doc.core.latest_version && c.security_advisory == doc.core.security_advisory
    }) {
        return Err(ApiError::unprocessable(
            "Publish matching Core metadata first",
        ));
    }
    for p in &doc.packages {
        if !inputs.packages.iter().any(|c| {
            c.package_id == p.package_id
                && c.kind == p.kind
                && c.version == p.version
                && c.zip_sha256 == p.zip_sha256
                && c.zip_size_bytes == p.zip_size_bytes
                && c.content_digest == p.content_digest
                && c.min_cms_version == p.min_cms_version
                && c.security_advisory == p.security_advisory
                && c.known_version_digests == p.known_version_digests
        }) {
            return Err(ApiError::unprocessable(format!(
                "Catalog drift for {}",
                p.package_id
            )));
        }
    }
    let skipped = inputs
        .packages
        .into_iter()
        .filter(|c| {
            !doc.packages
                .iter()
                .any(|p| p.package_id == c.package_id && p.kind == c.kind)
        })
        .map(|c| c.slug)
        .collect();
    let site = state.coordinator.paths().site_root().to_path_buf();
    let packages = doc.packages.clone();
    tokio::task::spawn_blocking(move || check_vault(&site, &packages))
        .await
        .map_err(|_| unavailable())??;
    Ok((doc, diff, skipped))
}
fn check_vault(site: &Path, packages: &[Package]) -> ApiResult<()> {
    for p in packages {
        let path = super::vault::vault_zip_path(site, p.kind, &p.zip_sha256);
        crate::secrets::ensure_no_reparse_or_symlink(&path)?;
        if !path.is_file()
            || std::fs::metadata(&path)
                .map_err(crate::package_fs::io_error)?
                .len()
                != p.zip_size_bytes
            || hash_file(&path)? != p.zip_sha256
        {
            return Err(ApiError::unprocessable("Missing or changed vault package"));
        }
    }
    Ok(())
}
pub async fn prepare(state: &AppState, r: Request) -> ApiResult<Value> {
    let _lease = state.coordinator.admit_mutation()?;
    let _lock = state.coordinator.lock_hub().await;
    let j = reconcile(state).await?;
    let (doc, diff, skipped) = candidate(state, &j, &r).await?;
    let raw = serde_json::to_string_pretty(&doc)? + "\n";
    if raw.len() > MAX_UPDATE_INDEX_BYTES {
        return Err(ApiError::unprocessable("Index too large"));
    }
    Ok(
        json!({"unchanged":diff.is_empty(),"sequence":doc.sequence,"raw_sha256":sha256_hex(raw.as_bytes()),"raw_index_json":raw,"diff":diff,"skipped_packages":skipped}),
    )
}
pub async fn publish(state: &AppState, actor: &SessionContext, input: Publish) -> ApiResult<Value> {
    let _lease = state.coordinator.admit_mutation()?;
    let _lock = state.coordinator.lock_hub().await;
    let j = reconcile(state).await?;
    let url = base(state)?;
    let allow_loopback_env = crate::updates::allow_updates_loopback(&state.runtime_config);
    let (allow, key) = test_config(&url, allow_loopback_env);
    let raw = input.raw_index_json.into_bytes();
    let mut sig = serde_json::to_vec_pretty(&input.signature)?;
    sig.push(b'\n');
    let (doc, _) = crypto_v2::verify(
        &raw,
        &sig,
        &url,
        allow,
        key.as_deref(),
        jiff::Timestamp::now(),
        0,
    )
    .map_err(map_verify_err)?;
    let hash = sha256_hex(&raw);
    if let Some(h) = &j.committed
        && h.sequence == doc.sequence
    {
        if h.hash != hash {
            return Err(ApiError::conflict("Conflicting V2 release"));
        }
        live(&root(state), &j, &url, allow_loopback_env)?;
        return Ok(json!(h));
    }
    let (mut expected, diff, _) = candidate(state, &j, &input.request).await?;
    expected.generated_at = doc.generated_at.clone();
    if diff.is_empty()
        || doc != expected
        || (serde_json::to_string_pretty(&doc)? + "\n").as_bytes() != raw.as_slice()
    {
        return Err(ApiError::unprocessable("Re-prepare the approved release"));
    }
    let next = Head {
        sequence: doc.sequence,
        hash,
        generated_at: doc.generated_at.clone(),
        packages: doc.packages.len(),
    };
    let dir = root(state);
    let site = state.coordinator.paths().site_root().to_path_buf();
    let name = tokio::task::spawn_blocking(move || stage(&site, &dir, &doc, &raw, &sig))
        .await
        .map_err(|_| unavailable())??;
    updates_v2::transition(
        &state.db,
        &j,
        Some(Pending {
            next,
            actor: actor.user.id,
            at: super::now_utc_rfc3339_secs(),
            stage: name,
        }),
    )
    .await?;
    let done = reconcile(state).await?;
    Ok(json!(done.committed))
}
pub async fn status(state: &AppState) -> ApiResult<Value> {
    let _guard = state.coordinator.lock_hub().await;
    let j = updates_v2::load(&state.db).await?;
    let allow_loopback_env = crate::updates::allow_updates_loopback(&state.runtime_config);
    let healthy =
        j.pending.is_none() && live(&root(state), &j, &base(state)?, allow_loopback_env).is_ok();
    Ok(json!({"committed":j.committed,"reconciled":healthy}))
}
