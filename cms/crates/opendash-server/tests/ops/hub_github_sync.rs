use std::{
    collections::{BTreeMap, HashMap},
    fs,
    io::{Cursor, Read as _},
    net::TcpListener,
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use axum::{
    Router,
    extract::{Path as AxPath, State},
    http::{HeaderValue, StatusCode, header as ax_header},
    response::IntoResponse,
    routing::get,
};
use opendash_engine::updates::crypto::verify_signed_updates_index_now;
use reqwest::{StatusCode as ReqStatus, header};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use zip::ZipArchive;

use crate::hub_publisher_support::{
    ServerGuard, TempDirGuard, activate_opendashcms_theme, build_cloud_template_pkg_zip,
    build_plugin_pkg_zip, build_theme_pkg_zip, build_zip, cli_keygen, sha256_hex, spawn_hub_server,
};

#[derive(Clone, Default)]
pub(super) struct MockGitHubState {
    pub(super) zips: Arc<Mutex<HashMap<String, Vec<u8>>>>,
    pub(super) hits: Arc<AtomicUsize>,
}

pub(super) async fn start_mock_github() -> (String, MockGitHubState) {
    async fn serve_archive(
        State(st): State<MockGitHubState>,
        AxPath((owner, repo, file)): AxPath<(String, String, String)>,
    ) -> impl IntoResponse {
        st.hits.fetch_add(1, Ordering::SeqCst);
        let tag = file.strip_suffix(".zip").unwrap_or(&file);
        let key = format!("{owner}/{repo}@{tag}");
        match st.zips.lock().unwrap().get(&key).cloned() {
            Some(bytes) => (
                StatusCode::OK,
                [(ax_header::CONTENT_TYPE, "application/zip")],
                bytes,
            )
                .into_response(),
            None => (StatusCode::NOT_FOUND, "archive not found").into_response(),
        }
    }

    async fn serve_release(
        State(st): State<MockGitHubState>,
        AxPath(name): AxPath<String>,
    ) -> impl IntoResponse {
        st.hits.fetch_add(1, Ordering::SeqCst);
        if name == "redirect-evil.zip" {
            return (
                StatusCode::FOUND,
                [(
                    ax_header::LOCATION,
                    HeaderValue::from_static("https://evil.example.com/bad.zip"),
                )],
                Vec::<u8>::new(),
            )
                .into_response();
        }
        match st
            .zips
            .lock()
            .unwrap()
            .get(&format!("release/{name}"))
            .cloned()
        {
            Some(bytes) => (
                StatusCode::OK,
                [(ax_header::CONTENT_TYPE, "application/zip")],
                bytes,
            )
                .into_response(),
            None => (StatusCode::NOT_FOUND, "release not found").into_response(),
        }
    }

    let state = MockGitHubState::default();
    let app = Router::new()
        .route("/{owner}/{repo}/archive/{file}", get(serve_archive))
        .route("/releases/{name}", get(serve_release))
        .with_state(state.clone());
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    listener.set_nonblocking(true).unwrap();
    let tokio_listener = tokio::net::TcpListener::from_std(listener).unwrap();
    tokio::spawn(async move {
        axum::serve(tokio_listener, app).await.unwrap();
    });
    (format!("http://127.0.0.1:{}", addr.port()), state)
}

fn wrap_zip_under_prefix(zip_bytes: &[u8], prefix: &str) -> Vec<u8> {
    let mut reader = ZipArchive::new(Cursor::new(zip_bytes)).unwrap();
    let mut files = BTreeMap::new();
    for i in 0..reader.len() {
        let mut entry = reader.by_index(i).unwrap();
        if entry.is_dir() {
            continue;
        }
        let raw_name = entry.name().unwrap().into_owned();
        let name = raw_name.strip_prefix("./").unwrap_or(&raw_name).to_owned();
        let mut buf = Vec::new();
        entry.read_to_end(&mut buf).unwrap();
        files.insert(format!("{prefix}/{name}"), buf);
    }
    build_zip(&files)
}

pub(super) fn hmac_sha256_hex(secret: &[u8], body: &[u8]) -> String {
    let mut key_block = [0u8; 64];
    if secret.len() > 64 {
        let digest = Sha256::digest(secret);
        key_block[..32].copy_from_slice(&digest);
    } else {
        key_block[..secret.len()].copy_from_slice(secret);
    }
    let mut inner = Vec::with_capacity(64 + body.len());
    inner.extend(key_block.iter().map(|b| b ^ 0x36));
    inner.extend_from_slice(body);
    let inner_hash = Sha256::digest(&inner);
    let mut outer = Vec::with_capacity(64 + 32);
    outer.extend(key_block.iter().map(|b| b ^ 0x5c));
    outer.extend_from_slice(&inner_hash);
    format!("{:x}", Sha256::digest(&outer))
}

pub(super) async fn create_admin_pat(srv: &ServerGuard) -> String {
    let resp = srv
        .client
        .post(format!("{}/api/admin/tokens", srv.origin))
        .header(header::COOKIE, &srv.cookie)
        .header(header::ORIGIN, &srv.origin)
        .header("X-CSRF-Token", &srv.csrf)
        .json(&json!({ "name": "hub-agent", "preset": "full_stack_developer", "expires_days": 7 }))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), ReqStatus::CREATED);
    let body: Value = resp.json().await.unwrap();
    body["token"].as_str().unwrap().to_owned()
}

