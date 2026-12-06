//! Scoped response-adapter qualification, not a full network/authorization benchmark.
use super::*;
use crate::l10n::{
    CatalogRegistry, L10nScope,
    metadata_sources::{reset_source_queries_for_test, source_queries_for_test},
};
use axum::response::IntoResponse;
use opendash_core::field_schema::{FieldContext, FieldSpec, validate_field_specs};
use serde_json::json;
use std::{collections::BTreeMap, sync::Arc, time::Instant};

async fn fixture() -> (std::path::PathBuf, AppState, Vec<Value>) {
    let root = std::env::temp_dir().join(format!(
        "opendash-i18n-middleware-{}",
        crate::auth::generate_random_token()
    ));
    std::fs::create_dir_all(&root).unwrap();
    let root = std::fs::canonicalize(root).unwrap();
    let paths = crate::paths::SitePaths::from_parts(root.clone(), root.join("site.sqlite"));
    for dir in [
        paths.uploads_dir(),
        paths.plugins_dir(),
        paths.runtime_dir(),
        paths.themes_dir(),
    ] {
        std::fs::create_dir_all(dir).unwrap();
    }
    let coordinator = Arc::new(crate::operations::SiteCoordinator::acquire(paths.clone()).unwrap());
    let db = crate::storage::init_db(paths.db_path()).await.unwrap();
    crate::storage::storage_layout::initialize_new_layout(&db)
        .await
        .unwrap();
    crate::storage::theme::ensure_default_starter_theme(&db, &paths.themes_dir())
        .await
        .unwrap();
    let installed = crate::storage::package_installations::find(&db, "theme", "opendash-starter")
        .await
        .unwrap()
        .expect("Production startup must register the current package");
    let installed_blocks: Value = serde_json::from_str(&installed.blocks_json).unwrap();
    assert_eq!(installed_blocks.as_object().unwrap().len(), 26);
    let recovery = crate::config::RecoveryState::new(false);
    let plugins = Arc::new(crate::plugin::PluginManager::new(db.clone(), false));
    let registry = Arc::new(CatalogRegistry::new_empty());
    let files = crate::builtin_themes::builtin_starter_theme_files();
    let po = std::str::from_utf8(&files["languages/opendash-starter-vi.po"]).unwrap();
    registry
        .reload_from_site_paths(
            &paths,
            BTreeMap::from([("vi".into(), crate::l10n::embedded_vi_mo().to_vec())]),
            BTreeMap::from([(
                (L10nScope::Theme, "opendash-starter".into(), "vi".into()),
                opendash_core::l10n::compile_po_to_mo(po).unwrap(),
            )]),
            BTreeMap::new(),
        )
        .unwrap();
    assert_eq!(registry.snapshot().catalogs.len(), 2);
    let state = AppState {
        content_registry: Arc::new(tokio::sync::RwLock::new(
            crate::storage::content::load_content_type_catalog(&db)
                .await
                .unwrap(),
        )),
        db,
        ui_locale: Arc::new(std::sync::RwLock::new(Some("vi".into()))),
        hooks: Arc::new(crate::hooks::HookDispatcher::new(plugins.clone())),
        plugin_manager: plugins,
        media_store: Arc::new(crate::media::MediaStore::new(paths.uploads_dir())),
        coordinator,
        backup_registry: Arc::new(crate::backup::BackupRuntimeRegistry::new()),
        block_template_cache: crate::page::BlockTemplateCache::global().clone(),
        site_cache_epoch: crate::cache::SiteCacheEpoch::global().clone(),
        render_cache: Arc::new(crate::cache::ExtensionRenderCache::new()),
        catalog_registry: registry,
        recovery: recovery.clone(),
        runtime_config: crate::config::RuntimeConfigV1::load(&paths).unwrap(),
        updates_service: Arc::new(crate::updates::UpdatesService::from_env(recovery)),
    };
    let mut raw: Vec<Value> = crate::storage::page::embedded_core_block_defs()
        .values()
        .map(|b| json!({"owner_kind":"core","schema":b.schema.schema}))
        .collect();
    for (name, bytes) in files
        .iter()
        .filter(|(name, _)| name.ends_with("/block.json"))
    {
        let schema: opendash_core::block_schema::BlockSchema =
            serde_json::from_slice(bytes).unwrap_or_else(|e| panic!("{name}: {e}"));
        raw.push(json!({"owner_kind":"theme","owner_id":"opendash-starter","schema":schema}));
    }
    assert_eq!(raw.len(), 74);
    (root, state, raw)
}

