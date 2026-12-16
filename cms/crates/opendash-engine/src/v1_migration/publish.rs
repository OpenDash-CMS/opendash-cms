use super::*;
use opendash_core::{backup::PortableRuntimeConfigV1, v1_migration::VerifyReceipt};
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::path::Path;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Prepared {
    version: u32,
    job: String,
    destination: String,
    identity: String,
    source: String,
    binary: String,
    plan: String,
    candidate: String,
}
#[cfg(unix)]
fn identity(path: &Path) -> Result<String> {
    use std::os::unix::fs::MetadataExt;
    let meta = fs::symlink_metadata(path).map_err(|_| "identity")?;
    require(meta.is_dir(), "identity")?;
    Ok(format!("{}:{}", meta.dev(), meta.ino()))
}
#[cfg(not(unix))]
fn identity(_: &Path) -> Result<String> {
    Err("unsupported_platform")
}
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn publish(stage: &Path, out: &Path) -> Result<()> {
    use std::{ffi::CString, os::unix::ffi::OsStrExt};
    let from = CString::new(stage.as_os_str().as_bytes()).map_err(|_| "path")?;
    let to = CString::new(out.as_os_str().as_bytes()).map_err(|_| "path")?;
    // SAFETY: NUL-terminated paths live for the duration of this no-replace syscall.
    #[cfg(target_os = "macos")]
    let rc = unsafe { libc::renamex_np(from.as_ptr(), to.as_ptr(), libc::RENAME_EXCL) };
    #[cfg(target_os = "linux")]
    let rc = unsafe {
        libc::syscall(
            libc::SYS_renameat2,
            libc::AT_FDCWD as libc::c_long,
            from.as_ptr(),
            libc::AT_FDCWD as libc::c_long,
            to.as_ptr(),
            libc::RENAME_NOREPLACE as libc::c_long,
        )
    };
    require(rc == 0, "publish_no_replace")?;
    sync(out.parent().ok_or("parent")?)
}
#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn publish(_: &Path, _: &Path) -> Result<()> {
    Err("unsupported_platform")
}
fn config(source: &Path) -> Result<Vec<u8>> {
    let file = source.join("config/site.json");
    let mut value: PortableRuntimeConfigV1 = if file.is_file() {
        serde_json::from_slice(&read(&file)?).map_err(|_| "invalid_config")?
    } else {
        PortableRuntimeConfigV1::default()
    };
    value.validate().map_err(|_| "invalid_config")?;
    value.recovery_safe_mode = true;
    encoded(&value)
}
fn reserve(out: &Path, build: bool) -> Result<(PathBuf, File, String)> {
    clean(out, build)?;
    let name = hash(out.to_str().ok_or("path")?.as_bytes());
    let home = out.parent().ok_or("parent")?.join(".migrate-v1");
    let job = home.join(&name);
    for path in [&home, &job] {
        if build && !path.exists() {
            private_dir(path)?;
        }
        clean(path, false)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            require(
                fs::metadata(path).map_err(|_| "job")?.permissions().mode() & 0o077 == 0,
                "job_permissions",
            )?;
        }
    }
    let lock = File::open(&job).map_err(|_| "job")?;
    lock.try_lock().map_err(|_| "busy")?;
    Ok((job, lock, name))
}
fn sync_tree(root: &Path) -> Result<()> {
    let mut dirs = vec![root.to_owned()];
    let mut n = 0;
    while n < dirs.len() {
        for item in fs::read_dir(&dirs[n]).map_err(|_| "sync_directory")? {
            let f = item.map_err(|_| "sync_directory")?.path();
            if f.is_dir() {
                dirs.push(f);
            } else {
                sync(&f)?;
            }
        }
        n += 1;
    }
    for d in dirs.iter().rev() {
        sync(d)?;
    }
    Ok(())
}
fn same_files(source: &Inventory, candidate: &Inventory, config: &[u8]) -> Result<()> {
    let mut expected = source.files.clone();
    expected.insert("config/site.json".into(), hash(config));
    let mut actual = candidate.files.clone();
    expected.remove(DB);
    actual.remove(DB);
    require(expected == actual, "file_mismatch")
}
async fn check(
    source: &Path,
    plan: &MigrationPlan,
    path: &Path,
    inv: &Inventory,
    parent: &Path,
) -> Result<String> {
    let copy = scratch(parent)?;
    let files = inventory(path, Some(&copy.0))?;
    same_files(inv, &files, &config(source)?)?;
    storage::packages(&copy.0, &files.files, 1).await?;
    storage::verify(plan.source_profile, source, &copy.0).await?;
    require(files == inventory(path, None)?, "candidate_changed")?;
    files.digest()
}
fn stable(r: &Request, plan: &MigrationPlan, inv: &Inventory) -> Result<()> {
    require(
        read(&r.plan)? == encoded(plan)?
            && hash(&read(&r.manifest)?) == plan.manifest_digest
            && inventory(&r.source, None)? == *inv,
        "stale_source",
    )
}
pub(super) async fn execute(
    build: bool,
    r: &Request,
    plan: &MigrationPlan,
    source: &Path,
    inv: &Inventory,
    digest: &str,
) -> Result<()> {
    let out = r.output.as_ref().ok_or("destination")?;
    let parent = out.parent().ok_or("parent")?;
    let (job, _lock, destination) = reserve(out, build)?;
    space(parent, inv.bytes)?;
    let prep = job.join("prepared.json");
    let receipt = job.join("receipt.json");
    let done = job.join("complete");
    let prepared: Prepared = if build {
        require(
            !prep.exists() && !done.exists() && !receipt.exists(),
            "existing_job",
        )?;
        let stage = scratch(parent)?;
        let root = &stage.0;
        require(
            inventory(&r.source, Some(root))? == *inv,
            "snapshot_changed",
        )?;
        fs::remove_file(root.join(DB)).map_err(|_| "private_copy")?;
        let cfg = root.join("config/site.json");
        if cfg.exists() {
            fs::remove_file(&cfg).map_err(|_| "private_config")?;
        } else if !root.join("config").exists() {
            private_dir(&root.join("config"))?;
        }
        write(&cfg, &config(source)?)?;
        storage::build(plan.source_profile, source, root).await?;
        for name in [
            "runtime/site.lock",
            "database/opendash.sqlite.opendash.lock",
        ] {
            let lock = root.join(name);
            if lock.exists() {
                fs::remove_file(lock).map_err(|_| "stage_lock")?;
            }
        }
        let candidate = check(source, plan, root, inv, parent).await?;
        stable(r, plan, inv)?;
        sync_tree(root)?;
        let record = Prepared {
            version: 1,
            job: hash(root.to_str().ok_or("path")?.as_bytes()),
            destination,
            identity: identity(root)?,
            source: plan.source_digest.clone(),
            binary: plan.executable_digest.clone(),
            plan: digest.to_owned(),
            candidate,
        };
        write(&prep, &encoded(&record)?)?;
        sync(job.parent().ok_or("parent")?)?;
        sync(parent)?;
        publish(root, out)?;
        record
    } else {
        let record: Prepared = serde_json::from_slice(&read(&prep)?).map_err(|_| "job_record")?;
        require(
            record.version == 1
                && record.destination == destination
                && record.identity == identity(out)?
                && record.plan == digest
                && record.source == plan.source_digest
                && record.binary == plan.executable_digest,
            "job_mismatch",
        )?;
        require(
            record.candidate == check(source, plan, out, inv, parent).await?,
            "candidate_mismatch",
        )?;
        stable(r, plan, inv)?;
        record
    };
    let bytes = encoded(&VerifyReceipt {
        version: 1,
        job: prepared.job,
        plan_sha256: digest.to_owned(),
        candidate_digest: prepared.candidate,
        verified: true,
    })?;
    if receipt.exists() {
        require(read(&receipt)? == bytes, "invalid_receipt")?;
    } else {
        require((build || r.recover) && !done.exists(), "missing_receipt")?;
        write(&receipt, &bytes)?;
    }
    if done.exists() {
        require(
            read(&done)? == hash(&bytes).as_bytes(),
            "completion_mismatch",
        )?;
    } else {
        require(build || r.recover, "incomplete")?;
        write(&done, hash(&bytes).as_bytes())?;
    }
    Ok(())
}
