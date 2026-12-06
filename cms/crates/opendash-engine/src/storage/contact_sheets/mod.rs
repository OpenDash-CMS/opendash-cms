mod attempts;
mod config;

use std::fmt;

use serde::{Deserialize, Serialize};

pub use attempts::{
    claim_or_create_manual_attempt, claim_pending_attempt, create_initial_attempt_in_conn,
    finish_attempt, get_submission_sheet_context, list_attempts_for_submission,
    recover_inflight_contact_deliveries, recover_inflight_sheet_deliveries,
    sanitize_restored_sheets_in_conn,
};
pub use config::{
    cleanup_unused_secret_blob, get_sheet_config, get_sheet_config_in_conn,
    has_sheet_config_for_form, list_form_ids_with_sheet_config, put_sheet_config_cas,
};

#[derive(Debug, Clone, Serialize)]
pub struct ContactFormSheetConfigPublic {
    pub form_id: i64,
    pub enabled: bool,
    pub webhook_url: String,
    pub sheet_name: String,
    pub has_secret: bool,
    pub version: i64,
    pub updated_at: Option<String>,
}

#[derive(Clone)]
pub struct ContactFormSheetConfigInternal {
    pub form_id: i64,
    pub enabled: bool,
    pub webhook_url: String,
    pub sheet_name: String,
    pub secret_ref: Option<String>,
    pub version: i64,
    pub updated_at: Option<String>,
}

impl fmt::Debug for ContactFormSheetConfigInternal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ContactFormSheetConfigInternal")
            .field("form_id", &self.form_id)
            .field("enabled", &self.enabled)
            .field("webhook_url", &self.webhook_url)
            .field("sheet_name", &self.sheet_name)
            .field(
                "secret_ref",
                &self.secret_ref.as_ref().map(|_| "[REDACTED]"),
            )
            .field("version", &self.version)
            .field("updated_at", &self.updated_at)
            .finish()
    }
}

impl ContactFormSheetConfigInternal {
    pub fn into_public(self) -> ContactFormSheetConfigPublic {
        ContactFormSheetConfigPublic {
            form_id: self.form_id,
            enabled: self.enabled,
            webhook_url: self.webhook_url,
            sheet_name: self.sheet_name,
            has_secret: self.secret_ref.is_some(),
            version: self.version,
            updated_at: self.updated_at,
        }
    }
}

#[derive(Debug, Clone)]
pub struct SheetConfigUpdate {
    pub enabled: bool,
    pub webhook_url: String,
    pub sheet_name: String,
    pub secret_ref: Option<String>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct SheetTransportSnapshot {
    pub webhook_url: String,
    #[serde(default)]
    pub sheet_name: String,
    #[serde(default)]
    pub secret_ref: Option<String>,
}

impl fmt::Debug for SheetTransportSnapshot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SheetTransportSnapshot")
            .field("webhook_url", &self.webhook_url)
            .field("sheet_name", &self.sheet_name)
            .field(
                "secret_ref",
                &self.secret_ref.as_ref().map(|_| "[REDACTED]"),
            )
            .finish()
    }
}

impl SheetTransportSnapshot {
    pub fn from_config(cfg: &ContactFormSheetConfigInternal) -> Self {
        Self {
            webhook_url: cfg.webhook_url.clone(),
            sheet_name: cfg.sheet_name.clone(),
            secret_ref: cfg.secret_ref.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SheetDeliveryAttemptPublic {
    pub id: i64,
    pub attempt_number: i64,
    pub version: i64,
    pub state: String,
    pub diagnostic_code: Option<String>,
    pub started_at: Option<String>,
    pub finished_at: Option<String>,
}

#[derive(Debug, Clone)]
pub struct SheetAttemptFull {
    pub id: i64,
    pub submission_id: i64,
    pub attempt_number: i64,
    pub state: String,
    pub version: i64,
    pub snapshot: SheetTransportSnapshot,
}

#[derive(Debug, Clone)]
pub struct SubmissionSheetContext {
    pub form_id: i64,
    pub form_slug: String,
    pub form_title: String,
    pub values_json: String,
    pub schema_json: String,
    pub reply_to_email: Option<String>,
    pub created_at: String,
}
