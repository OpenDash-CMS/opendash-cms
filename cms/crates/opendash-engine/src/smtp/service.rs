use std::sync::{Arc, OnceLock, Weak};

use axum::http::StatusCode;
use opendash_core::admin_ui_slots::MailCategory;
use opendash_core::hooks::HookEvent;
use opendash_core::mail::{
    MailProviderConfig, MailProviderKind, validate_http_api_key, validate_mailgun_domain,
};
use sqlx::SqlitePool;
use tokio::sync::Semaphore;

use super::{
    CompositeMailSender, MailDeliveryRequest, MailMessage, MailSender, MailTransport,
    SMTP_MAX_CONCURRENT_SENDS, SMTP_TOTAL_DEADLINE, mail_hooks, validate_mailbox,
    validate_smtp_host,
};
use crate::{
    error::{ApiError, ApiResult},
    hooks::HookDispatcher,
    operations::SiteCoordinator,
    secrets::SecretStore,
    storage::smtp::{
        self as smtp_store, NotificationAttemptFull, NotificationAttemptPublic, TlsMode,
    },
};

#[derive(Clone)]
pub struct SmtpService {
    pub(super) db: SqlitePool,
    secrets: SecretStore,
    pub(super) permits: Arc<Semaphore>,
    pub(super) sender: Arc<dyn MailSender>,
    pub(super) recovery: crate::config::RecoveryState,
    pub(super) dispatcher: Arc<OnceLock<Weak<HookDispatcher>>>,
    pub(super) coordinator: Arc<OnceLock<Weak<SiteCoordinator>>>,
}

impl SmtpService {
    pub fn new(db: SqlitePool, secrets: SecretStore) -> Self {
        Self::with_recovery_state(db, secrets, crate::config::RecoveryState::new(false))
    }

    pub fn with_recovery_state(
        db: SqlitePool,
        secrets: SecretStore,
        recovery: crate::config::RecoveryState,
    ) -> Self {
        Self {
            db,
            secrets,
            permits: Arc::new(Semaphore::new(SMTP_MAX_CONCURRENT_SENDS)),
            sender: Arc::new(CompositeMailSender::new()),
            recovery,
            dispatcher: Arc::new(OnceLock::new()),
            coordinator: Arc::new(OnceLock::new()),
        }
    }

    #[cfg(test)]
    pub fn with_sender(db: SqlitePool, secrets: SecretStore, sender: Arc<dyn MailSender>) -> Self {
        Self::with_sender_and_recovery(
            db,
            secrets,
            sender,
            crate::config::RecoveryState::new(false),
        )
    }

    pub fn with_sender_and_recovery(
        db: SqlitePool,
        secrets: SecretStore,
        sender: Arc<dyn MailSender>,
        recovery: crate::config::RecoveryState,
    ) -> Self {
        Self {
            db,
            secrets,
            permits: Arc::new(Semaphore::new(SMTP_MAX_CONCURRENT_SENDS)),
            sender,
            recovery,
            dispatcher: Arc::new(OnceLock::new()),
            coordinator: Arc::new(OnceLock::new()),
        }
    }

    pub fn attach_dispatcher(&self, dispatcher: &Arc<HookDispatcher>) {
        let _ = self.dispatcher.set(Arc::downgrade(dispatcher));
    }

    pub fn attach_coordinator(&self, coordinator: &Arc<SiteCoordinator>) {
        let _ = self.coordinator.set(Arc::downgrade(coordinator));
    }

    pub(crate) async fn has_before_send_subscribers(&self) -> bool {
        let Some(dispatcher) = self.dispatcher.get().and_then(Weak::upgrade) else {
            return false;
        };
        dispatcher
            .has_core_filter_subscribers(HookEvent::FilterMailBeforeSend)
            .await
    }

    pub fn spawn_initial_attempt(&self, attempt_id: i64, lease: crate::operations::MutationLease) {
        let svc = self.clone();
        tokio::spawn(async move {
            let _lease = lease;
            if let Ok(Some(attempt)) = smtp_store::claim_pending_attempt(&svc.db, attempt_id).await
            {
                let _ = svc.execute_claimed_attempt(attempt).await;
            }
        });
    }

    pub async fn execute_claimed_attempt(
        &self,
        attempt: NotificationAttemptFull,
    ) -> ApiResult<NotificationAttemptPublic> {
        super::contact_mail_hooks::execute_contact_attempt(self, attempt).await
    }

