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
use zip::write::SimpleFileOptions;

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
            "od-import-comm-{label}-{}-{nanos}",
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
    let img = image::RgbaImage::from_pixel(4, 4, image::Rgba([30, 140, 210, 255]));
    let mut cursor = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(img)
        .write_to(&mut cursor, image::ImageFormat::Png)
        .unwrap();
    cursor.into_inner()
}

fn build_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut cur = std::io::Cursor::new(Vec::new());
    {
        let mut w = zip::ZipWriter::new(&mut cur);
        let opts = SimpleFileOptions::default();
        for (name, data) in entries {
            w.start_file(*name, opts).unwrap();
            w.write_all(data).unwrap();
        }
        w.finish().unwrap();
    }
    cur.into_inner()
}

fn make_shopee_xlsx(img_url: &str) -> Vec<u8> {
    let wb = br#"<?xml version="1.0" encoding="UTF-8"?><workbook xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Instructions" sheetId="1" r:id="rId1"/><sheet name="Template" sheetId="2" r:id="rId2"/></sheets></workbook>"#;
    let rels = br#"<?xml version="1.0" encoding="UTF-8"?><Relationships><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet2.xml"/></Relationships>"#;
    let s1 = br#"<?xml version="1.0" encoding="UTF-8"?><worksheet><sheetData><row r="1"><c t="inlineStr"><is><t>Instructions</t></is></c></row></sheetData></worksheet>"#;
    let s2 = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><worksheet><sheetData>
        <row r="1"><c t="inlineStr"><is><t>et_title_product_id</t></is></c><c t="inlineStr"><is><t>ps_product_name</t></is></c><c t="inlineStr"><is><t>et_title_variation_name</t></is></c><c t="inlineStr"><is><t>ps_sku_short</t></is></c><c t="inlineStr"><is><t>ps_price</t></is></c><c t="inlineStr"><is><t>ps_stock</t></is></c><c t="inlineStr"><is><t>ps_item_cover_image</t></is></c></row>
        <row r="2"><c><v>7001.0</v></c><c t="inlineStr"><is><t>Shopee Imported Bag</t></is></c><c t="inlineStr"><is><t>Den</t></is></c><c t="inlineStr"><is><t>SHP-BLK-01</t></is></c><c><v>199000.0</v></c><c><v>9</v></c><c t="inlineStr"><is><t>{img_url}</t></is></c></row>
        <row r="3"><c><v>7001.0</v></c><c t="inlineStr"><is><t>Shopee Imported Bag</t></is></c><c t="inlineStr"><is><t>Trang</t></is></c><c t="inlineStr"><is><t>SHP-WHT-01</t></is></c><c><v>209000.0</v></c><c><v>4</v></c><c t="inlineStr"><is><t>{img_url}</t></is></c></row>
    </sheetData></worksheet>"#
    );
    build_zip(&[
        ("xl/workbook.xml", wb),
        ("xl/_rels/workbook.xml.rels", rels),
        ("xl/worksheets/sheet1.xml", s1),
        ("xl/worksheets/sheet2.xml", s2.as_bytes()),
    ])
}

