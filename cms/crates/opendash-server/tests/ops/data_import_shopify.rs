use std::{
    io::{Read, Write},
    net::{SocketAddr, TcpListener},
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use opendash_engine::{
    backup::BackupRuntimeRegistry,
    cache::{ExtensionRenderCache, SiteCacheEpoch},
    config::{RecoveryState, RuntimeConfigV1},
    hooks::HookDispatcher,
    l10n::CatalogRegistry,
    media::MediaStore,
    operations::SiteCoordinator,
    page::BlockTemplateCache,
    paths::SitePaths,
    plugin::PluginManager,
    state::AppState,
    storage,
};
use opendash_server::app::build_router_with_themes_root;
use reqwest::{Client, Response, StatusCode, header};
use serde_json::{Value, json};

async fn post_csrf(
    http: &Client,
    url: &str,
    cookie: &str,
    csrf: &str,
    origin: &str,
    ctype: &str,
    body: reqwest::Body,
) -> Response {
    http.post(url)
        .header(header::COOKIE, cookie)
        .header(header::ORIGIN, origin)
        .header("x-csrf-token", csrf)
        .header(header::CONTENT_TYPE, ctype)
        .body(body)
        .send()
        .await
        .unwrap()
}

async fn post_json_csrf(
    http: &Client,
    url: &str,
    cookie: &str,
    csrf: &str,
    origin: &str,
    val: Value,
) -> Response {
    post_csrf(
        http,
        url,
        cookie,
        csrf,
        origin,
        "application/json",
        serde_json::to_vec(&val).unwrap().into(),
    )
    .await
}

async fn setup_admin_session(http: &Client, origin: &str) -> (String, String) {
    let creds = json!({ "username": "admin", "password": "Password123!" });
    let r = http
        .post(format!("{origin}/auth/setup"))
        .header(header::ORIGIN, origin)
        .json(&creds)
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), StatusCode::CREATED);
    let login = http
        .post(format!("{origin}/auth/login"))
        .header(header::ORIGIN, origin)
        .json(&creds)
        .send()
        .await
        .unwrap();
    let cookie = login
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .filter_map(|s| s.split(';').next())
        .collect::<Vec<_>>()
        .join("; ");
    let csrf = login.json::<Value>().await.unwrap()["csrf_token"]
        .as_str()
        .unwrap()
        .to_owned();
    (cookie, csrf)
}

struct InProcessHarness {
    root: PathBuf,
    origin: String,
    http: Client,
    cookie: String,
    csrf: String,
    server: tokio::task::JoinHandle<()>,
}