async fn response(state: &AppState, raw: &[Value], overlay: bool) -> (Vec<u8>, usize) {
    reset_source_queries_for_test();
    // Both paths start at the same authorized DTO and serialize its route response.
    let original = axum::Json(json!({"items":raw})).into_response();
    let adapted = if overlay {
        project_response(
            state,
            "/api/admin/builder/blocks",
            original,
            state.site_cache_epoch.current(),
        )
        .await
        .unwrap_or_else(|_| panic!("Unexpected epoch change in isolated qualification"))
    } else {
        original
    };
    let bytes = axum::body::to_bytes(adapted.into_body(), 8 * 1024 * 1024)
        .await
        .unwrap()
        .to_vec();
    (bytes, source_queries_for_test())
}

async fn measure(state: &AppState, raw: &[Value]) -> Value {
    let original = serde_json::to_value(raw).unwrap();
    let mut samples = [Vec::new(), Vec::new()];
    let mut sizes = [0, 0];
    let mut keys = 0;
    for iteration in 0..120 {
        // Alternate order to reduce systematic warmup/host-load bias.
        for index in if iteration % 2 == 0 { [0, 1] } else { [1, 0] } {
            let start = Instant::now();
            let (bytes, queries) = response(state, raw, index == 1).await;
            let elapsed = start.elapsed().as_secs_f64() * 1000.;
            assert_eq!(queries, 0, "Warm projection must not query per label");
            if iteration >= 20 {
                samples[index].push(elapsed);
            }
            sizes[index] = bytes.len();
            if index == 1 && iteration == 119 {
                let mut projected: Value = serde_json::from_slice(&bytes).unwrap();
                for item in projected["items"].as_array_mut().unwrap() {
                    if let Some(display) = item.as_object_mut().unwrap().remove("display_i18n") {
                        keys += display["labels"].as_object().unwrap().len();
                    }
                }
                assert_eq!(
                    projected["items"], original,
                    "Adapter changed a raw DTO leaf"
                );
            }
            std::hint::black_box(bytes);
        }
    }
    for values in &mut samples {
        values.sort_by(f64::total_cmp);
    }
    json!({"raw":{"p50_ms":samples[0][49],"p95_ms":samples[0][94],"bytes":sizes[0]},
        "overlay":{"p50_ms":samples[1][49],"p95_ms":samples[1][94],"bytes":sizes[1],"keys":keys},
        "observed_warm_source_queries_per_response":0})
}

#[tokio::test]
#[ignore = "Run isolated with --include-ignored; uses the process-wide source cache and epoch"]
async fn qualify_metadata_response_with_real_catalogs_and_observed_source_queries() {
    let (root, state, raw) = fixture().await;
    let (cold, cold_queries) = response(&state, &raw, true).await;
    assert_eq!(
        cold_queries, 2,
        "One real package-list query per kind on cold cache"
    );
    let cold_json: Value = serde_json::from_slice(&cold).unwrap();
    let theme_items: Vec<_> = cold_json["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|item| item["owner_kind"] == "theme")
        .collect();
    assert_eq!(theme_items.len(), 26);
    assert!(
        theme_items.iter().all(|item| item["display_i18n"]["labels"]
            .as_object()
            .is_some_and(|labels| !labels.is_empty())),
        "Every installed Starter schema must participate in the qualification"
    );
    assert!(cold_json["items"].as_array().unwrap().iter().any(|item| {
        item["display_i18n"]["labels"]
            .as_object()
            .is_some_and(|labels| {
                labels
                    .values()
                    .any(|text| text == "Lưu" || text == "Văn bản")
            })
    }));
    let comparison = measure(&state, &raw[..73]).await;
    let current = measure(&state, &raw).await;
    let options: Vec<Value> = (0..100)
        .map(|i| json!({"value":format!("v{i}"),"label":"Save"}))
        .collect();
    let leaves: Vec<Value> = (0..48)
        .map(|i| json!({"type":"select","key":format!("f{i}"),"label":"Save","options":options}))
        .collect();
    let fields: Vec<FieldSpec> = serde_json::from_value(json!([{"type":"group","key":"outer","label":"Save","fields":[{"type":"group","key":"inner","label":"Save","fields":leaves}]}])).unwrap();
    validate_field_specs(&fields, FieldContext::StudioBlock).unwrap();
    let maximum = measure(
        &state,
        &[json!({"owner":{"kind":"core"},"schema":{"fields":fields},"values":{"label":"Save"}})],
    )
    .await;
    assert_eq!(maximum["overlay"]["keys"], 4850);
    println!(
        "I18N_MIDDLEWARE_BENCH {}",
        json!({
        "measurement":"real response serialization + buffering/parsing + catalog view + adapter + final serialization; no network/ACL",
        "profile":std::env::var("OPENDASH_I18N_BENCH_PROFILE").unwrap_or_else(|_| "default-test".into()),
        "locale":"vi","populated_catalogs":2,"warmup_pairs":20,"measured_pairs":100,
        "observed_cold_source_queries":cold_queries,"comparison73":comparison,"current74":current,"maximum":maximum})
    );
    state.db.close().await;
    drop(state);
    std::fs::remove_dir_all(root).unwrap();
}
