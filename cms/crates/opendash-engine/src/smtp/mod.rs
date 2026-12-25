pub mod commerce_mail;
mod contact_mail_hooks;
mod http_transport;
mod mail_hooks;
mod service;
mod smtp_transport;

use std::{fmt, future::Future, net::IpAddr, pin::Pin, time::Duration};

use lettre::message::Mailbox;
use opendash_core::mail::MailgunRegion;

use crate::{
    error::{ApiError, ApiResult},
    storage::smtp::TlsMode,
};

pub use commerce_mail::{ResendOrderEmailKind, build_commerce_resend_email};
pub use http_transport::HttpMailSender;
pub use service::{CommerceOrderEmailJob, SmtpService};
pub use smtp_transport::LettreSmtpSender;

pub const SMTP_MAX_CONCURRENT_SENDS: usize = 4;
pub const SMTP_TOTAL_DEADLINE: Duration = Duration::from_secs(10);
pub const MAX_SMTP_BODY_BYTES: usize = 32 * 1024;
pub const MAX_PLUGIN_MAIL_HTML_BYTES: usize = 128 * 1024;
pub const MAX_SMTP_HOST_BYTES: usize = 253;

#[derive(Debug, Clone)]
pub struct MailMessage {
    pub from: Mailbox,
    pub to: Mailbox,
    pub reply_to: Option<Mailbox>,
    pub subject: String,
    pub body: String,
    pub html: Option<String>,
}

#[derive(Clone)]
pub enum MailTransport {
    Smtp {
        host: String,
        port: u16,
        tls_mode: TlsMode,
        username: String,
        password: Option<String>,
    },
    Resend {
        api_key: String,
    },
    Brevo {
        api_key: String,
    },
    Mailgun {
        api_key: String,
        domain: String,
        region: MailgunRegion,
    },
    Sendgrid {
        api_key: String,
    },
    Postmark {
        api_key: String,
    },
}

impl fmt::Debug for MailTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Smtp {
                host,
                port,
                tls_mode,
                username,
                password,
            } => f
                .debug_struct("Smtp")
                .field("host", host)
                .field("port", port)
                .field("tls_mode", tls_mode)
                .field("username", username)
                .field("password", &password.as_ref().map(|_| "[REDACTED]"))
                .finish(),
            Self::Resend { .. } => f
                .debug_struct("Resend")
                .field("api_key", &"[REDACTED]")
                .finish(),
            Self::Brevo { .. } => f
                .debug_struct("Brevo")
                .field("api_key", &"[REDACTED]")
                .finish(),
            Self::Mailgun { domain, region, .. } => f
                .debug_struct("Mailgun")
                .field("api_key", &"[REDACTED]")
                .field("domain", domain)
                .field("region", region)
                .finish(),
            Self::Sendgrid { .. } => f
                .debug_struct("Sendgrid")
                .field("api_key", &"[REDACTED]")
                .finish(),
            Self::Postmark { .. } => f
                .debug_struct("Postmark")
                .field("api_key", &"[REDACTED]")
                .finish(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct MailDeliveryRequest {
    pub transport: MailTransport,
    pub message: MailMessage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MailFailureKind {
    Failed,
    Unknown,
}

#[derive(Debug, Clone)]
pub struct MailDeliveryError {
    pub kind: MailFailureKind,
    pub diagnostic_code: &'static str,
    pub detail: String,
}

impl MailDeliveryError {
    pub fn failed(diagnostic_code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            kind: MailFailureKind::Failed,
            diagnostic_code,
            detail: detail.into(),
        }
    }

    pub fn unknown(diagnostic_code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            kind: MailFailureKind::Unknown,
            diagnostic_code,
            detail: detail.into(),
        }
    }
}

pub trait MailSender: Send + Sync {
    fn send_mail<'a>(
        &'a self,
        req: &'a MailDeliveryRequest,
    ) -> Pin<Box<dyn Future<Output = Result<(), MailDeliveryError>> + Send + 'a>>;
}

pub struct CompositeMailSender {
    smtp: LettreSmtpSender,
    http: HttpMailSender,
}

impl CompositeMailSender {
    pub fn new() -> Self {
        Self {
            smtp: LettreSmtpSender::new(),
            http: HttpMailSender::new(),
        }
    }
}

impl MailSender for CompositeMailSender {
    fn send_mail<'a>(
        &'a self,
        req: &'a MailDeliveryRequest,
    ) -> Pin<Box<dyn Future<Output = Result<(), MailDeliveryError>> + Send + 'a>> {
        match &req.transport {
            MailTransport::Smtp { .. } => self.smtp.send_mail(req),
            _ => self.http.send_mail(req),
        }
    }
}

pub fn validate_smtp_host(raw: &str) -> ApiResult<String> {
    let host = raw.trim();
    if host.is_empty() || host.len() > MAX_SMTP_HOST_BYTES {
        return Err(ApiError::bad_request(
            "Host SMTP không hợp lệ (1..=253 ký tự ASCII).",
        ));
    }
    if !host.is_ascii()
        || host.contains("://")
        || host.contains('/')
        || host.contains('\\')
        || host.contains('@')
        || host.contains('?')
        || host.contains('#')
        || host
            .chars()
            .any(|c| c.is_ascii_whitespace() || c.is_ascii_control())
    {
        return Err(ApiError::bad_request(
            "Host SMTP chỉ chấp nhận tên miền ASCII hoặc địa chỉ IP, không chứa URL/path/thông tin đăng nhập.",
        ));
    }
    if host.parse::<IpAddr>().is_ok() {
        return Ok(host.to_string());
    }
    if host.contains(':') {
        return Err(ApiError::bad_request("Host SMTP không được chứa cổng."));
    }
    let labels: Vec<&str> = host.split('.').collect();
    if labels.iter().any(|l| {
        l.is_empty()
            || l.len() > 63
            || l.starts_with('-')
            || l.ends_with('-')
            || !l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    }) {
        return Err(ApiError::bad_request("Tên miền SMTP không hợp lệ."));
    }
    Ok(host.to_ascii_lowercase())
}

pub fn validate_mailbox(raw: &str, label: &str) -> ApiResult<Mailbox> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.len() > 320
        || trimmed.contains('\r')
        || trimmed.contains('\n')
        || trimmed.chars().any(|c| c.is_control())
    {
        return Err(ApiError::bad_request(format!("{label} không hợp lệ.")));
    }
    let mailbox: Mailbox = trimmed.parse().map_err(|_| {
        ApiError::bad_request(format!("{label} phải là đúng 1 địa chỉ email hợp lệ."))
    })?;
    Ok(mailbox)
}

#[cfg(test)]
mod http_tests;
#[cfg(test)]
mod smtp_tests;