pub(super) async fn v1_create_and_publish(
    srv: &ServerGuard,
    pat: &str,
    type_key: &str,
    slug: &str,
    title: &str,
    values: Value,
) -> i64 {
    let create = srv
        .client
        .post(format!(
            "{}/api/v1/content-types/{type_key}/entries",
            srv.origin
        ))
        .bearer_auth(pat)
        .json(&json!({ "title": title, "slug": slug, "values": values }))
        .send()
        .await
        .unwrap();
    assert_eq!(
        create.status(),
        ReqStatus::CREATED,
        "create {type_key}/{slug}"
    );
    let created: Value = create.json().await.unwrap();
    let id = created["id"].as_i64().unwrap();
    let ver = created["version"].as_i64().unwrap();
    let pub_res = srv
        .client
        .post(format!(
            "{}/api/v1/content-types/{type_key}/entries/{id}/publish",
            srv.origin
        ))
        .bearer_auth(pat)
        .header(header::IF_MATCH, format!("\"v{ver}\""))
        .send()
        .await
        .unwrap();
    assert_eq!(pub_res.status(), ReqStatus::OK, "publish {type_key}/{slug}");
    id
}

async fn mcp_call(srv: &ServerGuard, pat: &str, method: &str, params: Value) -> Value {
    let resp = srv
        .client
        .post(format!("{}/mcp", srv.origin))
        .bearer_auth(pat)
        .json(&json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), ReqStatus::OK);
    resp.json().await.unwrap()
}

fn set_private_mode(path: &Path, mode: u32) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
    }
    let _ = (path, mode);
}

pub(super) fn link_val(url: &str) -> Value {
    json!({ "url": url, "label": "GitHub Repo", "new_tab": false, "nofollow": false })
}

