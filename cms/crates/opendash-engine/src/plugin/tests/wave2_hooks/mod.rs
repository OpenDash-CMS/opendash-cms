use std::{
    fs,
    io::{Cursor, Write},
    sync::Arc,
    time::Duration,
};

use image::{DynamicImage, ImageFormat};
use serde_json::{Value, json};
use sqlx::SqlitePool;
use tokio::sync::watch;

use super::PluginTestTempDir;
use crate::{
    cache::ExtensionRenderCache, config::RecoveryState, hooks::HookDispatcher, media::MediaStore,
    operations::SiteCoordinator, paths::SitePaths, plugin::PluginManager,
};

mod content_nav_tests;
mod media_taxonomy_tests;
mod seo_edge_tests;

pub(super) fn build_wave2_js_zip(id: &str, manifest_json: &Value, plugin_js: &str) -> Vec<u8> {
    let mut manifest = manifest_json.clone();
    if let Some(obj) = manifest.as_object_mut() {
        obj.entry("id").or_insert_with(|| json!(id));
        obj.entry("version").or_insert_with(|| json!("1.0.0"));
        obj.entry("api_version").or_insert_with(|| json!(1));
        obj.entry("manifest_schema").or_insert_with(|| json!(4));
        obj.entry("min_host_version")
            .or_insert_with(|| json!("0.7.1"));
        obj.entry("name").or_insert_with(|| json!(id));
        obj.entry("entrypoint")
            .or_insert_with(|| json!("plugin.js"));
    }
    let manifest_bytes = serde_json::to_vec_pretty(&manifest).expect("serialize test manifest");
    let mut buf = Vec::new();
    {
        let mut cur = Cursor::new(&mut buf);
        let mut zip = zip::ZipWriter::new(&mut cur);
        let opts = zip::write::SimpleFileOptions::default();
        zip.start_file("manifest.json", opts).unwrap();
        zip.write_all(&manifest_bytes).unwrap();
        zip.start_file("plugin.js", opts).unwrap();
        zip.write_all(plugin_js.as_bytes()).unwrap();
        zip.finish().unwrap();
    }
    buf
}

pub(super) fn tiny_png_bytes(width: u32, height: u32) -> Vec<u8> {
    let img = DynamicImage::new_rgb8(width, height);
    let mut out = Cursor::new(Vec::new());
    img.write_to(&mut out, ImageFormat::Png)
        .expect("encode test png");
    out.into_inner()
}

pub(super) async fn create_test_actor(
    db: &SqlitePool,
    username: &str,
    role: crate::auth::Role,
) -> crate::auth::SessionContext {
    let role_str = match role {
        crate::auth::Role::Admin => "admin",
        crate::auth::Role::Editor => "editor",
    };
    let id =
        sqlx::query("INSERT INTO users (username, password_hash, role) VALUES (?, 'unused', ?)")
            .bind(username)
            .bind(role_str)
            .execute(db)
            .await
            .expect("insert test user")
            .last_insert_rowid();
    let session_id = format!("sess_{id}");
    let token_hash = format!("tok_{id}");
    let expires_at = crate::auth::current_time_secs() + 3600;
    sqlx::query(
        "INSERT INTO sessions (token_hash, user_id, csrf_token, expires_at, session_id) VALUES (?, ?, 'csrf', ?, ?)",
    )
    .bind(&token_hash)
    .bind(id)
    .bind(expires_at)
    .bind(&session_id)
    .execute(db)
    .await
    .expect("insert test session");
    crate::auth::SessionContext {
        user: crate::auth::AuthUser {
            id,
            username: username.to_owned(),
            role,
            email: None,
            totp_enabled: false,
            hub_mode_enabled: false,
        },
        session_id,
        mfa_setup_only: false,
        csrf_token: "csrf".to_owned(),
        token_hash,
        auth_method: crate::auth::AuthMethod::CookieSession,
        token_id: None,
        token_prefix: None,
        bearer_scopes: None,
    }
}

pub(super) struct Wave2TestHarness {
    _tmp: PluginTestTempDir,
    pub db: SqlitePool,
    pub coordinator: Arc<SiteCoordinator>,
    pub recovery: RecoveryState,
    pub pm: Arc<PluginManager>,
    pub hooks: Arc<HookDispatcher>,
    pub media_store: Arc<MediaStore>,
    pub render_cache: ExtensionRenderCache,
    _maint_tx: watch::Sender<bool>,
    shut_tx: watch::Sender<bool>,
}

impl Wave2TestHarness {
    pub async fn new(prefix: &str, safe_mode: bool, with_queue: bool) -> Self {
        let tmp = PluginTestTempDir::new(prefix);
        let root = fs::canonicalize(&tmp.0).unwrap_or_else(|_| tmp.0.clone());
        fs::create_dir_all(root.join("plugins")).unwrap();
        fs::create_dir_all(root.join("themes")).unwrap();
        fs::create_dir_all(root.join("uploads")).unwrap();
        fs::create_dir_all(root.join("database")).unwrap();

        let paths = SitePaths::from_parts(root.clone(), root.join("database/opendash.sqlite"))
            .canonicalize_for_runtime()
            .expect("canonicalize test SitePaths");
        let coordinator = Arc::new(
            SiteCoordinator::acquire(paths.clone()).expect("acquire test SiteCoordinator"),
        );
        let db = crate::storage::init_db(paths.db_path())
            .await
            .expect("init test db");
        let recovery = RecoveryState::new(safe_mode);
        let media_store = Arc::new(MediaStore::new(paths.uploads_dir()));
        let pm = Arc::new(
            PluginManager::with_roots(db.clone(), false, paths.plugins_dir(), paths.secrets_dir())
                .with_recovery_state(recovery.clone())
                .with_media_services(Arc::clone(&media_store), Arc::clone(&coordinator)),
        );
        let (maint_tx, maint_rx) = watch::channel(false);
        let (shut_tx, shut_rx) = watch::channel(false);
        let hooks = if with_queue {
            HookDispatcher::shared_with_async_queue(Arc::clone(&pm), maint_rx, shut_rx)
        } else {
            HookDispatcher::shared_new(Arc::clone(&pm))
        };

        Self {
            _tmp: tmp,
            db,
            coordinator,
            recovery,
            pm,
            hooks,
            media_store,
            render_cache: ExtensionRenderCache::new(),
            _maint_tx: maint_tx,
            shut_tx,
        }
    }

    pub async fn install_and_enable(&self, id: &str, manifest: Value, js: &str) {
        let zip = build_wave2_js_zip(id, &manifest, js);
        self.pm.install_plugin(&zip).await.expect("install plugin");
        self.pm.enable_plugin(id).await.expect("enable plugin");
    }

    pub async fn read_kv_json(&self, plugin_id: &str, key: &str) -> Option<String> {
        sqlx::query_scalar::<_, String>(
            "SELECT value_json FROM plugin_kv WHERE plugin_id = ? AND key = ?",
        )
        .bind(plugin_id)
        .bind(key)
        .fetch_optional(&self.db)
        .await
        .unwrap()
    }

    pub async fn wait_for_kv_json(&self, plugin_id: &str, key: &str, expected: &str) {
        for _ in 0..80 {
            if let Some(val) = self.read_kv_json(plugin_id, key).await
                && val == expected
            {
                return;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        let actual = self.read_kv_json(plugin_id, key).await;
        panic!(
            "timed out waiting for plugin_kv[{plugin_id}/{key}] == {expected:?}, got {actual:?}"
        );
    }
}

impl Drop for Wave2TestHarness {
    fn drop(&mut self) {
        let _ = self.shut_tx.send(true);
    }
}