    pub(super) fn build_attempt_transport(
        &self,
        provider: MailProviderKind,
        provider_config: &MailProviderConfig,
        host: &str,
        port: u16,
        tls_mode: TlsMode,
        username: &str,
        secret_ref: Option<&str>,
    ) -> Result<MailTransport, &'static str> {
        match provider {
            MailProviderKind::Smtp => {
                let clean_host = validate_smtp_host(host).map_err(|_| "invalid_host")?;
                if port == 0 {
                    return Err("invalid_port");
                }
                let password = match secret_ref {
                    Some(r) => Some(
                        self.secrets
                            .read_smtp_secret(r)
                            .map_err(|_| "secret_unavailable")?,
                    ),
                    None => None,
                };
                Ok(MailTransport::Smtp {
                    host: clean_host,
                    port,
                    tls_mode,
                    username: username.to_string(),
                    password,
                })
            }
            MailProviderKind::Resend
            | MailProviderKind::Brevo
            | MailProviderKind::Mailgun
            | MailProviderKind::Sendgrid
            | MailProviderKind::Postmark => {
                let r = secret_ref.ok_or("secret_missing")?;
                let raw_key = self
                    .secrets
                    .read_smtp_secret(r)
                    .map_err(|_| "secret_unavailable")?;
                let api_key = validate_http_api_key(&raw_key).map_err(|_| "invalid_api_key")?;
                match provider {
                    MailProviderKind::Resend => Ok(MailTransport::Resend { api_key }),
                    MailProviderKind::Brevo => Ok(MailTransport::Brevo { api_key }),
                    MailProviderKind::Mailgun => {
                        let domain = validate_mailgun_domain(&provider_config.mailgun_domain)
                            .map_err(|_| "invalid_provider_config")?;
                        Ok(MailTransport::Mailgun {
                            api_key,
                            domain,
                            region: provider_config.mailgun_region,
                        })
                    }
                    MailProviderKind::Sendgrid => Ok(MailTransport::Sendgrid { api_key }),
                    MailProviderKind::Postmark => Ok(MailTransport::Postmark { api_key }),
                    MailProviderKind::Smtp => unreachable!(),
                }
            }
        }
    }

    pub async fn send_test_email(&self) -> ApiResult<()> {
        self.send_test_email_to(None).await
    }

    pub async fn send_test_email_to(&self, recipient: Option<&str>) -> ApiResult<()> {
        if self.recovery.is_safe_mode() {
            return Err(ApiError::service_unavailable(
                "Hệ thống đang ở safe mode sau khi khôi phục; SMTP đang bị tắt.",
            ));
        }
        let settings = smtp_store::get_smtp_settings(&self.db).await?;
        let provider = settings.provider;
        let from = validate_mailbox(&settings.from_address, "from_address")?;
        let to = validate_mailbox(
            recipient.unwrap_or(&settings.recipient_address),
            "recipient_address",
        )?;

        let transport = match provider {
            MailProviderKind::Smtp => {
                let host = validate_smtp_host(&settings.host)?;
                if settings.port == 0 {
                    return Err(ApiError::bad_request(
                        "Cổng SMTP phải trong khoảng 1..=65535.",
                    ));
                }
                let password = match settings.secret_ref.as_deref() {
                    Some(r) => Some(self.secrets.read_smtp_secret(r)?),
                    None => None,
                };
                MailTransport::Smtp {
                    host,
                    port: settings.port,
                    tls_mode: settings.tls_mode,
                    username: settings.username,
                    password,
                }
            }
            MailProviderKind::Resend
            | MailProviderKind::Brevo
            | MailProviderKind::Mailgun
            | MailProviderKind::Sendgrid
            | MailProviderKind::Postmark => {
                let secret_ref = settings.secret_ref.as_deref().ok_or_else(|| {
                    ApiError::bad_request("Chưa cấu hình API key cho nhà cung cấp email hiện tại.")
                })?;
                let raw_key = self.secrets.read_smtp_secret(secret_ref)?;
                let api_key = validate_http_api_key(&raw_key).map_err(ApiError::bad_request)?;
                match provider {
                    MailProviderKind::Resend => MailTransport::Resend { api_key },
                    MailProviderKind::Brevo => MailTransport::Brevo { api_key },
                    MailProviderKind::Mailgun => {
                        let raw_domain = settings.provider_config.mailgun_domain.trim();
                        if raw_domain.is_empty() {
                            return Err(ApiError::bad_request(
                                "Cấu hình nhà cung cấp email chưa hợp lệ để gửi thử.",
                            ));
                        }
                        let domain =
                            validate_mailgun_domain(raw_domain).map_err(ApiError::bad_request)?;
                        MailTransport::Mailgun {
                            api_key,
                            domain,
                            region: settings.provider_config.mailgun_region,
                        }
                    }
                    MailProviderKind::Sendgrid => MailTransport::Sendgrid { api_key },
                    MailProviderKind::Postmark => MailTransport::Postmark { api_key },
                    MailProviderKind::Smtp => unreachable!(),
                }
            }
        };

        let req = MailDeliveryRequest {
            transport,
            message: MailMessage {
                from,
                to,
                reply_to: None,
                subject: "OpenDash email test".to_string(),
                body: "This is a test email from OpenDash Admin.".to_string(),
                html: None,
            },
        };

        let res = tokio::time::timeout(SMTP_TOTAL_DEADLINE, async {
            let _permit = self
                .permits
                .acquire()
                .await
                .map_err(|_| ApiError::internal("Không thể cấp phép kết nối SMTP."))?;
            self.sender.send_mail(&req).await.map_err(|err| {
                if provider == MailProviderKind::Smtp {
                    ApiError(
                        StatusCode::BAD_GATEWAY,
                        "Không thể gửi email kiểm tra qua máy chủ SMTP.".into(),
                    )
                } else {
                    ApiError(
                        StatusCode::BAD_GATEWAY,
                        format!(
                            "Không thể gửi email kiểm tra qua {} ({}).",
                            provider.display_label(),
                            err.diagnostic_code
                        )
                        .into(),
                    )
                }
            })
        })
        .await;

        match res {
            Ok(inner) => inner,
            Err(_) => {
                if provider == MailProviderKind::Smtp {
                    Err(ApiError(
                        StatusCode::BAD_GATEWAY,
                        "Hết thời gian chờ kết nối SMTP (10s).".into(),
                    ))
                } else {
                    Err(ApiError(
                        StatusCode::BAD_GATEWAY,
                        format!(
                            "Không thể gửi email kiểm tra qua {} (transport_error_or_timeout).",
                            provider.display_label()
                        )
                        .into(),
                    ))
                }
            }
        }
    }

    pub async fn is_password_reset_available(&self) -> bool {
        if self.recovery.is_safe_mode() {
            return false;
        }
        let Ok(settings) = smtp_store::get_smtp_settings(&self.db).await else {
            return false;
        };
        if !settings.enabled || validate_mailbox(&settings.from_address, "from_address").is_err() {
            return false;
        }
        self.build_attempt_transport(
            settings.provider,
            &settings.provider_config,
            &settings.host,
            settings.port,
            settings.tls_mode,
            &settings.username,
            settings.secret_ref.as_deref(),
        )
        .is_ok()
    }

    pub async fn send_transactional_email(
        &self,
        to_raw: &str,
        subject: &str,
        text: &str,
        html: Option<&str>,
        reply_to_raw: Option<&str>,
    ) -> ApiResult<()> {
        self.send_transactional_email_with_category(
            MailCategory::PluginMail,
            to_raw,
            subject,
            text,
            html,
            reply_to_raw,
        )
        .await
    }

    pub async fn send_transactional_email_with_category(
        &self,
        category: MailCategory,
        to_raw: &str,
        subject: &str,
        text: &str,
        html: Option<&str>,
        reply_to_raw: Option<&str>,
    ) -> ApiResult<()> {
        mail_hooks::send_direct_email(
            self,
            category,
            true,
            None,
            None,
            to_raw,
            subject,
            text,
            html,
            reply_to_raw,
            0,
        )
        .await
    }

    pub async fn send_plugin_email(
        &self,
        plugin_id: &str,
        to_raw: &str,
        subject: &str,
        text: &str,
        html: Option<&str>,
        reply_to_raw: Option<&str>,
    ) -> ApiResult<()> {
        self.send_plugin_email_with_depth(plugin_id, to_raw, subject, text, html, reply_to_raw, 0)
            .await
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn send_plugin_email_with_depth(
        &self,
        plugin_id: &str,
        to_raw: &str,
        subject: &str,
        text: &str,
        html: Option<&str>,
        reply_to_raw: Option<&str>,
        mail_hook_depth: u8,
    ) -> ApiResult<()> {
        mail_hooks::send_direct_email(
            self,
            MailCategory::PluginMail,
            false,
            Some(plugin_id),
            None,
            to_raw,
            subject,
            text,
            html,
            reply_to_raw,
            mail_hook_depth,
        )
        .await
    }

    pub fn spawn_commerce_order_email(
        &self,
        job: CommerceOrderEmailJob,
        lease: crate::operations::MutationLease,
    ) {
        let svc = self.clone();
        tokio::spawn(async move {
            let _lease = lease;
            mail_hooks::send_commerce_order_email(&svc, &job).await;
        });
    }
}

#[derive(Debug, Clone)]
pub struct CommerceOrderEmailJob {
    pub order_id: i64,
    pub to_email: String,
    pub subject: String,
    pub text_body: String,
    pub html_body: Option<String>,
}
