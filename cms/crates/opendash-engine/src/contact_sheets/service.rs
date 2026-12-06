use std::sync::Arc;

use axum::http::StatusCode;
use opendash_core::{
    contact::FormSchema,
    sheets::{
        neutralize_spreadsheet_cell, validate_apps_script_webhook_url, validate_sheet_name,
        validate_sheet_shared_secret,
    },
};
use serde_json::Value;
use sqlx::SqlitePool;
use tokio::sync::Semaphore;

use super::{
    AppsScriptSheetSender, SHEET_MAX_CONCURRENT_SENDS, SHEET_QUEUE_WAIT_TIMEOUT,
    SHEET_TOTAL_DEADLINE, SheetDeliveryPayload, SheetDeliveryRequest, SheetDeliverySender,
    SheetFailureKind, SheetSubmissionData, SheetSubmittedField, SheetTestFormInfo,
};
use crate::{
    error::{ApiError, ApiResult},
    secrets::SecretStore,
    storage::{
        contact as contact_store,
        contact_sheets::{self as sheet_store, SheetAttemptFull, SheetDeliveryAttemptPublic},
    },
};

#[derive(Clone)]
pub struct SheetSyncService {
    db: SqlitePool,
    secrets: SecretStore,
    permits: Arc<Semaphore>,
    sender: Arc<dyn SheetDeliverySender>,
    recovery: crate::config::RecoveryState,
}

impl SheetSyncService {
    pub fn with_recovery_state(
        db: SqlitePool,
        secrets: SecretStore,
        recovery: crate::config::RecoveryState,
    ) -> Self {
        Self {
            db,
            secrets,
            permits: Arc::new(Semaphore::new(SHEET_MAX_CONCURRENT_SENDS)),
            sender: Arc::new(AppsScriptSheetSender::new()),
            recovery,
        }
    }

    #[cfg(test)]
    pub fn with_sender(
        db: SqlitePool,
        secrets: SecretStore,
        sender: Arc<dyn SheetDeliverySender>,
    ) -> Self {
        Self {
            db,
            secrets,
            permits: Arc::new(Semaphore::new(SHEET_MAX_CONCURRENT_SENDS)),
            sender,
            recovery: crate::config::RecoveryState::new(false),
        }
    }

    pub fn spawn_initial_attempt(&self, attempt_id: i64, lease: crate::operations::MutationLease) {
        let svc = self.clone();
        tokio::spawn(async move {
            let _lease = lease;
            if let Ok(Some(attempt)) = sheet_store::claim_pending_attempt(&svc.db, attempt_id).await
            {
                let _ = svc.execute_claimed_attempt(attempt).await;
            }
        });
    }

    pub async fn execute_claimed_attempt(
        &self,
        attempt: SheetAttemptFull,
    ) -> ApiResult<SheetDeliveryAttemptPublic> {
        if self.recovery.is_safe_mode() {
            return sheet_store::finish_attempt(&self.db, attempt.id, "failed", Some("safe_mode"))
                .await;
        }
        let req = match self.prepare_submission_request(&attempt).await {
            Ok(req) => req,
            Err(code) => {
                return sheet_store::finish_attempt(&self.db, attempt.id, "failed", Some(code))
                    .await;
            }
        };

        let permit =
            match tokio::time::timeout(SHEET_QUEUE_WAIT_TIMEOUT, self.permits.acquire()).await {
                Ok(Ok(p)) => p,
                Ok(Err(_)) | Err(_) => {
                    return sheet_store::finish_attempt(
                        &self.db,
                        attempt.id,
                        "failed",
                        Some("queue_timeout"),
                    )
                    .await;
                }
            };
        let send_res =
            tokio::time::timeout(SHEET_TOTAL_DEADLINE, self.sender.send_sheet(&req)).await;
        drop(permit);

        match send_res {
            Ok(Ok(())) => sheet_store::finish_attempt(&self.db, attempt.id, "sent", None).await,
            Ok(Err(err)) => {
                let state = match err.kind {
                    SheetFailureKind::Failed => "failed",
                    SheetFailureKind::Unknown => "unknown",
                };
                sheet_store::finish_attempt(&self.db, attempt.id, state, Some(err.diagnostic_code))
                    .await
            }
            Err(_) => {
                sheet_store::finish_attempt(
                    &self.db,
                    attempt.id,
                    "unknown",
                    Some("transport_error_or_timeout"),
                )
                .await
            }
        }
    }

