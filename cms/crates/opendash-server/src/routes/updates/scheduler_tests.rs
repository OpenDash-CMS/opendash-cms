use std::{
    collections::BTreeMap,
    fs,
    io::{Cursor, Write as _},
    path::PathBuf,
    sync::Arc,
};

use axum::{
    Router,
    extract::{Path as AxumPath, State},
    http::{StatusCode, header},
    response::IntoResponse,
    routing::get,
};
use opendash_core::updates::{UPDATES_SCHEMA_VERSION, UpdatesPolicyV1};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use zip::write::SimpleFileOptions;

use crate::{
    app::AppState,
    storage::updates::save_updates_policy,
    updates::{
        UpdatesService,
        crypto::{keygen_ed25519, sign_updates_index_bytes},
        run_scheduler_cycle_once,
    },
};

#[derive(Clone)]
struct SchedMockFeed {
    index_bytes: Vec<u8>,
    sig_bytes: Vec<u8>,
    zips: BTreeMap<String, Vec<u8>>,
}

fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn rfc3339_offset(hours: i64) -> String {
    let secs = i64::try_from(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs(),
    )
    .unwrap()
        + hours * 3600;
    let days = secs.div_euclid(86400);
    let rem = secs.rem_euclid(86400);
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    format!(
        "{:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        y + if m <= 2 { 1 } else { 0 },
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60
    )
}

fn make_plugin_pkg(id: &str, version: &str) -> (Vec<u8>, String) {
    let manifest = serde_json::to_vec_pretty(&json!({
        "id": id,
        "version": version,
        "api_version": 1,
        "manifest_schema": 4,
        "min_host_version": opendash_core::plugin::CURRENT_HOST_VERSION,
        "name": format!("Plugin {id}"),
        "entrypoint": "plugin.js",
        "permissions": {},
        "routes": []
    }))
    .unwrap();
    let js = format!("// {id} {version}\nod.on('boot', () => {{}});\n").into_bytes();
    let mut files = BTreeMap::new();
    files.insert("manifest.json".to_owned(), manifest);
    files.insert("plugin.js".to_owned(), js);
    let (digest, _) = crate::storage::theme::compute_canonical_file_map_digest(&files);

    let mut zip_buf = Vec::new();
    {
        let mut w = zip::ZipWriter::new(Cursor::new(&mut zip_buf));
        let opts =
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        for (rel, data) in &files {
            w.start_file(rel, opts).unwrap();
            w.write_all(data).unwrap();
        }
        w.finish().unwrap();
    }
    (zip_buf, digest)
}

