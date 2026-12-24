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

async fn setup_admin_session(http: &Client, origin: &str) -> (String, String) {
    let creds = json!({ "username": "admin", "password": "Password123!" });
    assert_eq!(
        http.post(format!("{origin}/auth/setup"))
            .header(header::ORIGIN, origin)
            .json(&creds)
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::CREATED
    );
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
    recovery: RecoveryState,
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
            "od-import-http-{label}-{}-{nanos}",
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
            catalog_registry: Arc::new(CatalogRegistry::new_empty()),
            recovery: recovery.clone(),
            runtime_config: RuntimeConfigV1::load(&paths).unwrap(),
            updates_service: Arc::new(opendash_engine::updates::UpdatesService::from_env(
                recovery.clone(),
            )),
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
            recovery,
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
    origin: String,
}

impl Drop for SubprocessServer {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn free_port() -> u16 {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    listener.local_addr().unwrap().port()
}

fn valid_minimal_png() -> Vec<u8> {
    let img = image::RgbaImage::from_pixel(4, 4, image::Rgba([25, 160, 90, 255]));
    let dyn_img = image::DynamicImage::ImageRgba8(img);
    let mut cursor = std::io::Cursor::new(Vec::new());
    dyn_img
        .write_to(&mut cursor, image::ImageFormat::Png)
        .unwrap();
    cursor.into_inner()
}

fn valid_wxr(site_url: &str, image_url: &str) -> Vec<u8> {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0"
  xmlns:excerpt="http://wordpress.org/export/1.2/excerpt/"
  xmlns:content="http://purl.org/rss/1.0/modules/content/"
  xmlns:wp="http://wordpress.org/export/1.2/">
  <channel>
    <title>Legacy WP</title>
    <wp:base_site_url>{site_url}</wp:base_site_url>
    <wp:category><wp:term_id>1</wp:term_id><wp:category_nicename>tin-tuc</wp:category_nicename><wp:cat_name><![CDATA[Tin Tức]]></wp:cat_name></wp:category>
    <item>
      <wp:post_id>10</wp:post_id>
      <wp:post_type>attachment</wp:post_type>
      <title>Banner</title>
      <wp:attachment_url>{image_url}</wp:attachment_url>
    </item>
    <item>
      <wp:post_id>20</wp:post_id>
      <wp:post_type>post</wp:post_type>
      <wp:status>publish</wp:status>
      <title>Migrated Post</title>
      <link>{site_url}/2024/11/migrated-post/</link>
      <wp:post_name>migrated-post</wp:post_name>
      <content:encoded><![CDATA[<p>Imported post body</p><img src="{image_url}" alt="Hero" />]]></content:encoded>
      <category domain="category" nicename="tin-tuc"><![CDATA[Tin Tức]]></category>
      <wp:postmeta><wp:meta_key>_yoast_wpseo_title</wp:meta_key><wp:meta_value>Migrated SEO Title</wp:meta_value></wp:postmeta>
    </item>
    <item>
      <wp:post_id>30</wp:post_id>
      <wp:post_type>page</wp:post_type>
      <wp:status>publish</wp:status>
      <title>Contact Us</title>
      <link>{site_url}/company/contact-us/</link>
      <wp:post_name>contact-us</wp:post_name>
      <content:encoded><![CDATA[<p>Reach out here</p>]]></content:encoded>
    </item>
  </channel>
</rss>"#
    )
    .into_bytes()
}

