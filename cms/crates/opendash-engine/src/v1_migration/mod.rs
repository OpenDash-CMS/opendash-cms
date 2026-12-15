//! Snapshot-only operations. No server bootstrap and no live site defaults.
mod files;
mod publish;
use crate::storage::v1_migration as storage;
use files::*;
use opendash_core::v1_migration::MigrationPlan;
use sha2::{Digest, Sha256};
use std::path::PathBuf;
pub(crate) const DB: &str = "database/opendash.sqlite";
pub(crate) type Result<T> = std::result::Result<T, &'static str>;
pub(crate) fn require(ok: bool, code: &'static str) -> Result<()> {
    if ok { Ok(()) } else { Err(code) }
}
pub(crate) fn hash(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}
pub struct Request {
    pub source: PathBuf,
    pub manifest: PathBuf,
    pub plan: PathBuf,
    pub digest: Option<String>,
    pub output: Option<PathBuf>,
    pub recover: bool,
}
fn check_paths(r: &Request) -> Result<()> {
    clean(&r.source, false)?;
    clean(&r.manifest, false)?;
    clean(&r.plan, r.digest.is_none())?;
    require(
        !r.manifest.starts_with(&r.source)
            && !r.plan.starts_with(&r.source)
            && r.plan != r.manifest,
        "nested_path",
    )?;
    if let Some(o) = &r.output {
        require(
            !o.starts_with(&r.source)
                && !r.source.starts_with(o)
                && !r.plan.starts_with(o)
                && !r.manifest.starts_with(o),
            "nested_path",
        )?;
    }
    Ok(())
}
async fn prepare(r: &Request) -> Result<(MigrationPlan, Scratch, Inventory)> {
    check_paths(r)?;
    let raw = read(&r.manifest)?;
    let snapshot: Snapshot =
        serde_json::from_slice(&raw).map_err(|_| "invalid_snapshot_manifest")?;
    require(
        snapshot.version == 1 && snapshot.offline && snapshot.source == r.source,
        "offline_confirmation",
    )?;
    let inv = inventory(&r.source, None)?;
    require(
        inv.files == snapshot.files && inv.files.contains_key(DB),
        "snapshot_changed",
    )?;
    let parent = r.plan.parent().ok_or("parent")?;
    space(parent, inv.bytes)?;
    let scratch = scratch(parent)?;
    require(
        inventory(&r.source, Some(&scratch.0))? == inv,
        "snapshot_changed",
    )?;
    let (version, mut counts, excluded, transformations) = storage::inspect(&scratch.0).await?;
    if version != 1 {
        counts.insert(
            "folder_theme_refreshes".into(),
            storage::packages(&scratch.0, &inv.files, version).await?,
        );
    }
    let plan = MigrationPlan {
        version: 1,
        source_profile: version,
        source_digest: inv.digest()?,
        manifest_digest: hash(&raw),
        executable_digest: executable_digest()?,
        target_checksum: storage::baseline()?,
        mapping_digest: hash(&serde_json::to_vec(&transformations).map_err(|_| "rules")?),
        bytes: inv.bytes,
        files: inv.files.len(),
        limits: [500, 16777216, 33554432, 100000, 4096],
        counts,
        excluded,
        transformations,
        status: if version == 1 {
            "already_v1"
        } else {
            "eligible"
        }
        .into(),
    };
    Ok((plan, scratch, inv))
}
fn encoded<T: serde::Serialize>(value: &T) -> Result<Vec<u8>> {
    serde_json::to_vec(value).map_err(|_| "encode")
}
pub async fn run(operation: &str, r: Request) -> Result<(MigrationPlan, String)> {
    let (plan, source, inv) = prepare(&r).await?;
    let data = encoded(&plan)?;
    let digest = hash(&data);
    require(inventory(&r.source, None)? == inv, "snapshot_changed")?;
    if operation == "plan" {
        write(&r.plan, &data)?;
    } else {
        require(
            plan.source_profile != 1
                && r.digest.as_ref() == Some(&digest)
                && read(&r.plan)? == data,
            "stale_plan",
        )?;
        publish::execute(operation == "build", &r, &plan, &source.0, &inv, &digest).await?;
    }
    Ok((plan, digest))
}