#[tokio::test]
async fn commerce_guards_xxe_currency_and_start_options_mismatch() {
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
    assert_eq!(init["commerce_enabled"], false);
    assert!(init["currency"]["code"].as_str().is_some());

    // 1. Commerce disabled -> 409 conflict
    let dis = post_csrf(
        &h.http,
        &format!(
            "{}/api/admin/operations/imports/woocommerce/preflight?target_locale=vi",
            h.origin
        ),
        &h.cookie,
        &h.csrf,
        &h.origin,
        "text/csv",
        "Name,Regular price\nTee,100000\n".into(),
    )
    .await;
    assert_eq!(dis.status(), StatusCode::CONFLICT);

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

    // 2. XLSX XXE -> 422; malformed XLSX -> 422
    let xxe_xlsx = build_zip(&[
        (
            "xl/workbook.xml",
            br#"<?xml version="1.0"?><!DOCTYPE workbook [<!ENTITY x "1">]><workbook/>"#,
        ),
        ("xl/_rels/workbook.xml.rels", b"<Relationships/>"),
    ]);
    assert_eq!(
        post_csrf(
            &h.http,
            &format!(
                "{}/api/admin/operations/imports/shopee/preflight?target_locale=vi",
                h.origin
            ),
            &h.cookie,
            &h.csrf,
            &h.origin,
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
            xxe_xlsx.into()
        )
        .await
        .status(),
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        post_csrf(
            &h.http,
            &format!(
                "{}/api/admin/operations/imports/shopee/preflight?target_locale=vi",
                h.origin
            ),
            &h.cookie,
            &h.csrf,
            &h.origin,
            "application/zip",
            build_zip(&[("junk.txt", b"hi")]).into()
        )
        .await
        .status(),
        StatusCode::UNPROCESSABLE_ENTITY
    );

    // 3. Stage WooCommerce CSV -> test 422 options mismatch & 409 currency changed
    let wc_csv =
        "ID,Type,SKU,Name,Published,Regular price,Stock\n10,simple,WC-1,Áo Woo,1,150000,5\n";
    let staged_resp = post_csrf(
        &h.http,
        &format!(
            "{}/api/admin/operations/imports/woocommerce/preflight?target_locale=vi",
            h.origin
        ),
        &h.cookie,
        &h.csrf,
        &h.origin,
        "text/csv",
        wc_csv.into(),
    )
    .await;
    assert_eq!(staged_resp.status(), StatusCode::CREATED);
    let staged: Value = staged_resp.json().await.unwrap();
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
    assert_eq!(post_json_csrf(&h.http, &format!("{}/api/admin/operations/imports/{jid}/start", h.origin), &h.cookie, &h.csrf, &h.origin, json!({ "expected_version": jver, "options": { "conflict_mode": "upsert" }, "commerce_options": { "conflict_mode": "upsert" } })).await.status(), StatusCode::UNPROCESSABLE_ENTITY);

    // Change live currency VND -> USD -> start returns 409 currency_changed
    let cfg_resp: Value = h
        .http
        .get(format!("{}/api/admin/commerce/settings", h.origin))
        .header(header::COOKIE, &h.cookie)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let mut settings = cfg_resp["settings"].clone();
    let sver = cfg_resp["version"].as_i64().unwrap();
    settings["currency"] = json!({ "code": "USD", "symbol": "$", "symbol_position": "before", "decimal_digits": 2, "thousand_sep": ",", "decimal_sep": "." });
    let put_cfg = h
        .http
        .put(format!("{}/api/admin/commerce/settings", h.origin))
        .header(header::COOKIE, &h.cookie)
        .header(header::ORIGIN, &h.origin)
        .header("x-csrf-token", &h.csrf)
        .header(header::IF_MATCH, format!("\"v{sver}\""))
        .json(&settings)
        .send()
        .await
        .unwrap();
    assert_eq!(put_cfg.status(), StatusCode::OK);
    assert_eq!(
        post_json_csrf(
            &h.http,
            &format!("{}/api/admin/operations/imports/{jid}/start", h.origin),
            &h.cookie,
            &h.csrf,
            &h.origin,
            json!({ "expected_version": jver, "commerce_options": { "conflict_mode": "upsert" } })
        )
        .await
        .status(),
        StatusCode::CONFLICT
    );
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
async fn live_binary_woo_shopee_import_shop_render_and_rollback() {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let raw_root = std::env::temp_dir().join(format!(
        "od-import-comm-live-{}-{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(&raw_root).unwrap();
    let root = std::fs::canonicalize(&raw_root).unwrap();
    let db_path = root.join("database").join("opendash.sqlite");
    std::fs::create_dir_all(root.join("database")).unwrap();

    let cdn_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let cdn_port = cdn_listener.local_addr().unwrap().port();
    let png = valid_minimal_png();
    std::thread::spawn(move || {
        for mut s in cdn_listener.incoming().flatten().take(12) {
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
    let srv = SubprocessServer { child, root };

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

    let list_json: Value = http
        .get(format!("{origin}/api/admin/operations/imports"))
        .header(header::COOKIE, &cookie)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(list_json["commerce_enabled"], true);
    let locale = list_json["default_locale"].as_str().unwrap().to_owned();

    let img_url = format!("http://127.0.0.1:{cdn_port}/media/p.png");
    let wc_csv = format!(
        "ID,Type,SKU,Name,Published,Short description,Description,Regular price,Sale price,Stock,Categories,Tags,Images,Parent,Position,Attribute 1 name,Attribute 1 value(s)\n\
         10,variable,WOO-TEE,Woo Imported Tee,1,Short Woo,<p>Desc Woo</p>,,, ,Clothing > Tees,summer,{img_url},,,Size,\"S, M\"\n\
         11,variation,WOO-TEE-S,Woo Tee S,1,,,200000,180000,7,,,,10,1,Size,S\n\
         12,variation,WOO-TEE-M,Woo Tee M,1,,,220000,,12,,,,10,2,Size,M\n"
    );
    let wc_pre = post_csrf(
        &http,
        &format!(
            "{origin}/api/admin/operations/imports/woocommerce/preflight?target_locale={locale}"
        ),
        &cookie,
        &csrf,
        &origin,
        "text/csv",
        wc_csv.into_bytes().into(),
    )
    .await;
    assert_eq!(wc_pre.status(), StatusCode::CREATED);
    let wc_staged: Value = wc_pre.json().await.unwrap();
    let wc_jid = wc_staged["id"].as_str().unwrap().to_owned();
    assert_eq!(wc_staged["commerce_preflight"]["counts"]["products"], 1);
    assert_eq!(wc_staged["commerce_preflight"]["counts"]["variants"], 2);

    assert_eq!(post_json_csrf(&http, &format!("{origin}/api/admin/operations/imports/{wc_jid}/start"), &cookie, &csrf, &origin, json!({ "expected_version": wc_staged["version"].as_i64().unwrap(), "commerce_options": { "conflict_mode": "upsert", "sideload_images": true, "update_inventory": true } })).await.status(), StatusCode::ACCEPTED);
    let wc_done = poll_terminal(&http, &origin, &cookie, &wc_jid).await;
    assert_eq!(wc_done["state"], "succeeded", "wc={wc_done}");

    // Verify /shop & /product/woo-imported-tee render cleanly
    let shop = http.get(format!("{origin}/shop")).send().await.unwrap();
    assert_eq!(shop.status(), StatusCode::OK);
    assert!(shop.text().await.unwrap().contains("Woo Imported Tee"));
    let p_page = http
        .get(format!("{origin}/product/woo-imported-tee"))
        .send()
        .await
        .unwrap();
    assert_eq!(p_page.status(), StatusCode::OK);
    let p_html = p_page.text().await.unwrap();
    assert!(p_html.contains("Woo Imported Tee") && p_html.contains("/uploads/"));

    // Re-import with update_inventory=false + swapped SKUs -> stock 7 & 12 preserved
    let wc_csv_re = "ID,Type,SKU,Name,Published,Regular price,Stock,Parent,Position,Attribute 1 name,Attribute 1 value(s)\n\
         10,variable,WOO-TEE,Woo Imported Tee,1,,,, ,Size,\"S, M\"\n\
         11,variation,WOO-TEE-M,Woo Tee S,1,195000,999,10,1,Size,S\n\
         12,variation,WOO-TEE-S,Woo Tee M,1,215000,999,10,2,Size,M\n";
    let wc_pre2 = post_csrf(
        &http,
        &format!(
            "{origin}/api/admin/operations/imports/woocommerce/preflight?target_locale={locale}"
        ),
        &cookie,
        &csrf,
        &origin,
        "text/csv",
        wc_csv_re.into(),
    )
    .await;
    assert_eq!(wc_pre2.status(), StatusCode::CREATED);
    let wc_s2: Value = wc_pre2.json().await.unwrap();
    let wc_j2 = wc_s2["id"].as_str().unwrap().to_owned();
    assert_eq!(post_json_csrf(&http, &format!("{origin}/api/admin/operations/imports/{wc_j2}/start"), &cookie, &csrf, &origin, json!({ "expected_version": wc_s2["version"].as_i64().unwrap(), "commerce_options": { "conflict_mode": "upsert", "sideload_images": false, "update_inventory": false } })).await.status(), StatusCode::ACCEPTED);
    let wc_d2 = poll_terminal(&http, &origin, &cookie, &wc_j2).await;
    assert_eq!(wc_d2["state"], "succeeded", "wc2={wc_d2}");

    let prods: Value = http
        .get(format!("{origin}/api/admin/commerce/products"))
        .header(header::COOKIE, &cookie)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let eid = prods["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["slug"] == "woo-imported-tee")
        .unwrap()["entry_id"]
        .as_i64()
        .unwrap();
    let comp: Value = http
        .get(format!("{origin}/api/admin/commerce/products/{eid}"))
        .header(header::COOKIE, &cookie)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let stocks: Vec<i64> = comp["variants"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["stock_qty"].as_i64().unwrap())
        .collect();
    assert_eq!(stocks, vec![7, 12]);

    // Import Shopee XLSX -> /product/shopee-imported-bag -> rollback both -> 404
    let shp_pre = post_csrf(
        &http,
        &format!("{origin}/api/admin/operations/imports/shopee/preflight?target_locale={locale}"),
        &cookie,
        &csrf,
        &origin,
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        make_shopee_xlsx(&img_url).into(),
    )
    .await;
    assert_eq!(shp_pre.status(), StatusCode::CREATED);
    let shp_staged: Value = shp_pre.json().await.unwrap();
    let shp_jid = shp_staged["id"].as_str().unwrap().to_owned();
    assert_eq!(post_json_csrf(&http, &format!("{origin}/api/admin/operations/imports/{shp_jid}/start"), &cookie, &csrf, &origin, json!({ "expected_version": shp_staged["version"].as_i64().unwrap(), "commerce_options": { "conflict_mode": "upsert", "sideload_images": true } })).await.status(), StatusCode::ACCEPTED);
    let shp_done = poll_terminal(&http, &origin, &cookie, &shp_jid).await;
    assert_eq!(shp_done["state"], "succeeded", "shp={shp_done}");
    assert_eq!(
        http.get(format!("{origin}/product/shopee-imported-bag"))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::OK
    );

    let rb_wc1 = post_json_csrf(
        &http,
        &format!("{origin}/api/admin/operations/imports/{wc_jid}/rollback"),
        &cookie,
        &csrf,
        &origin,
        json!({ "expected_version": wc_done["version"].as_i64().unwrap(), "confirm": true }),
    )
    .await;
    assert_eq!(rb_wc1.status(), StatusCode::OK);
    let rb_wc1_json: Value = rb_wc1.json().await.unwrap();
    assert_eq!(
        rb_wc1_json["rollback_summary"]["entries_skipped_protected"],
        1
    );
    assert!(
        rb_wc1_json["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["code"] == "rollback_entry_modified_by_later_job")
    );
    assert_eq!(
        http.get(format!("{origin}/product/woo-imported-tee"))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::OK
    );

    let solo_csv = "ID,Type,SKU,Name,Published,Regular price,Stock\n91,simple,SOLO-1,Woo Solo Cap,1,120000,4\n";
    let solo_pre = post_csrf(
        &http,
        &format!("{origin}/api/admin/operations/imports/woocommerce/preflight?target_locale={locale}&source_scope=solo"),
        &cookie,
        &csrf,
        &origin,
        "text/csv",
        solo_csv.into(),
    )
    .await;
    assert_eq!(solo_pre.status(), StatusCode::CREATED);
    let solo_s: Value = solo_pre.json().await.unwrap();
    let solo_jid = solo_s["id"].as_str().unwrap().to_owned();
    assert_eq!(
        post_json_csrf(
            &http,
            &format!("{origin}/api/admin/operations/imports/{solo_jid}/start"),
            &cookie,
            &csrf,
            &origin,
            json!({ "expected_version": solo_s["version"].as_i64().unwrap(), "commerce_options": { "conflict_mode": "upsert", "sideload_images": false } })
        )
        .await
        .status(),
        StatusCode::ACCEPTED
    );
    let solo_done = poll_terminal(&http, &origin, &cookie, &solo_jid).await;
    assert_eq!(solo_done["state"], "succeeded");
    assert_eq!(
        http.get(format!("{origin}/product/woo-solo-cap"))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::OK
    );
    assert_eq!(
        post_json_csrf(
            &http,
            &format!("{origin}/api/admin/operations/imports/{solo_jid}/rollback"),
            &cookie,
            &csrf,
            &origin,
            json!({ "expected_version": solo_done["version"].as_i64().unwrap(), "confirm": true })
        )
        .await
        .status(),
        StatusCode::OK
    );
    assert_eq!(
        http.get(format!("{origin}/product/woo-solo-cap"))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::NOT_FOUND
    );

    assert_eq!(
        post_json_csrf(
            &http,
            &format!("{origin}/api/admin/operations/imports/{shp_jid}/rollback"),
            &cookie,
            &csrf,
            &origin,
            json!({ "expected_version": shp_done["version"].as_i64().unwrap(), "confirm": true })
        )
        .await
        .status(),
        StatusCode::OK
    );
    assert_eq!(
        http.get(format!("{origin}/product/shopee-imported-bag"))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::NOT_FOUND
    );
    drop(srv);
}
