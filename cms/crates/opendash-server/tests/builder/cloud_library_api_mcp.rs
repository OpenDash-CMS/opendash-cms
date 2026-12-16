//! Integration tests for REST API v1 (`/api/v1/cloud-library*`, `builder/compose`)
//! and MCP (`/mcp`: `list_cloud_templates`, `import_cloud_template`,
//! `compose_page_from_patterns`) Cloud Template Library integration.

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

struct Site {
    child: Child,
    root: PathBuf,
    base: String,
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
    pricing_item_json: Vec<u8>,
    landing_item_json: Vec<u8>,
    cta_item_json: Vec<u8>,
    hero_png: Vec<u8>,
    pricing_png: Vec<u8>,
    hero_asset_hits: Arc<AtomicUsize>,
    pricing_asset_hits: Arc<AtomicUsize>,
}

fn sha256_hex(bytes: &[u8]) -> String {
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

fn json_resp(bytes: Vec<u8>) -> Response {
    (
        StatusCode::OK,
        [(header::CONTENT_TYPE, "application/json")],
        bytes,
    )
        .into_response()
}

async fn mock_index(AxumState(st): AxumState<MockCloudState>, headers: HeaderMap) -> Response {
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
    json_resp(st.hero_item_json.clone())
}

async fn mock_pricing_item(AxumState(st): AxumState<MockCloudState>) -> Response {
    json_resp(st.pricing_item_json.clone())
}

async fn mock_landing_item(AxumState(st): AxumState<MockCloudState>) -> Response {
    json_resp(st.landing_item_json.clone())
}

async fn mock_cta_item(AxumState(st): AxumState<MockCloudState>) -> Response {
    json_resp(st.cta_item_json.clone())
}

async fn mock_hero_png(AxumState(st): AxumState<MockCloudState>) -> Response {
    st.hero_asset_hits.fetch_add(1, Ordering::SeqCst);
    (
        StatusCode::OK,
        [(header::CONTENT_TYPE, "image/png")],
        st.hero_png.clone(),
    )
        .into_response()
}

async fn mock_pricing_png(AxumState(st): AxumState<MockCloudState>) -> Response {
    st.pricing_asset_hits.fetch_add(1, Ordering::SeqCst);
    (
        StatusCode::OK,
        [(header::CONTENT_TYPE, "image/png")],
        st.pricing_png.clone(),
    )
        .into_response()
}

fn section_package(
    slug: &str,
    title: &str,
    category: &str,
    heading: &str,
    asset: Option<(&str, &str, &str)>,
) -> Vec<u8> {
    let mut children = vec![json!({
        "id": format!("{slug}-hd"),
        "block_id": "core/heading",
        "props": { "text": heading }
    })];
    let mut assets = Vec::new();
    if let Some((key, url, sha)) = asset {
        assets.push(json!({
            "key": key,
            "url": url,
            "sha256": sha,
            "mime_type": "image/png",
            "filename": format!("{key}.png"),
            "title": title,
            "alt": title
        }));
        children.push(json!({
            "id": format!("{slug}-img"),
            "block_id": "core/image",
            "props": { "image": format!("$media:{key}"), "alt": title }
        }));
    }
    serde_json::to_vec(&json!({
        "schema_version": 1,
        "slug": slug,
        "title": title,
        "kind": "section",
        "category": category,
        "collection": "starter-core",
        "description": format!("{title} description"),
        "assets": assets,
        "document": {
            "schema_version": 1,
            "blocks": [{
                "id": format!("{slug}-sec"),
                "block_id": "core/section",
                "props": {},
                "children": [{
                    "id": format!("{slug}-row"),
                    "block_id": "core/row",
                    "props": {},
                    "children": [{
                        "id": format!("{slug}-col"),
                        "block_id": "core/column",
                        "props": {},
                        "children": children
                    }]
                }]
            }]
        }
    }))
    .unwrap()
}

async fn start_mock_cloud() -> (String, MockCloudState, tokio::task::JoinHandle<()>) {
    let hero_png = make_png_bytes(16, 120, 210);
    let pricing_png = make_png_bytes(210, 80, 40);
    let hero_sha = sha256_hex(&hero_png);
    let pricing_sha = sha256_hex(&pricing_png);

    let hero_pkg = section_package(
        "hero-smoke",
        "Hero Smoke Section",
        "hero",
        "Cloud Hero",
        Some(("hero_img", "assets/hero.png", &hero_sha)),
    );
    let pricing_pkg = section_package(
        "pricing-smoke",
        "Pricing Smoke Section",
        "pricing",
        "Cloud Pricing",
        Some(("pricing_img", "assets/pricing.png", &pricing_sha)),
    );
    let cta_pkg = section_package("cta-text", "Text CTA Section", "cta", "Simple CTA", None);

    let landing_pkg = serde_json::to_vec(&json!({
        "schema_version": 1,
        "slug": "landing-smoke",
        "title": "Landing Smoke Page",
        "kind": "page",
        "category": "landing",
        "collection": "starter-core",
        "assets": [{
            "key": "hero_img",
            "url": "assets/hero.png",
            "sha256": hero_sha,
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
                            {"id": "pg-list", "block_id": "core/list", "props": {"type_key": "post", "limit": 3}}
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
            {"key": "pricing", "label": "Pricing"},
            {"key": "cta", "label": "CTA"},
            {"key": "landing", "label": "Landing"}
        ],
        "collections": [{"key": "starter-core", "label": "Starter Core"}],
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
                "slug": "pricing-smoke",
                "title": "Pricing Smoke Section",
                "kind": "section",
                "category": "pricing",
                "collection": "starter-core",
                "tags": ["pricing"],
                "preview_url": "assets/pricing.png",
                "item_url": "items/pricing-smoke.json",
                "block_count": 5,
                "required_blocks": ["core/section", "core/row", "core/column", "core/heading", "core/image"],
                "content_sha256": sha256_hex(&pricing_pkg)
            },
            {
                "slug": "cta-text",
                "title": "Text CTA Section",
                "kind": "section",
                "category": "cta",
                "collection": "starter-core",
                "tags": ["cta"],
                "item_url": "items/cta-text.json",
                "block_count": 4,
                "required_blocks": ["core/section", "core/row", "core/column", "core/heading"],
                "content_sha256": sha256_hex(&cta_pkg)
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
                "content_sha256": sha256_hex(&landing_pkg)
            }
        ]
    }))
    .unwrap();

    let state = MockCloudState {
        index_json,
        etag: "\"cloud-api-mcp-v1\"".to_owned(),
        hero_item_json: hero_pkg,
        pricing_item_json: pricing_pkg,
        landing_item_json: landing_pkg,
        cta_item_json: cta_pkg,
        hero_png,
        pricing_png,
        hero_asset_hits: Arc::new(AtomicUsize::new(0)),
        pricing_asset_hits: Arc::new(AtomicUsize::new(0)),
    };
    let app = Router::new()
        .route("/cloud-library/v1/index.json", get(mock_index))
        .route(
            "/cloud-library/v1/items/hero-smoke.json",
            get(mock_hero_item),
        )
        .route(
            "/cloud-library/v1/items/pricing-smoke.json",
            get(mock_pricing_item),
        )
        .route(
            "/cloud-library/v1/items/landing-smoke.json",
            get(mock_landing_item),
        )
        .route("/cloud-library/v1/items/cta-text.json", get(mock_cta_item))
        .route("/cloud-library/v1/assets/hero.png", get(mock_hero_png))
        .route(
            "/cloud-library/v1/assets/pricing.png",
            get(mock_pricing_png),
        )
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

async fn start_site(extra_env: &[(&str, &str)]) -> Site {
    let socket = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = socket.local_addr().unwrap().port();
    drop(socket);
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = fs::canonicalize(std::env::temp_dir())
        .unwrap()
        .join(format!(
            "opendash-cloud-api-{}-{unique}",
            std::process::id()
        ));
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

async fn login(client: &Client, site: &Site, username: &str, password: &str) -> (String, String) {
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

async fn create_custom_token(
    client: &Client,
    site: &Site,
    admin_cookie: &str,
    admin_csrf: &str,
    name: &str,
    scopes: &[&str],
) -> String {
    let res = client
        .post(format!("{}/api/admin/tokens", site.base))
        .header(header::COOKIE, admin_cookie)
        .header(header::ORIGIN, &site.base)
        .header("X-CSRF-Token", admin_csrf)
        .json(&json!({
            "name": name,
            "preset": "custom",
            "scopes": scopes,
            "expires_days": 7
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::CREATED);
    let body: Value = res.json().await.unwrap();
    body["token"].as_str().unwrap().to_owned()
}

async fn mcp_rpc(
    client: &Client,
    site: &Site,
    token: &str,
    method: &str,
    params: Value,
) -> (StatusCode, Value) {
    let res = client
        .post(format!("{}/mcp", site.base))
        .bearer_auth(token)
        .json(&json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": method,
            "params": params
        }))
        .send()
        .await
        .unwrap();
    let status = res.status();
    let body: Value = res.json().await.unwrap_or(Value::Null);
    (status, body)
}

fn unpack_mcp_json(rpc_body: &Value) -> Value {
    let text = rpc_body["result"]["content"][0]["text"]
        .as_str()
        .expect("mcp text content");
    serde_json::from_str(text).expect("mcp json payload")
}

#[tokio::test]
async fn cloud_library_rest_v1_compose_and_mcp_flows() {
    let (cloud_url, mock_state, _handle) = start_mock_cloud().await;
    let site = start_site(&[
        ("OPENDASH_CLOUD_LIBRARY_URL", &cloud_url),
        ("OPENDASH_CLOUD_LIBRARY_ALLOW_LOOPBACK", "1"),
    ])
    .await;
    let client = Client::new();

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

    let site_read_tok = create_custom_token(
        &client,
        &site,
        &admin_cookie,
        &admin_csrf,
        "site-read",
        &["site:read", "mcp:access"],
    )
    .await;
    let no_media_tok = create_custom_token(
        &client,
        &site,
        &admin_cookie,
        &admin_csrf,
        "no-media",
        &[
            "content:read",
            "content:write",
            "builder:write",
            "mcp:access",
        ],
    )
    .await;
    let no_mcp_tok = create_custom_token(
        &client,
        &site,
        &admin_cookie,
        &admin_csrf,
        "no-mcp",
        &["content:read", "builder:write"],
    )
    .await;
    let full_tok = create_custom_token(
        &client,
        &site,
        &admin_cookie,
        &admin_csrf,
        "full-cloud",
        &[
            "site:read",
            "content:read",
            "content:write",
            "builder:write",
            "design:write",
            "media:write",
            "mcp:access",
        ],
    )
    .await;

    // 1. OpenAPI documents new Cloud Library paths + upgraded builder/compose.
    let openapi: Value = client
        .get(format!("{}/api/v1/openapi.json", site.base))
        .bearer_auth(&site_read_tok)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(openapi["paths"]["/api/v1/cloud-library"]["get"].is_object());
    assert!(openapi["paths"]["/api/v1/cloud-library/import"]["post"].is_object());
    let compose_summary =
        openapi["paths"]["/api/v1/entries/{type_key}/{id}/builder/compose"]["post"]["summary"]
            .as_str()
            .unwrap();
    assert!(compose_summary.contains("cloud:<slug>"));
    assert!(compose_summary.contains("pattern:<slug_or_id>"));

    // 2. REST v1 catalog read: unauth 401, missing scope 403, valid content:read 200 + filters.
    assert_eq!(
        client
            .get(format!("{}/api/v1/cloud-library", site.base))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        client
            .get(format!("{}/api/v1/cloud-library", site.base))
            .bearer_auth(&site_read_tok)
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::FORBIDDEN
    );
    let cat_resp = client
        .get(format!(
            "{}/api/v1/cloud-library?kind=section&category=hero&q=Smoke",
            site.base
        ))
        .bearer_auth(&full_tok)
        .send()
        .await
        .unwrap();
    assert_eq!(cat_resp.status(), StatusCode::OK);
    assert_eq!(
        cat_resp.headers().get(header::CACHE_CONTROL).unwrap(),
        "no-store"
    );
    let cat_json: Value = cat_resp.json().await.unwrap();
    assert_eq!(cat_json["items"].as_array().unwrap().len(), 1);
    assert_eq!(cat_json["items"][0]["slug"], "hero-smoke");

    // 3. REST v1 import: missing media:write rejected before asset egress; text-only succeeds;
    //    save_pattern rejects Editor (403) and succeeds for Admin (201); create_draft_page
    //    defaults to "full_width" on Starter and honors explicit "canvas".
    let denied_media = client
        .post(format!("{}/api/v1/cloud-library/import", site.base))
        .bearer_auth(&no_media_tok)
        .json(&json!({ "slug": "hero-smoke", "mode": "prepare_document" }))
        .send()
        .await
        .unwrap();
    assert_eq!(denied_media.status(), StatusCode::FORBIDDEN);
    assert_eq!(mock_state.hero_asset_hits.load(Ordering::SeqCst), 0);

    let text_prep = client
        .post(format!("{}/api/v1/cloud-library/import", site.base))
        .bearer_auth(&no_media_tok)
        .json(&json!({ "slug": "cta-text", "mode": "prepare_document" }))
        .send()
        .await
        .unwrap();
    assert_eq!(text_prep.status(), StatusCode::OK);
    let text_prep_json: Value = text_prep.json().await.unwrap();
    assert_eq!(text_prep_json["mode"], "prepare_document");

    let prep_full = client
        .post(format!("{}/api/v1/cloud-library/import", site.base))
        .bearer_auth(&full_tok)
        .json(&json!({
            "slug": "hero-smoke",
            "mode": "prepare_document",
            "target_context": { "kind": "entry_body", "content_type": "page" }
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(prep_full.status(), StatusCode::OK);
    let prep_full_json: Value = prep_full.json().await.unwrap();
    let media_id = prep_full_json["document"]["blocks"][0]["children"][0]["children"][0]
        ["children"][1]["props"]["image"]
        .as_str()
        .unwrap();
    assert_eq!(media_id.len(), 64);
    assert_eq!(mock_state.hero_asset_hits.load(Ordering::SeqCst), 1);

    let ed_save_pattern = client
        .post(format!("{}/api/v1/cloud-library/import", site.base))
        .header(header::COOKIE, &editor_cookie)
        .header(header::ORIGIN, &site.base)
        .header("X-CSRF-Token", &editor_csrf)
        .json(&json!({ "slug": "hero-smoke", "mode": "save_pattern" }))
        .send()
        .await
        .unwrap();
    assert_eq!(ed_save_pattern.status(), StatusCode::FORBIDDEN);

    let denied_design = client
        .post(format!("{}/api/v1/cloud-library/import", site.base))
        .bearer_auth(&no_media_tok)
        .json(&json!({ "slug": "hero-smoke", "mode": "save_pattern" }))
        .send()
        .await
        .unwrap();
    assert_eq!(denied_design.status(), StatusCode::FORBIDDEN);

    let adm_pattern = client
        .post(format!("{}/api/v1/cloud-library/import", site.base))
        .bearer_auth(&full_tok)
        .json(&json!({ "slug": "hero-smoke", "mode": "save_pattern" }))
        .send()
        .await
        .unwrap();
    assert_eq!(adm_pattern.status(), StatusCode::CREATED);
    let adm_pattern_json: Value = adm_pattern.json().await.unwrap();
    let saved_pattern_id = adm_pattern_json["pattern_id"].as_i64().unwrap();
    let saved_pattern_slug = adm_pattern_json["slug"].as_str().unwrap().to_owned();
    assert_eq!(saved_pattern_slug, "hero-smoke");

    let default_page = client
        .post(format!("{}/api/v1/cloud-library/import", site.base))
        .bearer_auth(&full_tok)
        .json(&json!({ "slug": "landing-smoke", "mode": "create_draft_page" }))
        .send()
        .await
        .unwrap();
    assert_eq!(default_page.status(), StatusCode::CREATED);
    let default_page_json: Value = default_page.json().await.unwrap();
    assert_eq!(default_page_json["page_layout_key"], "full_width");
    let default_page_id = default_page_json["entry_id"].as_i64().unwrap();
    let fetched_default: Value = client
        .get(format!(
            "{}/api/v1/content-types/page/entries/{default_page_id}",
            site.base
        ))
        .bearer_auth(&full_tok)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(fetched_default["page_layout_key"], "full_width");

    let canvas_page = client
        .post(format!("{}/api/v1/cloud-library/import", site.base))
        .bearer_auth(&full_tok)
        .json(&json!({
            "slug": "landing-smoke",
            "mode": "create_draft_page",
            "page_layout_key": "canvas",
            "title": "Canvas Landing"
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(canvas_page.status(), StatusCode::CREATED);
    let canvas_page_json: Value = canvas_page.json().await.unwrap();
    assert_eq!(canvas_page_json["page_layout_key"], "canvas");
    let canvas_page_id = canvas_page_json["entry_id"].as_i64().unwrap();
    let fetched_canvas: Value = client
        .get(format!(
            "{}/api/v1/content-types/page/entries/{canvas_page_id}",
            site.base
        ))
        .bearer_auth(&full_tok)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(fetched_canvas["page_layout_key"], "canvas");

    let bad_layout = client
        .post(format!("{}/api/v1/cloud-library/import", site.base))
        .bearer_auth(&full_tok)
        .json(&json!({
            "slug": "landing-smoke",
            "mode": "create_draft_page",
            "page_layout_key": "missing-layout"
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(bad_layout.status(), StatusCode::UNPROCESSABLE_ENTITY);

    // 4. REST v1 builder/compose combining cloud:<slug> + pattern:<slug_or_id> + theme pattern + overrides.
    let pattern_fixture_zip = {
        use std::io::Write;
        use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};
        let mut bytes = Vec::new();
        {
            let mut writer = ZipWriter::new(std::io::Cursor::new(&mut bytes));
            let file_opts =
                SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
            let manifest = br#"{
                "manifest_version": 1,
                "theme_id": "pattern-fixture-theme",
                "name": "Pattern Fixture",
                "version": "1.0.0",
                "templates": [
                    { "kind": "index", "file": "index.html" },
                    { "kind": "page", "file": "page.html" }
                ],
                "page_layouts": [
                    { "key": "default", "label": "Default", "file": "page-layouts/default.html" },
                    { "key": "full_width", "label": "Full Width", "file": "page-layouts/full-width.html" },
                    { "key": "canvas", "label": "Canvas", "file": "page-layouts/canvas.html", "chrome": "none" }
                ],
                "patterns": [
                    { "key": "hero_launchpad", "title": "Hero Launchpad", "category": "hero", "file": "patterns/hero_launchpad.json" }
                ]
            }"#;
            let pattern_json = br#"{"schema_version":1,"blocks":[{"id":"pat-sec","block_id":"core/section","children":[{"id":"pat-row","block_id":"core/row","children":[{"id":"pat-col","block_id":"core/column","children":[{"id":"pat-h","block_id":"core/heading","props":{"text":"Launchpad","level":"h2"}}]}]}]}]}"#;
            for (path, content) in [
                ("theme.json", manifest.as_slice()),
                ("index.html", b"<main>{{ od_content() }}</main>".as_slice()),
                ("page.html", b"<main>{{ od_content() }}</main>".as_slice()),
                (
                    "page-layouts/default.html",
                    b"<main>{{ od_content() }}</main>".as_slice(),
                ),
                (
                    "page-layouts/full-width.html",
                    b"<main>{{ od_content() }}</main>".as_slice(),
                ),
                (
                    "page-layouts/canvas.html",
                    b"<main>{{ od_content() }}</main>".as_slice(),
                ),
                ("patterns/hero_launchpad.json", pattern_json.as_slice()),
            ] {
                writer.start_file(path, file_opts).unwrap();
                writer.write_all(content).unwrap();
            }
            writer.finish().unwrap();
        }
        crate::current_packages::current_theme_fixture_zip(bytes)
    };
    let pf_upload = client
        .post(format!("{}/api/admin/themes", site.base))
        .header(header::COOKIE, &admin_cookie)
        .header(header::ORIGIN, &site.base)
        .header("X-CSRF-Token", &admin_csrf)
        .header(header::CONTENT_TYPE, "application/zip")
        .body(pattern_fixture_zip)
        .send()
        .await
        .unwrap();
    let pf_status = pf_upload.status();
    let pf_body = pf_upload.text().await.unwrap();
    assert_eq!(
        pf_status,
        StatusCode::CREATED,
        "pattern fixture upload failed: {pf_body}"
    );
    let pf_act = client
        .put(format!("{}/api/admin/themes/active", site.base))
        .header(header::COOKIE, &admin_cookie)
        .header(header::ORIGIN, &site.base)
        .header("X-CSRF-Token", &admin_csrf)
        .header(
            header::IF_MATCH,
            crate::current_packages::selection_etag(&client, &site.base, &admin_cookie).await,
        )
        .json(&json!({ "theme_id": "pattern-fixture-theme" }))
        .send()
        .await
        .unwrap();
    assert_eq!(pf_act.status(), StatusCode::OK);

    let blank_page_res = client
        .post(format!("{}/api/v1/content-types/page/entries", site.base))
        .bearer_auth(&full_tok)
        .json(&json!({ "title": "Compose Target", "slug": "compose-target", "values": {} }))
        .send()
        .await
        .unwrap();
    assert_eq!(blank_page_res.status(), StatusCode::CREATED);
    let blank_page: Value = blank_page_res.json().await.unwrap();
    let compose_page_id = blank_page["id"].as_i64().unwrap();

    let stale_compose = client
        .post(format!(
            "{}/api/v1/entries/page/{compose_page_id}/builder/compose",
            site.base
        ))
        .bearer_auth(&full_tok)
        .header(header::IF_MATCH, "\"v99\"")
        .json(&json!({ "patterns": ["cloud:pricing-smoke"] }))
        .send()
        .await
        .unwrap();
    assert_eq!(stale_compose.status(), StatusCode::PRECONDITION_FAILED);
    assert_eq!(mock_state.pricing_asset_hits.load(Ordering::SeqCst), 0);

    let denied_compose_media = client
        .post(format!(
            "{}/api/v1/entries/page/{compose_page_id}/builder/compose",
            site.base
        ))
        .bearer_auth(&no_media_tok)
        .header(header::IF_MATCH, "\"v1\"")
        .json(&json!({ "patterns": ["cloud:pricing-smoke"] }))
        .send()
        .await
        .unwrap();
    assert_eq!(denied_compose_media.status(), StatusCode::FORBIDDEN);
    assert_eq!(mock_state.pricing_asset_hits.load(Ordering::SeqCst), 0);

    let composed_res = client
        .post(format!(
            "{}/api/v1/entries/page/{compose_page_id}/builder/compose",
            site.base
        ))
        .bearer_auth(&full_tok)
        .header(header::IF_MATCH, "\"v1\"")
        .json(&json!({
            "patterns": [
                "cloud:pricing-smoke",
                format!("pattern:{saved_pattern_slug}"),
                "theme:hero_launchpad"
            ],
            "overrides": [{
                "pattern_index": 0,
                "block_id": "core/heading",
                "props": { "text": "Composed Pricing Heading" }
            }]
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(composed_res.status(), StatusCode::OK);
    let composed: Value = composed_res.json().await.unwrap();
    assert_eq!(composed["version"], 2);
    assert_eq!(composed["etag"], "\"v2\"");
    assert_eq!(composed["outline"].as_array().unwrap().len(), 3);
    assert_eq!(mock_state.pricing_asset_hits.load(Ordering::SeqCst), 1);

    let preview: Value = client
        .post(format!(
            "{}/api/v1/entries/page/{compose_page_id}/builder/preview",
            site.base
        ))
        .bearer_auth(&full_tok)
        .json(&json!({}))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let html = preview["html"].as_str().unwrap();
    assert!(html.contains("Composed Pricing Heading"));
    assert!(html.contains("Cloud Hero"));

    let composed_by_id = client
        .post(format!(
            "{}/api/v1/entries/page/{compose_page_id}/builder/compose",
            site.base
        ))
        .bearer_auth(&full_tok)
        .header(header::IF_MATCH, "\"v2\"")
        .json(&json!({
            "patterns": [format!("pattern:{saved_pattern_id}")]
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(composed_by_id.status(), StatusCode::OK);
    let composed_by_id_json: Value = composed_by_id.json().await.unwrap();
    assert_eq!(composed_by_id_json["version"], 3);

    // 5. MCP /mcp HTTP transport: scope checks, tools/list, list_cloud_templates,
    //    import_cloud_template, and compose_page_from_patterns.
    let (no_mcp_status, _) = mcp_rpc(&client, &site, &no_mcp_tok, "tools/list", json!({})).await;
    assert_eq!(no_mcp_status, StatusCode::FORBIDDEN);

    let (tools_status, tools_body) =
        mcp_rpc(&client, &site, &full_tok, "tools/list", json!({})).await;
    assert_eq!(tools_status, StatusCode::OK);
    let tools = tools_body["result"]["tools"].as_array().unwrap();
    assert!(tools.iter().any(|t| t["name"] == "list_cloud_templates"));
    assert!(tools.iter().any(|t| t["name"] == "import_cloud_template"));
    let mcp_compose_desc = tools
        .iter()
        .find(|t| t["name"] == "compose_page_from_patterns")
        .unwrap()["description"]
        .as_str()
        .unwrap();
    assert!(mcp_compose_desc.contains("cloud:<slug>"));
    assert!(mcp_compose_desc.contains("pattern:<slug_or_id>"));

    let (_, denied_mcp_list) = mcp_rpc(
        &client,
        &site,
        &site_read_tok,
        "tools/call",
        json!({ "name": "list_cloud_templates", "arguments": {} }),
    )
    .await;
    assert_eq!(denied_mcp_list["result"]["isError"], true);

    let (_, mcp_list) = mcp_rpc(
        &client,
        &site,
        &full_tok,
        "tools/call",
        json!({
            "name": "list_cloud_templates",
            "arguments": { "kind": "section", "category": "pricing" }
        }),
    )
    .await;
    assert_eq!(mcp_list["result"]["isError"], false);
    let mcp_list_json = unpack_mcp_json(&mcp_list);
    assert_eq!(mcp_list_json["items"].as_array().unwrap().len(), 1);
    assert_eq!(mcp_list_json["items"][0]["slug"], "pricing-smoke");

    let (_, mcp_denied_design) = mcp_rpc(
        &client,
        &site,
        &no_media_tok,
        "tools/call",
        json!({
            "name": "import_cloud_template",
            "arguments": { "slug": "hero-smoke", "mode": "save_pattern" }
        }),
    )
    .await;
    assert_eq!(mcp_denied_design["result"]["isError"], true);

    let mcp_ed_save = client
        .post(format!("{}/mcp", site.base))
        .header(header::COOKIE, &editor_cookie)
        .header(header::ORIGIN, &site.base)
        .header("X-CSRF-Token", &editor_csrf)
        .json(&json!({
            "jsonrpc": "2.0",
            "id": 99,
            "method": "tools/call",
            "params": {
                "name": "import_cloud_template",
                "arguments": { "slug": "hero-smoke", "mode": "save_pattern" }
            }
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(mcp_ed_save.status(), StatusCode::OK);
    let mcp_ed_body: Value = mcp_ed_save.json().await.unwrap();
    assert_eq!(mcp_ed_body["result"]["isError"], true);

    let (_, mcp_import_page) = mcp_rpc(
        &client,
        &site,
        &full_tok,
        "tools/call",
        json!({
            "name": "import_cloud_template",
            "arguments": {
                "slug": "hero-smoke",
                "mode": "create_draft_page",
                "page_layout_key": "canvas",
                "title": "MCP Canvas Page"
            }
        }),
    )
    .await;
    assert_eq!(mcp_import_page["result"]["isError"], false);
    let mcp_page_json = unpack_mcp_json(&mcp_import_page);
    assert_eq!(mcp_page_json["page_layout_key"], "canvas");
    assert_eq!(mcp_page_json["version"], 1);
    let mcp_page_id = mcp_page_json["entry_id"].as_i64().unwrap();

    let (_, mcp_compose) = mcp_rpc(
        &client,
        &site,
        &full_tok,
        "tools/call",
        json!({
            "name": "compose_page_from_patterns",
            "arguments": {
                "content_type": "page",
                "id": mcp_page_id,
                "version": 1,
                "patterns": [
                    "cloud:pricing-smoke",
                    format!("pattern:{saved_pattern_id}"),
                    "hero_launchpad"
                ],
                "overrides": [{
                    "pattern_index": 0,
                    "block_id": "core/heading",
                    "props": { "text": "MCP Composed Title" }
                }]
            }
        }),
    )
    .await;
    assert_eq!(mcp_compose["result"]["isError"], false);
    let mcp_compose_json = unpack_mcp_json(&mcp_compose);
    assert_eq!(mcp_compose_json["version"], 2);
    assert_eq!(mcp_compose_json["outline"].as_array().unwrap().len(), 3);

    // 6. Verify Bearer audit logs classify Cloud Library & MCP Cloud calls under "studio".
    let activity: Value = client
        .get(format!(
            "{}/api/admin/activity?category=studio&limit=50",
            site.base
        ))
        .header(header::COOKIE, &admin_cookie)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let actions: Vec<&str> = activity["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|row| row["action"].as_str())
        .collect();
    assert!(actions.contains(&"api.get./api/v1/cloud-library"));
    assert!(actions.contains(&"api.post./api/v1/cloud-library/import"));
    assert!(actions.contains(&"mcp.import_cloud_template"));
    assert!(actions.contains(&"mcp.compose_page_from_patterns"));

    // 7. Minimal theme without declared page_layouts defaults imported pages to Core full_width.
    let minimal_zip = {
        use std::io::Write;
        use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};
        let mut bytes = Vec::new();
        {
            let mut writer = ZipWriter::new(std::io::Cursor::new(&mut bytes));
            let file_opts =
                SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
            let manifest = br#"{"manifest_version":1,"theme_id":"minimal-cloud-theme","name":"Minimal Cloud","version":"1.0.0","templates":[{"kind":"index","file":"index.html"},{"kind":"page","file":"page.html"}]}"#;
            for (path, content) in [
                ("theme.json", manifest.as_slice()),
                ("index.html", b"<main>{{ od_content() }}</main>".as_slice()),
                ("page.html", b"<main>{{ od_content() }}</main>".as_slice()),
            ] {
                writer.start_file(path, file_opts).unwrap();
                writer.write_all(content).unwrap();
            }
            writer.finish().unwrap();
        }
        crate::current_packages::current_theme_fixture_zip(bytes)
    };
    let min_up = client
        .post(format!("{}/api/admin/themes", site.base))
        .header(header::COOKIE, &admin_cookie)
        .header(header::ORIGIN, &site.base)
        .header("X-CSRF-Token", &admin_csrf)
        .header(header::CONTENT_TYPE, "application/zip")
        .body(minimal_zip)
        .send()
        .await
        .unwrap();
    assert_eq!(min_up.status(), StatusCode::CREATED);
    let sel_res = client
        .get(format!("{}/api/admin/themes", site.base))
        .header(header::COOKIE, &admin_cookie)
        .send()
        .await
        .unwrap();
    let sel_etag = sel_res
        .headers()
        .get(header::ETAG)
        .and_then(|v| v.to_str().ok())
        .unwrap()
        .to_owned();
    let min_act = client
        .put(format!("{}/api/admin/themes/active", site.base))
        .header(header::COOKIE, &admin_cookie)
        .header(header::ORIGIN, &site.base)
        .header("X-CSRF-Token", &admin_csrf)
        .header(header::IF_MATCH, sel_etag)
        .json(&json!({ "theme_id": "minimal-cloud-theme" }))
        .send()
        .await
        .unwrap();
    assert_eq!(min_act.status(), StatusCode::OK);

    let min_default = client
        .post(format!("{}/api/v1/cloud-library/import", site.base))
        .bearer_auth(&full_tok)
        .json(&json!({ "slug": "hero-smoke", "mode": "create_draft_page", "title": "Minimal Default" }))
        .send()
        .await
        .unwrap();
    assert_eq!(min_default.status(), StatusCode::CREATED);
    assert_eq!(
        min_default.json::<Value>().await.unwrap()["page_layout_key"],
        "full_width"
    );

    let min_canvas = client
        .post(format!("{}/api/v1/cloud-library/import", site.base))
        .bearer_auth(&full_tok)
        .json(&json!({ "slug": "hero-smoke", "mode": "create_draft_page", "page_layout_key": "canvas", "title": "Minimal Canvas" }))
        .send()
        .await
        .unwrap();
    assert_eq!(min_canvas.status(), StatusCode::CREATED);
    assert_eq!(
        min_canvas.json::<Value>().await.unwrap()["page_layout_key"],
        "canvas"
    );

    let min_bad = client
        .post(format!("{}/api/v1/cloud-library/import", site.base))
        .bearer_auth(&full_tok)
        .json(&json!({ "slug": "hero-smoke", "mode": "create_draft_page", "page_layout_key": "missing-layout" }))
        .send()
        .await
        .unwrap();
    assert_eq!(min_bad.status(), StatusCode::UNPROCESSABLE_ENTITY);
}
