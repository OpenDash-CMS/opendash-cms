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
pub fn sync_dir(path: &Path) -> ApiResult<()> {
    #[cfg(unix)]
    {
        File::open(path)
            .and_then(|f| f.sync_all())
            .map_err(io_error)?;
    }
    Ok(())
}
pub fn write_json<T: Serialize>(path: &Path, value: &T) -> ApiResult<()> {
    let bytes = serde_json::to_vec(value)?;
    if bytes.len() > 8 * 1024 * 1024 {
        return Err(io_error("Journal exceeds size bound"));
    }
    let parent = path.parent().ok_or_else(|| io_error("Missing parent"))?;
    crate::secrets::ensure_private_directory_tree(parent)?;
    let temp = parent.join(format!(".write-{}", crate::auth::generate_random_token()));
    let mut f = crate::secrets::create_private_file(&temp)?;
    f.write_all(&bytes)
        .and_then(|_| f.sync_all())
        .map_err(io_error)?;
    drop(f);
    fs::rename(&temp, path).map_err(io_error)?;
    sync_dir(parent)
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
                fs::rename(&target, &held).map_err(io_error)?;
                sync_dir(&self.root)?;
                sync_dir(&self.dir())?;
            }
            if matches!(self.operation.as_str(), "install" | "update")
                && self.dir().join("new").exists()
            {
                fs::rename(self.dir().join("new"), &target).map_err(io_error)?;
                sync_dir(&self.root)?;
            }
        }
        let mut next = self.clone();
        next.phase = "new_installed".into();
        write_json(&self.journal_path(), &next)
    }
    pub fn rollback(&self) -> ApiResult<()> {
        self.validate()?;
        let target = self.root.join(&self.folder_slug);
        let held = self.dir().join("old");
        if held.exists() {
            if target.exists() {
                crate::secrets::ensure_no_reparse_or_symlink(&target)?;
                fs::remove_dir_all(&target).map_err(io_error)?;
            }
            fs::rename(&held, &target).map_err(io_error)?;
        } else if matches!(self.operation.as_str(), "install" | "update")
            && target.exists()
            && !self.dir().join("new").exists()
        {
            fs::remove_dir_all(&target).map_err(io_error)?;
        }
        self.finish()
    }
    pub fn finish(&self) -> ApiResult<()> {
        self.validate()?;
        if self.dir().exists() {
            crate::secrets::ensure_no_reparse_or_symlink(&self.dir())?;
            fs::remove_dir_all(self.dir()).map_err(io_error)?;
        }
        sync_dir(&self.root)
    }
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
        root: root.into(),
    };
    fs::create_dir_all(root).map_err(io_error)?;
    journal.validate()?;
    if operation == "install" && root.join(slug).exists() {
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
                .and_then(|_| f.sync_all())
                .map_err(io_error)?;
            sync_dir(parent)?;
        }
        sync_dir(&new)?;
    }
    write_json(&journal.journal_path(), &journal)?;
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

pub fn read_files(root: &Path) -> ApiResult<BTreeMap<String, Vec<u8>>> {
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
                if rel == ".complete" {
                    continue;
                }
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
