use std::{
    net::SocketAddr,
    path::PathBuf,
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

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
    storage::{self, theme::compute_canonical_file_map_digest},
};
use opendash_server::{
    app::build_router_with_themes_root, routes::themes::package_assets::legacy_asset,
};

struct TempSite {
    root: PathBuf,
}

impl TempSite {
    fn new() -> Self {
        let root = std::fs::canonicalize(std::env::temp_dir())
            .unwrap()
            .join(format!(
                "od-legacy-theme-assets-{}-{}",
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
async fn legacy_theme_asset_http_wrapper_and_route_serve_calendar_fallback_assets() {
    let site = TempSite::new();
    let paths = SitePaths::from_parts(
        site.root.clone(),
        site.root.join("database/opendash.sqlite"),
    );
    let coordinator = Arc::new(SiteCoordinator::acquire(paths.clone()).unwrap());
    let db = storage::init_db(paths.db_path()).await.unwrap();
    storage::storage_layout::initialize_new_layout(&db)
        .await
        .unwrap();
    storage::theme::ensure_default_starter_theme(&db, &paths.themes_dir())
        .await
        .unwrap();
    std::fs::create_dir_all(paths.uploads_dir()).unwrap();
    std::fs::create_dir_all(paths.plugins_dir()).unwrap();
    std::fs::create_dir_all(paths.runtime_dir()).unwrap();

    let (digest, _) = compute_canonical_file_map_digest(&builtin_starter_theme_files());
    let fallback_digest = format!("fallback-{digest}");

    let direct = legacy_asset(
        &db,
        &paths.themes_dir(),
        &fallback_digest,
        "assets/style.css",
    )
    .await
    .unwrap();
    assert_eq!(direct.status(), axum::http::StatusCode::OK);

    let missing = legacy_asset(
        &db,
        &paths.themes_dir(),
        &fallback_digest,
        "assets/missing.css",
    )
    .await;
    assert!(missing.is_err());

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
        site_cache_epoch: Arc::clone(SiteCacheEpoch::global()),
        render_cache: Arc::new(ExtensionRenderCache::new()),
        catalog_registry: Arc::new(CatalogRegistry::new_empty()),
        recovery: recovery.clone(),
        runtime_config: RuntimeConfigV1::load(&paths).unwrap(),
        updates_service: Arc::new(opendash_engine::updates::UpdatesService::from_env(recovery)),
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
    let resp = client
        .get(format!(
            "http://{address}/theme/{fallback_digest}/assets/style.css"
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), reqwest::StatusCode::OK);
    assert!(resp.text().await.unwrap().len() > 0);
}