#[tokio::test]
async fn data_import_guards_streaming_limit_and_dtd_rejection() {
    let h = InProcessHarness::start("guards").await;

    // 1. Unauthenticated -> 401
    let unauth = h
        .http
        .get(format!("{}/api/admin/operations/imports", h.origin))
        .send()
        .await
        .unwrap();
    assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);

    // 2. Missing CSRF -> 403
    let no_csrf = h
        .http
        .post(format!(
            "{}/api/admin/operations/imports/wxr/preflight?target_locale=vi",
            h.origin
        ))
        .header(header::COOKIE, &h.cookie)
        .header(header::ORIGIN, &h.origin)
        .header(header::CONTENT_TYPE, "application/xml")
        .body("<rss/>")
        .send()
        .await
        .unwrap();
    assert_eq!(no_csrf.status(), StatusCode::FORBIDDEN);

    // 3. Bearer Admin PAT -> 403
    let tok_resp = h
        .http
        .post(format!("{}/api/admin/tokens", h.origin))
        .header(header::COOKIE, &h.cookie)
        .header(header::ORIGIN, &h.origin)
        .header("x-csrf-token", &h.csrf)
        .json(&json!({ "name": "pat-import-test", "preset": "admin" }))
        .send()
        .await
        .unwrap();
    assert_eq!(tok_resp.status(), StatusCode::CREATED);
    let pat = tok_resp.json::<Value>().await.unwrap()["token"]
        .as_str()
        .unwrap()
        .to_owned();

    let bearer_get = h
        .http
        .get(format!("{}/api/admin/operations/imports", h.origin))
        .bearer_auth(&pat)
        .send()
        .await
        .unwrap();
    assert_eq!(bearer_get.status(), StatusCode::FORBIDDEN);

    let bearer_post = h
        .http
        .post(format!(
            "{}/api/admin/operations/imports/wxr/preflight?target_locale=vi",
            h.origin
        ))
        .bearer_auth(&pat)
        .header(header::CONTENT_TYPE, "application/xml")
        .body("<rss/>")
        .send()
        .await
        .unwrap();
    assert_eq!(bearer_post.status(), StatusCode::FORBIDDEN);

    // 4. Unsupported Content-Type -> 415
    let pre_url = format!(
        "{}/api/admin/operations/imports/wxr/preflight?target_locale=vi",
        h.origin
    );
    let bad_ct = post_csrf(
        &h.http,
        &pre_url,
        &h.cookie,
        &h.csrf,
        &h.origin,
        "text/plain",
        "<rss/>".into(),
    )
    .await;
    assert_eq!(bad_ct.status(), StatusCode::UNSUPPORTED_MEDIA_TYPE);

    // 5. DTD / ENTITY rejection -> 422
    let dtd_xml =
        b"<?xml version=\"1.0\"?><!DOCTYPE rss [<!ENTITY x SYSTEM \"file:///etc/passwd\">]><rss/>";
    let dtd_resp = post_csrf(
        &h.http,
        &pre_url,
        &h.cookie,
        &h.csrf,
        &h.origin,
        "application/xml",
        dtd_xml.to_vec().into(),
    )
    .await;
    assert_eq!(dtd_resp.status(), StatusCode::UNPROCESSABLE_ENTITY);

    // 6. Streaming > 64 MiB without Content-Length -> 413
    let chunk = bytes::Bytes::from(vec![b'a'; 1024 * 1024]);
    let stream =
        futures_util::stream::iter((0..65).map(move |_| Ok::<_, std::io::Error>(chunk.clone())));
    let too_big = post_csrf(
        &h.http,
        &pre_url,
        &h.cookie,
        &h.csrf,
        &h.origin,
        "application/xml",
        reqwest::Body::wrap_stream(stream),
    )
    .await;
    assert_eq!(too_big.status(), StatusCode::PAYLOAD_TOO_LARGE);

    // 7. Safe Mode -> 503 BEFORE parsing XML
    h.recovery.set_safe_mode(true);
    let safe_resp = post_csrf(
        &h.http,
        &pre_url,
        &h.cookie,
        &h.csrf,
        &h.origin,
        "application/xml",
        dtd_xml.to_vec().into(),
    )
    .await;
    assert_eq!(safe_resp.status(), StatusCode::SERVICE_UNAVAILABLE);
}

