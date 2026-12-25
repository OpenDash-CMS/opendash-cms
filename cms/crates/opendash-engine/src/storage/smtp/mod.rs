mod attempts;
mod settings;

use std::fmt;

use opendash_core::mail::{MailProviderConfig, MailProviderKind};
use serde::{Deserialize, Serialize};

use crate::error::{ApiError, ApiResult};

pub use attempts::{
    claim_or_create_manual_attempt, claim_pending_attempt, create_initial_attempt_in_conn,
    create_initial_attempt_in_conn_with_policy, finish_attempt, get_submission_mail_context,
    list_attempts_for_submission, recover_inflight_notifications,
};
pub use settings::{get_smtp_settings, get_smtp_settings_in_conn, put_smtp_settings_cas};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TlsMode {
    #[default]
    Starttls,
    ImplicitTls,
}

impl TlsMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Starttls => "starttls",
            Self::ImplicitTls => "implicit_tls",
        }
    }

    pub fn parse(raw: &str) -> ApiResult<Self> {
        match raw {
            "starttls" => Ok(Self::Starttls),
            "implicit_tls" => Ok(Self::ImplicitTls),
            _ => Err(ApiError::bad_request(
                "tls_mode phải là starttls hoặc implicit_tls.",
            )),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct SmtpSettingsPublic {
    pub enabled: bool,
    pub provider: MailProviderKind,
    pub provider_config: MailProviderConfig,
    pub host: String,
    pub port: u16,
    pub tls_mode: TlsMode,
    pub username: String,
    pub has_password: bool,
    pub from_address: String,
    pub recipient_address: String,
    pub version: i64,
}

#[derive(Clone)]
pub struct SmtpSettingsInternal {
    pub enabled: bool,
    pub provider: MailProviderKind,
    pub provider_config: MailProviderConfig,
    pub host: String,
    pub port: u16,
    pub tls_mode: TlsMode,
    pub username: String,
    pub secret_ref: Option<String>,
    pub from_address: String,
    pub recipient_address: String,
    pub version: i64,
}

impl fmt::Debug for SmtpSettingsInternal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SmtpSettingsInternal")
            .field("enabled", &self.enabled)
            .field("provider", &self.provider)
            .field("provider_config", &self.provider_config)
            .field("host", &self.host)
            .field("port", &self.port)
            .field("tls_mode", &self.tls_mode)
            .field("username", &self.username)
            .field(
                "secret_ref",
                &self.secret_ref.as_ref().map(|_| "[REDACTED]"),
            )
            .field("from_address", &self.from_address)
            .field("recipient_address", &self.recipient_address)
            .field("version", &self.version)
            .finish()
    }
}

impl SmtpSettingsInternal {
    pub fn into_public(self) -> SmtpSettingsPublic {
        SmtpSettingsPublic {
            enabled: self.enabled,
            provider: self.provider,
            provider_config: self.provider_config,
            host: self.host,
            port: self.port,
            tls_mode: self.tls_mode,
            username: self.username,
            has_password: self.secret_ref.is_some(),
            from_address: self.from_address,
            recipient_address: self.recipient_address,
            version: self.version,
        }
    }
}

fn default_snapshot_enabled() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransportSnapshot {
    #[serde(default = "default_snapshot_enabled")]
    pub enabled: bool,
    pub settings_version: i64,
    #[serde(default)]
    pub provider: MailProviderKind,
    #[serde(default)]
    pub provider_config: MailProviderConfig,
    pub host: String,
    pub port: u16,
    pub tls_mode: TlsMode,
    pub username: String,
    pub secret_ref: Option<String>,
    pub from_address: String,
    pub recipient_address: String,
}

impl TransportSnapshot {
    pub(super) fn from_settings(settings: SmtpSettingsInternal) -> Self {
        Self {
            enabled: settings.enabled,
            settings_version: settings.version,
            provider: settings.provider,
            provider_config: settings.provider_config,
            host: settings.host,
            port: settings.port,
            tls_mode: settings.tls_mode,
            username: settings.username,
            secret_ref: settings.secret_ref,
            from_address: settings.from_address,
            recipient_address: settings.recipient_address,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NotificationAttemptPublic {
    pub id: i64,
    pub attempt_number: i64,
    pub version: i64,
    pub provider: MailProviderKind,
    pub state: String,
    pub diagnostic_code: Option<String>,
    pub started_at: Option<String>,
    pub finished_at: Option<String>,
}

#[derive(Debug, Clone)]
pub struct NotificationAttemptFull {
    pub id: i64,
    pub submission_id: i64,
    pub attempt_number: i64,
    pub state: String,
    pub version: i64,
    pub snapshot: TransportSnapshot,
}

#[derive(Clone, Default)]
pub struct SmtpSettingsUpdate {
    pub enabled: bool,
    pub provider: MailProviderKind,
    pub provider_config: MailProviderConfig,
    pub host: String,
    pub port: u16,
    pub tls_mode: TlsMode,
    pub username: String,
    pub secret_ref: Option<String>,
    pub from_address: String,
    pub recipient_address: String,
}

impl fmt::Debug for SmtpSettingsUpdate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SmtpSettingsUpdate")
            .field("enabled", &self.enabled)
            .field("provider", &self.provider)
            .field("provider_config", &self.provider_config)
            .field("host", &self.host)
            .field("port", &self.port)
            .field("tls_mode", &self.tls_mode)
            .field("username", &self.username)
            .field(
                "secret_ref",
                &self.secret_ref.as_ref().map(|_| "[REDACTED]"),
            )
            .field("from_address", &self.from_address)
            .field("recipient_address", &self.recipient_address)
            .finish()
    }
}

pub struct SubmissionMailContext {
    pub values_json: String,
    pub schema_json: String,
    pub stored_reply_to: Option<String>,
    pub created_at: String,
    pub form_title: String,
}
