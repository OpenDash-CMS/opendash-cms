//! Integration tests for Cloud Template Library backend proxy, ETag cache,
//! SSRF rejection, atomic media sideload/dedup, RBAC, and draft Page creation.

use axum::{
    Router,
    extract::State as AxumState,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::get,
};
use reqwest::Client;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Cursor,
    net::TcpListener,
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

pub(super) struct Site {
    pub(super) child: Child,
    pub(super) root: PathBuf,
    pub(super) base: String,
}

impl Drop for Site {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[derive(Clone)]
struct MockCloudState {
    index_json: Vec<u8>,
    etag: String,
    hero_item_json: Vec<u8>,
    page_item_json: Vec<u8>,
    ssrf_item_json: Vec<u8>,
    sample_png: Vec<u8>,
    index_hits: Arc<AtomicUsize>,
    asset_hits: Arc<AtomicUsize>,
}

pub(super) fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn make_png_bytes(r: u8, g: u8, b: u8) -> Vec<u8> {
    let img = image::RgbaImage::from_pixel(8, 8, image::Rgba([r, g, b, 255]));
    let mut out = Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(img)
        .write_to(&mut out, image::ImageFormat::Png)
        .unwrap();
    out.into_inner()
}

async fn mock_index(AxumState(st): AxumState<MockCloudState>, headers: HeaderMap) -> Response {
    st.index_hits.fetch_add(1, Ordering::SeqCst);
    if headers
        .get(header::IF_NONE_MATCH)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.trim() == st.etag)
    {
        return (StatusCode::NOT_MODIFIED, [(header::ETAG, st.etag.clone())]).into_response();
    }
    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "application/json".to_owned()),
            (header::ETAG, st.etag.clone()),
        ],
        st.index_json.clone(),
    )
        .into_response()
}

async fn mock_hero_item(AxumState(st): AxumState<MockCloudState>) -> Response {
    (
        StatusCode::OK,
        [(header::CONTENT_TYPE, "application/json")],
        st.hero_item_json.clone(),
    )
        .into_response()
}

async fn mock_page_item(AxumState(st): AxumState<MockCloudState>) -> Response {
    (
        StatusCode::OK,
        [(header::CONTENT_TYPE, "application/json")],
        st.page_item_json.clone(),
    )
        .into_response()
}

async fn mock_ssrf_item(AxumState(st): AxumState<MockCloudState>) -> Response {
    (
        StatusCode::OK,
        [(header::CONTENT_TYPE, "application/json")],
        st.ssrf_item_json.clone(),
    )
        .into_response()
}

async fn mock_asset_png(AxumState(st): AxumState<MockCloudState>) -> Response {
    st.asset_hits.fetch_add(1, Ordering::SeqCst);
    (
        StatusCode::OK,
        [(header::CONTENT_TYPE, "image/png")],
        st.sample_png.clone(),
    )
        .into_response()
}