impl Drop for InProcessHarness {
    fn drop(&mut self) {
        self.server.abort();
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

impl InProcessHarness {
    async fn start(label: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let raw_root = std::env::temp_dir().join(format!(
            "od-import-shopify-{label}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&raw_root).unwrap();
        let root = std::fs::canonicalize(&raw_root).unwrap();
        let paths = SitePaths::from_parts(root.clone(), root.join("database/opendash.sqlite"));
        for dir in [
            root.join("database"),
            paths.themes_dir(),
            paths.uploads_dir(),
            paths.plugins_dir(),
            paths.runtime_dir(),
        ] {
            std::fs::create_dir_all(&dir).unwrap();
        }
        let coordinator = Arc::new(SiteCoordinator::acquire(paths.clone()).unwrap());
        let db = storage::init_db(paths.db_path()).await.unwrap();
        let recovery = RecoveryState::new(false);
        let plugins =
            Arc::new(PluginManager::new(db.clone(), false).with_recovery_state(recovery.clone()));
        let state = AppState {
            db: db.clone(),
            ui_locale: Arc::new(std::sync::RwLock::new(None)),
            plugin_manager: plugins.clone(),
            hooks: Arc::new(HookDispatcher::new(plugins)),
            media_store: Arc::new(MediaStore::new(paths.uploads_dir())),
            content_registry: Arc::new(tokio::sync::RwLock::new(
                storage::content::load_content_type_catalog(&db)
                    .await
                    .unwrap(),
            )),
            coordinator,
            backup_registry: Arc::new(BackupRuntimeRegistry::new()),
            block_template_cache: BlockTemplateCache::global().clone(),
            full_page_cache: Default::default(),
            site_cache_epoch: Arc::clone(SiteCacheEpoch::global()),
            render_cache: Arc::new(ExtensionRenderCache::new()),
            admin_ui_slot_cache: Arc::new(opendash_engine::cache::AdminSlotCaches::new()),
            catalog_registry: Arc::new(CatalogRegistry::new_empty()),
            recovery: recovery.clone(),
            runtime_config: RuntimeConfigV1::load(&paths).unwrap(),
            updates_service: Arc::new(opendash_engine::updates::UpdatesService::from_env(recovery)),
            data_import_wakeup: opendash_engine::data_import::shared_wakeup(),
        };
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let origin = format!("http://{addr}");
        let router = build_router_with_themes_root(state, addr.to_string(), paths.themes_dir());
        let server = tokio::spawn(async move {
            axum::serve(
                listener,
                router.into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap();
        });
        let http = Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .unwrap();
        let (cookie, csrf) = setup_admin_session(&http, &origin).await;
        Self {
            root,
            origin,
            http,
            cookie,
            csrf,
            server,
        }
    }
}

struct SubprocessServer {
    child: Child,
    root: PathBuf,
}

impl Drop for SubprocessServer {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn free_port() -> u16 {
    TcpListener::bind(("127.0.0.1", 0))
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

fn valid_minimal_png() -> Vec<u8> {
    let img = image::RgbaImage::from_pixel(4, 4, image::Rgba([20, 110, 190, 255]));
    let mut cursor = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(img)
        .write_to(&mut cursor, image::ImageFormat::Png)
        .unwrap();
    cursor.into_inner()
}

async fn poll_terminal(http: &Client, origin: &str, cookie: &str, job_id: &str) -> Value {
    let mut detail = Value::Null;
    for _ in 0..80 {
        tokio::time::sleep(Duration::from_millis(100)).await;
        detail = http
            .get(format!("{origin}/api/admin/operations/imports/{job_id}"))
            .header(header::COOKIE, cookie)
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        if matches!(
            detail["state"].as_str(),
            Some("succeeded" | "failed" | "cancelled")
        ) {
            return detail;
        }
    }
    detail
}

#[tokio::test]
async fn shopify_guards_csrf_409_415_422_and_options_mismatch() {
    let h = InProcessHarness::start("guards").await;
    let init: Value = h
        .http
        .get(format!("{}/api/admin/operations/imports", h.origin))
        .header(header::COOKIE, &h.cookie)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let locale = init["default_locale"].as_str().unwrap_or("vi");
    let url = format!(
        "{}/api/admin/operations/imports/shopify/preflight?target_locale={locale}",
        h.origin
    );
    assert_eq!(
        h.http
            .post(&url)
            .header(header::ORIGIN, &h.origin)
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        h.http
            .post(&url)
            .header(header::COOKIE, &h.cookie)
            .header(header::ORIGIN, &h.origin)
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        post_csrf(
            &h.http,
            &url,
            &h.cookie,
            &h.csrf,
            &h.origin,
            "text/csv",
            "Handle,Title,Variant Price\nmug,Mug,10.00\n".into()
        )
        .await
        .status(),
        StatusCode::CONFLICT
    );
    assert_eq!(
        post_json_csrf(
            &h.http,
            &format!("{}/api/admin/commerce/toggle", h.origin),
            &h.cookie,
            &h.csrf,
            &h.origin,
            json!({ "enabled": true })
        )
        .await
        .status(),
        StatusCode::OK
    );

    let bad_ct = post_csrf(
        &h.http,
        &url,
        &h.cookie,
        &h.csrf,
        &h.origin,
        "application/json",
        "{}".into(),
    )
    .await;
    assert_eq!(bad_ct.status(), StatusCode::UNSUPPORTED_MEDIA_TYPE);
    assert_eq!(
        bad_ct
            .headers()
            .get("x-opendash-error-code")
            .and_then(|v| v.to_str().ok()),
        Some("import.shopify_csv_type_invalid")
    );
    assert!(
        bad_ct
            .text()
            .await
            .unwrap()
            .contains("Only Shopify product CSV files are accepted.")
    );

    assert_eq!(
        post_csrf(
            &h.http,
            &url,
            &h.cookie,
            &h.csrf,
            &h.origin,
            "text/csv",
            "Handle,Title\nbad,NoPrice\n".into()
        )
        .await
        .status(),
        StatusCode::UNPROCESSABLE_ENTITY
    );

    let staged: Value = post_csrf(
        &h.http,
        &url,
        &h.cookie,
        &h.csrf,
        &h.origin,
        "text/csv",
        "Handle,Title,Variant SKU,Variant Price\nshopify-x,Shopify X,SH-X,19000\n".into(),
    )
    .await
    .json()
    .await
    .unwrap();
    let jid = staged["id"].as_str().unwrap();
    let jver = staged["version"].as_i64().unwrap();
    assert_eq!(
        post_json_csrf(
            &h.http,
            &format!("{}/api/admin/operations/imports/{jid}/start", h.origin),
            &h.cookie,
            &h.csrf,
            &h.origin,
            json!({ "expected_version": jver, "options": { "conflict_mode": "upsert" } })
        )
        .await
        .status(),
        StatusCode::UNPROCESSABLE_ENTITY
    );
}

#[tokio::test]
async fn live_binary_shopify_import_shop_render_and_rollback() {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let raw_root = std::env::temp_dir().join(format!(
        "od-import-shopify-live-{}-{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(&raw_root).unwrap();
    let root = std::fs::canonicalize(&raw_root).unwrap();
    let db_path = root.join("database").join("opendash.sqlite");
    std::fs::create_dir_all(root.join("database")).unwrap();

    let cdn = TcpListener::bind("127.0.0.1:0").unwrap();
    let cdn_port = cdn.local_addr().unwrap().port();
    let png = valid_minimal_png();
    std::thread::spawn(move || {
        for mut s in cdn.incoming().flatten().take(8) {
            let mut buf = [0u8; 512];
            let _ = s.read(&mut buf);
            let hdr = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: image/png\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                png.len()
            );
            let _ = s.write_all(hdr.as_bytes());
            let _ = s.write_all(&png);
        }
    });

    let port = free_port();
    let origin = format!("http://127.0.0.1:{port}");
    let child = Command::new(env!("CARGO_BIN_EXE_opendash"))
        .env("OPENDASH_SITE_ROOT", &root)
        .env("OPENDASH_DB_PATH", &db_path)
        .env("OPENDASH_PORT", port.to_string())
        .env("OPENDASH_IMPORT_ALLOW_LOOPBACK", "1")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn opendash binary");
    let _srv = SubprocessServer { child, root };

    let http = Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .unwrap();
    let mut ready = false;
    for _ in 0..200 {
        if let Ok(r) = http.get(format!("{origin}/api/health")).send().await
            && r.status() == StatusCode::OK
        {
            ready = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(ready, "live server did not become ready");

    let (cookie, csrf) = setup_admin_session(&http, &origin).await;
    assert_eq!(
        post_json_csrf(
            &http,
            &format!("{origin}/api/admin/commerce/toggle"),
            &cookie,
            &csrf,
            &origin,
            json!({ "enabled": true })
        )
        .await
        .status(),
        StatusCode::OK
    );

    let list: Value = http
        .get(format!("{origin}/api/admin/operations/imports"))
        .header(header::COOKIE, &cookie)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let locale = list["default_locale"].as_str().unwrap().to_owned();

    let h_img = format!("http://127.0.0.1:{cdn_port}/media/hoodie-1.png");
    let g_img = format!("http://127.0.0.1:{cdn_port}/media/hoodie-2.png");
    let csv = format!(
        "Handle,Title,Body (HTML),Product Category,Type,Tags,Published,Status,Gift Card,Option1 Name,Option1 Value,Variant SKU,Variant Grams,Variant Inventory Tracker,Variant Inventory Qty,Variant Price,Image Src,Image Position\n\
         shopify-hoodie,Shopify Hoodie,<p>Fleece hoodie</p>,Apparel > Hoodies,Hoodies,winter,TRUE,active,FALSE,Size,S,SHP-HD-S,450,shopify,6,320000,{g_img},2\n\
         shopify-hoodie,,,,,,,,,,M,SHP-HD-M,460,shopify,8,340000,{h_img},1\n\
         shopify-hoodie,,,,,,,,,,,,,,,,{g_img},3\n\
         shopify-mug,Simple Mug,<p>Single</p>,Home > Kitchen,,mug,TRUE,active,FALSE,Title,Default Title,SHP-MG,250,shopify,12,110000,{h_img},1\n\
         shopify-gift,Gift Card,<p>GC</p>,,,,TRUE,active,TRUE,Denominations,50,SHP-GC,0,,0,50000,,\n"
    );
    let pre = post_csrf(
        &http,
        &format!("{origin}/api/admin/operations/imports/shopify/preflight?target_locale={locale}"),
        &cookie,
        &csrf,
        &origin,
        "text/csv",
        csv.into_bytes().into(),
    )
    .await;
    assert_eq!(pre.status(), StatusCode::CREATED);
    let staged: Value = pre.json().await.unwrap();
    assert_eq!(staged["source_kind"], "shopify_csv");
    assert_eq!(staged["commerce_preflight"]["counts"]["products"], 2);
    assert_eq!(staged["commerce_preflight"]["counts"]["variants"], 3);

    let jid = staged["id"].as_str().unwrap().to_owned();
    let jver = staged["version"].as_i64().unwrap();
    assert_eq!(
        post_json_csrf(
            &http,
            &format!("{origin}/api/admin/operations/imports/{jid}/start"),
            &cookie,
            &csrf,
            &origin,
            json!({
                "expected_version": jver,
                "commerce_options": {
                    "conflict_mode": "upsert",
                    "sideload_images": true,
                    "update_inventory": true
                }
            })
        )
        .await
        .status(),
        StatusCode::ACCEPTED
    );

    let done = poll_terminal(&http, &origin, &cookie, &jid).await;
    assert_eq!(done["state"], "succeeded", "shopify_done={done}");

    let shop = http.get(format!("{origin}/shop")).send().await.unwrap();
    assert_eq!(shop.status(), StatusCode::OK);
    assert!(shop.text().await.unwrap().contains("Shopify Hoodie"));

    let p_page = http
        .get(format!("{origin}/product/shopify-hoodie"))
        .send()
        .await
        .unwrap();
    assert_eq!(p_page.status(), StatusCode::OK);
    let html = p_page.text().await.unwrap();
    assert!(html.contains("Shopify Hoodie") && html.contains("/uploads/"));

    assert_eq!(
        post_json_csrf(
            &http,
            &format!("{origin}/api/admin/operations/imports/{jid}/rollback"),
            &cookie,
            &csrf,
            &origin,
            json!({ "expected_version": done["version"].as_i64().unwrap(), "confirm": true })
        )
        .await
        .status(),
        StatusCode::OK
    );
    assert_eq!(
        http.get(format!("{origin}/product/shopify-hoodie"))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::NOT_FOUND
    );
}