#[tokio::test]
async fn github_cpt_sync_auto_sign_webhook_idempotency_and_ssrf_circuit_breaker() {
    let (mock_base, mock) = start_mock_github().await;
    let (theme_v12, _) = build_theme_pkg_zip("starter-pro", "1.2.0");
    let (theme_v13, _) = build_theme_pkg_zip("starter-pro", "1.3.0");
    let theme_v13_sha = sha256_hex(&theme_v13);
    let (plug_v10, _) = build_plugin_pkg_zip("seo-pack", "1.0.0");
    let tpl_zip = build_cloud_template_pkg_zip("hero-saas", "Hero SaaS Template");
    {
        let mut map = mock.zips.lock().unwrap();
        map.insert(
            "OpenDash-CMS/starter-pro@v1.2.0".into(),
            wrap_zip_under_prefix(&theme_v12, "starter-pro-1.2.0"),
        );
        map.insert(
            "OpenDash-CMS/monorepo@v1.0.0".into(),
            wrap_zip_under_prefix(&plug_v10, "monorepo-1.0.0/plugins/seo-pack"),
        );
        map.insert(
            "OpenDash-CMS/templates@v1.0.0".into(),
            wrap_zip_under_prefix(&tpl_zip, "templates-1.0.0/hero-saas"),
        );
        map.insert("release/starter-pro-1.3.0.zip".into(), theme_v13.clone());
    }

    let key_dir = TempDirGuard::new("ext-signing-key");
    let (pk8_path, pub_hex) = cli_keygen(&key_dir.0);
    set_private_mode(&pk8_path, 0o600);

    let site_dir = TempDirGuard::new("hub-gh-sync");
    let webhook_secret = "whsec_opendash_test_2026";
    let srv = spawn_hub_server(
        &site_dir.0,
        &[
            ("OPENDASH_UPDATES_ALLOW_LOOPBACK", "1"),
            ("OPENDASH_UPDATES_TEST_PUBKEY_HEX", &pub_hex),
            ("OPENDASH_HUB_SIGNING_KEY_FILE", pk8_path.to_str().unwrap()),
            ("OPENDASH_HUB_WEBHOOK_SECRET", webhook_secret),
        ],
        true,
    )
    .await;
    activate_opendashcms_theme(&srv).await;
    let pat = create_admin_pat(&srv).await;

    // 1. Hub MCP exposes hub_get_status & hub_sync_feeds.
    let tools_resp = mcp_call(&srv, &pat, "tools/list", json!({})).await;
    let tool_names: Vec<&str> = tools_resp["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|t| t["name"].as_str())
        .collect();
    assert!(tool_names.contains(&"hub_get_status"));
    assert!(tool_names.contains(&"hub_sync_feeds"));

    // 2. Seed published Hub CPTs via Agent REST v1 (preserving published status on cloud_template).
    v1_create_and_publish(
        &srv,
        &pat,
        "core_release",
        "opendash-0-2-1",
        "OpenDash 0.2.1",
        json!({ "release_version": "0.2.1", "security_advisory": false }),
    )
    .await;
    let theme_id = v1_create_and_publish(
        &srv,
        &pat,
        "theme_package",
        "starter-pro",
        "Starter Pro",
        json!({
            "package_id": "starter-pro",
            "source_repo_url": link_val(&format!("{mock_base}/OpenDash-CMS/starter-pro")),
            "git_ref": "v1.2.0"
        }),
    )
    .await;
    v1_create_and_publish(
        &srv,
        &pat,
        "plugin_package",
        "seo-pack",
        "SEO Pack",
        json!({
            "package_id": "seo-pack",
            "source_repo_url": link_val(&format!("{mock_base}/OpenDash-CMS/monorepo")),
            "repo_subpath": "plugins/seo-pack",
            "git_ref": "v1.0.0"
        }),
    )
    .await;
    let tpl_id = v1_create_and_publish(
        &srv,
        &pat,
        "cloud_template",
        "hero-saas",
        "Hero SaaS",
        json!({
            "template_kind": "section",
            "source_repo_url": link_val(&format!("{mock_base}/OpenDash-CMS/templates")),
            "repo_subpath": "hero-saas",
            "git_ref": "v1.0.0"
        }),
    )
    .await;

    // 3. Full 3-phase sync via REST v1 -> ensures all 3 GitHub CPTs are synced, Cloud Library emitted, and UpdatesV1 auto-signed.
    let sync_res = srv
        .client
        .post(format!("{}/api/v1/hub/sync", srv.origin))
        .bearer_auth(&pat)
        .json(&json!({}))
        .send()
        .await
        .unwrap();
    assert_eq!(sync_res.status(), ReqStatus::OK);
    let sync_json: Value = sync_res.json().await.unwrap();
    assert_eq!(sync_json["github"]["failed"], 0, "sync report: {sync_json}");
    let checked_count = sync_json["github"]["synced"].as_u64().unwrap()
        + sync_json["github"]["skipped"].as_u64().unwrap();
    assert_eq!(checked_count, 3, "sync report: {sync_json}");
    assert_eq!(sync_json["cloud_feed_synced"], true);

    let tpl_after: Value = srv
        .client
        .get(format!(
            "{}/api/v1/content-types/cloud_template/entries/{tpl_id}",
            srv.origin
        ))
        .bearer_auth(&pat)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(tpl_after["publication_status"], "published");
    assert_eq!(tpl_after["values"]["sync_status"], "synced");

    let cloud_idx: Value = srv
        .client
        .get(format!("{}/cloud-library/v1/index.json", srv.origin))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(cloud_idx["items"][0]["slug"], "hero-saas");

    let raw_idx = srv
        .client
        .get(format!("{}/updates/v1/index.json", srv.origin))
        .send()
        .await
        .unwrap()
        .bytes()
        .await
        .unwrap();
    let raw_sig = srv
        .client
        .get(format!("{}/updates/v1/index.json.sig", srv.origin))
        .send()
        .await
        .unwrap()
        .bytes()
        .await
        .unwrap();
    let base_url = url::Url::parse(&format!("{}/updates/v1/", srv.origin)).unwrap();
    let (verified_idx, _) =
        verify_signed_updates_index_now(&raw_idx, &raw_sig, &base_url, true, Some(&pub_hex), 1)
            .expect("auto-signed UpdatesV1 must verify cryptographically");
    let seq1 = verified_idx.sequence;
    assert!(seq1 >= 1);
    assert_eq!(verified_idx.core.latest_version, "0.2.1");
    assert_eq!(verified_idx.packages.len(), 2);

    // 4. Zero-loop idempotency: let any queued coalescing wakeup drain, then second sync performs 0 mock fetches and does NOT bump sequence.
    tokio::time::sleep(Duration::from_millis(450)).await;
    let hits_before = mock.hits.load(Ordering::SeqCst);
    let seq_before_idem = srv
        .client
        .get(format!("{}/updates/v1/index.json", srv.origin))
        .send()
        .await
        .unwrap()
        .json::<Value>()
        .await
        .unwrap()["sequence"]
        .as_u64()
        .unwrap();
    let sync2: Value = srv
        .client
        .post(format!("{}/api/v1/hub/sync", srv.origin))
        .bearer_auth(&pat)
        .json(&json!({}))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(mock.hits.load(Ordering::SeqCst), hits_before);
    assert_eq!(sync2["github"]["synced"], 0);
    assert_eq!(sync2["github"]["skipped"], 3);
    assert!(sync2["auto_signed_sequence"].is_null());

    // 5. Webhook: reject invalid signature (401), accept signed release v1.3.0 & sync -> newer sequence + v1.3.0 zip.
    let wh_body = serde_json::to_vec(&json!({
        "action": "published",
        "repository": { "full_name": "OpenDash-CMS/starter-pro" },
        "release": {
            "tag_name": "v1.3.0",
            "assets": [{ "browser_download_url": format!("{mock_base}/releases/starter-pro-1.3.0.zip") }]
        }
    }))
    .unwrap();
    let bad_wh = srv
        .client
        .post(format!("{}/api/public/hub/github-webhook", srv.origin))
        .header("X-GitHub-Event", "release")
        .header(
            "X-Hub-Signature-256",
            "sha256=0000000000000000000000000000000000000000000000000000000000000000",
        )
        .body(wh_body.clone())
        .send()
        .await
        .unwrap();
    assert_eq!(bad_wh.status(), ReqStatus::UNAUTHORIZED);

    let good_sig = format!(
        "sha256={}",
        hmac_sha256_hex(webhook_secret.as_bytes(), &wh_body)
    );
    let good_wh = srv
        .client
        .post(format!("{}/api/public/hub/github-webhook", srv.origin))
        .header("X-GitHub-Event", "release")
        .header("X-Hub-Signature-256", good_sig)
        .body(wh_body)
        .send()
        .await
        .unwrap();
    assert_eq!(good_wh.status(), ReqStatus::OK);
    let wh_res: Value = good_wh.json().await.unwrap();
    assert_eq!(wh_res["updated_entries"], 1);

    let mcp_sync = mcp_call(
        &srv,
        &pat,
        "tools/call",
        json!({ "name": "hub_sync_feeds", "arguments": {} }),
    )
    .await;
    assert_eq!(mcp_sync["result"]["isError"], false);
    let idx_v2: Value = srv
        .client
        .get(format!("{}/updates/v1/index.json", srv.origin))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let seq2 = idx_v2["sequence"].as_u64().unwrap();
    assert!(
        seq2 > seq_before_idem,
        "expected sequence > {seq_before_idem}, got {seq2}"
    );
    let starter_pkg = idx_v2["packages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["package_id"] == "starter-pro")
        .unwrap();
    assert_eq!(starter_pkg["version"], "1.3.0");
    let dl_url = starter_pkg["download_url"].as_str().unwrap().to_owned();
    let dl_bytes = srv
        .client
        .get(&dl_url)
        .send()
        .await
        .unwrap()
        .bytes()
        .await
        .unwrap();
    assert_eq!(sha256_hex(&dl_bytes), theme_v13_sha);

    // 6. Disallowed 302 redirect triggers non-destructive error + failed_source_key circuit breaker.
    let current_theme: Value = srv
        .client
        .get(format!(
            "{}/api/v1/content-types/theme_package/entries/{theme_id}",
            srv.origin
        ))
        .bearer_auth(&pat)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let cur_ver = current_theme["version"].as_i64().unwrap();
    let mut vals = current_theme["values"].as_object().unwrap().clone();
    vals.insert(
        "release_zip_url".into(),
        json!(format!("{mock_base}/releases/redirect-evil.zip")),
    );
    let upd = srv
        .client
        .put(format!(
            "{}/api/v1/content-types/theme_package/entries/{theme_id}",
            srv.origin
        ))
        .bearer_auth(&pat)
        .header(header::IF_MATCH, format!("\"v{cur_ver}\""))
        .json(&json!({ "title": "Starter Pro", "slug": "starter-pro", "values": vals }))
        .send()
        .await
        .unwrap();
    assert_eq!(upd.status(), ReqStatus::OK);

    let sync_err: Value = srv
        .client
        .post(format!("{}/api/v1/hub/sync", srv.origin))
        .bearer_auth(&pat)
        .json(&json!({}))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let status_res = mcp_call(
        &srv,
        &pat,
        "tools/call",
        json!({ "name": "hub_get_status", "arguments": {} }),
    )
    .await;
    assert_eq!(status_res["result"]["isError"], false);
    let err_theme: Value = srv
        .client
        .get(format!(
            "{}/api/v1/content-types/theme_package/entries/{theme_id}",
            srv.origin
        ))
        .bearer_auth(&pat)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(
        err_theme["values"]["sync_status"], "error",
        "sync_err: {sync_err}"
    );
    assert!(
        !err_theme["values"]["failed_source_key"]
            .as_str()
            .unwrap_or("")
            .is_empty()
    );

    // Live feed still serves intact sequence despite error; repeated non-forced sync skips without hitting mock.
    tokio::time::sleep(Duration::from_millis(450)).await;
    let hits_after_err = mock.hits.load(Ordering::SeqCst);
    let sync_skip: Value = srv
        .client
        .post(format!("{}/api/v1/hub/sync", srv.origin))
        .bearer_auth(&pat)
        .json(&json!({}))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(mock.hits.load(Ordering::SeqCst), hits_after_err);
    assert_eq!(sync_skip["github"]["failed"], 0);
    let live_after_err: Value = srv
        .client
        .get(format!("{}/updates/v1/index.json", srv.origin))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(live_after_err["sequence"], seq2);
}

#[tokio::test]
async fn non_hub_fail_closed_and_insecure_signing_key_rejected() {
    // 1. Regular site (without 4 Hub CPTs): REST /api/v1/hub/* & webhook return 404, MCP hides hub tools.
    let normal_dir = TempDirGuard::new("non-hub");
    let srv_normal = spawn_hub_server(&normal_dir.0, &[], true).await;
    let pat_normal = create_admin_pat(&srv_normal).await;
    assert_eq!(
        srv_normal
            .client
            .get(format!("{}/api/v1/hub/status", srv_normal.origin))
            .bearer_auth(&pat_normal)
            .send()
            .await
            .unwrap()
            .status(),
        ReqStatus::NOT_FOUND
    );
    assert_eq!(
        srv_normal
            .client
            .post(format!("{}/api/v1/hub/sync", srv_normal.origin))
            .bearer_auth(&pat_normal)
            .json(&json!({}))
            .send()
            .await
            .unwrap()
            .status(),
        ReqStatus::NOT_FOUND
    );
    assert_eq!(
        srv_normal
            .client
            .post(format!(
                "{}/api/public/hub/github-webhook",
                srv_normal.origin
            ))
            .json(&json!({}))
            .send()
            .await
            .unwrap()
            .status(),
        ReqStatus::NOT_FOUND
    );
    let tools_normal = mcp_call(&srv_normal, &pat_normal, "tools/list", json!({})).await;
    let names_normal: Vec<&str> = tools_normal["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|t| t["name"].as_str())
        .collect();
    assert!(!names_normal.contains(&"hub_get_status"));
    assert!(!names_normal.contains(&"hub_sync_feeds"));

    // 2. Signing key inside site_root must be rejected cleanly with 422 without creating CURRENT.
    let hub_dir = TempDirGuard::new("bad-key-hub");
    let bad_key_dir = hub_dir.0.join("database");
    fs::create_dir_all(&bad_key_dir).unwrap();
    let (bad_key_path, bad_pub_hex) = cli_keygen(&bad_key_dir);
    set_private_mode(&bad_key_path, 0o600);

    let srv_bad = spawn_hub_server(
        &hub_dir.0,
        &[
            ("OPENDASH_UPDATES_ALLOW_LOOPBACK", "1"),
            ("OPENDASH_UPDATES_TEST_PUBKEY_HEX", &bad_pub_hex),
            (
                "OPENDASH_HUB_SIGNING_KEY_FILE",
                bad_key_path.to_str().unwrap(),
            ),
        ],
        true,
    )
    .await;
    activate_opendashcms_theme(&srv_bad).await;
    let pat_bad = create_admin_pat(&srv_bad).await;
    let sync_bad = srv_bad
        .client
        .post(format!("{}/api/v1/hub/sync", srv_bad.origin))
        .bearer_auth(&pat_bad)
        .json(&json!({}))
        .send()
        .await
        .unwrap();
    assert_eq!(sync_bad.status(), ReqStatus::UNPROCESSABLE_ENTITY);
    assert!(!hub_dir.0.join("public/updates/v1/CURRENT").exists());

    // 3. Signing key outside site_root with world/group-readable 0644 permissions must also be rejected on Unix.
    #[cfg(unix)]
    {
        let ext_dir = TempDirGuard::new("bad-perm-key");
        let (perm_key, perm_pub) = cli_keygen(&ext_dir.0);
        set_private_mode(&perm_key, 0o644);
        let perm_site = TempDirGuard::new("bad-perm-hub");
        let srv_perm = spawn_hub_server(
            &perm_site.0,
            &[
                ("OPENDASH_UPDATES_ALLOW_LOOPBACK", "1"),
                ("OPENDASH_UPDATES_TEST_PUBKEY_HEX", &perm_pub),
                ("OPENDASH_HUB_SIGNING_KEY_FILE", perm_key.to_str().unwrap()),
            ],
            true,
        )
        .await;
        activate_opendashcms_theme(&srv_perm).await;
        let pat_perm = create_admin_pat(&srv_perm).await;
        let res_perm = srv_perm
            .client
            .post(format!("{}/api/v1/hub/sync", srv_perm.origin))
            .bearer_auth(&pat_perm)
            .json(&json!({}))
            .send()
            .await
            .unwrap();
        assert_eq!(res_perm.status(), ReqStatus::UNPROCESSABLE_ENTITY);
        assert!(!perm_site.0.join("public/updates/v1/CURRENT").exists());
    }
}
