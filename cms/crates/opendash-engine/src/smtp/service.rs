use std::sync::Arc;

use axum::http::StatusCode;
use lettre::message::Mailbox;
use opendash_core::mail::{
    MailProviderConfig, MailProviderKind, validate_http_api_key, validate_mailgun_domain,
};
use sqlx::SqlitePool;
use tokio::sync::Semaphore;

use super::{
    CompositeMailSender, MAX_SMTP_BODY_BYTES, MailDeliveryError, MailDeliveryRequest,
    MailFailureKind, MailMessage, MailSender, MailTransport, SMTP_MAX_CONCURRENT_SENDS,
    SMTP_TOTAL_DEADLINE, validate_mailbox, validate_smtp_host,
};
use crate::{
    error::{ApiError, ApiResult},
    secrets::SecretStore,
    storage::smtp::{
        self as smtp_store, NotificationAttemptFull, NotificationAttemptPublic, TlsMode,
    },
};

#[derive(Clone)]
pub struct SmtpService {
    db: SqlitePool,
    secrets: SecretStore,
    permits: Arc<Semaphore>,
    sender: Arc<dyn MailSender>,
    recovery: crate::config::RecoveryState,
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

    #[allow(dead_code)]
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
        }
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
        if self.recovery.is_safe_mode() {
            return smtp_store::finish_attempt(&self.db, attempt.id, "failed", Some("safe_mode"))
                .await;
        }
        let req = match self.prepare_submission_mail(&attempt).await {
            Ok(req) => req,
            Err(code) => {
                return smtp_store::finish_attempt(&self.db, attempt.id, "failed", Some(code))
                    .await;
            }
        };

        let send_res = tokio::time::timeout(SMTP_TOTAL_DEADLINE, async {
            let _permit = self.permits.acquire().await.map_err(|_| {
                MailDeliveryError::unknown("transport_error_or_timeout", "semaphore closed")
            })?;
            self.sender.send_mail(&req).await
        })
        .await;

        match send_res {
            Ok(Ok(())) => smtp_store::finish_attempt(&self.db, attempt.id, "sent", None).await,
            Ok(Err(err)) => {
                let state = match err.kind {
                    MailFailureKind::Failed => "failed",
                    MailFailureKind::Unknown => "unknown",
                };
                smtp_store::finish_attempt(&self.db, attempt.id, state, Some(err.diagnostic_code))
                    .await
            }
            Err(_) => {
                smtp_store::finish_attempt(
                    &self.db,
                    attempt.id,
                    "unknown",
                    Some("transport_error_or_timeout"),
                )
                .await
            }
        }
    }

    fn build_attempt_transport(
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

    async fn prepare_submission_mail(
        &self,
        attempt: &NotificationAttemptFull,
    ) -> Result<MailDeliveryRequest, &'static str> {
        let snap = &attempt.snapshot;
        let from =
            validate_mailbox(&snap.from_address, "from_address").map_err(|_| "invalid_from")?;
        let to = validate_mailbox(&snap.recipient_address, "recipient_address")
            .map_err(|_| "invalid_recipient")?;
        let transport = self.build_attempt_transport(
            snap.provider,
            &snap.provider_config,
            &snap.host,
            snap.port,
            snap.tls_mode,
            &snap.username,
            snap.secret_ref.as_deref(),
        )?;

        let ctx = smtp_store::get_submission_mail_context(&self.db, attempt.submission_id)
            .await
            .map_err(|_| "db_error")?
            .ok_or("submission_missing")?;

        let payload: serde_json::Map<String, serde_json::Value> =
            serde_json::from_str(&ctx.values_json).map_err(|_| "invalid_payload")?;
        let schema: opendash_core::contact::FormSchema =
            serde_json::from_str(&ctx.schema_json).map_err(|_| "invalid_schema")?;

        let mut reply_to: Option<Mailbox> = None;
        if let Some(rt_email) = ctx.stored_reply_to.as_deref() {
            if let Ok(mb) = validate_mailbox(rt_email, "reply_to") {
                reply_to = Some(mb);
            }
        } else if let Some(rt_key) = schema.reply_to_field.as_deref() {
            let is_email_field = schema
                .fields
                .iter()
                .any(|f| f.key == rt_key && f.kind == opendash_core::contact::FormKind::Email);
            if is_email_field
                && let Some(val) = payload.get(rt_key).and_then(|v| v.as_str())
                && let Ok(mb) = validate_mailbox(val, "reply_to")
            {
                reply_to = Some(mb);
            }
        }

        let mut body = format!(
            "Thư liên hệ mới #{}\nForm: {}\nThời gian: {}\n\n",
            attempt.submission_id, ctx.form_title, ctx.created_at
        );
        for field in &schema.fields {
            if let Some(val) = payload.get(&field.key).and_then(|v| v.as_str()) {
                body.push_str(&format!("{}: {}\n", field.label, val));
            }
        }
        if body.len() > MAX_SMTP_BODY_BYTES {
            body.truncate(MAX_SMTP_BODY_BYTES);
            while !body.is_char_boundary(body.len()) {
                body.pop();
            }
        }

        Ok(MailDeliveryRequest {
            transport,
            message: MailMessage {
                from,
                to,
                reply_to,
                subject: format!("OpenDash contact #{}", attempt.submission_id),
                body,
                html: None,
            },
        })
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
        self.send_email_inner(true, to_raw, subject, text, html, reply_to_raw)
            .await
    }

    pub async fn send_plugin_email(
        &self,
        _plugin_id: &str,
        to_raw: &str,
        subject: &str,
        text: &str,
        html: Option<&str>,
        reply_to_raw: Option<&str>,
    ) -> ApiResult<()> {
        self.send_email_inner(false, to_raw, subject, text, html, reply_to_raw)
            .await
    }

    async fn send_email_inner(
        &self,
        require_enabled: bool,
        to_raw: &str,
        subject: &str,
        text: &str,
        html: Option<&str>,
        reply_to_raw: Option<&str>,
    ) -> ApiResult<()> {
        if self.recovery.is_safe_mode() {
            return Err(ApiError::service_unavailable(
                "Hệ thống đang ở safe mode sau khi khôi phục; SMTP đang bị tắt.",
            ));
        }
        let settings = smtp_store::get_smtp_settings(&self.db).await?;
        if require_enabled && !settings.enabled {
            return Err(ApiError::bad_request(
                "Chưa cấu hình hoặc chưa bật dịch vụ email.",
            ));
        }
        let provider = settings.provider;
        let from = validate_mailbox(&settings.from_address, "from_address")?;
        let to = validate_mailbox(to_raw, "to")?;
        let reply_to = match reply_to_raw {
            Some(rt) => Some(validate_mailbox(rt, "reply_to")?),
            None => None,
        };
        let transport = self
            .build_attempt_transport(
                provider,
                &settings.provider_config,
                &settings.host,
                settings.port,
                settings.tls_mode,
                &settings.username,
                settings.secret_ref.as_deref(),
            )
            .map_err(|code| {
                ApiError::bad_request(format!("Chưa cấu hình đầy đủ email transport ({code})."))
            })?;

        let req = MailDeliveryRequest {
            transport,
            message: MailMessage {
                from,
                to,
                reply_to,
                subject: subject.to_owned(),
                body: text.to_owned(),
                html: html.map(ToOwned::to_owned),
            },
        };
        let res = tokio::time::timeout(SMTP_TOTAL_DEADLINE, async {
            let _permit = self
                .permits
                .acquire()
                .await
                .map_err(|_| ApiError::internal("Không thể cấp phép kết nối SMTP."))?;
            self.sender
                .send_mail(&req)
                .await
                .map_err(|err| ApiError(StatusCode::BAD_GATEWAY, err.detail.into()))
        })
        .await;
        match res {
            Ok(inner) => inner,
            Err(_) => Err(ApiError(
                StatusCode::BAD_GATEWAY,
                "Hết thời gian chờ gửi email (10s).".into(),
            )),
        }
    }

    pub fn spawn_commerce_order_email(
        &self,
        job: CommerceOrderEmailJob,
        lease: crate::operations::MutationLease,
    ) {
        let svc = self.clone();
        tokio::spawn(async move {
            let _lease = lease;
            if svc.recovery.is_safe_mode() || job.to_email.trim().is_empty() {
                return;
            }
            let Ok(settings) = smtp_store::get_smtp_settings(&svc.db).await else {
                return;
            };
            if !settings.enabled {
                return;
            }
            match svc
                .send_plugin_email(
                    "commerce",
                    &job.to_email,
                    &job.subject,
                    &job.text_body,
                    job.html_body.as_deref(),
                    None,
                )
                .await
            {
                Ok(()) => {
                    let _ = crate::storage::commerce::append_order_event(
                        &svc.db,
                        job.order_id,
                        "system",
                        "smtp",
                        "order_email_sent",
                        &format!("Đã gửi email thông báo tới {}.", job.to_email),
                        None,
                    )
                    .await;
                }
                Err(err) => {
                    let _ = crate::storage::commerce::append_order_event(
                        &svc.db,
                        job.order_id,
                        "system",
                        "smtp",
                        "order_email_failed",
                        &format!("Không thể gửi email tới {}: {}", job.to_email, err.1),
                        None,
                    )
                    .await;
                }
            }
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
