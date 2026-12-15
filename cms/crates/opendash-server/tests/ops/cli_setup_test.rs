use std::{
    fs,
    io::{Read, Write},
    net::TcpListener,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::atomic::{AtomicU64, Ordering},
    thread,
    time::Duration,
};

use serde_json::{Value, json};

static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

fn opendash_bin() -> &'static str {
    env!("CARGO_BIN_EXE_opendash")
}

struct TempDirGuard(PathBuf);

impl TempDirGuard {
    fn new(label: &str) -> Self {
        let id = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "opendash-cli-setup-{label}-{}-{id}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp dir");
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct ServerGuard(Option<Child>);

impl ServerGuard {
    fn child_mut(&mut self) -> &mut Child {
        self.0.as_mut().expect("server child missing")
    }

    fn stop_and_collect(mut self) -> std::process::Output {
        let mut child = self.0.take().expect("server child missing");
        let _ = child.kill();
        child.wait_with_output().expect("wait server child")
    }
}

impl Drop for ServerGuard {
    fn drop(&mut self) {
        if let Some(ref mut child) = self.0 {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

fn free_loopback_port(addr: &str) -> Option<u16> {
    TcpListener::bind(addr)
        .ok()
        .and_then(|l| l.local_addr().ok())
        .map(|a| a.port())
}

fn spawn_single_http_response(
    addr: &str,
    raw_response: Vec<u8>,
) -> Option<(u16, thread::JoinHandle<()>)> {
    let listener = TcpListener::bind(addr).ok()?;
    let port = listener.local_addr().ok()?.port();
    let handle = thread::spawn(move || {
        if let Ok((mut stream, _)) = listener.accept() {
            let mut req_buf = [0u8; 1024];
            let _ = stream.read(&mut req_buf);
            let _ = stream.write_all(&raw_response);
            let _ = stream.flush();
        }
    });
    Some((port, handle))
}

#[test]
fn init_doctor_and_check_config_respect_read_only_and_global_site() {
    let base = TempDirGuard::new("init-doctor");
    let nonexistent = base.path().join("does-not-exist");

    let missing_doc = Command::new(opendash_bin())
        .args(["--site"])
        .arg(&nonexistent)
        .args(["doctor", "--json"])
        .env_remove("OPENDASH_SITE_ROOT")
        .env_remove("OPENDASH_BIND_ADDR")
        .env_remove("OPENDASH_PUBLIC_ORIGIN")
        .output()
        .expect("run doctor on nonexistent dir");
    assert!(!missing_doc.status.success());
    assert!(
        !nonexistent.exists(),
        "doctor must never create missing site_root"
    );
    let missing_json: Value =
        serde_json::from_slice(&missing_doc.stdout).expect("parse doctor json");
    assert_eq!(missing_json["ok"], Value::Bool(false));

    let missing_check = Command::new(opendash_bin())
        .args(["--site"])
        .arg(&nonexistent)
        .args(["check", "config"])
        .env_remove("OPENDASH_SITE_ROOT")
        .output()
        .expect("run check config");
    assert!(missing_check.status.success());
    assert!(!nonexistent.join("database").exists());
    assert!(!nonexistent.join("runtime").exists());

    let site_dir = base.path().join("my-site");
    let init_out = Command::new(opendash_bin())
        .args(["init"])
        .arg(&site_dir)
        .args(["--port", "18891"])
        .env_remove("OPENDASH_SITE_ROOT")
        .output()
        .expect("run init");
    assert!(
        init_out.status.success(),
        "init failed: {}",
        String::from_utf8_lossy(&init_out.stderr)
    );
    let init_stdout = String::from_utf8_lossy(&init_out.stdout);
    assert!(init_stdout.contains("opendash serve --site"));
    assert!(site_dir.join("config/site.json").is_file());
    assert!(!site_dir.join("database/opendash.sqlite").exists());
    assert!(!site_dir.join("runtime").exists());

    // doctor immediately after init exits 0 with warn on database & http_health
    let post_init_doc = Command::new(opendash_bin())
        .args(["doctor", "--site"])
        .arg(&site_dir)
        .arg("--json")
        .env_remove("OPENDASH_SITE_ROOT")
        .env_remove("OPENDASH_BIND_ADDR")
        .env_remove("OPENDASH_PUBLIC_ORIGIN")
        .output()
        .expect("doctor after init");
    assert!(
        post_init_doc.status.success(),
        "doctor post-init failed: {}",
        String::from_utf8_lossy(&post_init_doc.stdout)
    );
    let doc_json: Value =
        serde_json::from_slice(&post_init_doc.stdout).expect("parse post-init doctor json");
    assert_eq!(doc_json["ok"], Value::Bool(true));
    assert!(!site_dir.join("database/opendash.sqlite").exists());
    assert!(!site_dir.join("runtime").exists());

    // global --site check config + --port override equivalence
    let cfg_a = Command::new(opendash_bin())
        .args(["--site"])
        .arg(&site_dir)
        .args(["check", "config", "--port", "19123"])
        .env_remove("OPENDASH_SITE_ROOT")
        .output()
        .expect("check config --site before");
    let cfg_b = Command::new(opendash_bin())
        .args(["check", "config", "--site"])
        .arg(&site_dir)
        .args(["--port=19123"])
        .env_remove("OPENDASH_SITE_ROOT")
        .output()
        .expect("check config --site after");
    assert!(cfg_a.status.success() && cfg_b.status.success());
    let ja: Value = serde_json::from_slice(&cfg_a.stdout).expect("json a");
    let jb: Value = serde_json::from_slice(&cfg_b.stdout).expect("json b");
    assert_eq!(ja["port"], json!(19123));
    assert_eq!(ja, jb);

    // init refuses overwrite without --force and preserves database with --force
    let deny_reinit = Command::new(opendash_bin())
        .args(["init"])
        .arg(&site_dir)
        .output()
        .expect("reinit without force");
    assert!(!deny_reinit.status.success());

    let db_sentinel = site_dir.join("database/opendash.sqlite");
    fs::write(&db_sentinel, b"sentinel").expect("write db sentinel");
    let force_reinit = Command::new(opendash_bin())
        .args(["init"])
        .arg(&site_dir)
        .args(["--port", "18892", "--force"])
        .output()
        .expect("reinit with force");
    assert!(force_reinit.status.success());
    assert_eq!(fs::read(&db_sentinel).unwrap(), b"sentinel");

    // Missing --site value and unknown serve flags fail with exit 1
    let bad_site = Command::new(opendash_bin())
        .args(["--site"])
        .output()
        .expect("missing --site value");
    assert!(!bad_site.status.success());
    let bad_flag = Command::new(opendash_bin())
        .args(["--definitely-unknown-flag"])
        .output()
        .expect("unknown flag");
    assert!(!bad_flag.status.success());
    let bad_pos = Command::new(opendash_bin())
        .args(["serve", "unexpected-arg"])
        .output()
        .expect("unexpected positional");
    assert!(!bad_pos.status.success());
}

#[test]
fn healthcheck_handles_chunked_encoding_64k_cap_and_ipv6_loopback() {
    let chunked_resp = b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\na\r\n{\"status\":\r\n5\r\n\"ok\"}\r\n0\r\n\r\n".to_vec();
    let (port, handle) =
        spawn_single_http_response("127.0.0.1:0", chunked_resp).expect("bind mock listener");
    let hc = Command::new(opendash_bin())
        .args(["healthcheck", "--port", &port.to_string(), "--json"])
        .env_remove("OPENDASH_SITE_ROOT")
        .env_remove("OPENDASH_BIND_ADDR")
        .env_remove("OPENDASH_PORT")
        .output()
        .expect("run healthcheck chunked");
    let _ = handle.join();
    assert!(
        hc.status.success(),
        "chunked healthcheck failed: {}",
        String::from_utf8_lossy(&hc.stdout)
    );
    let hc_json: Value = serde_json::from_slice(&hc.stdout).expect("parse healthcheck json");
    assert_eq!(hc_json["ok"], Value::Bool(true));
    assert_eq!(hc_json["status"], json!(200));

    let mut oversized = b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nConnection: close\r\n\r\n{\"status\":\"ok\",\"pad\":\"".to_vec();
    oversized.resize(65 * 1024, b'a');
    oversized.extend_from_slice(b"\"}");
    let (over_port, over_handle) =
        spawn_single_http_response("127.0.0.1:0", oversized).expect("bind oversized listener");
    let over_hc = Command::new(opendash_bin())
        .args(["healthcheck", "--port", &over_port.to_string(), "--json"])
        .env_remove("OPENDASH_SITE_ROOT")
        .env_remove("OPENDASH_BIND_ADDR")
        .output()
        .expect("run oversized healthcheck");
    let _ = over_handle.join();
    assert!(!over_hc.status.success());
    let over_json: Value = serde_json::from_slice(&over_hc.stdout).expect("oversized json");
    assert_eq!(over_json["ok"], Value::Bool(false));

    if let Some((v6_port, v6_handle)) = spawn_single_http_response(
        "[::1]:0",
        b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nConnection: close\r\n\r\n{\"status\":\"ok\"}".to_vec(),
    ) {
        let v6_hc = Command::new(opendash_bin())
            .args(["healthcheck", "--port", &v6_port.to_string(), "--json"])
            .env("OPENDASH_BIND_ADDR", "::1")
            .env_remove("OPENDASH_SITE_ROOT")
            .output()
            .expect("run ipv6 healthcheck");
        let _ = v6_handle.join();
        assert!(v6_hc.status.success());
        let v6_json: Value = serde_json::from_slice(&v6_hc.stdout).expect("v6 json");
        assert!(v6_json["url"].as_str().unwrap().contains("[::1]"));
    }
}

#[test]
fn serve_banner_check_migration_and_db_compat_roundtrip() {
    let base = TempDirGuard::new("migration-compat");
    let site_dir = base.path().join("site");
    let port = free_loopback_port("127.0.0.1:0").expect("free port");

    let init_out = Command::new(opendash_bin())
        .args(["init"])
        .arg(&site_dir)
        .args(["--port", &port.to_string()])
        .output()
        .expect("init");
    assert!(init_out.status.success());

    // Non-existent path must fail check migration cleanly without creating a blank DB
    let missing_copy = base.path().join("missing-copy.sqlite");
    let missing_res = Command::new(opendash_bin())
        .args(["--site"])
        .arg(&site_dir)
        .args(["check", "migration", "--db"])
        .arg(&missing_copy)
        .output()
        .expect("check migration missing");
    assert!(!missing_res.status.success());
    assert!(!missing_copy.exists());

    // Boot real server with `--site` & `--port`, wait for healthy endpoint, check banner + doctor + healthcheck
    let mut cmd = Command::new(opendash_bin());
    cmd.args(["serve", "--site"])
        .arg(&site_dir)
        .args(["--port", &port.to_string()])
        .env_remove("OPENDASH_SITE_ROOT")
        .env_remove("OPENDASH_BIND_ADDR")
        .env_remove("OPENDASH_PUBLIC_ORIGIN")
        .env_remove("OPENDASH_TEST_TEMPLATE_DB")
        .env_remove("OPENDASH_DEBUG_FAST_TEST")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut guard = ServerGuard(Some(cmd.spawn().expect("spawn opendash serve")));

    let mut healthy = false;
    for _ in 0..160 {
        if let Some(status) = guard.child_mut().try_wait().expect("try_wait") {
            let mut err_buf = String::new();
            if let Some(mut s) = guard.child_mut().stderr.take() {
                let _ = s.read_to_string(&mut err_buf);
            }
            panic!("server exited early ({status}): {err_buf}");
        }
        let hc = Command::new(opendash_bin())
            .args(["healthcheck", "--site"])
            .arg(&site_dir)
            .args(["--timeout-ms", "500", "--json"])
            .env_remove("OPENDASH_BIND_ADDR")
            .output()
            .expect("healthcheck");
        if hc.status.success() {
            healthy = true;
            break;
        }
        thread::sleep(Duration::from_millis(150));
    }
    assert!(healthy, "server did not pass healthcheck within timeout");

    let live_doc = Command::new(opendash_bin())
        .args(["--site"])
        .arg(&site_dir)
        .args(["doctor", "--json"])
        .env_remove("OPENDASH_BIND_ADDR")
        .output()
        .expect("live doctor");
    assert!(live_doc.status.success());
    let live_doc_json: Value = serde_json::from_slice(&live_doc.stdout).expect("live doctor json");
    let checks = live_doc_json["checks"].as_array().unwrap();
    assert_eq!(
        checks.iter().find(|c| c["id"] == "site_lock").unwrap()["status"],
        json!("warn")
    );
    assert_eq!(
        checks.iter().find(|c| c["id"] == "http_health").unwrap()["status"],
        json!("pass")
    );

    let out = guard.stop_and_collect();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("/admin/") && stdout.contains("Setup     : Create first admin at"),
        "unexpected startup banner: {stdout}"
    );

    // Reject migration dry-run on live DB inside site_root
    let live_db = site_dir.join("database/opendash.sqlite");
    let inside_res = Command::new(opendash_bin())
        .args(["--site"])
        .arg(&site_dir)
        .args(["check", "migration", "--db"])
        .arg(&live_db)
        .output()
        .expect("check migration live db");
    assert!(!inside_res.status.success());

    // Copy outside site_root and run check migration
    let copy_db = base.path().join("isolated-copy.sqlite");
    fs::copy(&live_db, &copy_db).expect("copy sqlite outside site_root");
    let copy_res = Command::new(opendash_bin())
        .args(["--site"])
        .arg(&site_dir)
        .args(["check", "migration", "--db"])
        .arg(&copy_db)
        .output()
        .expect("check migration copy");
    assert!(
        copy_res.status.success(),
        "copy check migration failed: {}",
        String::from_utf8_lossy(&copy_res.stdout)
    );

    // check db-compat fails on stale manifest and passes on full migration version list
    let stale_manifest = base.path().join("stale-manifest.json");
    fs::write(
        &stale_manifest,
        serde_json::to_vec(&json!({
            "migration_checksums": { "0002_future.sql": "deadbeef" }
        }))
        .unwrap(),
    )
    .unwrap();
    let stale_res = Command::new(opendash_bin())
        .args(["--site"])
        .arg(&site_dir)
        .args(["check", "db-compat", "--manifest"])
        .arg(&stale_manifest)
        .output()
        .expect("stale check db-compat");
    assert!(!stale_res.status.success());

    let mig_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../migrations");
    let mut mig_map = serde_json::Map::new();
    for entry in fs::read_dir(&mig_dir).expect("read migrations dir") {
        let name = entry.unwrap().file_name().to_string_lossy().to_string();
        if name.ends_with(".sql") {
            mig_map.insert(name, json!("0000000000000000"));
        }
    }
    let ok_manifest = base.path().join("ok-manifest.json");
    fs::write(
        &ok_manifest,
        serde_json::to_vec(&json!({ "migration_checksums": mig_map })).unwrap(),
    )
    .unwrap();
    let ok_res = Command::new(opendash_bin())
        .args(["--site"])
        .arg(&site_dir)
        .args(["check", "db-compat", "--manifest"])
        .arg(&ok_manifest)
        .output()
        .expect("matching check db-compat");
    assert!(
        ok_res.status.success(),
        "matching check db-compat failed: {}",
        String::from_utf8_lossy(&ok_res.stdout)
    );
}

#[test]
fn init_lang_and_title_flags_persist_without_db_and_dry_run_skips_disk_db() {
    let base = TempDirGuard::new("lang-title-dry-run");
    let site_a = base.path().join("site-a");
    let init_a = Command::new(opendash_bin())
        .args(["init"])
        .arg(&site_a)
        .args(["--port", "18921", "--lang", "en", "--title", "My Studio"])
        .output()
        .expect("init --lang --title");
    assert!(
        init_a.status.success(),
        "{}",
        String::from_utf8_lossy(&init_a.stderr)
    );
    assert!(!site_a.join("database/opendash.sqlite").exists());

    let cfg_a: Value =
        serde_json::from_slice(&fs::read(site_a.join("config/site.json")).unwrap()).unwrap();
    assert_eq!(cfg_a["bootstrap_content_language"], json!("en"));
    assert_eq!(cfg_a["bootstrap_site_title"], json!("My Studio"));

    let site_b = base.path().join("site-b");
    let init_b = Command::new(opendash_bin())
        .args(["init"])
        .arg(&site_b)
        .args(["--lang=en-US", "--title=Equiv Studio"])
        .output()
        .expect("init --lang= --title=");
    assert!(
        init_b.status.success(),
        "{}",
        String::from_utf8_lossy(&init_b.stderr)
    );
    let cfg_b: Value =
        serde_json::from_slice(&fs::read(site_b.join("config/site.json")).unwrap()).unwrap();
    assert_eq!(cfg_b["bootstrap_content_language"], json!("en-US"));
    assert_eq!(cfg_b["bootstrap_site_title"], json!("Equiv Studio"));

    for bad_args in [
        vec!["--lang", "posts"],
        vec!["--lang", "multilingual"],
        vec!["--title", "Bad\nTitle"],
    ] {
        let bad_dir = base.path().join("bad-site");
        let _ = fs::remove_dir_all(&bad_dir);
        let out = Command::new(opendash_bin())
            .args(["init"])
            .arg(&bad_dir)
            .args(&bad_args)
            .output()
            .expect("invalid init flag");
        assert!(!out.status.success(), "expected failure for {bad_args:?}");
        assert!(!bad_dir.join("config/site.json").exists());
    }

    let dry_bp = base.path().join("dry-blueprint.json");
    fs::write(
        &dry_bp,
        serde_json::to_vec(&json!({
            "blueprint_version": 1,
            "site": { "title": "Dry Run Clinic", "content_language": "en", "cms_locale": "en" },
            "entries": [{ "content_type": "page", "slug": "home", "title": "Home", "status": "published" },
                        { "content_type": "page", "slug": "news", "title": "News" }],
            "menus": [{ "key": "primary", "title": "Main", "items": [{ "label": "Home", "url": "/" }] }],
            "reading": { "home_page_slug": "home", "posts_page_slug": "news" }
        })).unwrap(),
    ).unwrap();
    let dry_out = Command::new(opendash_bin())
        .args(["--site"])
        .arg(&site_a)
        .args(["blueprint", "apply"])
        .arg(&dry_bp)
        .arg("--dry-run")
        .env_remove("OPENDASH_SITE_ROOT")
        .output()
        .expect("dry-run blueprint apply");
    assert!(
        dry_out.status.success(),
        "{}",
        String::from_utf8_lossy(&dry_out.stderr)
    );
    let report: Value = serde_json::from_slice(&dry_out.stdout).expect("dry-run json");
    assert_eq!(report["dry_run"], json!(true));
    assert_eq!(report["ok"], json!(true));
    assert!(!site_a.join("database/opendash.sqlite").exists());
}
