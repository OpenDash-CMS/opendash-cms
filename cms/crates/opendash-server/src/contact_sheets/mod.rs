mod http_transport;
mod service;

#[cfg(test)]
mod http_tests;

use std::{fmt, future::Future, pin::Pin, time::Duration};

use serde::Serialize;

pub use http_transport::AppsScriptSheetSender;
pub use service::SheetSyncService;

pub const SHEET_MAX_CONCURRENT_SENDS: usize = 4;
pub const SHEET_QUEUE_WAIT_TIMEOUT: Duration = Duration::from_secs(3);
pub const SHEET_TOTAL_DEADLINE: Duration = Duration::from_secs(10);
pub const SHEET_CONNECT_TIMEOUT: Duration = Duration::from_secs(4);
pub const MAX_SHEET_REQUEST_BYTES: usize = 256 * 1024;
pub const MAX_SHEET_RESPONSE_BYTES: usize = 16 * 1024;

#[derive(Debug, Clone, Serialize)]
pub struct SheetSubmittedField {
    pub key: String,
    pub label: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SheetSubmissionData {
    pub id: i64,
    pub form_id: i64,
    pub form_slug: String,
    pub form_title: String,
    pub created_at: String,
    pub reply_to_email: Option<String>,
    pub fields: Vec<SheetSubmittedField>,
    pub row_headers: Vec<String>,
    pub row_values: Vec<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SheetTestFormInfo {
    pub id: i64,
    pub slug: String,
    pub title: String,
}

#[derive(Clone, Serialize)]
pub struct SheetDeliveryPayload {
    pub event: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub secret: Option<String>,
    pub sheet_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub form: Option<SheetTestFormInfo>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub submission: Option<SheetSubmissionData>,
}

impl fmt::Debug for SheetDeliveryPayload {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SheetDeliveryPayload")
            .field("event", &self.event)
            .field("secret", &self.secret.as_ref().map(|_| "[REDACTED]"))
            .field("sheet_name", &self.sheet_name)
            .field("form", &self.form)
            .field("submission", &self.submission)
            .finish()
    }
}

#[derive(Debug, Clone)]
pub struct SheetDeliveryRequest {
    pub webhook_url: String,
    pub payload: SheetDeliveryPayload,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SheetFailureKind {
    Failed,
    Unknown,
}

#[derive(Debug, Clone)]
pub struct SheetDeliveryError {
    pub kind: SheetFailureKind,
    pub diagnostic_code: &'static str,
    pub detail: String,
}

impl SheetDeliveryError {
    pub fn failed(diagnostic_code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            kind: SheetFailureKind::Failed,
            diagnostic_code,
            detail: detail.into(),
        }
    }

    pub fn unknown(diagnostic_code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            kind: SheetFailureKind::Unknown,
            diagnostic_code,
            detail: detail.into(),
        }
    }
}

pub trait SheetDeliverySender: Send + Sync {
    fn send_sheet<'a>(
        &'a self,
        req: &'a SheetDeliveryRequest,
    ) -> Pin<Box<dyn Future<Output = Result<(), SheetDeliveryError>> + Send + 'a>>;
}
