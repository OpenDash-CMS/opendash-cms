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

pub fn build_hub_test_theme_zip() -> Vec<u8> {
    fn pub_field(key: &str, label: &str, ftype: &str, extra: Value) -> Value {
        let mut obj = serde_json::Map::new();
        obj.insert("key".into(), json!(key));
        obj.insert("label".into(), json!(label));
        obj.insert("type".into(), json!(ftype));
        obj.insert(
            "acl".into(),
            json!({ "min_view_role": "editor", "min_edit_role": "editor", "public_exposure": "public" }),
        );
        if let Some(map) = extra.as_object() {
            for (k, v) in map {
                obj.insert(k.clone(), v.clone());
            }
        }
        Value::Object(obj)
    }
    fn priv_field(key: &str, label: &str, ftype: &str, extra: Value) -> Value {
        let mut obj = serde_json::Map::new();
        obj.insert("key".into(), json!(key));
        obj.insert("label".into(), json!(label));
        obj.insert("type".into(), json!(ftype));
        obj.insert(
            "acl".into(),
            json!({ "min_view_role": "editor", "min_edit_role": "admin", "public_exposure": "private" }),
        );
        if let Some(map) = extra.as_object() {
            for (k, v) in map {
                obj.insert(k.clone(), v.clone());
            }
        }
        Value::Object(obj)
    }
    fn github_fields() -> Vec<Value> {
        vec![
            pub_field("source_repo_url", "Source Repo", "link", json!({})),
            pub_field(
                "repo_subpath",
                "Subpath",
                "text",
                json!({ "max_chars": 160 }),
            ),
            pub_field("git_ref", "Git Ref", "text", json!({ "max_chars": 128 })),
            pub_field("release_zip_url", "Release ZIP URL", "url", json!({})),
            priv_field(
                "synced_source_key",
                "Synced Key",
                "text",
                json!({ "max_chars": 64 }),
            ),
            priv_field(
                "failed_source_key",
                "Failed Key",
                "text",
                json!({ "max_chars": 64 }),
            ),
            priv_field(
                "sync_status",
                "Sync Status",
                "select",
                json!({
                    "allow_null": true,
                    "default": "idle",
                    "options": [
                        { "value": "idle", "label": "Idle" },
                        { "value": "syncing", "label": "Syncing" },
                        { "value": "synced", "label": "Synced" },
                        { "value": "error", "label": "Error" }
                    ]
                }),
            ),
            priv_field(
                "last_sync_error",
                "Sync Error",
                "textarea",
                json!({ "max_chars": 512 }),
            ),
            priv_field(
                "last_synced_at",
                "Last Synced",
                "text",
                json!({ "max_chars": 48 }),
            ),
        ]
    }
    let mut pkg_fields = vec![
        pub_field(
            "package_id",
            "Package ID",
            "text",
            json!({ "max_chars": 64 }),
        ),
        pub_field(
            "latest_version",
            "Latest Version",
            "text",
            json!({ "max_chars": 32 }),
        ),
        pub_field(
            "min_cms_version",
            "Min CMS",
            "text",
            json!({ "max_chars": 32 }),
        ),
        pub_field(
            "security_advisory",
            "Security",
            "boolean",
            json!({ "default": false }),
        ),
        pub_field(
            "changelog_summary",
            "Changelog",
            "textarea",
            json!({ "max_chars": 600 }),
        ),
        pub_field(
            "zip_sha256",
            "ZIP SHA-256",
            "text",
            json!({ "max_chars": 64 }),
        ),
        pub_field("zip_size_bytes", "ZIP Size", "number", json!({})),
        pub_field(
            "content_digest",
            "Content Digest",
            "text",
            json!({ "max_chars": 80 }),
        ),
        pub_field(
            "release_history",
            "Release History",
            "repeater",
            json!({
                "max_items": 32,
                "fields": [
                    { "key": "version", "label": "Version", "type": "text", "max_chars": 32 },
                    { "key": "content_digest", "label": "Content Digest", "type": "text", "max_chars": 80 },
                    { "key": "zip_sha256", "label": "ZIP SHA-256", "type": "text", "max_chars": 64 },
                    { "key": "released_at", "label": "Released At", "type": "text", "max_chars": 48 },
                    { "key": "changelog", "label": "Changelog", "type": "textarea", "max_chars": 400 }
                ]
            }),
        ),
    ];
    pkg_fields.extend(github_fields());

    let mut tpl_fields = vec![
        pub_field(
            "template_kind",
            "Kind",
            "select",
            json!({ "allow_null": false, "default": "section", "options": [{ "value": "section", "label": "Section" }, { "value": "page", "label": "Page" }] }),
        ),
        pub_field(
            "min_cms_version",
            "Min CMS",
            "text",
            json!({ "max_chars": 32 }),
        ),
        pub_field(
            "mobile_preview",
            "Mobile Preview",
            "media",
            json!({ "media_kind": "image" }),
        ),
        pub_field("tags_csv", "Tags", "text", json!({ "max_chars": 240 })),
    ];
    tpl_fields.extend(github_fields());

    let manifest = serde_json::to_vec_pretty(&json!({
        "manifest_version": 1,
        "theme_id": "hub-test-theme",
        "name": "Hub Test Theme",
        "version": "1.0.0",
        "design_tokens": { "colors": { "primary": "#111111" } },
        "templates": [
            { "kind": "index", "file": "index.html" },
            { "kind": "page", "file": "page.html" },
            { "kind": "single", "file": "single.html" },
            { "kind": "archive", "file": "archive.html" }
        ],
        "declarations": {
            "taxonomy_definitions": [
                { "key": "template_category", "label": "Template Categories", "hierarchical": false, "public": true, "rewrite_base": "template-category" },
                { "key": "template_collection", "label": "Template Collections", "hierarchical": false, "public": true, "rewrite_base": "template-collection" },
                { "key": "theme_category", "label": "Theme Categories", "hierarchical": false, "public": true, "rewrite_base": "theme-category" },
                { "key": "plugin_category", "label": "Plugin Categories", "hierarchical": false, "public": true, "rewrite_base": "plugin-category" }
            ],
            "content_types": [
                { "key": "cloud_template", "label": "Templates", "singular_label": "Template", "taxonomies": ["template_category", "template_collection"], "rewrite_base": "templates", "settings": { "public": true, "has_archive": true, "publication": "draft_publish", "hierarchical": false, "supports": ["builder", "featured_image", "excerpt", "menu_order"] } },
                { "key": "theme_package", "label": "Themes", "singular_label": "Theme", "taxonomies": ["theme_category"], "rewrite_base": "theme-catalog", "settings": { "public": true, "has_archive": true, "publication": "draft_publish", "hierarchical": false, "supports": ["editor", "builder", "featured_image", "excerpt", "menu_order"] } },
                { "key": "plugin_package", "label": "Plugins", "singular_label": "Plugin", "taxonomies": ["plugin_category"], "rewrite_base": "plugins", "settings": { "public": true, "has_archive": true, "publication": "draft_publish", "hierarchical": false, "supports": ["editor", "builder", "featured_image", "excerpt", "menu_order"] } },
                { "key": "core_release", "label": "Core Releases", "singular_label": "Core Release", "taxonomies": [], "rewrite_base": "releases", "settings": { "public": true, "has_archive": true, "publication": "draft_publish", "hierarchical": false, "supports": ["editor", "excerpt", "menu_order"] } }
            ],
            "field_groups": [
                { "local_key": "template_meta", "title": "Template Meta", "default_region": "sidebar", "location": [[{ "param": "content_type", "op": "eq", "value": "cloud_template" }]], "fields": tpl_fields },
                { "local_key": "theme_package_meta", "title": "Theme Meta", "default_region": "sidebar", "location": [[{ "param": "content_type", "op": "eq", "value": "theme_package" }]], "fields": pkg_fields.clone() },
                { "local_key": "plugin_package_meta", "title": "Plugin Meta", "default_region": "sidebar", "location": [[{ "param": "content_type", "op": "eq", "value": "plugin_package" }]], "fields": pkg_fields },
                { "local_key": "core_release_meta", "title": "Core Release Meta", "default_region": "sidebar", "location": [[{ "param": "content_type", "op": "eq", "value": "core_release" }]], "fields": [
                    pub_field("release_version", "Release Version", "text", json!({ "max_chars": 32 })),
                    pub_field("security_advisory", "Security Advisory", "boolean", json!({ "default": false })),
                    pub_field("release_url", "Release Notes URL", "url", json!({}))
                ] }
            ]
        }
    }))
    .unwrap();
    let idx =
        current::full_template_fixture("<main><h1>{{ site.title }}</h1></main>", false, false);
    let pg = current::full_template_fixture("<main>{{ od_content() }}</main>", true, false);
    let mut files = BTreeMap::new();
    files.insert("theme.json".into(), manifest);
    files.insert("index.html".into(), idx.clone().into_bytes());
    files.insert("page.html".into(), pg.clone().into_bytes());
    files.insert("single.html".into(), pg.into_bytes());
    files.insert("archive.html".into(), idx.into_bytes());
    build_zip(&files)
}

pub async fn activate_opendashcms_theme(srv: &ServerGuard) {
    let zip_bytes = build_hub_test_theme_zip();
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
    let st = inst.status();
    let err_body = inst.text().await.unwrap_or_default();
    assert_eq!(
        st,
        StatusCode::CREATED,
        "install hub-test-theme failed: {err_body}"
    );

    let etag = current::selection_etag(&srv.client, &srv.origin, &srv.cookie).await;
    let act = srv
        .client
        .put(format!("{}/api/admin/themes/active", srv.origin))
        .header(header::COOKIE, &srv.cookie)
        .header(header::ORIGIN, &srv.origin)
        .header("X-CSRF-Token", &srv.csrf)
        .header(header::IF_MATCH, &etag)
        .json(&json!({ "theme_id": "hub-test-theme" }))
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
    files.insert("plugin.js".into(), b"function onLoad() {}\n".to_vec());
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
    for _ in 0..1200 {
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
    let dec = age::Decryptor::new(Cursor::new(age_bytes)).unwrap();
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
