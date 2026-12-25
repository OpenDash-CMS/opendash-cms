//! Real authenticated HTTP/MCP ingress; intentionally no background index worker.
use std::{
    net::SocketAddr,
    path::PathBuf,
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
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
    storage::{
        self,
        seo::{
            html_sitemap_page, prepared_sitemap_part, run_sitemap_index_chunk, sitemap_index_status,
        },
    },
};
use opendash_server::app::build_router_with_themes_root;
use serde_json::{Value, json};
use sqlx::SqlitePool;

struct Fixture {
    root: PathBuf,
    db: SqlitePool,
    coordinator: Arc<SiteCoordinator>,
    locale: String,
}

impl Fixture {
    async fn new() -> Self {
        let root = std::fs::canonicalize(std::env::temp_dir())
            .unwrap()
            .join(format!(
                "sitemap-privacy-ingress-{}-{}",
                std::process::id(),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
        std::fs::create_dir_all(&root).unwrap();
        let db_path = root.join("database/opendash.sqlite");
        let coordinator = Arc::new(
            SiteCoordinator::acquire(SitePaths::from_parts(root.clone(), db_path.clone())).unwrap(),
        );
        let db = storage::init_db(&db_path).await.unwrap();
        let locale: String = sqlx::query_scalar("SELECT code FROM site_locales WHERE is_default=1")
            .fetch_one(&db)
            .await
            .unwrap();
        sqlx::query("UPDATE site_public_settings SET public_origin='https://index.example',indexing_enabled=1 WHERE id=1")
            .execute(&db)
            .await
            .unwrap();
        Self {
            root,
            db,
            coordinator,
            locale,
        }
    }

    async fn entry(&self, slug: &str, group: &str, locale: &str, raw: &str) -> i64 {
        let id: i64 = sqlx::query_scalar(
            "INSERT INTO content_entries(content_type_key,slug,title,publication_status,values_json,version,locale,translation_group_id) VALUES('post',?,?,'draft',?,1,?,?) RETURNING id",
        )
        .bind(slug)
        .bind(slug)
        .bind(raw)
        .bind(locale)
        .bind(group)
        .fetch_one(&self.db)
        .await
        .unwrap();
        sqlx::query("UPDATE content_entries SET publication_status='published' WHERE id=?")
            .bind(id)
            .execute(&self.db)
            .await
            .unwrap();
        let path = format!("/posts/{slug}");
        sqlx::query(
            "INSERT INTO permalink_route_claims(path,target_kind,target_id,locale) VALUES(?,'entry',?,?)",
        )
        .bind(path)
        .bind(id.to_string())
        .bind(locale)
        .execute(&self.db)
        .await
        .unwrap();
        id
    }

    async fn drain(&self) {
        for tick in 0..5000 {
            run_sitemap_index_chunk(
                &self.db,
                self.coordinator.clone(),
                RecoveryState::new(false),
                tick % 2 == 0,
            )
            .await
            .unwrap();
            let status = sitemap_index_status(&self.db).await.unwrap();
            if status.phase == "ready" && status.dirty_count == 0 {
                return;
            }
        }
        panic!(
            "did not drain: {:?}",
            sitemap_index_status(&self.db).await.unwrap()
        );
    }

    async fn xml(&self) -> String {
        prepared_sitemap_part(&self.db, 1).await.unwrap()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

async fn execute(f: &Fixture, sql: &str) {
    let sql = sql.replace("$locale", &f.locale);
    let mut tx = f.db.begin().await.unwrap();
    sqlx::raw_sql(sqlx::AssertSqlSafe(sql.as_str()))
        .execute(&mut *tx)
        .await
        .unwrap_or_else(|e| panic!("{}: {e}", sql.chars().take(200).collect::<String>()));
    tx.commit().await.unwrap();
}

async fn positive(f: &Fixture) {
    let xml = f.xml().await;
    for value in [
        "/posts/alpha</loc>",
        "/fr/posts/beta</loc>",
        "alpha.png",
        "beta.png",
        "xhtml:link",
    ] {
        assert!(xml.contains(value), "missing baseline {value}: {xml}");
    }
    for locale in [&f.locale, "fr"] {
        assert!(
            !html_sitemap_page(&f.db, locale, 1)
                .await
                .unwrap()
                .is_empty()
        );
    }
}

async fn fenced(f: &Fixture, paths: &[&str], images: &[&str]) {
    let parts: Vec<i64> = sqlx::query_scalar("SELECT id FROM sitemap_index_parts ORDER BY id")
        .fetch_all(&f.db)
        .await
        .unwrap();
    for part in parts {
        match prepared_sitemap_part(&f.db, part as usize).await {
            Ok(xml) => {
                for path in paths {
                    assert!(!xml.contains(path), "leaked {path}: {xml}");
                }
                for image in images {
                    assert!(!xml.contains(image), "leaked {image}: {xml}");
                }
            }
            Err(err) => assert_eq!(err.0, axum::http::StatusCode::SERVICE_UNAVAILABLE),
        }
    }
    for locale in [&f.locale, "fr"] {
        match html_sitemap_page(&f.db, locale, 1).await {
            Ok(items) => {
                for item in items {
                    assert!(!paths.contains(&item.path.as_str()), "HTML leaked {item:?}");
                }
            }
            Err(e) => assert!(matches!(e.0.as_u16(), 404 | 503), "{e:?}"),
        }
    }
}

async fn privacy_fixture() -> Fixture {
    let f = Fixture::new().await;
    execute(&f, "INSERT INTO site_locales(code,bcp47_tag,label,enabled,position) VALUES('fr','fr','French',1,1); UPDATE site_locales_state SET multilingual_enabled=1; UPDATE site_permalink_settings SET post_structure='/posts/%postname%';").await;
    assert_eq!(f.entry("alpha", "shared", &f.locale, "{}").await, 1);
    assert_eq!(f.entry("beta", "shared", "fr", "{}").await, 2);
    assert_eq!(f.entry("gamma", "other", &f.locale, "{}").await, 3);
    execute(&f, r#"
      UPDATE permalink_route_claims SET path='/fr/posts/beta' WHERE target_id='2';
      INSERT INTO media_assets(id,filename,mime_type,extension,byte_size,width,height,thumb_width,thumb_height,original_relative_path)
        VALUES(printf('%064d',1),'alpha.png','image/png','png',100,2,2,2,2,'2026/12/alpha.png'),
              (printf('%064d',2),'beta.png','image/png','png',100,2,2,2,2,'2026/12/beta.png');
      INSERT INTO media_generations(media_id,next_generation) VALUES(printf('%064d',1),1);
      INSERT INTO entry_seo(entry_id,og_image_id) VALUES(1,printf('%064d',1)),(2,printf('%064d',2));
      INSERT INTO seo_public_media_refs(source_kind,source_id,media_id)
        VALUES('entry_seo',1,printf('%064d',1)),('entry_seo',2,printf('%064d',2));
      INSERT INTO taxonomy_terms(id,kind,name,slug,locale,translation_group_id)
        VALUES(1001,'category','Alpha term','alpha-term','$locale','term-shared'),
              (1002,'category','Beta term','beta-term','fr','term-shared'),
              (1003,'category','Third term','third-term','$locale','term-third');
      INSERT INTO entry_terms(entry_id,term_id) VALUES(1,1001),(2,1002);
      INSERT INTO permalink_route_claims(path,target_kind,target_id,locale)
        VALUES('/category/alpha-term','term','1001','$locale'),('/fr/category/beta-term','term','1002','fr');
      INSERT INTO entry_builder_documents VALUES(1,'{"schema_version":1,"blocks":[]}',datetime('now'));
      INSERT INTO entry_builder_media_refs VALUES(1,printf('%064d',1),'image','builder');
      INSERT INTO entry_pattern_refs VALUES(1,3);
      INSERT INTO entry_public_paths VALUES(1,'$locale','/posts/alpha');
      INSERT INTO term_field_media_refs(term_id,locale,field_key,media_id) VALUES(1001,'$locale','photo',printf('%064d',1));
      INSERT INTO plugins(id,version,name,manifest_json,wasm_blob,enabled) VALUES('privacy','1','Privacy','{}',X'0061736d01000000',1);
      INSERT INTO installed_packages(kind,package_id,folder_slug,source_origin,content_digest,install_generation,availability,last_transaction_id)
        VALUES('theme','privacy','privacy','builtin',printf('%064d',1),1,'ready','privacy');
      INSERT INTO plugin_entry_projections(entry_id,plugin_id,locale,seo_json) VALUES(1,'privacy','$locale','{}');
      INSERT INTO content_field_groups(group_id,owner_kind,local_key,title,fields_json) VALUES('privacy','user','privacy','Privacy','[]');
      INSERT INTO content_field_group_targets(group_id,target_kind,target_key) VALUES('privacy','content_type','post');
      INSERT INTO content_type_taxonomy_overrides(content_type_key,taxonomies_json) VALUES('post','["category","tag"]');
      INSERT INTO seo_profiles(scope_kind,scope_key,locale,title_template) VALUES('cpt_single','post','$locale','%title%');
      INSERT INTO theme_packages(theme_id,display_name) VALUES('privacy','Privacy');
      INSERT INTO theme_revisions(revision_id,theme_id,version,revision_digest,manifest_json,provenance_json) VALUES('privacy','privacy','1',printf('%064d',1),'{}','{}');
      INSERT INTO theme_blocks(id,fields_json,template) VALUES('privacy','[]','');
    "#).await;
    f.drain().await;
    positive(&f).await;
    f
}

#[tokio::test]
async fn http_and_mcp_commits_withdraw_published_translation_before_worker_runs() {
    let f = privacy_fixture().await;
    let paths = f.coordinator.paths().clone();
    std::fs::create_dir_all(paths.uploads_dir()).unwrap();
    std::fs::create_dir_all(paths.plugins_dir()).unwrap();
    std::fs::create_dir_all(paths.runtime_dir()).unwrap();
    let recovery = RecoveryState::new(false);
    let plugins =
        Arc::new(PluginManager::new(f.db.clone(), false).with_recovery_state(recovery.clone()));
    let state = AppState {
        db: f.db.clone(),
        ui_locale: Arc::new(std::sync::RwLock::new(None)),
        plugin_manager: plugins.clone(),
        hooks: Arc::new(HookDispatcher::new(plugins)),
        media_store: Arc::new(MediaStore::new(paths.uploads_dir())),
        content_registry: Arc::new(tokio::sync::RwLock::new(
            storage::content::load_content_type_catalog(&f.db)
                .await
                .unwrap(),
        )),
        coordinator: f.coordinator.clone(),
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
    let address = listener.local_addr().unwrap();
    let router = build_router_with_themes_root(state, address.to_string(), paths.themes_dir());
    let server = tokio::spawn(async move {
        axum::serve(
            listener,
            router.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .await
        .unwrap();
    });
    struct Stop(tokio::task::JoinHandle<()>);
    impl Drop for Stop {
        fn drop(&mut self) {
            self.0.abort();
        }
    }
    let _stop = Stop(server);
    let http = reqwest::Client::new();
    let base = format!("http://{address}");
    let credentials = json!({"username":"privacy_admin","password":"PrivacyFixturePassword123!"});
    let setup = http
        .post(format!("{base}/auth/setup"))
        .json(&credentials)
        .send()
        .await
        .unwrap();
    assert_eq!(setup.status(), 201, "{}", setup.text().await.unwrap());
    let login = http
        .post(format!("{base}/auth/login"))
        .json(&credentials)
        .send()
        .await
        .unwrap();
    assert_eq!(login.status(), 200);
    let cookie = login
        .headers()
        .get_all("set-cookie")
        .iter()
        .map(|v| v.to_str().unwrap().split(';').next().unwrap())
        .collect::<Vec<_>>()
        .join("; ");
    let csrf = login.json::<Value>().await.unwrap()["csrf_token"]
        .as_str()
        .unwrap()
        .to_owned();
    f.drain().await;
    positive(&f).await;

    let updated = http
        .patch(format!("{base}/api/admin/content-types/post/entries/1/seo"))
        .header("Cookie", &cookie)
        .header("Origin", &base)
        .header("X-CSRF-Token", &csrf)
        .header("If-Match", "\"v1\"")
        .json(&json!({"noindex":true,"allow_public_update":true}))
        .send()
        .await
        .unwrap();
    assert_eq!(updated.status(), 200, "{}", updated.text().await.unwrap());
    fenced(
        &f,
        &["/posts/alpha", "/fr/posts/beta"],
        &["alpha.png", "beta.png"],
    )
    .await;
    let xml = http
        .get(format!("{base}/sitemaps/1.xml"))
        .send()
        .await
        .unwrap();
    assert_eq!(xml.status(), 200);
    let xml = xml.text().await.unwrap();
    assert!(!xml.contains("/posts/alpha") && !xml.contains("alpha.png"));

    execute(&f, "UPDATE entry_seo SET noindex=0 WHERE entry_id=1").await;
    f.drain().await;
    positive(&f).await;

    let token = http
        .post(format!("{base}/api/admin/tokens"))
        .header("Cookie", &cookie)
        .header("Origin", &base)
        .header("X-CSRF-Token", &csrf)
        .json(&json!({"name":"privacy-test","preset":"full_site_builder","expires_days":1}))
        .send()
        .await
        .unwrap();
    assert_eq!(token.status(), 201);
    let token = token.json::<Value>().await.unwrap()["token"]
        .as_str()
        .unwrap()
        .to_owned();
    let response = http
        .post(format!("{base}/mcp"))
        .bearer_auth(token)
        .json(&json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{
            "name":"update_seo","arguments":{"content_type":"post","id":1,"version":2,"noindex":true,"allow_public_update":true}
        }}))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let result = response.json::<Value>().await.unwrap();
    assert_eq!(result["result"]["isError"], false, "{result}");
    fenced(
        &f,
        &["/posts/alpha", "/fr/posts/beta"],
        &["alpha.png", "beta.png"],
    )
    .await;
    f.drain().await;
    let xml = f.xml().await;
    assert!(!xml.contains("/posts/alpha") && !xml.contains("alpha.png"));
    assert!(xml.contains("/fr/posts/beta</loc>"));
}
