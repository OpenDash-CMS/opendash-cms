//! Same-volume, journaled package replacement. SQLite commit is the durable witness.
use crate::error::{ApiError, ApiResult};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::OnceLock,
};

mod asset_read;
mod fs_ops;
mod preconditions;
pub(crate) use asset_read::open_owned_regular_file;
pub use asset_read::{
    AssetReadError, read_bounded_owned_file, read_unhashed_theme_asset,
    read_verified_package_asset, sha256_hex,
};
pub use fs_ops::{ensure_safe_parent_dirs, rename, write_file_atomic};
pub(crate) use fs_ops::{remove_dir_all, remove_file};
pub use preconditions::{check_preconditions, header_etag_eq};

#[cfg(test)]
mod tests;

pub fn gate() -> &'static tokio::sync::RwLock<()> {
    static GATE: OnceLock<tokio::sync::RwLock<()>> = OnceLock::new();
    GATE.get_or_init(|| tokio::sync::RwLock::new(()))
}
pub fn io_error(e: impl std::fmt::Display) -> ApiError {
    ApiError::internal(format!("Package filesystem: {e}"))
}
pub fn hash_file(path: &Path) -> ApiResult<String> {
    crate::secrets::ensure_no_reparse_or_symlink(path)?;
    let mut f = File::open(path).map_err(io_error)?;
    let mut sha = Sha256::new();
    let mut buf = [0u8; 65536];
    loop {
        let n = f.read(&mut buf).map_err(io_error)?;
        if n == 0 {
            break;
        }
        sha.update(&buf[..n]);
    }
    Ok(format!("{:x}", sha.finalize()))
}
pub(crate) fn maybe_sync_file(file: &File) -> std::io::Result<()> {
    #[cfg(debug_assertions)]
    if crate::config::debug_fast_test_mode()
        && std::env::var_os("OPENDASH_TEST_FORCE_FSYNC").is_none()
    {
        return Ok(());
    }
    file.sync_all()
}

