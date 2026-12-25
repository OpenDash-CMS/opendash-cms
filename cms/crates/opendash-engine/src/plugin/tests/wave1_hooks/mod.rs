use std::{
    fs,
    future::Future,
    io::{Cursor, Write},
    pin::Pin,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use serde_json::{Value, json};
use sqlx::SqlitePool;
use tokio::sync::watch;

use super::{PluginTestTempDir, create_test_db};
use crate::{
    cache::AdminSlotCaches,
    config::RecoveryState,
    hooks::HookDispatcher,
    media::MediaStore,
    operations::SiteCoordinator,
    paths::SitePaths,
    plugin::PluginManager,
    secrets::SecretStore,
    smtp::{MailDeliveryError, MailDeliveryRequest, MailSender, SmtpService},
    storage::smtp::{SmtpSettingsUpdate, put_smtp_settings_cas},
};

mod auth_mail_tests;
mod slots_tests;

pub(super) fn build_wave1_js_zip(id: &str, manifest_json: &Value, plugin_js: &str) -> Vec<u8> {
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

#[derive(Default)]
pub(super) struct MockMailSender {
    pub sent: Mutex<Vec<MailDeliveryRequest>>,
    pub fail_next: AtomicBool,
}

impl MockMailSender {
    pub fn sent_count(&self) -> usize {
        self.sent.lock().unwrap().len()
    }

    pub fn take_sent(&self) -> Vec<MailDeliveryRequest> {
        std::mem::take(&mut *self.sent.lock().unwrap())
    }
}

impl MailSender for MockMailSender {
    fn send_mail<'a>(
        &'a self,
        req: &'a MailDeliveryRequest,
    ) -> Pin<Box<dyn Future<Output = Result<(), MailDeliveryError>> + Send + 'a>> {
        Box::pin(async move {
            if self.fail_next.swap(false, Ordering::SeqCst) {
                return Err(MailDeliveryError::failed(
                    "mock_smtp_error",
                    "Simulated transport failure",
                ));
            }
            self.sent.lock().unwrap().push(req.clone());
            Ok(())
        })
    }
}

pub(super) struct Wave1TestHarness {
    _tmp: PluginTestTempDir,
    pub db: SqlitePool,
    _coordinator: Arc<SiteCoordinator>,
    pub pm: Arc<PluginManager>,
    pub hooks: Arc<HookDispatcher>,
    pub smtp: Arc<SmtpService>,
    pub mail_sender: Arc<MockMailSender>,
    pub caches: AdminSlotCaches,
    _maint_tx: watch::Sender<bool>,
    shut_tx: watch::Sender<bool>,
}

impl Wave1TestHarness {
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
        let db = create_test_db().await;
        let recovery = RecoveryState::new(safe_mode);
        let mail_sender = Arc::new(MockMailSender::default());
        let smtp = Arc::new(SmtpService::with_sender_and_recovery(
            db.clone(),
            SecretStore::new(paths.secrets_dir().join("smtp")),
            mail_sender.clone(),
            recovery.clone(),
        ));
        let media_store = Arc::new(MediaStore::new(paths.uploads_dir()));
        let pm = Arc::new(
            PluginManager::with_roots(db.clone(), false, paths.plugins_dir(), paths.secrets_dir())
                .with_recovery_state(recovery)
                .with_media_services(media_store, Arc::clone(&coordinator))
                .with_smtp_service(Arc::clone(&smtp)),
        );
        let (maint_tx, maint_rx) = watch::channel(false);
        let (shut_tx, shut_rx) = watch::channel(false);
        let hooks = if with_queue {
            HookDispatcher::shared_with_async_queue(Arc::clone(&pm), maint_rx, shut_rx)
        } else {
            HookDispatcher::shared_new(Arc::clone(&pm))
        };
        smtp.attach_dispatcher(&hooks);
        smtp.attach_coordinator(&coordinator);

        Self {
            _tmp: tmp,
            db,
            _coordinator: coordinator,
            pm,
            hooks,
            smtp,
            mail_sender,
            caches: AdminSlotCaches::new(),
            _maint_tx: maint_tx,
            shut_tx,
        }
    }

    pub async fn install_and_enable(&self, id: &str, manifest: Value, js: &str) {
        let zip = build_wave1_js_zip(id, &manifest, js);
        self.pm.install_plugin(&zip).await.expect("install plugin");
        self.pm.enable_plugin(id).await.expect("enable plugin");
    }

    pub async fn seed_smtp(&self, enabled: bool) {
        let current = crate::storage::smtp::get_smtp_settings(&self.db)
            .await
            .expect("read smtp settings");
        put_smtp_settings_cas(
            &self.db,
            current.version,
            SmtpSettingsUpdate {
                enabled,
                provider: opendash_core::mail::MailProviderKind::Smtp,
                provider_config: opendash_core::mail::MailProviderConfig::default(),
                host: "127.0.0.1".into(),
                port: 2525,
                tls_mode: crate::storage::smtp::TlsMode::Starttls,
                username: String::new(),
                secret_ref: None,
                from_address: "cms@example.com".into(),
                recipient_address: "admin@example.com".into(),
            },
        )
        .await
        .expect("seed smtp settings");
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

impl Drop for Wave1TestHarness {
    fn drop(&mut self) {
        let _ = self.shut_tx.send(true);
    }
}
