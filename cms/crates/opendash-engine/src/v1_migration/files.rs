use super::*;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
};
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Snapshot {
    pub version: u32,
    pub source: PathBuf,
    pub offline: bool,
    pub files: BTreeMap<String, String>,
}
#[derive(Default, PartialEq)]
pub(super) struct Inventory {
    pub files: BTreeMap<String, String>,
    pub bytes: u64,
}
impl Inventory {
    pub fn digest(&self) -> Result<String> {
        Ok(hash(
            &serde_json::to_vec(&self.files).map_err(|_| "inventory")?,
        ))
    }
}
pub(super) fn clean(path: &Path, new: bool) -> Result<()> {
    require(
        path.is_absolute() && path.to_str().is_some() && path.file_name().is_some(),
        "absolute_path",
    )?;
    let check = if new {
        path.parent().ok_or("parent")?
    } else {
        path
    };
    require(
        check.canonicalize().is_ok_and(|p| p == check),
        "unsafe_path",
    )?;
    if new {
        require(
            fs::symlink_metadata(path).is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound),
            "already_exists",
        )?;
    }
    Ok(())
}
pub(super) fn private_dir(path: &Path) -> Result<()> {
    let mut d = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        d.mode(0o700);
    }
    d.create(path).map_err(|_| "create_dir")?;
    crate::secrets::ensure_private_directory_tree(path).map_err(|_| "private_acl")
}
pub(super) fn write(path: &Path, data: &[u8]) -> Result<()> {
    let mut file = crate::secrets::create_private_file(path).map_err(|_| "exclusive_file")?;
    file.write_all(data)
        .and_then(|_| file.sync_all())
        .map_err(|_| "sync_file")?;
    sync(path.parent().ok_or("parent")?)
}
pub(super) fn sync(path: &Path) -> Result<()> {
    File::open(path)
        .and_then(|f| f.sync_all())
        .map_err(|_| "sync_directory")
}
pub(super) fn read(path: &Path) -> Result<Vec<u8>> {
    clean(path, false)?;
    let f = File::open(path).map_err(|_| "read_file")?;
    let mut b = Vec::new();
    f.take(16 * 1024 * 1024 + 1)
        .read_to_end(&mut b)
        .map_err(|_| "read_file")?;
    require(b.len() <= 16 * 1024 * 1024, "metadata_limit")?;
    Ok(b)
}
// Cargo can link the binary to its artifact cache. Never exempt snapshot files.
pub(super) fn executable_digest() -> Result<String> {
    let mut f = File::open(std::env::current_exe().map_err(|_| "binary")?).map_err(|_| "binary")?;
    let mut h = Sha256::new();
    std::io::copy(&mut f, &mut h).map_err(|_| "binary")?;
    Ok(format!("{:x}", h.finalize()))
}
pub(super) fn stream(path: &Path, copy: Option<&Path>) -> Result<String> {
    let mut opt = File::options();
    opt.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opt.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    let mut f = opt.open(path).map_err(|_| "open_file")?;
    let meta = f.metadata().map_err(|_| "metadata")?;
    require(meta.is_file(), "special_file")?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        require(meta.nlink() == 1, "hard_link")?;
    }
    let mut dst = copy
        .map(crate::secrets::create_private_file)
        .transpose()
        .map_err(|_| "copy_create")?;
    let mut digest = Sha256::new();
    let mut buf = [0u8; 65536];
    let mut total = 0;
    loop {
        let n = f.read(&mut buf).map_err(|_| "read_file")?;
        if n == 0 {
            break;
        }
        total += n as u64;
        require(total <= meta.len(), "file_changed")?;
        digest.update(&buf[..n]);
        if let Some(out) = &mut dst {
            out.write_all(&buf[..n]).map_err(|_| "disk_write")?;
        }
    }
    require(total == meta.len(), "file_changed")?;
    if let Some(out) = dst {
        out.sync_all().map_err(|_| "sync_file")?;
    }
    Ok(format!("{:x}", digest.finalize()))
}
pub(super) fn inventory(root: &Path, copy: Option<&Path>) -> Result<Inventory> {
    let mut inv = Inventory::default();
    let mut dirs = vec![root.to_owned()];
    let mut seen = BTreeSet::new();
    while let Some(dir) = dirs.pop() {
        for item in fs::read_dir(dir).map_err(|_| "read_tree")? {
            let path = item.map_err(|_| "read_tree")?.path();
            let name = path
                .strip_prefix(root)
                .map_err(|_| "path")?
                .to_str()
                .ok_or("path_encoding")?;
            require(
                !name.contains('\\') && name.len() <= 4096 && seen.len() < 100000,
                "path_limit",
            )?;
            require(seen.insert(name.to_lowercase()), "case_collision")?;
            let ty = fs::symlink_metadata(&path).map_err(|_| "metadata")?;
            require(!ty.is_symlink(), "link")?;
            let dest = copy.map(|x| x.join(name));
            if ty.is_dir() {
                require(
                    !path.ends_with(".git") && !path.ends_with(".migrate-v1"),
                    "checkout",
                )?;
                if let Some(d) = dest {
                    private_dir(&d)?;
                }
                dirs.push(path);
                continue;
            }
            require(
                ty.is_file()
                    && !["-shm", "-wal", "-journal", ".opendash.lock", "site.lock"]
                        .iter()
                        .any(|x| name.ends_with(x)),
                "journal_or_lock",
            )?;
            require(
                matches!(
                    name.split('/').next(),
                    Some(
                        "database"
                            | "themes"
                            | "plugins"
                            | "config"
                            | "uploads"
                            | "runtime"
                            | "languages"
                            | "hub-vault"
                            | "cloud-library"
                            | "seed-meta.json"
                            | "credentials.json"
                            | ".studio-id"
                            | "server.log"
                    )
                ),
                "unknown_store",
            )?;
            inv.bytes = inv.bytes.checked_add(ty.len()).ok_or("size_limit")?;
            inv.files
                .insert(name.to_string(), stream(&path, dest.as_deref())?);
        }
    }
    Ok(inv)
}
pub(super) struct Scratch(pub PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
pub(super) fn scratch(parent: &Path) -> Result<Scratch> {
    let mut id = [0u8; 16];
    use ring::rand::SecureRandom;
    ring::rand::SystemRandom::new()
        .fill(&mut id)
        .map_err(|_| "rng")?;
    let p = parent.join(format!(".v1-{}", hash(&id)));
    private_dir(&p)?;
    Ok(Scratch(p))
}
#[cfg(unix)]
pub(super) fn space(dir: &Path, bytes: u64) -> Result<()> {
    use std::os::unix::ffi::OsStrExt;
    let name = std::ffi::CString::new(dir.as_os_str().as_bytes()).map_err(|_| "path")?;
    let mut out = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    // SAFETY: valid C path, output read only after successful statvfs.
    let stats = unsafe {
        require(
            libc::statvfs(name.as_ptr(), out.as_mut_ptr()) == 0,
            "volume",
        )?;
        out.assume_init()
    };
    let avail = (stats.f_bavail as u64).saturating_mul(stats.f_frsize as u64);
    let need = bytes.saturating_mul(4).saturating_add(1 << 30);
    require(
        avail >= need.saturating_add((need / 10).max(1 << 30)),
        "disk_space",
    )
}
#[cfg(not(unix))]
pub(super) fn space(_: &Path, _: u64) -> Result<()> {
    Err("unsupported_platform")
}
