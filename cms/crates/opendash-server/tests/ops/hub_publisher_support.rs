#![allow(dead_code)]

use std::{
    collections::BTreeMap,
    fs,
    io::{Cursor, Read as _, Write as _},
    net::TcpListener,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use age::secrecy::SecretString;
use opendash_core::backup::BackupManifestV1;
use reqwest::{Client, StatusCode, header};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

use crate::current_packages as current;

static SEQ: AtomicU64 = AtomicU64::new(0);

pub struct TempDirGuard(pub PathBuf);

impl TempDirGuard {
    pub fn new(label: &str) -> Self {
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "opendash-hub-ops-{label}-{}-{seq}-{nanos}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp dir");
        Self(fs::canonicalize(&dir).expect("canonical temp dir"))
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub struct ServerGuard {
    pub child: Child,
    pub root: PathBuf,
    pub origin: String,
    pub client: Client,
    pub cookie: String,
    pub csrf: String,
}

impl Drop for ServerGuard {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub async fn spawn_hub_server(
    root: &Path,
    extra_env: &[(&str, &str)],
    bootstrap: bool,
) -> ServerGuard {
    fs::create_dir_all(root).expect("create server root");
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind free port");
    let port = listener.local_addr().expect("addr").port();
    drop(listener);
    let origin = format!("http://127.0.0.1:{port}");
    let log = fs::File::create(root.join("server.log")).expect("log file");
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_opendash"));
    cmd.env("OPENDASH_HOST", "127.0.0.1")
        .env("OPENDASH_PORT", port.to_string())
        .env("OPENDASH_SITE_ROOT", root)
        .env("OPENDASH_PUBLIC_ORIGIN", &origin)
        .stdout(Stdio::from(log.try_clone().expect("clone log")))
        .stderr(Stdio::from(log));
    for (k, v) in extra_env {
        cmd.env(k, v);
    }
    let child = cmd.spawn().expect("spawn opendash server");

    let client = Client::builder().build().expect("client");
    let mut ready = false;
    for _ in 0..500 {
        if let Ok(resp) = client.get(format!("{origin}/api/health")).send().await
            && resp.status() == StatusCode::OK
        {
            ready = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(
        ready,
        "server not ready at {origin}: {}",
        fs::read_to_string(root.join("server.log")).unwrap_or_default()
    );

    if bootstrap {
        let setup = client
            .post(format!("{origin}/auth/setup"))
            .header(header::ORIGIN, &origin)
            .json(&json!({ "username": "admin", "password": "HubOpsTestPassword123!" }))
            .send()
            .await
            .unwrap();
        assert_eq!(setup.status(), StatusCode::CREATED);
    }

    let login = client
        .post(format!("{origin}/auth/login"))
        .header(header::ORIGIN, &origin)
        .json(&json!({ "username": "admin", "password": "HubOpsTestPassword123!" }))
        .send()
        .await
        .unwrap();
    assert_eq!(login.status(), StatusCode::OK);
    let cookie = login
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .filter_map(|s| s.split(';').next())
        .collect::<Vec<_>>()
        .join("; ");
    let body: Value = login.json().await.unwrap();
    let csrf = body["csrf_token"].as_str().unwrap().to_owned();

    ServerGuard {
        child,
        root: root.to_path_buf(),
        origin,
        client,
        cookie,
        csrf,
    }
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

pub fn canonical_digest(files: &BTreeMap<String, Vec<u8>>) -> String {
    let mut hasher = Sha256::new();
    for (rel, content) in files {
        let file_hex = sha256_hex(content);
        hasher.update(rel.as_bytes());
        hasher.update(b"\0");
        hasher.update(file_hex.as_bytes());
        hasher.update(b"\0");
        hasher.update((content.len() as u64).to_le_bytes());
        hasher.update(b"\n");
    }
    format!("{:x}", hasher.finalize())
}

pub fn build_zip(files: &BTreeMap<String, Vec<u8>>) -> Vec<u8> {
    let mut buf = Vec::new();
    {
        let mut writer = ZipWriter::new(Cursor::new(&mut buf));
        let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        for (rel, bytes) in files {
            writer.start_file(rel, opts).unwrap();
            writer.write_all(bytes).unwrap();
        }
        writer.finish().unwrap();
    }
    buf
}

pub fn package_dir_zip(dir: &Path) -> Vec<u8> {
    let mut files = BTreeMap::new();
    fn walk(base: &Path, cur: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        for entry in fs::read_dir(cur).unwrap() {
            let p = entry.unwrap().path();
            let name = p.file_name().unwrap().to_str().unwrap();
            if name == "README.md" || name == ".DS_Store" {
                continue;
            }
            if p.is_dir() {
                walk(base, &p, out);
            } else {
                let rel = p
                    .strip_prefix(base)
                    .unwrap()
                    .to_str()
                    .unwrap()
                    .replace('\\', "/");
                out.insert(rel, fs::read(&p).unwrap());
            }
        }
    }
    walk(dir, dir, &mut files);
    build_zip(&files)
}

pub async fn activate_opendashcms_theme(srv: &ServerGuard) {
    let theme_dir =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/themes/opendashcms-theme");
    let zip_bytes = package_dir_zip(&theme_dir);
    let inst = srv
        .client
        .post(format!("{}/api/admin/themes", srv.origin))
        .header(header::COOKIE, &srv.cookie)
        .header(header::ORIGIN, &srv.origin)
        .header("X-CSRF-Token", &srv.csrf)
        .header(header::CONTENT_TYPE, "application/zip")
        .body(zip_bytes)
        .send()
        .await
        .unwrap();
    assert_eq!(inst.status(), StatusCode::CREATED);

    let etag = current::selection_etag(&srv.client, &srv.origin, &srv.cookie).await;
    let act = srv
        .client
        .put(format!("{}/api/admin/themes/active", srv.origin))
        .header(header::COOKIE, &srv.cookie)
        .header(header::ORIGIN, &srv.origin)
        .header("X-CSRF-Token", &srv.csrf)
        .header(header::IF_MATCH, &etag)
        .json(&json!({ "theme_id": "opendashcms-theme" }))
        .send()
        .await
        .unwrap();
    assert_eq!(act.status(), StatusCode::OK);
}

pub fn build_theme_pkg_zip(id: &str, version: &str) -> (Vec<u8>, String) {
    let manifest = serde_json::to_vec_pretty(&json!({
        "manifest_version": 1,
        "theme_id": id,
        "name": format!("Theme {id}"),
        "version": version,
        "design_tokens": { "colors": { "primary": "#111111" } },
        "templates": [
            { "kind": "index", "file": "index.html" },
            { "kind": "page", "file": "page.html" }
        ]
    }))
    .unwrap();
    let idx = current::full_template_fixture(
        &format!("<main data-ver=\"{version}\"><h1>{{{{ site.title }}}}</h1></main>"),
        false,
        false,
    );
    let pg = current::full_template_fixture("<main>{{ od_content() }}</main>", true, false);
    let mut files = BTreeMap::new();
    files.insert("theme.json".into(), manifest);
    files.insert("index.html".into(), idx.into_bytes());
    files.insert("page.html".into(), pg.into_bytes());
    let digest = canonical_digest(&files);
    (build_zip(&files), digest)
}

pub fn build_plugin_pkg_zip(id: &str, version: &str) -> (Vec<u8>, String) {
    let manifest = serde_json::to_vec_pretty(&json!({
        "id": id,
        "version": version,
        "api_version": 1,
        "manifest_schema": 4,
        "min_host_version": opendash_core::plugin::CURRENT_HOST_VERSION,
        "name": format!("Plugin {id}"),
        "entrypoint": "plugin.js",
        "permissions": {},
        "public_assets": [],
        "routes": []
    }))
    .unwrap();
    let mut files = BTreeMap::new();
    files.insert("manifest.json".into(), manifest);
    files.insert("plugin.js".into(), b"export function onLoad() {}".to_vec());
    let digest = canonical_digest(&files);
    (build_zip(&files), digest)
}

pub fn build_cloud_template_pkg_zip(slug: &str, title: &str) -> Vec<u8> {
    let pkg = json!({
        "schema_version": 1,
        "slug": slug,
        "title": title,
        "kind": "section",
        "category": "hero",
        "collection": "token-first-starter",
        "description": format!("Description for {title}"),
        "assets": [],
        "document": {
            "schema_version": 1,
            "blocks": [{
                "id": format!("sec-{slug}"),
                "block_id": "core/section",
                "props": { "tag": "section", "content_width": "wide" },
                "children": [{
                    "id": format!("hd-{slug}"),
                    "block_id": "core/heading",
                    "props": { "level": "h2", "text": title, "size": "2xl" }
                }]
            }]
        }
    });
    let mut files = BTreeMap::new();
    files.insert(
        "package.json".into(),
        serde_json::to_vec_pretty(&pkg).unwrap(),
    );
    build_zip(&files)
}

pub fn cli_keygen(dir: &Path) -> (PathBuf, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_opendash"))
        .args([
            "updates",
            "keygen",
            "--out-dir",
            dir.to_str().unwrap(),
            "--force",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "keygen failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    (
        PathBuf::from(v["private_key_path"].as_str().unwrap()),
        v["public_key_hex"].as_str().unwrap().to_owned(),
    )
}

pub fn cli_sign_index(dir: &Path, raw_index_json: &str, key_file: &Path, base_url: &str) -> Value {
    let idx_path = dir.join("index.json");
    let sig_path = dir.join("index.json.sig");
    fs::write(&idx_path, raw_index_json.as_bytes()).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_opendash"))
        .args([
            "updates",
            "sign-index",
            "--index",
            idx_path.to_str().unwrap(),
            "--key-file",
            key_file.to_str().unwrap(),
            "--key-id",
            "test-hub-key",
            "--base-url",
            base_url,
            "--out",
            sig_path.to_str().unwrap(),
            "--json",
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "sign-index failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&fs::read(&sig_path).unwrap()).unwrap()
}

pub async fn poll_op_job(srv: &ServerGuard, job_id: &str) -> Value {
    for _ in 0..240 {
        let resp = srv
            .client
            .get(format!("{}/api/admin/operations/jobs/{job_id}", srv.origin))
            .header(header::COOKIE, &srv.cookie)
            .send()
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let job: Value = resp.json().await.map(current::normalize).unwrap();
        if matches!(
            job["state"].as_str(),
            Some("succeeded" | "failed" | "canceled")
        ) {
            return job;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("job {job_id} timed out");
}

pub fn decrypt_backup_manifest(age_bytes: &[u8], passphrase: &str) -> BackupManifestV1 {
    let age::Decryptor::Passphrase(mut dec) = age::Decryptor::new(Cursor::new(age_bytes)).unwrap()
    else {
        panic!("expected passphrase decryptor");
    };
    let mut id = age::scrypt::Identity::new(SecretString::from(passphrase.to_owned()));
    id.set_max_work_factor(16);
    let mut reader = dec
        .decrypt(std::iter::once(&id as &dyn age::Identity))
        .unwrap();
    let mut zip_bytes = Vec::new();
    reader.read_to_end(&mut zip_bytes).unwrap();
    let mut archive = zip::ZipArchive::new(Cursor::new(zip_bytes)).unwrap();
    let mut mf = archive.by_name("manifest.json").unwrap();
    let mut raw = Vec::new();
    mf.read_to_end(&mut raw).unwrap();
    opendash_core::backup_manifest_v2::parse_backup_manifest(&raw).unwrap()
}
