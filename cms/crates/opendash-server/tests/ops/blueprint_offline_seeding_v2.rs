use std::{
    fs,
    net::TcpListener,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use opendash_core::blueprint::{BlueprintApplyMode, SiteBlueprintV1};
use opendash_engine::storage::{
    blueprint::{BlueprintApplyError, apply_blueprint},
    init_db_with_template_option,
    storage_layout::initialize_new_layout_with_bootstrap,
};
use reqwest::{Client, StatusCode, header};
use serde_json::{Value, json};

static SEQ: AtomicU64 = AtomicU64::new(0);

fn opendash_bin() -> &'static str {
    env!("CARGO_BIN_EXE_opendash")
}

fn free_port() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.local_addr().unwrap().port()
}

fn temp_dir(label: &str) -> PathBuf {
    let id = SEQ.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "opendash-bp-v2-{label}-{}-{id}-{nanos}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

struct ServerGuard {
    child: Child,
    root: PathBuf,
    origin: String,
}

impl Drop for ServerGuard {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = fs::remove_dir_all(&self.root);
    }
}

pub(super) fn install_wave1_theme(themes_dir: &Path) {
    let theme_dir = themes_dir.join("wave1-demo");
    fs::create_dir_all(theme_dir.join("template-part")).unwrap();
    fs::write(
        theme_dir.join("theme.json"),
        serde_json::to_string_pretty(&json!({
            "manifest_version": 1,
            "theme_id": "wave1-demo",
            "name": "Wave1 Demo",
            "version": "1.0.0",
            "menus": ["primary", "footer"],
            "design_tokens": { "colors": { "primary": "#1f2937" } },
            "templates": [
                { "kind": "index", "file": "index.html" },
                { "kind": "page", "file": "page.html" },
                { "kind": "single", "file": "single.html" },
                { "kind": "archive", "file": "archive.html" },
                { "kind": "taxonomy", "file": "taxonomy.html" },
                { "kind": "search", "file": "search.html" }
            ],
            "parts": {
                "header": "template-part/header.html",
                "footer": "template-part/footer.html"
            },
            "part_formats": {
                "header": "blocks",
                "footer": "blocks"
            }
        }))
        .unwrap(),
    )
    .unwrap();
    let header = r#"<!-- od:core/section {"id":"hdr","props":{"tag":"header"}} --><!-- od:core/row {"id":"hdr-row","props":{"columns":2}} --><!-- od:core/column {"id":"hdr-c1","props":{"span":6}} --><!-- od:core/site-brand {"id":"hdr-brand"} /--><!-- /od:core/column --><!-- od:core/column {"id":"hdr-c2","props":{"span":6}} --><!-- od:core/menu {"id":"hdr-menu","props":{"source_mode":"slot","slot_key":"primary","max_depth":2}} /--><!-- /od:core/column --><!-- /od:core/row --><!-- /od:core/section -->"#;
    let footer = r#"<!-- od:core/section {"id":"ftr","props":{"tag":"footer"}} --><!-- od:core/row {"id":"ftr-row","props":{"columns":1}} --><!-- od:core/column {"id":"ftr-c1","props":{"span":12}} --><!-- od:core/menu {"id":"ftr-menu","props":{"source_mode":"slot","slot_key":"footer","max_depth":2}} /--><!-- /od:core/column --><!-- /od:core/row --><!-- /od:core/section -->"#;
    fs::write(theme_dir.join("template-part/header.html"), header).unwrap();
    fs::write(theme_dir.join("template-part/footer.html"), footer).unwrap();

    let shell = |body: &str| {
        format!(
            "<!doctype html><html lang=\"{{{{ locale.language_tag }}}}\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">{{{{ od_head() }}}}</head><body>{{{{ od_part(\"header\") }}}}<main>{body}</main>{{{{ od_part(\"footer\") }}}}{{{{ od_footer() }}}}</body></html>"
        )
    };
    fs::write(
        theme_dir.join("index.html"),
        shell("<h1>{{ site.title }}</h1><!-- od:layout {\"key\":\"main\"} --><!-- /od:layout -->"),
    )
    .unwrap();
    fs::write(
        theme_dir.join("page.html"),
        shell("<h1>{{ entry.title }}</h1><!-- od:layout {\"key\":\"main\"} --><!-- od:core/section {\"id\":\"pg-s\"} --><!-- od:core/row {\"id\":\"pg-r\"} --><!-- od:core/column {\"id\":\"pg-c\"} --><!-- od:core/entry-content {\"id\":\"pg-ec\",\"props\":{\"prose_style\":\"none\"}} /--><!-- /od:core/column --><!-- /od:core/row --><!-- /od:core/section --><!-- /od:layout -->"),
    )
    .unwrap();
    fs::write(
        theme_dir.join("single.html"),
        shell("<h1>{{ entry.title }}</h1><p class=\"raw-excerpt\">{{ entry.excerpt }}</p><p class=\"field-excerpt\">{{ entry.fields.excerpt }}</p><!-- od:layout {\"key\":\"main\"} --><!-- od:core/section {\"id\":\"sg-s\"} --><!-- od:core/row {\"id\":\"sg-r\"} --><!-- od:core/column {\"id\":\"sg-c\"} --><!-- od:core/entry-content {\"id\":\"sg-ec\",\"props\":{\"prose_style\":\"none\"}} /--><!-- /od:core/column --><!-- /od:core/row --><!-- /od:core/section --><!-- /od:layout -->"),
    )
    .unwrap();
    fs::write(
        theme_dir.join("archive.html"),
        shell("<h1>Archive</h1><!-- od:layout {\"key\":\"main\"} --><!-- od:core/section {\"id\":\"ar-s\"} --><!-- od:core/row {\"id\":\"ar-r\"} --><!-- od:core/column {\"id\":\"ar-c\"} --><!-- od:core/archive-loop {\"id\":\"arch\"} --><!-- od:core/loop-item {\"id\":\"arch-item\"} --><!-- od:core/entry-title {\"id\":\"arch-t\",\"props\":{\"link_to_entry\":true}} /--><!-- /od:core/loop-item --><!-- /od:core/archive-loop --><!-- /od:core/column --><!-- /od:core/row --><!-- /od:core/section --><!-- /od:layout -->"),
    )
    .unwrap();
    fs::write(
        theme_dir.join("taxonomy.html"),
        shell("<h1>{{ term.name }}</h1><!-- od:layout {\"key\":\"main\"} --><!-- /od:layout -->"),
    )
    .unwrap();
    fs::write(
        theme_dir.join("search.html"),
        shell("<h1>Search</h1><!-- od:layout {\"key\":\"main\"} --><!-- od:core/section {\"id\":\"sr-s\"} --><!-- od:core/row {\"id\":\"sr-r\"} --><!-- od:core/column {\"id\":\"sr-c\"} --><!-- od:core/search-form {\"id\":\"search-form\"} /--><!-- od:core/search-results {\"id\":\"search-results\",\"props\":{\"show_excerpt\":true}} /--><!-- /od:core/column --><!-- /od:core/row --><!-- /od:core/section --><!-- /od:layout -->"),
    )
    .unwrap();
}

async fn spawn_server(root: &Path, port: u16) -> ServerGuard {
    let origin = format!("http://127.0.0.1:{port}");
    let child = Command::new(opendash_bin())
        .args(["serve", "--site"])
        .arg(root)
        .args(["--port", &port.to_string()])
        .env_remove("OPENDASH_SITE_ROOT")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let client = Client::new();
    let mut ready = false;
    for _ in 0..400 {
        if let Ok(r) = client.get(format!("{origin}/api/health")).send().await
            && r.status().is_success()
        {
            ready = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(ready, "server failed to become ready on {origin}");
    ServerGuard {
        child,
        root: root.to_path_buf(),
        origin,
    }
}

#[tokio::test]
async fn offline_blueprint_cli_syncs_permalinks_fts5_locale_multi_menus_and_post_excerpt() {
    let root = temp_dir("offline-cli");
    let port = free_port();
    let init_out = Command::new(opendash_bin())
        .args(["init"])
        .arg(&root)
        .args([
            "--port",
            &port.to_string(),
            "--lang",
            "en",
            "--title",
            "Init Clinic",
        ])
        .output()
        .unwrap();
    assert!(
        init_out.status.success(),
        "{}",
        String::from_utf8_lossy(&init_out.stderr)
    );
    install_wave1_theme(&root.join("themes"));

    let long_excerpt = "Breathable lime render protects brick walls through tropical monsoons while timber louvers temper afternoon glare across every clinical bay. ".repeat(2);
    assert!(long_excerpt.chars().count() > 260);
    let bp_path = root.join("blueprint.json");
    fs::write(
        &bp_path,
        serde_json::to_vec_pretty(&json!({
            "blueprint_version": 1,
            "site": {
                "title": "Aura Dental Studio",
                "tagline": "Calm Evidence Dentistry",
                "timezone": "UTC",
                "content_language": "en",
                "cms_locale": "en"
            },
            "theme": { "activate": "folder:wave1-demo" },
            "taxonomies": [
                { "key": "service_cat", "label": "Service Categories", "hierarchical": true, "public": true }
            ],
            "content_types": [
                { "key": "service", "label": "Services", "singular_label": "Service", "public": true, "has_archive": true }
            ],
            "terms": [
                { "taxonomy": "service_cat", "slug": "implants", "name": "Dental Implants" }
            ],
            "entries": [
                { "content_type": "page", "slug": "home", "title": "Home", "status": "published" },
                { "content_type": "page", "slug": "locations", "title": "Clinic Locations", "status": "published" },
                {
                    "content_type": "service",
                    "slug": "titanium-implant",
                    "title": "Titanium Implant",
                    "status": "published",
                    "terms": [{ "taxonomy": "service_cat", "slug": "implants" }],
                    "fields": { "body": "Biocompatible titanium fixture protocol." }
                },
                {
                    "content_type": "post",
                    "slug": "calm-care-notes",
                    "title": "Calm Care Notes",
                    "status": "published",
                    "excerpt": long_excerpt,
                    "fields": { "body": "Full post body distinct from explicit excerpt." }
                }
            ],
            "menus": [
                {
                    "key": "primary",
                    "title": "Primary Navigation",
                    "slot": "primary",
                    "items": [
                        { "label": "Locations", "url": "/locations" },
                        {
                            "label": "Implants Term",
                            "taxonomy": "service_cat",
                            "term_slug": "implants",
                            "children": [
                                { "label": "Book Form", "url": "/locations#appointment-form" }
                            ]
                        },
                        { "label": "Find Titanium", "url": "/?s=titanium" }
                    ]
                },
                {
                    "key": "footer-nav",
                    "title": "Footer Navigation",
                    "slot": "footer",
                    "items": [
                        { "label": "Visit Us", "entry_slug": "locations", "content_type": "page" },
                        { "label": "Docs", "url": "https://example.com/privacy" }
                    ]
                }
            ],
            "reading": { "home_page_slug": "home" }
        }))
        .unwrap(),
    )
    .unwrap();

    let apply_out = Command::new(opendash_bin())
        .args(["--site"])
        .arg(&root)
        .args(["blueprint", "apply"])
        .arg(&bp_path)
        .env_remove("OPENDASH_SITE_ROOT")
        .output()
        .unwrap();
    assert!(
        apply_out.status.success(),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&apply_out.stdout),
        String::from_utf8_lossy(&apply_out.stderr)
    );
    let report: Value = serde_json::from_slice(&apply_out.stdout).unwrap();
    assert_eq!(report["counts"]["menus"], json!(2));

    let srv = spawn_server(&root, port).await;
    let client = Client::new();
    for path in [
        "/",
        "/locations",
        "/service",
        "/service/titanium-implant",
        "/service_cat/implants",
        "/calm-care-notes",
        "/?s=titanium",
    ] {
        let resp = client
            .get(format!("{}{}", srv.origin, path))
            .send()
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK, "failed route {path}");
    }

    let home_html = client
        .get(format!("{}/", srv.origin))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(home_html.contains("Aura Dental Studio"));
    assert!(!home_html.contains(">OpenDash<"));
    assert!(home_html.contains("lang=\"en\""));
    assert!(home_html.contains("href=\"/locations\""));
    assert!(home_html.contains("href=\"/service_cat/implants\""));
    assert!(home_html.contains("href=\"/?s=titanium\""));
    assert!(home_html.contains("href=\"https://example.com/privacy\""));
    assert!(home_html.contains("target=\"_blank\""));
    assert!(!home_html.contains("href=\"/locations\" class=\"text-sm font-semibold"));
    assert!(!home_html.contains("href=\"/?s=titanium\" class=\"text-sm font-semibold"));

    let loc_html = client
        .get(format!("{}/locations", srv.origin))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(loc_html.contains("href=\"/locations\" class=\"text-sm font-semibold"));

    let post_html = client
        .get(format!("{}/calm-care-notes", srv.origin))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(post_html.contains(long_excerpt.trim()));
    assert!(!post_html.contains("monsoons while timber louvers..."));

    let search_html = client
        .get(format!("{}/?s=titanium", srv.origin))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(search_html.contains("Titanium Implant"));
}

#[tokio::test]
async fn single_locale_switch_cascades_seo_profiles_guards_rollback_and_refreshes_ui_locale() {
    let dir = temp_dir("seo-cascade-rollback");
    install_wave1_theme(&dir.join("themes"));
    let db = init_db_with_template_option(&dir.join("database/opendash.sqlite"), false)
        .await
        .unwrap();
    initialize_new_layout_with_bootstrap(&db, None, None)
        .await
        .unwrap();
    opendash_engine::storage::theme::ensure_default_starter_theme(&db, &dir.join("themes"))
        .await
        .unwrap();

    sqlx::query(
        "INSERT INTO seo_profiles (scope_kind, scope_key, locale, title_template)
         VALUES ('site', 'site', 'vi', '{{ site.title }}')",
    )
    .execute(&db)
    .await
    .unwrap();

    // Failing preflight (invalid timezone) with theme.activate must NOT leave wave1-demo active.
    let bad_bp: SiteBlueprintV1 = serde_json::from_value(json!({
        "blueprint_version": 1,
        "site": { "timezone": "Not/A_Zone", "content_language": "en" },
        "theme": { "activate": "folder:wave1-demo" }
    }))
    .unwrap();
    let bad_err = apply_blueprint(
        &db,
        &dir.join("themes"),
        &bad_bp,
        BlueprintApplyMode::Upsert,
        false,
    )
    .await
    .unwrap_err();
    assert!(matches!(bad_err, BlueprintApplyError::Validation(_)));
    let active_after_bad: Option<String> = sqlx::query_scalar::<_, Option<String>>(
        "SELECT theme_id FROM runtime_theme_selection WHERE id = 1",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert_ne!(active_after_bad.as_deref(), Some("wave1-demo"));

    // Valid switch vi -> en cascades seo_profiles without FK failure and updates general_settings_locales.
    let good_bp: SiteBlueprintV1 = serde_json::from_value(json!({
        "blueprint_version": 1,
        "site": {
            "title": "Cascaded Studio",
            "tagline": "Clean En",
            "timezone": "UTC",
            "content_language": "en",
            "cms_locale": "en"
        },
        "theme": { "activate": "folder:wave1-demo" },
        "entries": [{ "content_type": "page", "slug": "home", "title": "Home", "status": "published" }],
        "reading": { "home_page_slug": "home" }
    }))
    .unwrap();
    apply_blueprint(
        &db,
        &dir.join("themes"),
        &good_bp,
        BlueprintApplyMode::Upsert,
        false,
    )
    .await
    .unwrap();
    let seo_locale: String =
        sqlx::query_scalar("SELECT locale FROM seo_profiles WHERE scope_kind = 'site' LIMIT 1")
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!(seo_locale, "en");
    let gs_title: String = sqlx::query_scalar(
        "SELECT site_title FROM site_general_settings_locales WHERE locale = 'en'",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(gs_title, "Cascaded Studio");

    // Enabling multilingual blocks single-locale content_language switch with Conflict (409).
    sqlx::query("UPDATE site_locales_state SET multilingual_enabled = 1 WHERE id = 1")
        .execute(&db)
        .await
        .unwrap();
    let switch_bp: SiteBlueprintV1 = serde_json::from_value(json!({
        "blueprint_version": 1,
        "site": { "content_language": "fr" }
    }))
    .unwrap();
    let multi_err = apply_blueprint(
        &db,
        &dir.join("themes"),
        &switch_bp,
        BlueprintApplyMode::Upsert,
        true,
    )
    .await
    .unwrap_err();
    assert!(matches!(multi_err, BlueprintApplyError::Conflict(_)));
    db.close().await;
    let _ = fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn admin_http_blueprint_apply_updates_app_state_ui_locale() {
    let root = temp_dir("http-ui-locale");
    let port = free_port();
    assert!(
        Command::new(opendash_bin())
            .args(["init"])
            .arg(&root)
            .args(["--port", &port.to_string()])
            .output()
            .unwrap()
            .status
            .success()
    );
    install_wave1_theme(&root.join("themes"));
    let srv = spawn_server(&root, port).await;
    let client = Client::new();

    assert_eq!(
        client
            .post(format!("{}/auth/setup", srv.origin))
            .header(header::ORIGIN, &srv.origin)
            .json(&json!({ "username": "admin", "password": "Password123!" }))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::CREATED
    );
    let login = client
        .post(format!("{}/auth/login", srv.origin))
        .header(header::ORIGIN, &srv.origin)
        .json(&json!({ "username": "admin", "password": "Password123!" }))
        .send()
        .await
        .unwrap();
    let cookie = login
        .headers()
        .get(header::SET_COOKIE)
        .unwrap()
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string();
    let csrf = login.json::<Value>().await.unwrap()["csrf_token"]
        .as_str()
        .unwrap()
        .to_string();

    let apply_resp = client
        .post(format!("{}/api/admin/blueprint/apply", srv.origin))
        .header(header::COOKIE, &cookie)
        .header(header::ORIGIN, &srv.origin)
        .header("x-csrf-token", &csrf)
        .json(&json!({
            "blueprint_version": 1,
            "site": {
                "title": "HTTP Applied Site",
                "content_language": "en",
                "cms_locale": "en"
            },
            "theme": { "activate": "folder:wave1-demo" }
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(apply_resp.status(), StatusCode::OK);

    let boot: Value = client
        .get(format!("{}/api/i18n/admin", srv.origin))
        .header(header::COOKIE, &cookie)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(boot["configured_locale"], json!("en"));
    assert_eq!(boot["effective_locale"], json!("en"));
}