    fn read_validated_secret(
        &self,
        secret_ref: Option<&str>,
    ) -> Result<Option<String>, &'static str> {
        match secret_ref {
            None => Ok(None),
            Some(r) => {
                let raw = self
                    .secrets
                    .read_smtp_secret(r)
                    .map_err(|_| "secret_unavailable")?;
                let validated = validate_sheet_shared_secret(&raw).map_err(|_| "invalid_secret")?;
                Ok(Some(validated))
            }
        }
    }

    fn stringify_field_value(val: Option<&Value>) -> String {
        match val {
            Some(Value::String(s)) => neutralize_spreadsheet_cell(s),
            Some(Value::Bool(b)) => {
                if *b {
                    "true".to_string()
                } else {
                    "false".to_string()
                }
            }
            Some(Value::Number(n)) => neutralize_spreadsheet_cell(&n.to_string()),
            Some(Value::Null) | None => String::new(),
            Some(other) => neutralize_spreadsheet_cell(&other.to_string()),
        }
    }

    async fn prepare_submission_request(
        &self,
        attempt: &SheetAttemptFull,
    ) -> Result<SheetDeliveryRequest, &'static str> {
        let snap = &attempt.snapshot;
        let webhook_url = validate_apps_script_webhook_url(&snap.webhook_url)
            .map_err(|_| "invalid_webhook_url")?;
        let sheet_name = validate_sheet_name(&snap.sheet_name).map_err(|_| "invalid_sheet_name")?;
        let secret = self.read_validated_secret(snap.secret_ref.as_deref())?;

        let ctx = sheet_store::get_submission_sheet_context(&self.db, attempt.submission_id)
            .await
            .map_err(|_| "db_error")?
            .ok_or("submission_missing")?;
        let values: serde_json::Map<String, Value> =
            serde_json::from_str(&ctx.values_json).map_err(|_| "invalid_payload")?;
        let schema: FormSchema =
            serde_json::from_str(&ctx.schema_json).map_err(|_| "invalid_schema")?;

        let mut fields = Vec::with_capacity(schema.fields.len());
        let mut row_headers = vec![
            "Submitted At".to_string(),
            "Submission ID".to_string(),
            "Form".to_string(),
        ];
        let mut row_values = vec![
            Value::String(neutralize_spreadsheet_cell(&ctx.created_at)),
            Value::from(attempt.submission_id),
            Value::String(neutralize_spreadsheet_cell(&ctx.form_slug)),
        ];

        for field in &schema.fields {
            let safe_value = Self::stringify_field_value(values.get(&field.key));
            let safe_label = neutralize_spreadsheet_cell(&field.label);
            row_headers.push(safe_label.clone());
            row_values.push(Value::String(safe_value.clone()));
            fields.push(SheetSubmittedField {
                key: field.key.clone(),
                label: safe_label,
                value: safe_value,
            });
        }

        let reply_to_email = ctx
            .reply_to_email
            .as_deref()
            .map(neutralize_spreadsheet_cell);

        Ok(SheetDeliveryRequest {
            webhook_url,
            payload: SheetDeliveryPayload {
                event: "contact_submission",
                secret,
                sheet_name,
                form: None,
                submission: Some(SheetSubmissionData {
                    id: attempt.submission_id,
                    form_id: ctx.form_id,
                    form_slug: neutralize_spreadsheet_cell(&ctx.form_slug),
                    form_title: neutralize_spreadsheet_cell(&ctx.form_title),
                    created_at: neutralize_spreadsheet_cell(&ctx.created_at),
                    reply_to_email,
                    fields,
                    row_headers,
                    row_values,
                }),
            },
        })
    }

    pub async fn test_form_sheet_connection(&self, form_id: i64) -> ApiResult<()> {
        if self.recovery.is_safe_mode() {
            return Err(ApiError::service_unavailable(
                "Hệ thống đang ở safe mode sau khi khôi phục; đồng bộ Google Sheets đang bị tắt.",
            ));
        }

        let form = contact_store::get_form(&self.db, form_id).await?;
        let cfg = sheet_store::get_sheet_config(&self.db, form_id).await?;
        if cfg.webhook_url.trim().is_empty() {
            return Err(ApiError::bad_request(
                "Chưa cấu hình URL Google Apps Script cho form này.",
            ));
        }
        let webhook_url =
            validate_apps_script_webhook_url(&cfg.webhook_url).map_err(ApiError::bad_request)?;
        let sheet_name = validate_sheet_name(&cfg.sheet_name).map_err(ApiError::bad_request)?;
        let secret = match cfg.secret_ref.as_deref() {
            None => None,
            Some(r) => {
                let raw = self.secrets.read_smtp_secret(r)?;
                Some(validate_sheet_shared_secret(&raw).map_err(ApiError::bad_request)?)
            }
        };

        let req = SheetDeliveryRequest {
            webhook_url,
            payload: SheetDeliveryPayload {
                event: "test",
                secret,
                sheet_name,
                form: Some(SheetTestFormInfo {
                    id: form.id,
                    slug: form.slug,
                    title: form.title,
                }),
                submission: None,
            },
        };

        let permit =
            match tokio::time::timeout(SHEET_QUEUE_WAIT_TIMEOUT, self.permits.acquire()).await {
                Ok(Ok(p)) => p,
                Ok(Err(_)) | Err(_) => {
                    return Err(ApiError::service_unavailable(
                        "Hàng đợi đồng bộ Google Sheets đang bận; vui lòng thử lại sau.",
                    ));
                }
            };
        let res = tokio::time::timeout(SHEET_TOTAL_DEADLINE, self.sender.send_sheet(&req)).await;
        drop(permit);

        match res {
            Ok(Ok(())) => Ok(()),
            Ok(Err(err)) => Err(ApiError(
                StatusCode::BAD_GATEWAY,
                format!("Không thể kết nối Google Sheets ({}).", err.diagnostic_code).into(),
            )),
            Err(_) => Err(ApiError(
                StatusCode::BAD_GATEWAY,
                "Không thể kết nối Google Sheets (transport_error_or_timeout).".into(),
            )),
        }
    }
}