#[tokio::test]
async fn live_binary_wxr_import_public_render_redirects_and_rollback() {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let raw_root =
        std::env::temp_dir().join(format!("od-import-live-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(&raw_root).unwrap();
    let root = std::fs::canonicalize(&raw_root).unwrap();
    let db_path = root.join("database").join("opendash.sqlite");
    std::fs::create_dir_all(root.join("database")).unwrap();

    // Start local WP media mock HTTP server.
    let wp_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let wp_port = wp_listener.local_addr().unwrap().port();
    let png = valid_minimal_png();
    std::thread::spawn(move || {
        for mut s in wp_listener.incoming().flatten().take(4) {
            let mut req_buf = [0u8; 512];
            let _ = s.read(&mut req_buf);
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
    let srv = SubprocessServer {
        child,
        root,
        origin: origin.clone(),
    };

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
    assert!(ready, "live opendash server did not become ready");

    let (cookie, csrf) = setup_admin_session(&http, &origin).await;

    let list_init = http
        .get(format!("{origin}/api/admin/operations/imports"))
        .header(header::COOKIE, &cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(list_init.status(), StatusCode::OK);
    let list_json: Value = list_init.json().await.unwrap();
    let default_locale = list_json["default_locale"].as_str().unwrap().to_owned();

    let wxr_bytes = valid_wxr(
        &format!("http://127.0.0.1:{wp_port}"),
        &format!("http://127.0.0.1:{wp_port}/wp-content/uploads/banner.png"),
    );

    // Stage WXR job
    let preflight_resp = http
        .post(format!(
            "{origin}/api/admin/operations/imports/wxr/preflight?target_locale={default_locale}"
        ))
        .header(header::COOKIE, &cookie)
        .header(header::ORIGIN, &origin)
        .header("x-csrf-token", &csrf)
        .header(header::CONTENT_TYPE, "application/xml")
        .header("x-file-name", "wordpress-export.xml")
        .body(wxr_bytes)
        .send()
        .await
        .unwrap();
    assert_eq!(preflight_resp.status(), StatusCode::CREATED);
    let staged: Value = preflight_resp.json().await.unwrap();
    let job_id = staged["id"].as_str().unwrap().to_owned();
    assert_eq!(staged["state"], "staged");
    assert_eq!(staged["preflight"]["counts"]["posts"], 1);
    assert_eq!(staged["preflight"]["counts"]["pages"], 1);

    // Start job
    let start_body = serde_json::to_vec(&json!({
        "expected_version": staged["version"].as_i64().unwrap(),
        "options": { "conflict_mode": "upsert", "sideload_media": true, "generate_redirects": true }
    }))
    .unwrap();
    let start_resp = post_csrf(
        &http,
        &format!("{origin}/api/admin/operations/imports/{job_id}/start"),
        &cookie,
        &csrf,
        &origin,
        "application/json",
        start_body.into(),
    )
    .await;
    assert_eq!(start_resp.status(), StatusCode::ACCEPTED);

    // Poll until terminal
    let mut final_detail = Value::Null;
    for _ in 0..80 {
        tokio::time::sleep(Duration::from_millis(100)).await;
        let poll = http
            .get(format!("{origin}/api/admin/operations/imports/{job_id}"))
            .header(header::COOKIE, &cookie)
            .send()
            .await
            .unwrap()
            .json::<Value>()
            .await
            .unwrap();
        if matches!(poll["state"].as_str(), Some("succeeded" | "failed")) {
            final_detail = poll;
            break;
        }
    }
    assert_eq!(final_detail["state"], "succeeded", "detail={final_detail}");
    assert_eq!(final_detail["summary"]["entries_created"], 2);
    assert_eq!(final_detail["summary"]["media_downloaded"], 1);
    assert!(
        final_detail["summary"]["redirects_created"]
            .as_u64()
            .unwrap()
            >= 1
    );

    // Verify 301 redirect and public HTML rendering
    let redir_page = http
        .get(format!("{origin}/company/contact-us"))
        .send()
        .await
        .unwrap();
    assert_eq!(redir_page.status(), StatusCode::MOVED_PERMANENTLY);

    let contact_page = http
        .get(format!("{origin}/contact-us"))
        .send()
        .await
        .unwrap();
    assert_eq!(contact_page.status(), StatusCode::OK);
    assert!(
        contact_page
            .text()
            .await
            .unwrap()
            .contains("Reach out here")
    );

    // Verify post renders public responsive /uploads/ media + Yoast SEO title
    let public_post = http
        .get(format!("{origin}/migrated-post"))
        .send()
        .await
        .unwrap();
    assert_eq!(public_post.status(), StatusCode::OK);
    let post_html = public_post.text().await.unwrap();
    assert!(post_html.contains("Migrated SEO Title"));
    assert!(post_html.contains("/uploads/"));

    // Rollback and confirm clean removal (404, zero tombstones)
    let rb_body = serde_json::to_vec(&json!({
        "expected_version": final_detail["version"].as_i64().unwrap(),
        "confirm": true
    }))
    .unwrap();
    let rb_resp = post_csrf(
        &http,
        &format!("{origin}/api/admin/operations/imports/{job_id}/rollback"),
        &cookie,
        &csrf,
        &origin,
        "application/json",
        rb_body.into(),
    )
    .await;
    assert_eq!(rb_resp.status(), StatusCode::OK);
    let rb_json: Value = rb_resp.json().await.unwrap();
    assert_eq!(rb_json["state"], "rolled_back");

    let post_after = http
        .get(format!("{origin}/migrated-post"))
        .send()
        .await
        .unwrap();
    assert_eq!(post_after.status(), StatusCode::NOT_FOUND);
    let redir_after = http
        .get(format!("{origin}/company/contact-us"))
        .send()
        .await
        .unwrap();
    assert_eq!(redir_after.status(), StatusCode::NOT_FOUND);
    drop(srv);
}