async fn start_mock_cloud() -> (String, MockCloudState, tokio::task::JoinHandle<()>) {
    let png = make_png_bytes(16, 120, 210);
    let png_sha = sha256_hex(&png);

    let hero_pkg = serde_json::to_vec(&json!({
        "schema_version": 1,
        "slug": "hero-smoke",
        "title": "Hero Smoke Section",
        "kind": "section",
        "category": "hero",
        "collection": "starter-core",
        "description": "Portable hero smoke template.",
        "assets": [{
            "key": "hero_img",
            "url": "assets/hero.png",
            "sha256": png_sha,
            "mime_type": "image/png",
            "filename": "hero.png",
            "title": "Hero visual",
            "alt": "Hero visual"
        }],
        "document": {
            "schema_version": 1,
            "blocks": [{
                "id": "sec-1",
                "block_id": "core/section",
                "props": {},
                "children": [{
                    "id": "row-1",
                    "block_id": "core/row",
                    "props": {},
                    "children": [{
                        "id": "col-1",
                        "block_id": "core/column",
                        "props": {},
                        "children": [
                            {"id": "hd-1", "block_id": "core/heading", "props": {"text": "Cloud Hero"}},
                            {"id": "img-1", "block_id": "core/image", "props": {"image": "$media:hero_img", "alt": "Hero"}}
                        ]
                    }]
                }]
            }]
        }
    }))
    .unwrap();

    let page_pkg = serde_json::to_vec(&json!({
        "schema_version": 1,
        "slug": "landing-smoke",
        "title": "Landing Smoke Page",
        "kind": "page",
        "category": "landing",
        "collection": "starter-core",
        "assets": [{
            "key": "hero_img",
            "url": "assets/hero.png",
            "sha256": png_sha,
            "mime_type": "image/png"
        }],
        "document": {
            "schema_version": 1,
            "blocks": [{
                "id": "pg-sec",
                "block_id": "core/section",
                "props": {},
                "children": [{
                    "id": "pg-row",
                    "block_id": "core/row",
                    "props": {},
                    "children": [{
                        "id": "pg-col",
                        "block_id": "core/column",
                        "props": {},
                        "children": [
                            {"id": "pg-hd", "block_id": "core/heading", "props": {"text": "Landing Starter"}},
                            {"id": "pg-img", "block_id": "core/image", "props": {"image": "$media:hero_img", "alt": "Starter"}},
                            {"id": "pg-list", "block_id": "core/list", "props": {"type_key": "post", "page_size": 3}}
                        ]
                    }]
                }]
            }]
        }
    }))
    .unwrap();

    let ssrf_pkg = serde_json::to_vec(&json!({
        "schema_version": 1,
        "slug": "ssrf-escape",
        "title": "SSRF Escape Attempt",
        "kind": "section",
        "category": "hero",
        "assets": [{
            "key": "bad",
            "url": "http://169.254.169.254/latest/meta-data",
            "sha256": png_sha,
            "mime_type": "image/png"
        }],
        "document": {
            "schema_version": 1,
            "blocks": [{
                "id": "bad-sec",
                "block_id": "core/section",
                "props": {},
                "children": [{
                    "id": "bad-row",
                    "block_id": "core/row",
                    "props": {},
                    "children": [{
                        "id": "bad-col",
                        "block_id": "core/column",
                        "props": {},
                        "children": [
                            {"id": "bad-img", "block_id": "core/image", "props": {"image": "$media:bad", "alt": "Bad"}}
                        ]
                    }]
                }]
            }]
        }
    }))
    .unwrap();

    let index_json = serde_json::to_vec(&json!({
        "schema_version": 1,
        "generated_at": "2026-12-06T00:00:00Z",
        "categories": [
            {"key": "hero", "label": "Hero"},
            {"key": "landing", "label": "Landing"}
        ],
        "collections": [
            {"key": "starter-core", "label": "Starter Core"}
        ],
        "items": [
            {
                "slug": "hero-smoke",
                "title": "Hero Smoke Section",
                "kind": "section",
                "category": "hero",
                "collection": "starter-core",
                "tags": ["hero"],
                "preview_url": "assets/hero.png",
                "item_url": "items/hero-smoke.json",
                "block_count": 5,
                "required_blocks": ["core/section", "core/row", "core/column", "core/heading", "core/image"],
                "content_sha256": sha256_hex(&hero_pkg)
            },
            {
                "slug": "landing-smoke",
                "title": "Landing Smoke Page",
                "kind": "page",
                "category": "landing",
                "collection": "starter-core",
                "tags": ["landing"],
                "item_url": "items/landing-smoke.json",
                "block_count": 6,
                "required_blocks": ["core/section", "core/row", "core/column", "core/heading", "core/image", "core/list"],
                "content_sha256": sha256_hex(&page_pkg)
            },
            {
                "slug": "ssrf-escape",
                "title": "SSRF Escape Attempt",
                "kind": "section",
                "category": "hero",
                "preview_url": "https://evil.example.com/p.png",
                "item_url": "items/ssrf-escape.json",
                "block_count": 4,
                "required_blocks": ["core/section", "core/row", "core/column", "core/image"],
                "content_sha256": sha256_hex(&ssrf_pkg)
            },
            {
                "slug": "future-block",
                "title": "Future CMS Template",
                "kind": "section",
                "category": "hero",
                "item_url": "items/hero-smoke.json",
                "block_count": 2,
                "required_blocks": ["core/section", "core/future-nonexistent"],
                "min_cms_version": "99.0.0",
                "content_sha256": sha256_hex(&hero_pkg)
            }
        ]
    }))
    .unwrap();

    let state = MockCloudState {
        index_json,
        etag: "\"cloud-smoke-v1\"".to_owned(),
        hero_item_json: hero_pkg,
        page_item_json: page_pkg,
        ssrf_item_json: ssrf_pkg,
        sample_png: png,
        index_hits: Arc::new(AtomicUsize::new(0)),
        asset_hits: Arc::new(AtomicUsize::new(0)),
    };
    let app = Router::new()
        .route("/cloud-library/v1/index.json", get(mock_index))
        .route(
            "/cloud-library/v1/items/hero-smoke.json",
            get(mock_hero_item),
        )
        .route(
            "/cloud-library/v1/items/landing-smoke.json",
            get(mock_page_item),
        )
        .route(
            "/cloud-library/v1/items/ssrf-escape.json",
            get(mock_ssrf_item),
        )
        .route("/cloud-library/v1/assets/hero.png", get(mock_asset_png))
        .with_state(state.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    (
        format!("http://127.0.0.1:{}/cloud-library/v1/", addr.port()),
        state,
        handle,
    )
}

pub(super) async fn start_site(extra_env: &[(&str, &str)]) -> Site {
    let socket = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = socket.local_addr().unwrap().port();
    drop(socket);
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = fs::canonicalize(std::env::temp_dir())
        .unwrap()
        .join(format!("opendash-cloud-{}-{unique}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    let stderr = fs::File::create(root.join("startup.log")).unwrap();
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_opendash"));
    cmd.env("OPENDASH_SITE_ROOT", &root)
        .env("OPENDASH_PORT", port.to_string())
        .stdout(Stdio::null())
        .stderr(Stdio::from(stderr));
    for (k, v) in extra_env {
        cmd.env(k, v);
    }
    let mut child = cmd.spawn().unwrap();
    let base = format!("http://127.0.0.1:{port}");
    for _ in 0..400 {
        if let Some(status) = child.try_wait().unwrap() {
            panic!(
                "server {status}: {}",
                fs::read_to_string(root.join("startup.log")).unwrap()
            );
        }
        if let Ok(result) = Client::new().get(format!("{base}/api/health")).send().await
            && result.status().is_success()
        {
            return Site { child, root, base };
        }
        tokio::time::sleep(Duration::from_millis(80)).await;
    }
    panic!("server startup timeout");
}

pub(super) async fn login(
    client: &Client,
    site: &Site,
    username: &str,
    password: &str,
) -> (String, String) {
    let res = client
        .post(format!("{}/auth/login", site.base))
        .json(&json!({"username": username, "password": password}))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let cookie = res
        .headers()
        .get_all("set-cookie")
        .iter()
        .map(|v| v.to_str().unwrap().split(';').next().unwrap().to_owned())
        .collect::<Vec<_>>()
        .join("; ");
    let data: Value = res.json().await.unwrap();
    (cookie, data["csrf_token"].as_str().unwrap().to_owned())
}

#[tokio::test]
async fn cloud_library_catalog_import_dedup_rbac_and_ssrf_guards() {
    let (cloud_url, mock_state, _handle) = start_mock_cloud().await;
    let site = start_site(&[
        ("OPENDASH_CLOUD_LIBRARY_URL", &cloud_url),
        ("OPENDASH_CLOUD_LIBRARY_ALLOW_LOOPBACK", "1"),
    ])
    .await;
    let client = Client::new();

    // Unauthenticated rejected
    let anon = client
        .get(format!("{}/api/admin/cloud-library", site.base))
        .send()
        .await
        .unwrap();
    assert_eq!(anon.status(), StatusCode::UNAUTHORIZED);

    let setup = client
        .post(format!("{}/auth/setup", site.base))
        .header("Origin", &site.base)
        .json(&json!({"username": "admin", "password": "AdminPassword123!"}))
        .send()
        .await
        .unwrap();
    assert_eq!(setup.status(), StatusCode::CREATED);
    let (admin_cookie, admin_csrf) = login(&client, &site, "admin", "AdminPassword123!").await;

    let ed_create = client
        .post(format!("{}/api/admin/users", site.base))
        .header(header::COOKIE, &admin_cookie)
        .header(header::ORIGIN, &site.base)
        .header("X-CSRF-Token", &admin_csrf)
        .json(&json!({"username": "editor1", "password": "EditorPassword123!", "role": "editor"}))
        .send()
        .await
        .unwrap();
    assert_eq!(ed_create.status(), StatusCode::CREATED);
    let (editor_cookie, editor_csrf) = login(&client, &site, "editor1", "EditorPassword123!").await;

    // 1. Catalog cache + ETag cooldown + compatibility flags + unsafe preview stripped
    let cat1 = client
        .get(format!("{}/api/admin/cloud-library", site.base))
        .header(header::COOKIE, &admin_cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(cat1.status(), StatusCode::OK);
    let cat_body: Value = cat1.json().await.unwrap();
    assert_eq!(mock_state.index_hits.load(Ordering::SeqCst), 1);
    let items = cat_body["items"].as_array().unwrap();
    let future = items.iter().find(|i| i["slug"] == "future-block").unwrap();
    assert_eq!(future["compatibility"]["compatible"], false);
    assert_eq!(future["compatibility"]["requires_newer_cms"], true);
    let ssrf_item = items.iter().find(|i| i["slug"] == "ssrf-escape").unwrap();
    assert!(ssrf_item["preview_url"].is_null());

    // 2nd list + forced refresh within 15s cooldown reuse RAM cache
    let _ = client
        .get(format!(
            "{}/api/admin/cloud-library?refresh=true",
            site.base
        ))
        .header(header::COOKIE, &admin_cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(mock_state.index_hits.load(Ordering::SeqCst), 1);

    // 2. PrepareDocument sideloads image once, returns rewritten 64-hex media_id
    let prep1 = client
        .post(format!("{}/api/admin/cloud-library/import", site.base))
        .header(header::COOKIE, &editor_cookie)
        .header(header::ORIGIN, &site.base)
        .header("X-CSRF-Token", &editor_csrf)
        .json(&json!({"slug": "hero-smoke", "mode": "prepare_document", "target_context": {"kind": "entry_body", "content_type": "page"}}))
        .send()
        .await
        .unwrap();
    assert_eq!(prep1.status(), StatusCode::OK);
    let prep1_json: Value = prep1.json().await.unwrap();
    let media_id_1 = prep1_json["document"]["blocks"][0]["children"][0]["children"][0]["children"]
        [1]["props"]["image"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(media_id_1.len(), 64);
    assert_eq!(mock_state.asset_hits.load(Ordering::SeqCst), 1);

    // Deleting unreferenced media invalidates active check; re-import re-fetches asset safely
    let media_meta = client
        .get(format!("{}/api/admin/media/{media_id_1}", site.base))
        .header(header::COOKIE, &admin_cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(media_meta.status(), StatusCode::OK);
    let media_etag = media_meta
        .headers()
        .get(header::ETAG)
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    let media_del = client
        .delete(format!("{}/api/admin/media/{media_id_1}", site.base))
        .header(header::COOKIE, &admin_cookie)
        .header(header::ORIGIN, &site.base)
        .header("X-CSRF-Token", &admin_csrf)
        .header(header::IF_MATCH, media_etag)
        .send()
        .await
        .unwrap();
    assert!(media_del.status().is_success());

    // 3. SavePattern twice: Admin succeeds with suffix -2; asset fetched again once then deduped
    let sp1 = client
        .post(format!("{}/api/admin/cloud-library/import", site.base))
        .header(header::COOKIE, &admin_cookie)
        .header(header::ORIGIN, &site.base)
        .header("X-CSRF-Token", &admin_csrf)
        .json(&json!({"slug": "hero-smoke", "mode": "save_pattern"}))
        .send()
        .await
        .unwrap();
    assert_eq!(sp1.status(), StatusCode::CREATED);
    let sp1_json: Value = sp1.json().await.unwrap();
    assert_eq!(sp1_json["slug"], "hero-smoke");
    assert_eq!(mock_state.asset_hits.load(Ordering::SeqCst), 2);

    let sp2 = client
        .post(format!("{}/api/admin/cloud-library/import", site.base))
        .header(header::COOKIE, &admin_cookie)
        .header(header::ORIGIN, &site.base)
        .header("X-CSRF-Token", &admin_csrf)
        .json(&json!({"slug": "hero-smoke", "mode": "save_pattern"}))
        .send()
        .await
        .unwrap();
    assert_eq!(sp2.status(), StatusCode::CREATED);
    let sp2_json: Value = sp2.json().await.unwrap();
    assert_eq!(sp2_json["slug"], "hero-smoke-2");
    assert_eq!(mock_state.asset_hits.load(Ordering::SeqCst), 2);

    // 4. Editor blocked from save_pattern (403) and page-only core/list in pattern, allowed create_draft_page (draft-only -> 404 public)
    let ed_save = client
        .post(format!("{}/api/admin/cloud-library/import", site.base))
        .header(header::COOKIE, &editor_cookie)
        .header(header::ORIGIN, &site.base)
        .header("X-CSRF-Token", &editor_csrf)
        .json(&json!({"slug": "hero-smoke", "mode": "save_pattern"}))
        .send()
        .await
        .unwrap();
    assert_eq!(ed_save.status(), StatusCode::FORBIDDEN);

    let adm_page_as_pattern = client
        .post(format!("{}/api/admin/cloud-library/import", site.base))
        .header(header::COOKIE, &admin_cookie)
        .header(header::ORIGIN, &site.base)
        .header("X-CSRF-Token", &admin_csrf)
        .json(&json!({"slug": "landing-smoke", "mode": "save_pattern"}))
        .send()
        .await
        .unwrap();
    assert_eq!(
        adm_page_as_pattern.status(),
        StatusCode::UNPROCESSABLE_ENTITY
    );

    let ed_page = client
        .post(format!("{}/api/admin/cloud-library/import", site.base))
        .header(header::COOKIE, &editor_cookie)
        .header(header::ORIGIN, &site.base)
        .header("X-CSRF-Token", &editor_csrf)
        .json(&json!({"slug": "landing-smoke", "mode": "create_draft_page"}))
        .send()
        .await
        .unwrap();
    assert_eq!(ed_page.status(), StatusCode::CREATED);
    let ed_page_json: Value = ed_page.json().await.unwrap();
    let page_id = ed_page_json["entry_id"].as_i64().unwrap();
    let page_slug = ed_page_json["slug"].as_str().unwrap().to_owned();
    assert_eq!(mock_state.asset_hits.load(Ordering::SeqCst), 2);

    let pub_draft = client
        .get(format!("{}/{}", site.base, page_slug))
        .send()
        .await
        .unwrap();
    assert_eq!(pub_draft.status(), StatusCode::NOT_FOUND);
    let studio_open = client
        .get(format!(
            "{}/api/admin/entries/page/{page_id}/builder",
            site.base
        ))
        .header(header::COOKIE, &editor_cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(studio_open.status(), StatusCode::OK);

    // 5. SSRF / cross-origin asset URL blocked before egress
    let ssrf = client
        .post(format!("{}/api/admin/cloud-library/import", site.base))
        .header(header::COOKIE, &admin_cookie)
        .header(header::ORIGIN, &site.base)
        .header("X-CSRF-Token", &admin_csrf)
        .json(&json!({"slug": "ssrf-escape", "mode": "save_pattern"}))
        .send()
        .await
        .unwrap();
    assert_eq!(ssrf.status(), StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn cloud_library_disabled_returns_503() {
    let site = start_site(&[("OPENDASH_CLOUD_LIBRARY_DISABLED", "1")]).await;
    let client = Client::new();
    let setup = client
        .post(format!("{}/auth/setup", site.base))
        .header("Origin", &site.base)
        .json(&json!({"username": "admin", "password": "AdminPassword123!"}))
        .send()
        .await
        .unwrap();
    assert_eq!(setup.status(), StatusCode::CREATED);
    let (cookie, csrf) = login(&client, &site, "admin", "AdminPassword123!").await;

    let res = client
        .get(format!("{}/api/admin/cloud-library", site.base))
        .header(header::COOKIE, &cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::SERVICE_UNAVAILABLE);

    let imp = client
        .post(format!("{}/api/admin/cloud-library/import", site.base))
        .header(header::COOKIE, &cookie)
        .header(header::ORIGIN, &site.base)
        .header("X-CSRF-Token", &csrf)
        .json(&json!({"slug": "hero-smoke", "mode": "save_pattern"}))
        .send()
        .await
        .unwrap();
    assert_eq!(imp.status(), StatusCode::SERVICE_UNAVAILABLE);
}
