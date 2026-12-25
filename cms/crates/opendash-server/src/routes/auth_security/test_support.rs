use std::{
    fs,
    net::SocketAddr,
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::Duration,
};

use axum::{
    Extension, Router,
    extract::ConnectInfo,
    http::{HeaderMap, StatusCode},
    routing::{get, post},
};
use serde_json::{Value, json};

use crate::{
    auth::rate_limit::AuthRateLimiter,
    routes::{auth as auth_routes, contact::ExpectedListenerOrigin, settings, smtp, users},
    secrets::{AuthSecretStore, SecretStore},
    smtp::{MailDeliveryError, MailDeliveryRequest, MailSender, MailTransport, SmtpService},
};

struct TempDirGuard(PathBuf);

impl TempDirGuard {
    fn new(prefix: &str) -> Self {
        static SEQ: AtomicU64 = AtomicU64::new(1);
        let base = fs::canonicalize(std::env::temp_dir()).unwrap_or_else(|_| std::env::temp_dir());
        let dir = base.join(format!(
            "opendash-auth-sec-test-{prefix}-{}-{}",
            std::process::id(),
            SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[derive(Clone, Debug)]
pub(super) struct RecordedMail {
    pub kind: String,
    pub to: String,
    pub body: String,
}

#[derive(Default)]
pub(super) struct RecordingMailSender {
    pub sent: Mutex<Vec<RecordedMail>>,
    pub fail_next: AtomicBool,
}

impl RecordingMailSender {
    pub fn count(&self) -> usize {
        self.sent.lock().unwrap().len()
    }

    pub fn take_all(&self) -> Vec<RecordedMail> {
        std::mem::take(&mut *self.sent.lock().unwrap())
    }
}

impl MailSender for RecordingMailSender {
    fn send_mail<'a>(
        &'a self,
        req: &'a MailDeliveryRequest,
    ) -> std::pin::Pin<
        Box<dyn std::future::Future<Output = Result<(), MailDeliveryError>> + Send + 'a>,
    > {
        Box::pin(async move {
            if self.fail_next.swap(false, Ordering::SeqCst) {
                return Err(MailDeliveryError::failed(
                    "mock_failure",
                    "Simulated mail failure",
                ));
            }
            let kind = match &req.transport {
                MailTransport::Smtp { .. } => "smtp",
                MailTransport::Resend { .. } => "resend",
                MailTransport::Brevo { .. } => "brevo",
                MailTransport::Mailgun { .. } => "mailgun",
                MailTransport::Sendgrid { .. } => "sendgrid",
                MailTransport::Postmark { .. } => "postmark",
            };
            self.sent.lock().unwrap().push(RecordedMail {
                kind: kind.to_string(),
                to: req.message.to.to_string(),
                body: req.message.body.clone(),
            });
            Ok(())
        })
    }
}

pub(super) struct TestSite {
    _tmp: TempDirGuard,
    pub base_url: String,
    pub untrusted_peer_url: String,
    pub recorder: Arc<RecordingMailSender>,
    pub recovery: crate::config::RecoveryState,
    pub client: reqwest::Client,
    tasks: Vec<tokio::task::JoinHandle<()>>,
}

impl Drop for TestSite {
    fn drop(&mut self) {
        for task in &self.tasks {
            task.abort();
        }
    }
}

impl TestSite {
    pub async fn start(trusted_origin: Option<&str>) -> Self {
        let tmp = TempDirGuard::new("route");
        fs::create_dir_all(tmp.0.join("themes")).unwrap();
        fs::create_dir_all(tmp.0.join("plugins")).unwrap();
        fs::create_dir_all(tmp.0.join("uploads")).unwrap();
        let paths = crate::paths::SitePaths::from_parts(
            tmp.0.clone(),
            tmp.0.join("database/opendash.sqlite"),
        )
        .canonicalize_for_runtime()
        .unwrap();
        let coordinator =
            Arc::new(crate::operations::SiteCoordinator::acquire(paths.clone()).unwrap());
        let db = crate::storage::init_db(paths.db_path()).await.unwrap();
        let plugin_manager = Arc::new(crate::plugin::PluginManager::with_roots(
            db.clone(),
            false,
            paths.plugins_dir(),
            paths.secrets_dir(),
        ));
        let hooks = Arc::new(crate::hooks::HookDispatcher::new(plugin_manager.clone()));
        let content_registry = Arc::new(tokio::sync::RwLock::new(
            crate::storage::content::load_content_type_catalog(&db)
                .await
                .unwrap(),
        ));
        let mut runtime_config = crate::config::RuntimeConfigV1::load(&paths).unwrap();
        if let Some(origin) = trusted_origin {
            runtime_config.portable.trusted_public_origin = Some(origin.to_string());
        }
        let recovery = crate::config::RecoveryState::new(false);
        let state = crate::app::AppState {
            db: db.clone(),
            ui_locale: Arc::new(std::sync::RwLock::new(None)),
            plugin_manager,
            hooks,
            media_store: Arc::new(crate::media::MediaStore::new(paths.uploads_dir())),
            content_registry,
            coordinator,
            backup_registry: Arc::new(crate::backup::BackupRuntimeRegistry::new()),
            block_template_cache: crate::page::BlockTemplateCache::global().clone(),
            full_page_cache: Default::default(),
            site_cache_epoch: Arc::clone(crate::cache::SiteCacheEpoch::global()),
            render_cache: Arc::new(crate::cache::ExtensionRenderCache::new()),
            admin_ui_slot_cache: Arc::new(crate::cache::AdminSlotCaches::new()),
            catalog_registry: Arc::new(crate::l10n::CatalogRegistry::new_empty()),
            recovery: recovery.clone(),
            runtime_config: runtime_config.clone(),
            updates_service: Arc::new(crate::updates::UpdatesService::from_env(recovery.clone())),
            data_import_wakeup: crate::data_import::shared_wakeup(),
        };

        let recorder = Arc::new(RecordingMailSender::default());
        let smtp_secrets = SecretStore::new(paths.secrets_dir().join("smtp"));
        let auth_secrets = AuthSecretStore::new(paths.auth_secrets_dir());
        let smtp_service = SmtpService::with_sender_and_recovery(
            db,
            smtp_secrets.clone(),
            recorder.clone(),
            recovery.clone(),
        );
        let limiter = AuthRateLimiter::new();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let base_url = format!("http://127.0.0.1:{port}");

        let router = super::router()
            .route("/api/health", get(crate::routes::health::status))
            .route("/auth/setup", post(auth_routes::auth_setup))
            .route("/auth/login", post(auth_routes::auth_login))
            .route("/auth/me", get(auth_routes::auth_me))
            .route(
                "/api/admin/users",
                get(users::user_list).post(users::user_create),
            )
            .route(
                "/api/admin/settings/smtp",
                get(smtp::get_smtp_settings).put(smtp::put_smtp_settings),
            )
            .route(
                "/api/admin/settings/public",
                get(settings::public_get).put(settings::public_put),
            )
            .merge(crate::routes::auth_tokens::router())
            .merge(crate::routes::api_v1::overview::router())
            .layer(Extension(crate::routes::themes::ThemeStoreRoot(
                paths.themes_dir(),
            )))
            .layer(Extension(recovery.clone()))
            .layer(Extension(smtp_secrets))
            .layer(Extension(auth_secrets))
            .layer(Extension(smtp_service.clone()))
            .layer(Extension(limiter.clone()))
            .layer(Extension(ExpectedListenerOrigin(base_url.clone())))
            .layer(Extension(runtime_config))
            .with_state(state.clone());

        let peer_listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let untrusted_peer_url = format!(
            "http://127.0.0.1:{}",
            peer_listener.local_addr().unwrap().port()
        );
        let peer_router = Router::new()
            .route(
                "/auth/password-reset/request",
                post(super::auth_password_reset_request),
            )
            .layer(Extension(ConnectInfo(SocketAddr::from((
                [203, 0, 113, 9],
                5555,
            )))))
            .layer(Extension(limiter))
            .layer(Extension(smtp_service))
            .layer(Extension(ExpectedListenerOrigin(
                untrusted_peer_url.clone(),
            )))
            .with_state(state);

        let t1 = tokio::spawn(async move {
            let _ = axum::serve(
                listener,
                router.into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await;
        });
        let t2 = tokio::spawn(async move {
            let _ = axum::serve(peer_listener, peer_router).await;
        });

        Self {
            _tmp: tmp,
            base_url,
            untrusted_peer_url,
            recorder,
            recovery,
            client: reqwest::Client::new(),
            tasks: vec![t1, t2],
        }
    }

    pub async fn req(
        &self,
        method: reqwest::Method,
        path: &str,
        cookie: Option<&str>,
        csrf: Option<&str>,
        if_match: Option<&str>,
        extra: &[(&str, &str)],
        body: Option<Value>,
    ) -> (StatusCode, HeaderMap, Value) {
        let url = if path.starts_with("http") {
            path.to_string()
        } else {
            format!("{}{path}", self.base_url)
        };
        let mut r = self.client.request(method, url);
        if let Some(c) = cookie {
            r = r.header("Cookie", c);
        }
        if let Some(t) = csrf {
            r = r.header("X-CSRF-Token", t);
        }
        if let Some(m) = if_match {
            r = r.header("If-Match", m);
        }
        for (k, v) in extra {
            r = r.header(*k, *v);
        }
        if let Some(b) = body {
            r = r.json(&b);
        }
        let resp = r.send().await.unwrap();
        let status = resp.status();
        let headers = resp.headers().clone();
        let text = resp.text().await.unwrap_or_default();
        let val = serde_json::from_str(&text).unwrap_or_else(|_| json!({ "raw": text }));
        (status, headers, val)
    }

    pub async fn wait_for_mails(&self, expected: usize) -> Vec<RecordedMail> {
        for _ in 0..80 {
            if self.recorder.count() >= expected {
                return self.recorder.take_all();
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!(
            "timed out waiting for {expected} emails, got {}",
            self.recorder.count()
        );
    }
}

pub(super) fn extract_reset_token(body: &str) -> (&str, String) {
    let idx = body
        .find("/admin/#/reset-password?token=")
        .expect("reset URL present");
    let origin_start = body[..idx].rfind("http").expect("origin scheme present");
    let origin = &body[origin_start..idx];
    let tok_start = idx + "/admin/#/reset-password?token=".len();
    let token: String = body[tok_start..]
        .chars()
        .take_while(|c| c.is_ascii_hexdigit())
        .collect();
    assert_eq!(token.len(), 64);
    (origin, token)
}

pub(super) async fn setup_admin_and_login(site: &TestSite) -> (String, String) {
    let (s, _, _) = site.req(
        reqwest::Method::POST,
        "/auth/setup",
        None,
        None,
        None,
        &[],
        Some(json!({ "username": "admin", "password": "AdminPassword123!", "email": "admin@example.com" })),
    ).await;
    assert_eq!(s, StatusCode::CREATED);
    let (ls, lh, lv) = site
        .req(
            reqwest::Method::POST,
            "/auth/login",
            None,
            None,
            None,
            &[],
            Some(json!({ "username": "admin", "password": "AdminPassword123!" })),
        )
        .await;
    assert_eq!(ls, StatusCode::OK);
    let cookie = lh
        .get_all(reqwest::header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .find_map(|s| s.split(';').next().map(|kv| kv.to_string()))
        .unwrap();
    (cookie, lv["csrf_token"].as_str().unwrap().to_string())
}