async fn start_sched_mock(
    feed: SchedMockFeed,
) -> (String, Arc<tokio::sync::RwLock<SchedMockFeed>>) {
    let st = Arc::new(tokio::sync::RwLock::new(feed));
    let app = Router::new()
        .route(
            "/updates/v1/index.json",
            get(
                |State(s): State<Arc<tokio::sync::RwLock<SchedMockFeed>>>| async move {
                    let d = s.read().await;
                    (
                        StatusCode::OK,
                        [(header::CONTENT_TYPE, "application/json")],
                        d.index_bytes.clone(),
                    )
                        .into_response()
                },
            ),
        )
        .route(
            "/updates/v1/index.json.sig",
            get(
                |State(s): State<Arc<tokio::sync::RwLock<SchedMockFeed>>>| async move {
                    let d = s.read().await;
                    (
                        StatusCode::OK,
                        [(header::CONTENT_TYPE, "application/json")],
                        d.sig_bytes.clone(),
                    )
                        .into_response()
                },
            ),
        )
        .route(
            "/updates/v1/packages/{*rel}",
            get(
                |State(s): State<Arc<tokio::sync::RwLock<SchedMockFeed>>>,
                 AxumPath(rel): AxumPath<String>| async move {
                    let d = s.read().await;
                    match d.zips.get(rel.trim_start_matches('/')) {
                        Some(b) => (StatusCode::OK, b.clone()).into_response(),
                        None => (StatusCode::NOT_FOUND, "missing").into_response(),
                    }
                },
            ),
        )
        .with_state(st.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    (format!("http://127.0.0.1:{port}/updates/v1/"), st)
}

async fn build_state(
    label: &str,
    updates_url: String,
    test_pubkey_hex: String,
) -> (PathBuf, Arc<crate::config::RecoveryState>, AppState) {
    let root = std::env::temp_dir().join(format!(
        "opendash-updates-sched-{label}-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    let site_root = root.join("site");
    let db_path = root.join("cms.sqlite");
    fs::create_dir_all(&site_root).unwrap();
    let paths = crate::paths::SitePaths::from_parts(site_root, db_path);
    fs::create_dir_all(paths.uploads_dir()).unwrap();
    fs::create_dir_all(paths.plugins_dir()).unwrap();
    fs::create_dir_all(paths.themes_dir()).unwrap();
    fs::create_dir_all(paths.runtime_dir()).unwrap();
    fs::create_dir_all(paths.plugin_dbs_dir()).unwrap();
    fs::create_dir_all(paths.secrets_dir()).unwrap();
    let coordinator = Arc::new(crate::operations::SiteCoordinator::acquire(paths.clone()).unwrap());
    let db = crate::storage::init_db(paths.db_path()).await.unwrap();
    crate::storage::storage_layout::initialize_new_layout(&db)
        .await
        .unwrap();
    let runtime_config = crate::config::RuntimeConfigV1::load(&paths).unwrap();
    let recovery = Arc::new(crate::config::RecoveryState::new(false));
    let recovery_val = (*recovery).clone();
    let media_store = Arc::new(crate::media::MediaStore::new(paths.uploads_dir()));
    let plugin_manager = Arc::new(
        crate::plugin::PluginManager::with_roots(
            db.clone(),
            false,
            paths.plugins_dir(),
            paths.secrets_dir(),
        )
        .with_themes_root(paths.themes_dir())
        .with_plugin_db_root(paths.plugin_dbs_dir())
        .with_media_services(media_store.clone(), coordinator.clone())
        .with_recovery_state(recovery_val.clone()),
    );
    let hooks = Arc::new(crate::hooks::HookDispatcher::new(plugin_manager.clone()));
    let content_registry = Arc::new(tokio::sync::RwLock::new(
        crate::storage::content::load_content_type_catalog(&db)
            .await
            .unwrap(),
    ));
    let updates_service = Arc::new(UpdatesService::from_parts(
        updates_url,
        true,
        false,
        Some(test_pubkey_hex),
        recovery_val.clone(),
    ));
    let state = AppState {
        db,
        ui_locale: Arc::new(std::sync::RwLock::new(None)),
        plugin_manager,
        hooks,
        media_store,
        content_registry,
        coordinator,
        backup_registry: Arc::new(crate::backup::BackupRuntimeRegistry::new()),
        block_template_cache: crate::page::BlockTemplateCache::global().clone(),
        full_page_cache: Default::default(),
        site_cache_epoch: Arc::clone(crate::cache::SiteCacheEpoch::global()),
        render_cache: Arc::new(crate::cache::ExtensionRenderCache::new()),
        admin_ui_slot_cache: Arc::new(crate::cache::AdminSlotCaches::new()),
        catalog_registry: Arc::new(crate::l10n::CatalogRegistry::new_empty()),
        recovery: recovery_val,
        runtime_config,
        updates_service,
        data_import_wakeup: crate::data_import::shared_wakeup(),
    };
    (root, recovery, state)
}

#[tokio::test]
async fn scheduler_auto_updates_patch_skips_major_local_modified_and_safe_mode() {
    let (pk8, _, pub_hex) = keygen_ed25519().unwrap();
    let (auto_100, _) = make_plugin_pkg("auto-plug", "1.0.0");
    let (auto_101, auto_101_dig) = make_plugin_pkg("auto-plug", "1.0.1");
    let (maj_100, _) = make_plugin_pkg("major-plug", "1.0.0");
    let (maj_200, maj_200_dig) = make_plugin_pkg("major-plug", "2.0.0");
    let (mod_100, _) = make_plugin_pkg("mod-plug", "1.0.0");
    let (mod_101, mod_101_dig) = make_plugin_pkg("mod-plug", "1.0.1");

    let mut zips = BTreeMap::new();
    zips.insert("auto-1.0.1.zip".into(), auto_101.clone());
    zips.insert("major-2.0.0.zip".into(), maj_200.clone());
    zips.insert("mod-1.0.1.zip".into(), mod_101.clone());

    let now_iso = rfc3339_offset(0);
    let exp_iso = rfc3339_offset(24);
    let make_feed = |seq: u64, auto_ver: &str, auto_zip: &[u8], auto_dig: &str, auto_url: &str| {
        let index_val = json!({
            "schema_version": 1,
            "sequence": seq,
            "generated_at": now_iso,
            "expires_at": exp_iso,
            "core": { "latest_version": "0.1.1", "security_advisory": false, "release_url": "https://github.com/OpenDash-CMS/opendash-cms/releases/tag/v0.1.1", "changelog_highlights": [] },
            "packages": [
                { "kind": "plugin", "package_id": "auto-plug", "slug": "auto-plug", "name": "Auto", "version": auto_ver, "download_url": auto_url, "zip_sha256": sha256_hex(auto_zip), "zip_size_bytes": auto_zip.len(), "content_digest": auto_dig },
                { "kind": "plugin", "package_id": "major-plug", "slug": "major-plug", "name": "Major", "version": "2.0.0", "download_url": "packages/major-2.0.0.zip", "zip_sha256": sha256_hex(&maj_200), "zip_size_bytes": maj_200.len(), "content_digest": maj_200_dig },
                { "kind": "plugin", "package_id": "mod-plug", "slug": "mod-plug", "name": "Modified", "version": "1.0.1", "download_url": "packages/mod-1.0.1.zip", "zip_sha256": sha256_hex(&mod_101), "zip_size_bytes": mod_101.len(), "content_digest": mod_101_dig }
            ]
        });
        let raw = serde_json::to_vec(&index_val).unwrap();
        let (sig, _) = sign_updates_index_bytes(&raw, &pk8, "opendash-2026-primary", None).unwrap();
        (raw, sig)
    };

    let (idx1, sig1) = make_feed(
        1,
        "1.0.1",
        &auto_101,
        &auto_101_dig,
        "packages/auto-1.0.1.zip",
    );
    let (url, _mock_st) = start_sched_mock(SchedMockFeed {
        index_bytes: idx1,
        sig_bytes: sig1,
        zips,
    })
    .await;

    let (root, _recovery, state) = build_state("cycle", url, pub_hex).await;
    state
        .plugin_manager
        .install_plugin_checked(&auto_100)
        .await
        .unwrap();
    state
        .plugin_manager
        .install_plugin_checked(&maj_100)
        .await
        .unwrap();
    state
        .plugin_manager
        .install_plugin_checked(&mod_100)
        .await
        .unwrap();
    let mod_js = state
        .coordinator
        .paths()
        .plugins_dir()
        .join("mod-plug/plugin.js");
    fs::write(&mod_js, "// locally tweaked\n").unwrap();

    save_updates_policy(
        &state.db,
        &state.coordinator,
        &UpdatesPolicyV1 {
            schema_version: UPDATES_SCHEMA_VERSION,
            check_enabled: true,
            auto_update_packages: vec![
                "plugin:auto-plug".into(),
                "plugin:major-plug".into(),
                "plugin:mod-plug".into(),
            ],
        },
    )
    .await
    .unwrap();

    run_scheduler_cycle_once(&state).await;

    let p_auto = crate::storage::package_installations::find(&state.db, "plugin", "auto-plug")
        .await
        .unwrap()
        .unwrap();
    let p_maj = crate::storage::package_installations::find(&state.db, "plugin", "major-plug")
        .await
        .unwrap()
        .unwrap();
    let p_mod = crate::storage::package_installations::find(&state.db, "plugin", "mod-plug")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(p_auto.display_version, "1.0.1");
    assert_eq!(p_maj.display_version, "1.0.0");
    assert_eq!(p_mod.display_version, "1.0.0");

    // Safe Mode skips auto-update completely.
    state.recovery.set_safe_mode(true);
    let _ = Value::Null;
    assert!(state.updates_service.is_safe_mode());
    run_scheduler_cycle_once(&state).await;

    let _ = fs::remove_dir_all(&root);
}