pub fn sync_dir(path: &Path) -> ApiResult<()> {
    #[cfg(unix)]
    {
        let f = File::open(path).map_err(io_error)?;
        maybe_sync_file(&f).map_err(io_error)?;
    }
    Ok(())
}
pub fn nearest_existing_directory(path: &Path) -> ApiResult<PathBuf> {
    let mut parent = path;
    while !parent.exists() {
        parent = parent
            .parent()
            .ok_or_else(|| io_error("Missing directory ancestor"))?;
    }
    Ok(parent.to_path_buf())
}
pub fn sync_directory_chain(dir: &Path, stop: &Path) -> ApiResult<()> {
    if !dir.starts_with(stop) {
        return Err(io_error("Invalid sync boundary"));
    }
    let mut path = dir;
    loop {
        sync_dir(path)?;
        if path == stop {
            break;
        }
        path = path
            .parent()
            .ok_or_else(|| io_error("Missing sync parent"))?;
    }
    Ok(())
}
pub fn write_json<T: Serialize>(path: &Path, value: &T) -> ApiResult<()> {
    write_json_inner(path, value, None)
}
fn write_json_inner<T: Serialize>(
    path: &Path,
    value: &T,
    owned_temp: Option<PathBuf>,
) -> ApiResult<()> {
    let bytes = serde_json::to_vec(value)?;
    if bytes.len() > 8 * 1024 * 1024 {
        return Err(io_error("Journal exceeds size bound"));
    }
    let parent = path.parent().ok_or_else(|| io_error("Missing parent"))?;
    let durable_parent = nearest_existing_directory(parent)?;
    crate::secrets::ensure_private_directory_tree(parent)?;
    let temp = if let Some(temp) = owned_temp {
        crate::secrets::ensure_no_reparse_or_symlink(&temp)?;
        if temp.exists() {
            remove_file(&temp).map_err(io_error)?;
        }
        temp
    } else {
        parent.join(format!(".write-{}", crate::auth::generate_random_token()))
    };
    let mut f = crate::secrets::create_private_file(&temp)?;
    f.write_all(&bytes)
        .and_then(|_| maybe_sync_file(&f))
        .map_err(io_error)?;
    drop(f);
    rename(&temp, path).map_err(io_error)?;
    sync_directory_chain(parent, &durable_parent)
}
pub fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> ApiResult<T> {
    crate::secrets::ensure_no_reparse_or_symlink(path)?;
    let meta = fs::metadata(path).map_err(io_error)?;
    if meta.len() > 8 * 1024 * 1024 {
        return Err(io_error("Journal exceeds size bound"));
    }
    Ok(serde_json::from_slice(&fs::read(path).map_err(io_error)?)?)
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackageJournal {
    pub version: u32,
    pub transaction_id: String,
    pub kind: String,
    pub package_id: String,
    pub folder_slug: String,
    pub expected_generation: i64,
    pub next_generation: i64,
    pub operation: String,
    pub phase: String,
    #[serde(default)]
    pub had_target: bool,
    #[serde(default)]
    pub file_digests: BTreeMap<String, String>,
    #[serde(skip)]
    pub root: PathBuf,
}
impl PackageJournal {
    pub fn dir(&self) -> PathBuf {
        self.root.join(".staging").join(&self.transaction_id)
    }
    fn journal_path(&self) -> PathBuf {
        self.dir().join("journal.json")
    }
    fn write(&self) -> ApiResult<()> {
        self.validate()?;
        write_json_inner(
            &self.journal_path(),
            self,
            Some(self.dir().join("journal.tmp")),
        )
    }
    fn validate(&self) -> ApiResult<()> {
        if self.version != 1
            || !matches!(self.kind.as_str(), "theme" | "plugin")
            || !opendash_core::package_storage::valid_package_slug(&self.folder_slug)
            || !opendash_core::backup::is_valid_sha256_hex(&self.transaction_id)
            || self.next_generation
                != self
                    .expected_generation
                    .checked_add(1)
                    .ok_or_else(|| io_error("Generation overflow"))?
        {
            return Err(io_error("Invalid package journal"));
        }
        opendash_core::id::validate_package_id(&self.package_id).map_err(io_error)?;
        if !matches!(
            self.operation.as_str(),
            "install" | "update" | "delete" | "unregister"
        ) {
            return Err(io_error("Invalid operation"));
        }
        crate::secrets::ensure_no_reparse_or_symlink(&self.root)?;
        Ok(())
    }
    pub fn publish(&self) -> ApiResult<()> {
        self.validate()?;
        let target = self.root.join(&self.folder_slug);
        let held = self.dir().join("old");
        if self.operation != "unregister" {
            if target.exists() && !held.exists() {
                if self.operation == "install" {
                    return Err(ApiError::conflict(
                        "Destination package folder already exists",
                    ));
                }
                crate::secrets::ensure_no_reparse_or_symlink(&target)?;
                rename(&target, &held).map_err(io_error)?;
                sync_dir(&self.root)?;
                sync_dir(&self.dir())?;
            }
            if matches!(self.operation.as_str(), "install" | "update")
                && self.dir().join("new").exists()
            {
                rename(self.dir().join("new"), &target).map_err(io_error)?;
                sync_dir(&self.root)?;
            }
        }
        let mut next = self.clone();
        next.phase = "new_installed".into();
        next.write()
    }
    pub fn rollback(&self) -> ApiResult<()> {
        self.validate()?;
        let target = self.root.join(&self.folder_slug);
        let held = self.dir().join("old");
        if held.exists() {
            if target.exists() {
                crate::secrets::ensure_no_reparse_or_symlink(&target)?;
                self.verify_new_target(&target)?;
                remove_dir_all(&target).map_err(io_error)?;
            }
            rename(&held, &target).map_err(io_error)?;
        } else if !self.had_target
            && matches!(self.operation.as_str(), "install" | "update")
            && target.exists()
            && !self.dir().join("new").exists()
        {
            self.verify_new_target(&target)?;
            remove_dir_all(&target).map_err(io_error)?;
        }
        sync_dir(&self.root)?;
        self.finish()
    }
    fn verify_new_target(&self, target: &Path) -> ApiResult<()> {
        use sha2::Digest;
        let actual: BTreeMap<_, _> = read_all_files(target)?
            .into_iter()
            .map(|(name, bytes)| (name, format!("{:x}", Sha256::digest(bytes))))
            .collect();
        if self.file_digests.is_empty() || actual != self.file_digests {
            return Err(ApiError::conflict(
                "Package target changed outside this transaction; recovery requires reconciliation",
            ));
        }
        Ok(())
    }
    pub fn finish(&self) -> ApiResult<()> {
        self.validate()?;
        if self.dir().exists() {
            crate::secrets::ensure_no_reparse_or_symlink(&self.dir())?;
            for entry in fs::read_dir(self.dir()).map_err(io_error)? {
                let entry = entry.map_err(io_error)?;
                crate::secrets::ensure_no_reparse_or_symlink(&entry.path())?;
                if !matches!(
                    entry.file_name().to_str(),
                    Some("old" | "new" | "journal.json" | "journal.tmp")
                ) {
                    return Err(ApiError::conflict(
                        "Unknown package transaction file; cleanup requires reconciliation",
                    ));
                }
            }
            // Keep the commit/recovery witness until every payload is gone.
            for name in ["old", "new"] {
                let path = self.dir().join(name);
                if path.exists() {
                    remove_dir_all(path).map_err(io_error)?;
                }
            }
            for name in ["journal.tmp", "journal.json"] {
                let path = self.dir().join(name);
                if path.exists() {
                    remove_file(path).map_err(io_error)?;
                }
            }
            fs::remove_dir(self.dir()).map_err(io_error)?;
        }
        if self.root.join(".staging").is_dir() {
            sync_dir(&self.root.join(".staging"))?;
        }
        sync_dir(&self.root)
    }
}
pub fn require_no_pending_transaction(root: &Path, kind: &str, id: &str) -> ApiResult<()> {
    let staging = root.join(".staging");
    if !staging.exists() {
        return Ok(());
    }
    crate::secrets::ensure_no_reparse_or_symlink(&staging)?;
    for entry in fs::read_dir(staging).map_err(io_error)? {
        let path = entry.map_err(io_error)?.path();
        crate::secrets::ensure_no_reparse_or_symlink(&path)?;
        let journal = path.join("journal.json");
        if !journal.is_file() {
            continue;
        }
        let pending: PackageJournal = read_json(&journal)?;
        pending.validate()?;
        if pending.root != root || pending.kind != kind {
            return Err(ApiError::conflict("Package journal identity changed"));
        }
        if pending.package_id == id {
            return Err(ApiError::conflict(
                "Package recovery/cleanup is pending; reconcile and restart before another mutation",
            ));
        }
    }
    Ok(())
}

pub fn prepare(
    root: &Path,
    kind: &str,
    id: &str,
    slug: &str,
    expected: i64,
    operation: &str,
    files: Option<&BTreeMap<String, Vec<u8>>>,
) -> ApiResult<PackageJournal> {
    let journal = PackageJournal {
        version: 1,
        transaction_id: crate::auth::generate_random_token(),
        kind: kind.into(),
        package_id: id.into(),
        folder_slug: slug.into(),
        expected_generation: expected,
        next_generation: expected
            .checked_add(1)
            .ok_or_else(|| io_error("Generation overflow"))?,
        operation: operation.into(),
        phase: "prepared".into(),
        had_target: fs::symlink_metadata(root.join(slug)).is_ok(),
        file_digests: files
            .map(|files| {
                files
                    .iter()
                    .map(|(name, bytes)| (name.clone(), format!("{:x}", Sha256::digest(bytes))))
                    .collect()
            })
            .unwrap_or_default(),
        root: root.into(),
    };
    fs::create_dir_all(root).map_err(io_error)?;
    journal.validate()?;
    if operation == "install" && journal.had_target {
        return Err(ApiError::conflict(
            "Unregistered destination already exists",
        ));
    }
    if let Some(files) = files {
        for name in files.keys() {
            opendash_core::backup::validate_safe_relative_key(name).map_err(io_error)?;
        }
        let new = journal.dir().join("new");
        fs::create_dir_all(&new).map_err(io_error)?;
        for (name, bytes) in files {
            let path = new.join(name);
            let parent = path.parent().ok_or_else(|| io_error("Invalid parent"))?;
            fs::create_dir_all(parent).map_err(io_error)?;
            let mut f = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
                .map_err(io_error)?;
            f.write_all(bytes)
                .and_then(|_| maybe_sync_file(&f))
                .map_err(io_error)?;
            sync_directory_chain(parent, &new)?;
        }
        sync_dir(&new)?;
    }
    journal.write()?;
    sync_dir(&root.join(".staging"))?;
    sync_dir(root)?;
    Ok(journal)
}
pub async fn recover(db: &sqlx::SqlitePool, root: &Path) -> ApiResult<()> {
    let _gate = gate().write().await;
    let stage = root.join(".staging");
    if !stage.exists() {
        return Ok(());
    }
    crate::secrets::ensure_no_reparse_or_symlink(&stage)?;
    for item in fs::read_dir(&stage).map_err(io_error)? {
        let dir = item.map_err(io_error)?.path();
        crate::secrets::ensure_no_reparse_or_symlink(&dir)?;
        let path = dir.join("journal.json");
        if !path.exists() {
            continue;
        }
        let mut journal: PackageJournal = read_json(&path)?;
        journal.root = root.into();
        journal.validate()?;
        if journal.dir() != dir {
            return Err(io_error("Journal identity/path mismatch"));
        }
        let descriptor =
            crate::storage::package_installations::find(db, &journal.kind, &journal.package_id)
                .await?;
        match descriptor {
            Some(p)
                if p.last_transaction_id == journal.transaction_id
                    && p.install_generation == journal.next_generation =>
            {
                journal.finish()?
            }
            Some(p) if p.install_generation == journal.expected_generation => journal.rollback()?,
            None if journal.expected_generation == 0 => journal.rollback()?,
            _ => return Err(io_error("Package recovery generation mismatch")),
        }
    }
    Ok(())
}

fn read_all_files(root: &Path) -> ApiResult<BTreeMap<String, Vec<u8>>> {
    fn walk(
        root: &Path,
        dir: &Path,
        out: &mut BTreeMap<String, Vec<u8>>,
        total: &mut usize,
    ) -> ApiResult<()> {
        crate::secrets::ensure_no_reparse_or_symlink(dir)?;
        for item in fs::read_dir(dir).map_err(io_error)? {
            let path = item.map_err(io_error)?.path();
            crate::secrets::ensure_no_reparse_or_symlink(&path)?;
            let meta = fs::symlink_metadata(&path).map_err(io_error)?;
            if meta.is_dir() {
                walk(root, &path, out, total)?;
            } else if meta.is_file() {
                if meta.len() > 8 * 1024 * 1024 {
                    return Err(io_error("Package file exceeds bound"));
                }
                let rel = path
                    .strip_prefix(root)
                    .map_err(io_error)?
                    .to_str()
                    .ok_or_else(|| io_error("Non UTF-8 package path"))?
                    .replace('\\', "/");
                opendash_core::backup::validate_safe_relative_key(&rel).map_err(io_error)?;
                *total += meta.len() as usize;
                if *total > 64 * 1024 * 1024 || out.len() >= 1024 {
                    return Err(io_error("Package tree exceeds bound"));
                }
                out.insert(rel, fs::read(&path).map_err(io_error)?);
            } else {
                return Err(io_error("Unexpected package filesystem object"));
            }
        }
        Ok(())
    }
    let mut out = BTreeMap::new();
    walk(root, root, &mut out, &mut 0)?;
    Ok(out)
}

pub fn read_files(root: &Path) -> ApiResult<BTreeMap<String, Vec<u8>>> {
    let mut files = read_all_files(root)?;
    files.remove(".complete");
    Ok(files)
}
