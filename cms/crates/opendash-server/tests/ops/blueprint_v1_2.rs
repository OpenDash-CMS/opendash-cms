use std::{
    net::SocketAddr,
    path::PathBuf,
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
    storage::{self, operations::OperationKind},
};
use opendash_server::app::build_router_with_themes_root;
use reqwest::{Client, Response, StatusCode, header};
use serde_json::{Value, json};
use sqlx::SqlitePool;

struct BlueprintSite {
    root: PathBuf,
    db: SqlitePool,
    coordinator: Arc<SiteCoordinator>,
    origin: String,
    http: Client,
    cookie: String,
    csrf: String,
    server: tokio::task::JoinHandle<()>,
}

impl Drop for BlueprintSite {
    fn drop(&mut self) {
        self.server.abort();
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

impl BlueprintSite {
    async fn start(label: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let raw_root =
            std::env::temp_dir().join(format!("od-bp-v12-{label}-{}-{nanos}", std::process::id()));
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
        storage::theme::ensure_default_starter_theme(&db, &paths.themes_dir())
            .await
            .unwrap();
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
            coordinator: coordinator.clone(),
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
        let http = Client::new();
        let creds = json!({ "username": "admin", "password": "Password123!" });
        assert_eq!(
            http.post(format!("{origin}/auth/setup"))
                .header(header::ORIGIN, &origin)
                .json(&creds)
                .send()
                .await
                .unwrap()
                .status(),
            StatusCode::CREATED
        );
        let login = http
            .post(format!("{origin}/auth/login"))
            .header(header::ORIGIN, &origin)
            .json(&creds)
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
        let csrf = login.json::<Value>().await.unwrap()["csrf_token"]
            .as_str()
            .unwrap()
            .to_owned();
        Self {
            root,
            db,
            coordinator,
            origin,
            http,
            cookie,
            csrf,
            server,
        }
    }

    async fn admin_post(&self, path: &str, body: &Value) -> Response {
        self.http
            .post(format!("{}{path}", self.origin))
            .header(header::COOKIE, &self.cookie)
            .header(header::ORIGIN, &self.origin)
            .header("x-csrf-token", &self.csrf)
            .json(body)
            .send()
            .await
            .unwrap()
    }

    async fn v1_post(&self, path: &str, tok: &str, body: &Value) -> Response {
        self.http
            .post(format!("{}{path}", self.origin))
            .bearer_auth(tok)
            .json(body)
            .send()
            .await
            .unwrap()
    }

    async fn mcp_bp(&self, tok: &str, id: u64, dry_run: bool, bp: &Value) -> Value {
        let resp = self
            .http
            .post(format!("{}/mcp", self.origin))
            .bearer_auth(tok)
            .json(&json!({
                "jsonrpc": "2.0",
                "id": id,
                "method": "tools/call",
                "params": { "name": "blueprint_apply", "arguments": { "dry_run": dry_run, "blueprint": bp } }
            }))
            .send()
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        resp.json().await.unwrap()
    }

    async fn create_token(&self, name: &str, preset: &str) -> String {
        let resp = self
            .admin_post(
                "/api/admin/tokens",
                &json!({ "name": name, "preset": preset }),
            )
            .await;
        assert_eq!(resp.status(), StatusCode::CREATED);
        resp.json::<Value>().await.unwrap()["token"]
            .as_str()
            .unwrap()
            .to_owned()
    }
}

fn tiny_png_b64() -> String {
    tiny_png_rgba_b64(24, 144, 255)
}

fn tiny_png_rgba_b64(r: u8, g: u8, b: u8) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut png = Vec::new();
    let img = image::RgbaImage::from_pixel(2, 2, image::Rgba([r, g, b, 255]));
    image::DynamicImage::ImageRgba8(img)
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();
    let mut out = String::with_capacity(png.len().div_ceil(3) * 4);
    for c in png.chunks(3) {
        let n = ((c[0] as u32) << 16)
            | ((*c.get(1).unwrap_or(&0) as u32) << 8)
            | (*c.get(2).unwrap_or(&0) as u32);
        out.push(TABLE[((n >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((n >> 12) & 0x3f) as usize] as char);
        out.push(if c.len() > 1 {
            TABLE[((n >> 6) & 0x3f) as usize] as char
        } else {
            '='
        });
        out.push(if c.len() > 2 {
            TABLE[(n & 0x3f) as usize] as char
        } else {
            '='
        });
    }
    out
}

#[tokio::test]
async fn blueprint_v1_2_permalinks_scope_create_only_and_starter_rejection() {
    let site = BlueprintSite::start("permalinks").await;
    let fs_tok = site.create_token("fs", "full_stack_developer").await;
    let td_tok = site.create_token("td", "theme_developer").await;

    let starter_bad = site
        .v1_post(
            "/api/v1/themes/opendash-starter/starter",
            &fs_tok,
            &json!({
                "blueprint": {
                    "blueprint_version": 1,
                    "permalinks": { "post_structure": "/starter/%postname%" },
                    "entries": [{ "content_type": "page", "slug": "st-p", "title": "Starter" }]
                }
            }),
        )
        .await;
    assert_eq!(starter_bad.status(), StatusCode::UNPROCESSABLE_ENTITY);

    let v12_perm = json!({
        "blueprint_version": 1,
        "schema_version": "1.2",
        "content_types": [{ "key": "guide", "label": "Guides", "singular_label": "Guide", "public": true, "has_archive": true }],
        "taxonomies": [{ "key": "topic", "label": "Topics", "hierarchical": true, "public": true }],
        "permalinks": {
            "post_structure": "/journal/%postname%",
            "content_type_bases": { "guide": "handbook" },
            "taxonomy_bases": { "topic": "subjects" }
        },
        "terms": [{ "taxonomy": "topic", "slug": "getting-started", "name": "Getting Started" }],
        "entries": [
            { "content_type": "post", "slug": "hello-perm", "title": "Hello Perm", "status": "published" },
            { "content_type": "guide", "slug": "first-guide", "title": "First Guide", "status": "published" }
        ]
    });
    assert_eq!(
        site.v1_post("/api/v1/blueprint/apply", &td_tok, &v12_perm)
            .await
            .status(),
        StatusCode::FORBIDDEN
    );
    let ok = site
        .v1_post("/api/v1/blueprint/apply", &fs_tok, &v12_perm)
        .await;
    let ok_st = ok.status();
    let ok_body = ok.text().await.unwrap();
    assert_eq!(ok_st, StatusCode::OK, "v1.2 apply failed: {ok_body}");

    for path in [
        "/journal/hello-perm",
        "/handbook/first-guide",
        "/subjects/getting-started",
    ] {
        assert_eq!(
            site.http
                .get(format!("{}{path}", site.origin))
                .send()
                .await
                .unwrap()
                .status(),
            StatusCode::OK,
            "missing {path}"
        );
    }
    assert_eq!(
        site.v1_post(
            "/api/v1/blueprint/apply?mode=create_only",
            &fs_tok,
            &json!({ "blueprint_version": 1, "schema_version": "1.2", "permalinks": { "post_structure": "/other/%postname%" } }),
        )
        .await
        .status(),
        StatusCode::CONFLICT
    );
}

#[tokio::test]
async fn blueprint_v1_2_cyclic_post_and_product_refs_upsert_and_create_only() {
    let site = BlueprintSite::start("cyclic").await;
    let fs_tok = site.create_token("fs", "full_stack_developer").await;
    assert_eq!(
        site.admin_post("/api/admin/commerce/toggle", &json!({ "enabled": true }))
            .await
            .status(),
        StatusCode::OK
    );

    let cyclic_bp = |ta: &str, tb: &str, tp: &str| {
        json!({
            "blueprint_version": 1,
            "schema_version": "1.2",
            "field_groups": [
                {
                    "key": "post_links",
                    "title": "Post Links",
                    "location_rules": [[{ "param": "content_type", "op": "eq", "value": "post" }]],
                    "fields": [
                        { "key": "related_post", "label": "Related Post", "type": "entry_ref", "target_types": ["post"] },
                        { "key": "related_product", "label": "Related Product", "type": "entry_ref", "target_types": ["product"] },
                        { "key": "plain_note", "label": "Plain Note", "type": "text" },
                        { "key": "plain_url", "label": "Plain URL", "type": "url" }
                    ]
                },
                {
                    "key": "prod_links",
                    "title": "Product Links",
                    "location_rules": [[{ "param": "content_type", "op": "eq", "value": "product" }]],
                    "fields": [{ "key": "featured_post", "label": "Featured Post", "type": "entry_ref", "target_types": ["post"] }]
                }
            ],
            "entries": [
                {
                    "content_type": "post", "slug": "post-a", "title": ta, "status": "published",
                    "fields": { "related_post": "$post:post-b", "related_product": "$product:prod-a", "plain_note": "$post:post-b", "plain_url": "https://example.test/$post:post-b" }
                },
                { "content_type": "post", "slug": "post-b", "title": tb, "status": "published", "fields": { "related_post": "$post:post-a" } }
            ],
            "commerce": {
                "products": [{
                    "slug": "prod-a", "title": tp, "status": "published", "fields": { "featured_post": "$post:post-a" },
                    "commerce": {
                        "product_kind": "simple", "gallery_media_ids": [], "taxable": true, "requires_shipping": true, "weight_grams": 200, "options": [],
                        "variants": [{ "sku": "CYC-A", "title": "Default", "price_minor": 50000, "track_inventory": true, "stock_qty": 5, "weight_grams": 200, "is_default": true }]
                    }
                }]
            }
        })
    };

    let c1 = site
        .v1_post(
            "/api/v1/blueprint/apply?mode=create_only",
            &fs_tok,
            &cyclic_bp("Post A", "Post B", "Cycle Mug"),
        )
        .await;
    let c1_st = c1.status();
    let c1_body = c1.text().await.unwrap();
    assert_eq!(
        c1_st,
        StatusCode::OK,
        "cyclic create_only failed: {c1_body}"
    );

    let load_row = |slug: &'static str| {
        let db = site.db.clone();
        async move {
            sqlx::query_as::<_, (i64, String, String, String)>(
                "SELECT id, title, publication_status, values_json FROM content_entries WHERE slug = ? AND trashed_at IS NULL",
            ).bind(slug).fetch_one(&db).await.unwrap()
        }
    };
    let (id_a, _, st_a, val_a) = load_row("post-a").await;
    let (id_b, _, st_b, val_b) = load_row("post-b").await;
    let (id_p, _, st_p, val_p) = load_row("prod-a").await;
    assert_eq!(
        (st_a.as_str(), st_b.as_str(), st_p.as_str()),
        ("published", "published", "published")
    );

    let (va, vb, vp): (Value, Value, Value) = (
        serde_json::from_str(&val_a).unwrap(),
        serde_json::from_str(&val_b).unwrap(),
        serde_json::from_str(&val_p).unwrap(),
    );
    assert_eq!(
        (
            &va["related_post"],
            &va["related_product"],
            &vb["related_post"],
            &vp["featured_post"]
        ),
        (&json!(id_b), &json!(id_p), &json!(id_a), &json!(id_a))
    );
    assert_eq!(
        (&va["plain_note"], &va["plain_url"]),
        (
            &json!("$post:post-b"),
            &json!("https://example.test/$post:post-b")
        )
    );

    assert_eq!(
        site.v1_post(
            "/api/v1/blueprint/apply?mode=create_only",
            &fs_tok,
            &cyclic_bp("A2", "B2", "P2")
        )
        .await
        .status(),
        StatusCode::CONFLICT
    );
    assert_eq!(
        site.v1_post(
            "/api/v1/blueprint/apply?mode=upsert",
            &fs_tok,
            &cyclic_bp("Post A Upd", "Post B Upd", "Cycle Mug Upd")
        )
        .await
        .status(),
        StatusCode::OK
    );
    let (id_a2, title_a2, _, _) = load_row("post-a").await;
    let (id_b2, title_b2, _, _) = load_row("post-b").await;
    let (id_p2, title_p2, _, _) = load_row("prod-a").await;
    assert_eq!((id_a2, id_b2, id_p2), (id_a, id_b, id_p));
    assert_eq!(
        (title_a2.as_str(), title_b2.as_str(), title_p2.as_str()),
        ("Post A Upd", "Post B Upd", "Cycle Mug Upd")
    );
}

#[tokio::test]
async fn blueprint_v1_2_dry_run_zero_lease_and_maintenance_503() {
    let site = BlueprintSite::start("maint").await;
    let fs_tok = site.create_token("fs", "full_stack_developer").await;
    let maint = site
        .coordinator
        .begin_maintenance(OperationKind::Reconcile, Duration::from_secs(5))
        .await
        .unwrap();

    let bp = json!({
        "blueprint_version": 1,
        "schema_version": "1.2",
        "media": [{ "key": "dry-img", "content_type": "image/png", "data_base64": tiny_png_b64() }],
        "entries": [{ "content_type": "post", "slug": "maint-dry-post", "title": "Maint Dry Post", "status": "published" }]
    });

    let admin_dry = site
        .admin_post("/api/admin/blueprint/apply?dry_run=true", &bp)
        .await;
    assert_eq!(admin_dry.status(), StatusCode::OK);
    assert_eq!(
        admin_dry.json::<Value>().await.unwrap()["dry_run"],
        json!(true)
    );
    let v1_dry = site
        .v1_post("/api/v1/blueprint/apply?dry_run=true", &fs_tok, &bp)
        .await;
    assert_eq!(v1_dry.status(), StatusCode::OK);
    assert_eq!(
        v1_dry.json::<Value>().await.unwrap()["dry_run"],
        json!(true)
    );
    let mcp_dry = site.mcp_bp(&fs_tok, 1, true, &bp).await;
    assert_ne!(mcp_dry["result"]["isError"], json!(true), "{mcp_dry}");

    let admin_live = site
        .admin_post("/api/admin/blueprint/apply?dry_run=false", &bp)
        .await;
    assert_eq!(admin_live.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(
        admin_live
            .headers()
            .get(header::RETRY_AFTER)
            .and_then(|v| v.to_str().ok()),
        Some("3")
    );
    assert_eq!(
        site.v1_post("/api/v1/blueprint/apply?dry_run=false", &fs_tok, &bp)
            .await
            .status(),
        StatusCode::SERVICE_UNAVAILABLE
    );
    let mcp_live = site.mcp_bp(&fs_tok, 2, false, &bp).await;
    assert_eq!(mcp_live["result"]["isError"], json!(true), "{mcp_live}");

    drop(maint);
    assert_eq!(
        site.v1_post("/api/v1/blueprint/apply?dry_run=false", &fs_tok, &bp)
            .await
            .status(),
        StatusCode::OK
    );
}

#[tokio::test]
async fn blueprint_rejects_unknown_entry_keys_and_allows_benign_ampersand_in_builder() {
    let site = BlueprintSite::start("entry-amp").await;
    let fs_tok = site.create_token("fs", "full_stack_developer").await;

    let bad_entry = json!({
        "blueprint_version": 1,
        "entries": [{
            "content_type": "post",
            "slug": "bad-entry-keys",
            "title": "Bad Entry",
            "featured_image": "$media:hero",
            "content": "<p>Text</p>"
        }]
    });
    let bad_res = site
        .v1_post("/api/v1/blueprint/apply?dry_run=true", &fs_tok, &bad_entry)
        .await;
    assert_eq!(bad_res.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let bad_body = bad_res.text().await.unwrap();
    assert!(bad_body.contains("entries[0].featured_image"), "{bad_body}");
    assert!(bad_body.contains("fields.featured_image"), "{bad_body}");
    assert!(bad_body.contains("entries[0].content"), "{bad_body}");

    let wrap_text = |html: &str| {
        json!({
            "blueprint_version": 1,
            "entries": [{
                "content_type": "page",
                "slug": "amp-page",
                "title": "Amp Page",
                "status": "published",
                "builder_blocks": [{
                    "id": "sec-1",
                    "block_id": "core/section",
                    "children": [{
                        "id": "row-1",
                        "block_id": "core/row",
                        "children": [{
                            "id": "col-1",
                            "block_id": "core/column",
                            "children": [{
                                "id": "txt-1",
                                "block_id": "core/text",
                                "props": { "content": html }
                            }]
                        }]
                    }]
                }]
            }]
        })
    };

    let ok_res = site
        .v1_post(
            "/api/v1/blueprint/apply?dry_run=false",
            &fs_tok,
            &wrap_text("<p>Vitamin C & E &amp; D <a href=\"https://example.com\">Docs</a></p>"),
        )
        .await;
    let ok_status = ok_res.status();
    let ok_body = ok_res.text().await.unwrap();
    assert_eq!(ok_status, StatusCode::OK, "{ok_body}");

    for dangerous in [
        "<p><script>alert(1)</script> & E</p>",
        "<p style=\"color:red\">Vitamin C & E</p>",
        "<p>&copy</p>",
    ] {
        let rej = site
            .v1_post(
                "/api/v1/blueprint/apply?dry_run=true",
                &fs_tok,
                &wrap_text(dangerous),
            )
            .await;
        assert_eq!(
            rej.status(),
            StatusCode::UNPROCESSABLE_ENTITY,
            "{dangerous}"
        );
        let rej_body = rej.text().await.unwrap();
        assert!(
            rej_body.contains("Builder HTML requires elevated permissions"),
            "{dangerous}: {rej_body}"
        );
    }
}

#[tokio::test]
async fn blueprint_v1_2_terms_description_featured_image_and_modes() {
    let site = BlueprintSite::start("terms-media").await;
    let fs_tok = site.create_token("fs", "full_stack_developer").await;

    let bp_seed = json!({
        "blueprint_version": 1,
        "schema_version": "1.2",
        "media": [{ "key": "cat-img", "content_type": "image/png", "data_base64": tiny_png_b64(), "alt": "Category Hero" }],
        "terms": [
            {
                "taxonomy": "category",
                "slug": "decor-items",
                "name": "Decor Items",
                "description": "  Curated accents for living spaces  ",
                "featured_image": "$media:cat-img"
            },
            {
                "taxonomy": "category",
                "slug": "minimal-term",
                "name": "Minimal Term"
            }
        ]
    });
    let dry = site
        .v1_post("/api/v1/blueprint/apply?dry_run=true", &fs_tok, &bp_seed)
        .await;
    assert_eq!(dry.status(), StatusCode::OK);

    let res = site
        .v1_post("/api/v1/blueprint/apply", &fs_tok, &bp_seed)
        .await;
    let st = res.status();
    let body: Value = res.json().await.unwrap();
    assert_eq!(st, StatusCode::OK, "apply failed: {body}");
    let img_id = body["media_ids"]["cat-img"].as_str().unwrap().to_owned();

    let def_loc: String = sqlx::query_scalar("SELECT code FROM site_locales WHERE is_default = 1")
        .fetch_one(&site.db)
        .await
        .unwrap();

    let row: (String, Option<String>, String, i64) = sqlx::query_as(
        "SELECT name, featured_image_media_id, description, version
           FROM taxonomy_terms WHERE kind = 'category' AND slug = 'decor-items' AND locale = ?",
    )
    .bind(&def_loc)
    .fetch_one(&site.db)
    .await
    .unwrap();
    assert_eq!(row.0, "Decor Items");
    assert_eq!(row.1.as_deref(), Some(img_id.as_str()));
    assert_eq!(row.2, "Curated accents for living spaces");
    assert_eq!(row.3, 1);

    let min_desc: String = sqlx::query_scalar(
        "SELECT description FROM taxonomy_terms WHERE kind = 'category' AND slug = 'minimal-term' AND locale = ?",
    )
    .bind(&def_loc)
    .fetch_one(&site.db)
    .await
    .unwrap();
    assert_eq!(min_desc, "");

    assert_eq!(
        site.http
            .get(format!("{}/media/{img_id}/file", site.origin))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::OK
    );

    // Upsert omitting optional description & featured_image preserves DB values.
    let upsert_omit = json!({
        "blueprint_version": 1,
        "schema_version": "1.2",
        "terms": [{ "taxonomy": "category", "slug": "decor-items", "name": "Decor Items v2" }]
    });
    assert_eq!(
        site.v1_post("/api/v1/blueprint/apply?mode=upsert", &fs_tok, &upsert_omit)
            .await
            .status(),
        StatusCode::OK
    );
    let after: (String, Option<String>, String, i64) = sqlx::query_as(
        "SELECT name, featured_image_media_id, description, version
           FROM taxonomy_terms WHERE kind = 'category' AND slug = 'decor-items' AND locale = ?",
    )
    .bind(&def_loc)
    .fetch_one(&site.db)
    .await
    .unwrap();
    assert_eq!(after.0, "Decor Items v2");
    assert_eq!(after.1.as_deref(), Some(img_id.as_str()));
    assert_eq!(after.2, "Curated accents for living spaces");
    assert_eq!(after.3, 2);

    // Pre-existing term occupying bp-category-tg-collide: applying slug 'tg-collide' picks suffix -2.
    sqlx::query(
        "INSERT INTO taxonomy_terms (kind, locale, translation_group_id, name, slug, description)
         VALUES ('category', ?, 'bp-category-tg-collide', 'Existing TG', 'tg-existing', '')",
    )
    .bind(&def_loc)
    .execute(&site.db)
    .await
    .unwrap();
    let tg_res = site
        .v1_post(
            "/api/v1/blueprint/apply?mode=upsert",
            &fs_tok,
            &json!({
                "blueprint_version": 1,
                "schema_version": "1.2",
                "terms": [{ "taxonomy": "category", "slug": "tg-collide", "name": "TG Collide" }]
            }),
        )
        .await;
    let tg_status = tg_res.status();
    let tg_body = tg_res.text().await.unwrap();
    assert_eq!(
        tg_status,
        StatusCode::OK,
        "tg collision apply failed: {tg_body}"
    );
    let assigned_tg: String = sqlx::query_scalar(
        "SELECT translation_group_id FROM taxonomy_terms WHERE kind = 'category' AND slug = 'tg-collide' AND locale = ?",
    )
    .bind(&def_loc)
    .fetch_one(&site.db)
    .await
    .unwrap();
    assert_eq!(assigned_tg, "bp-category-tg-collide-2");

    // CreateOnly must reject pre-existing terms with 409 Conflict.
    assert_eq!(
        site.v1_post(
            "/api/v1/blueprint/apply?mode=create_only",
            &fs_tok,
            &upsert_omit
        )
        .await
        .status(),
        StatusCode::CONFLICT
    );

    // dry_run=true rejects $media:<key> pointing to active non-image asset cleanly (422).
    let vid_id = "c".repeat(64);
    sqlx::query(
        "INSERT INTO media_assets (id, kind, filename, mime_type, extension, byte_size, width, height, duration_ms, video_codec, lifecycle_state)
         VALUES (?, 'video', 'clip.mp4', 'video/mp4', 'mp4', 1024, 640, 360, 1000, 'h264', 'active')",
    )
    .bind(&vid_id)
    .execute(&site.db)
    .await
    .unwrap();
    let bad_dry = site
        .v1_post(
            "/api/v1/blueprint/apply?dry_run=true",
            &fs_tok,
            &json!({
                "blueprint_version": 1,
                "media": [{ "key": "clip", "media_id": vid_id }],
                "terms": [{ "taxonomy": "category", "slug": "video-cat", "name": "Video Cat", "featured_image": "$media:clip" }]
            }),
        )
        .await;
    assert_eq!(bad_dry.status(), StatusCode::UNPROCESSABLE_ENTITY);

    // Literal media_id requires ContentRead scope in addition to DesignWrite + ContentWrite.
    let no_read_tok: String = site
        .admin_post(
            "/api/admin/tokens",
            &json!({
                "name": "bp-no-read",
                "preset": "custom",
                "scopes": ["design:write", "content:write"]
            }),
        )
        .await
        .json::<Value>()
        .await
        .unwrap()["token"]
        .as_str()
        .unwrap()
        .to_owned();
    let literal_bp = json!({
        "blueprint_version": 1,
        "terms": [{ "taxonomy": "category", "slug": "lit-cat", "name": "Literal Cat", "featured_image": img_id }]
    });
    assert_eq!(
        site.v1_post(
            "/api/v1/blueprint/apply?dry_run=true",
            &no_read_tok,
            &literal_bp
        )
        .await
        .status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        site.v1_post("/api/v1/blueprint/apply?dry_run=true", &fs_tok, &literal_bp)
            .await
            .status(),
        StatusCode::OK
    );

    // S01 trashed-media suppression on product_cat featured_image_media_id.
    assert_eq!(
        site.admin_post("/api/admin/commerce/toggle", &json!({ "enabled": true }))
            .await
            .status(),
        StatusCode::OK
    );
    assert_eq!(
        site.v1_post(
            "/api/v1/blueprint/apply",
            &fs_tok,
            &json!({
                "blueprint_version": 1,
                "terms": [
                    { "taxonomy": "product_cat", "slug": "cat-active-img", "name": "Cat Active", "featured_image": img_id },
                    { "taxonomy": "product_cat", "slug": "cat-trashed-img", "name": "Cat Trashed", "featured_image": img_id }
                ]
            }),
        )
        .await
        .status(),
        StatusCode::OK
    );
    let trash_id = "d".repeat(64);
    sqlx::query(
        "INSERT INTO media_assets (id, kind, filename, mime_type, extension, byte_size, width, height, thumb_width, thumb_height, lifecycle_state)
         VALUES (?, 'image', 'deleting.png', 'image/png', 'png', 64, 10, 10, 10, 10, 'deleting')",
    )
    .bind(&trash_id)
    .execute(&site.db)
    .await
    .unwrap();
    sqlx::query(
        "UPDATE taxonomy_terms SET featured_image_media_id = ? WHERE kind = 'product_cat' AND slug = 'cat-trashed-img'",
    )
    .bind(&trash_id)
    .execute(&site.db)
    .await
    .unwrap();
    let mut conn = site.db.acquire().await.unwrap();
    let hydrated =
        opendash_engine::storage::commerce::query_public_product_categories_filtered_in_conn(
            &mut conn,
            &def_loc,
            "dynamic",
            &[],
            false,
            48,
            false,
        )
        .await
        .unwrap();
    let active_card = hydrated
        .iter()
        .find(|c| c.slug == "cat-active-img")
        .unwrap();
    let trashed_card = hydrated
        .iter()
        .find(|c| c.slug == "cat-trashed-img")
        .unwrap();
    let cat_img_rel: Option<String> =
        sqlx::query_scalar("SELECT original_relative_path FROM media_assets WHERE id = ?")
            .bind(&img_id)
            .fetch_one(&site.db)
            .await
            .unwrap();
    let cat_img_rel = cat_img_rel.expect("blueprint media should allocate calendar path");
    assert!(cat_img_rel.contains("/cat-img-"));
    let cat_img_url = format!("/uploads/{cat_img_rel}");
    assert_eq!(
        site.http
            .get(format!("{}{cat_img_url}", site.origin))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::OK
    );

    assert_eq!(
        active_card.featured_image_media_id.as_deref(),
        Some(img_id.as_str())
    );
    assert_eq!(
        active_card.thumbnail_url.as_deref(),
        Some(cat_img_url.as_str())
    );
    assert_eq!(trashed_card.featured_image_media_id, None);
    assert_eq!(trashed_card.thumbnail_url, None);
    assert_eq!(trashed_card.thumbnail_alt, None);
    drop(conn);

    // Dotted title on Blueprint media produces readable stem (`vase-2-0-...`) and legacy null path keeps `/media/{id}/file`.
    let vase_b64 = tiny_png_rgba_b64(200, 100, 50);
    let stem_bp = site
        .v1_post(
            "/api/v1/blueprint/apply",
            &fs_tok,
            &json!({
                "blueprint_version": 1,
                "schema_version": "1.2",
                "media": [{ "key": "m_vase", "title": "Vase 2.0", "content_type": "image/png", "data_base64": vase_b64 }],
                "terms": [{ "taxonomy": "product_cat", "slug": "vase-cat", "name": "Vase Cat", "featured_image": "$media:m_vase" }]
            }),
        )
        .await;
    assert_eq!(stem_bp.status(), StatusCode::OK);
    let stem_body: Value = stem_bp.json().await.unwrap();
    let vase_id = stem_body["media_ids"]["m_vase"]
        .as_str()
        .unwrap()
        .to_owned();
    let vase_rel: String =
        sqlx::query_scalar("SELECT original_relative_path FROM media_assets WHERE id = ?")
            .bind(&vase_id)
            .fetch_one(&site.db)
            .await
            .unwrap();
    assert!(
        vase_rel.contains("/vase-2-0-"),
        "unexpected stem path: {vase_rel}"
    );

    let legacy_id = "e".repeat(64);
    sqlx::query(
        "INSERT INTO media_assets (id, kind, filename, mime_type, extension, byte_size, width, height, thumb_width, thumb_height, lifecycle_state)
         VALUES (?, 'image', 'legacy.png', 'image/png', 'png', 64, 10, 10, 10, 10, 'active')",
    )
    .bind(&legacy_id)
    .execute(&site.db)
    .await
    .unwrap();
    sqlx::query(
        "UPDATE taxonomy_terms SET featured_image_media_id = ? WHERE kind = 'product_cat' AND slug = 'cat-active-img'",
    )
    .bind(&legacy_id)
    .execute(&site.db)
    .await
    .unwrap();
    let mut conn = site.db.acquire().await.unwrap();
    let fallback_hydrated =
        opendash_engine::storage::commerce::query_public_product_categories_filtered_in_conn(
            &mut conn,
            &def_loc,
            "dynamic",
            &[],
            false,
            48,
            false,
        )
        .await
        .unwrap();
    let fallback_card = fallback_hydrated
        .iter()
        .find(|c| c.slug == "cat-active-img")
        .unwrap();
    assert_eq!(
        fallback_card.thumbnail_url.as_deref(),
        Some(format!("/media/{legacy_id}/file").as_str())
    );
}
