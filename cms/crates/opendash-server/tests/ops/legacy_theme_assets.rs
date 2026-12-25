use std::{
    net::SocketAddr,
    path::PathBuf,
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

use opendash_core::package_storage::id_key;
use opendash_engine::{
    backup::BackupRuntimeRegistry,
    builtin_themes::builtin_starter_theme_files,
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
        theme::{
            ThemeAssetResolution, compute_canonical_file_map_digest, resolve_theme_package_asset,
        },
    },
};
use opendash_server::app::build_router_with_themes_root;

struct TempSite {
    root: PathBuf,
}

impl TempSite {
    fn new() -> Self {
        let root = std::fs::canonicalize(std::env::temp_dir())
            .unwrap()
            .join(format!(
                "od-theme-package-assets-{}-{}",
                std::process::id(),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
        std::fs::create_dir_all(&root).unwrap();
        Self { root }
    }
}

impl Drop for TempSite {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

#[tokio::test]
async fn format2_theme_package_and_readable_routes_retire_legacy_digest_route() {
    let site = TempSite::new();
    let paths = SitePaths::from_parts(
        site.root.clone(),
        site.root.join("database/opendash.sqlite"),
    );
    let coordinator = Arc::new(SiteCoordinator::acquire(paths.clone()).unwrap());
    let db = storage::init_db(paths.db_path()).await.unwrap();
    assert_eq!(
        storage::storage_layout::layout_status(&db).await.unwrap().0,
        2
    );
    storage::theme::ensure_default_starter_theme(&db, &paths.themes_dir())
        .await
        .unwrap();
    std::fs::create_dir_all(paths.uploads_dir()).unwrap();
    std::fs::create_dir_all(paths.plugins_dir()).unwrap();
    std::fs::create_dir_all(paths.runtime_dir()).unwrap();

    let (digest, _) = compute_canonical_file_map_digest(&builtin_starter_theme_files());
    let key = id_key("opendash-starter");

    let direct = resolve_theme_package_asset(
        &db,
        &paths.themes_dir(),
        "opendash-starter",
        "assets/style.css",
        Some(&digest),
    )
    .await
    .unwrap();
    assert!(matches!(
        direct,
        ThemeAssetResolution::Asset {
            etag: Some(_),
            cache_control: "public, no-cache",
            ..
        }
    ));

    let missing = resolve_theme_package_asset(
        &db,
        &paths.themes_dir(),
        "opendash-starter",
        "assets/missing.css",
        Some(&digest),
    )
    .await
    .unwrap();
    assert!(matches!(
        missing,
        ThemeAssetResolution::NotFoundCode("not_found")
    ));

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

    let client = reqwest::Client::new();

    // Legacy /theme/{digest}/* and /theme/fallback-{digest}/* must return 404
    for retired in [
        format!("http://{address}/theme/{digest}/assets/style.css"),
        format!("http://{address}/theme/fallback-{digest}/assets/style.css"),
    ] {
        let resp = client.get(&retired).send().await.unwrap();
        assert_eq!(resp.status(), reqwest::StatusCode::NOT_FOUND, "{retired}");
    }

    // Current package route works while starter folder exists (live-editable: public, no-cache regardless of ?v=)
    let pkg_url = format!("http://{address}/theme/package/{key}/assets/style.css?v={digest}");
    let pkg_resp = client.get(&pkg_url).send().await.unwrap();
    assert_eq!(pkg_resp.status(), reqwest::StatusCode::OK);
    assert!(pkg_resp.headers().contains_key(reqwest::header::ETAG));
    assert_eq!(
        pkg_resp.headers()[reqwest::header::CACHE_CONTROL],
        "public, no-cache"
    );
    assert!(!pkg_resp.bytes().await.unwrap().is_empty());

    // Live-editable folder theme does not 410 on mismatched ?v= while disk folder exists
    let wrong_digest = "0".repeat(64);
    let live_wrong_v = client
        .get(format!(
            "http://{address}/theme/package/{key}/assets/style.css?v={wrong_digest}"
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(live_wrong_v.status(), reqwest::StatusCode::OK);
    assert_eq!(
        live_wrong_v.headers()[reqwest::header::CACHE_CONTROL],
        "public, no-cache"
    );

    // Readable /themes/{slug}/assets/* works with SVG CSP and blocks symlinks
    std::fs::write(
        paths.themes_dir().join("opendash-starter/assets/logo.svg"),
        b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>",
    )
    .unwrap();
    let svg = client
        .get(format!(
            "http://{address}/themes/opendash-starter/assets/logo.svg"
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(svg.status(), reqwest::StatusCode::OK);
    assert_eq!(
        svg.headers()[reqwest::header::CONTENT_SECURITY_POLICY],
        "default-src 'none'; style-src 'unsafe-inline'; sandbox"
    );
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(
            paths.themes_dir().join("opendash-starter/theme.json"),
            paths.themes_dir().join("opendash-starter/assets/link.css"),
        )
        .unwrap();
        let sym = client
            .get(format!(
                "http://{address}/themes/opendash-starter/assets/link.css"
            ))
            .send()
            .await
            .unwrap();
        assert_eq!(sym.status(), reqwest::StatusCode::NOT_FOUND);
    }

    // Remove installed folder on disk: built-in starter fallback still serves via /theme/package/...
    std::fs::remove_dir_all(paths.themes_dir().join("opendash-starter")).unwrap();
    let fallback_resp = client.get(&pkg_url).send().await.unwrap();
    assert_eq!(fallback_resp.status(), reqwest::StatusCode::OK);
    assert_eq!(
        fallback_resp.headers()[reqwest::header::CACHE_CONTROL],
        "public, max-age=31536000, immutable"
    );
    assert!(!fallback_resp.bytes().await.unwrap().is_empty());

    // Built-in fallback still returns 410 Gone on mismatched ?v=
    let fallback_gone = client
        .get(format!(
            "http://{address}/theme/package/{key}/assets/style.css?v={wrong_digest}"
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(fallback_gone.status(), reqwest::StatusCode::GONE);

    let missing_http = client
        .get(format!(
            "http://{address}/theme/package/{key}/assets/missing.css?v={digest}"
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(missing_http.status(), reqwest::StatusCode::NOT_FOUND);
}
