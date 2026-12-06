#![allow(dead_code)]

use std::{
    collections::BTreeMap,
    fs,
    io::{Cursor, Write as _},
    net::TcpListener,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use axum::{
    Router,
    extract::{Path as AxumPath, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
    routing::get,
};
use reqwest::Client;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use zip::write::SimpleFileOptions;

static TEST_SEQ: AtomicU64 = AtomicU64::new(0);

pub struct TempDirGuard(pub PathBuf);

impl TempDirGuard {
    pub fn new(label: &str) -> Self {
        let seq = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("time")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "opendash-updates-ops-{label}-{}-{seq}-{nanos}",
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

pub async fn start_isolated_server(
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
        .stdout(Stdio::from(log.try_clone().expect("clone log")))
        .stderr(Stdio::from(log));
    for (k, v) in extra_env {
        cmd.env(k, v);
    }
    let child = cmd.spawn().expect("spawn opendash server");

    let client = Client::builder().build().expect("reqwest client");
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
            .json(&json!({ "username": "admin", "password": "UpdatesTestPassword123!" }))
            .send()
            .await
            .expect("auth setup");
        assert_eq!(setup.status(), StatusCode::CREATED);
    }
    let login = client
        .post(format!("{origin}/auth/login"))
        .header(header::ORIGIN, &origin)
        .json(&json!({ "username": "admin", "password": "UpdatesTestPassword123!" }))
        .send()
        .await
        .expect("auth login");
    assert_eq!(login.status(), StatusCode::OK);
    let cookie = login
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .filter_map(|s| s.split(';').next())
        .collect::<Vec<_>>()
        .join("; ");
    let body: Value = login.json().await.expect("login body");
    let csrf = body["csrf_token"].as_str().expect("csrf token").to_owned();

    ServerGuard {
        child,
        root: root.to_path_buf(),
        origin,
        client,
        cookie,
        csrf,
    }
}

pub fn canonical_digest(files: &BTreeMap<String, Vec<u8>>) -> String {
    let mut hasher = Sha256::new();
    for (rel, content) in files {
        let file_hex = format!("{:x}", Sha256::digest(content));
        hasher.update(rel.as_bytes());
        hasher.update(b"\0");
        hasher.update(file_hex.as_bytes());
        hasher.update(b"\0");
        hasher.update((content.len() as u64).to_le_bytes());
        hasher.update(b"\n");
    }
    format!("{:x}", hasher.finalize())
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

pub fn build_zip(files: &BTreeMap<String, Vec<u8>>) -> Vec<u8> {
    let mut buf = Vec::new();
    {
        let mut writer = zip::ZipWriter::new(Cursor::new(&mut buf));
        let opts =
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        for (rel, bytes) in files {
            writer.start_file(rel, opts).expect("start zip entry");
            writer.write_all(bytes).expect("write zip entry");
        }
        writer.finish().expect("finish zip");
    }
    buf
}

pub fn build_theme_zip(
    id: &str,
    name: &str,
    version: &str,
    footer_marker: &str,
) -> (Vec<u8>, String) {
    let manifest = serde_json::to_vec_pretty(&json!({
        "manifest_version": 1,
        "theme_id": id,
        "name": name,
        "version": version,
        "design_tokens": { "colors": { "primary": "#111111" } },
        "templates": [
            { "kind": "index", "file": "index.html" },
            { "kind": "page", "file": "page.html" },
            { "kind": "single", "file": "single.html" }
        ]
    }))
    .expect("theme manifest");

    let index_html = crate::current_packages::full_template_fixture(
        &format!(
            "<main data-ver=\"{version}\"><h1>{{{{ site.title }}}}</h1><footer>{footer_marker}</footer></main>"
        ),
        false,
        false,
    );
    let page_html = crate::current_packages::full_template_fixture(
        "<main>{{ od_content() }}</main>",
        true,
        false,
    );
    let single_html = crate::current_packages::full_template_fixture(
        "<main><article><h1>{{ entry.title }}</h1></article>{{ od_content() }}</main>",
        true,
        false,
    );

    let mut files = BTreeMap::new();
    files.insert("theme.json".into(), manifest);
    files.insert("index.html".into(), index_html.into_bytes());
    files.insert("page.html".into(), page_html.into_bytes());
    files.insert("single.html".into(), single_html.into_bytes());
    let digest = canonical_digest(&files);
    (build_zip(&files), digest)
}

pub fn build_plugin_zip(
    id: &str,
    name: &str,
    version: &str,
    permissions: Value,
    public_assets: &[&str],
    routes: Value,
    plugin_js: &str,
    extra_files: &[(&str, &[u8])],
) -> (Vec<u8>, String) {
    let manifest = serde_json::to_vec_pretty(&json!({
        "id": id,
        "version": version,
        "api_version": 1,
        "manifest_schema": 4,
        "min_host_version": opendash_core::plugin::CURRENT_HOST_VERSION,
        "name": name,
        "entrypoint": "plugin.js",
        "permissions": permissions,
        "public_assets": public_assets,
        "routes": routes
    }))
    .expect("plugin manifest");

    let mut files = BTreeMap::new();
    files.insert("manifest.json".into(), manifest);
    files.insert("plugin.js".into(), plugin_js.as_bytes().to_vec());
    for (rel, data) in extra_files {
        files.insert((*rel).to_owned(), data.to_vec());
    }
    let digest = canonical_digest(&files);
    (build_zip(&files), digest)
}

pub fn cli_keygen(out_dir: &Path) -> (PathBuf, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_opendash"))
        .args([
            "updates",
            "keygen",
            "--out-dir",
            out_dir.to_str().expect("utf8 path"),
            "--force",
            "--json",
        ])
        .output()
        .expect("run keygen");
    assert!(
        output.status.success(),
        "keygen failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let parsed: Value = serde_json::from_slice(&output.stdout).expect("keygen json");
    let key_file = PathBuf::from(
        parsed["private_key_path"]
            .as_str()
            .expect("private_key_path"),
    );
    let pub_hex = parsed["public_key_hex"]
        .as_str()
        .expect("pub_hex")
        .to_owned();
    (key_file, pub_hex)
}

pub fn cli_sign_index(
    work_dir: &Path,
    index_val: &Value,
    key_file: &Path,
    key_id: &str,
    base_url: Option<&str>,
) -> (Vec<u8>, Vec<u8>) {
    let index_path = work_dir.join("index.json");
    let sig_path = work_dir.join("index.json.sig");
    let index_bytes = serde_json::to_vec_pretty(index_val).expect("serialize index");
    fs::write(&index_path, &index_bytes).expect("write index.json");
    let mut args = vec![
        "updates".to_owned(),
        "sign-index".to_owned(),
        "--index".to_owned(),
        index_path.to_str().expect("idx str").to_owned(),
        "--key-file".to_owned(),
        key_file.to_str().expect("key str").to_owned(),
        "--key-id".to_owned(),
        key_id.to_owned(),
        "--out".to_owned(),
        sig_path.to_str().expect("sig str").to_owned(),
        "--json".to_owned(),
    ];
    if let Some(url) = base_url {
        args.push("--base-url".to_owned());
        args.push(url.to_owned());
    }
    let output = Command::new(env!("CARGO_BIN_EXE_opendash"))
        .args(&args)
        .output()
        .expect("run sign-index");
    assert!(
        output.status.success(),
        "sign-index failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let sig_bytes = fs::read(&sig_path).expect("read index.json.sig");
    (index_bytes, sig_bytes)
}

#[derive(Clone)]
pub struct MockFeedData {
    pub index_bytes: Vec<u8>,
    pub sig_bytes: Vec<u8>,
    pub etag: String,
    pub index_status_override: Option<StatusCode>,
    pub packages: BTreeMap<String, Vec<u8>>,
}

pub struct MockFeedServer {
    pub base_url: String,
    pub state: Arc<Mutex<MockFeedData>>,
}

impl MockFeedServer {
    pub async fn start(initial: MockFeedData) -> Self {
        let state = Arc::new(Mutex::new(initial));
        let app = Router::new()
            .route("/updates/v1/index.json", get(serve_index))
            .route("/updates/v1/index.json.sig", get(serve_sig))
            .route("/updates/v1/packages/{*rel}", get(serve_pkg))
            .with_state(state.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind mock feed");
        let port = listener.local_addr().expect("mock addr").port();
        tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });
        Self {
            base_url: format!("http://127.0.0.1:{port}/updates/v1/"),
            state,
        }
    }
}

async fn serve_index(
    State(state): State<Arc<Mutex<MockFeedData>>>,
    headers: HeaderMap,
) -> Response {
    let data = state.lock().expect("mock lock").clone();
    if let Some(st) = data.index_status_override {
        return (st, "forced failure").into_response();
    }
    if headers
        .get(header::IF_NONE_MATCH)
        .and_then(|v| v.to_str().ok())
        == Some(data.etag.as_str())
    {
        let mut resp_headers = HeaderMap::new();
        if let Ok(hv) = HeaderValue::from_str(&data.etag) {
            resp_headers.insert(header::ETAG, hv);
        }
        return (StatusCode::NOT_MODIFIED, resp_headers).into_response();
    }
    let mut resp_headers = HeaderMap::new();
    resp_headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/json"),
    );
    if let Ok(hv) = HeaderValue::from_str(&data.etag) {
        resp_headers.insert(header::ETAG, hv);
    }
    (StatusCode::OK, resp_headers, data.index_bytes).into_response()
}

async fn serve_sig(State(state): State<Arc<Mutex<MockFeedData>>>) -> Response {
    let data = state.lock().expect("mock lock").clone();
    (
        StatusCode::OK,
        [(header::CONTENT_TYPE, "application/json")],
        data.sig_bytes,
    )
        .into_response()
}

async fn serve_pkg(
    State(state): State<Arc<Mutex<MockFeedData>>>,
    AxumPath(rel): AxumPath<String>,
) -> Response {
    let key = rel.trim_start_matches('/').to_owned();
    let data = state.lock().expect("mock lock").clone();
    match data.packages.get(&key) {
        Some(bytes) => (
            StatusCode::OK,
            [(header::CONTENT_TYPE, "application/zip")],
            bytes.clone(),
        )
            .into_response(),
        None => (StatusCode::NOT_FOUND, "missing").into_response(),
    }
}

pub fn rfc3339_offset(hours: i64) -> String {
    let secs = i64::try_from(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("time")
            .as_secs(),
    )
    .expect("i64")
        + hours * 3600;
    let ts = std::time::UNIX_EPOCH + Duration::from_secs(u64::try_from(secs.max(0)).unwrap());
    let secs_since_epoch = ts.duration_since(UNIX_EPOCH).unwrap().as_secs() as i64;
    let days = secs_since_epoch.div_euclid(86400);
    let rem = secs_since_epoch.rem_euclid(86400);
    let (y, m, d) = civil_from_days(days);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60
    )
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    (y + if m <= 2 { 1 } else { 0 }, m, d)
}
