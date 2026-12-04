use crate::l10n::host_extractors::{HostBytes, HostPath};
use axum::{
    Extension, Json,
    body::Bytes,
    extract::{Path, State, rejection::JsonRejection},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use opendash_core::mail::{
    MailProviderConfig, MailProviderKind, validate_http_api_key, validate_provider_config,
};
use serde::Deserialize;
use sqlx::SqlitePool;

use crate::{
    auth::{forbid_bearer_token, require_admin, require_admin_with_csrf},
    error::{ApiError, ApiResult},
    routes::settings::{no_store_headers, parse_if_match},
    secrets::{MAX_SMTP_PASSWORD_BYTES, SecretStore},
    smtp::{SmtpService, validate_mailbox, validate_smtp_host},
    storage::smtp::{self as smtp_store, SmtpSettingsUpdate, TlsMode},
};

pub const MAX_SMTP_SETTINGS_JSON_BYTES: usize = 8 * 1024;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PasswordUpdateMode {
    Keep,
    Replace,
    Clear,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PasswordUpdate {
    pub mode: PasswordUpdateMode,
    pub value: Option<String>,
}

fn default_smtp_port() -> u16 {
    587
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SmtpSettingsPutBody {
    pub enabled: bool,
    #[serde(default)]
    pub provider: MailProviderKind,
    #[serde(default)]
    pub provider_config: MailProviderConfig,
    #[serde(default)]
    pub host: String,
    #[serde(default = "default_smtp_port")]
    pub port: u16,
    #[serde(default)]
    pub tls_mode: TlsMode,
    #[serde(default)]
    pub username: String,
    pub from_address: String,
    pub recipient_address: String,
    pub password_update: PasswordUpdate,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NotifySubmissionBody {
    #[serde(default)]
    pub acknowledge_duplicate_risk: bool,
}

fn parse_json<T: serde::de::DeserializeOwned>(
    payload: Result<Json<T>, JsonRejection>,
) -> ApiResult<T> {
    payload
        .map(|Json(v)| v)
        .map_err(|err| ApiError::bad_request(format!("Dữ liệu JSON không hợp lệ: {err}")))
}

pub async fn get_smtp_settings(
    State(db): State<SqlitePool>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    let actor = require_admin(&headers, &db).await?;
    forbid_bearer_token(&actor)?;
    let settings = smtp_store::get_smtp_settings(&db).await?;
    let ver = settings.version;
    Ok((no_store_headers(Some(ver)), Json(settings.into_public())).into_response())
}

pub async fn put_smtp_settings(
    crate::operations::AdmittedMutation(_lease): crate::operations::AdmittedMutation,
    State(db): State<SqlitePool>,
    Extension(secrets): Extension<SecretStore>,
    headers: HeaderMap,
    payload: Result<Json<SmtpSettingsPutBody>, JsonRejection>,
) -> ApiResult<Response> {
    let actor = require_admin_with_csrf(&headers, &db).await?;
    forbid_bearer_token(&actor)?;
    let expected_version = parse_if_match(&headers)?;
    let body = parse_json(payload)?;

    let current = smtp_store::get_smtp_settings(&db).await?;
    if current.version != expected_version {
        return Err(ApiError::conflict(
            "Cấu hình SMTP đã thay đổi (If-Match không khớp).",
        ));
    }

    if body.provider != current.provider
        && current.secret_ref.is_some()
        && matches!(body.password_update.mode, PasswordUpdateMode::Keep)
    {
        return Err(ApiError::bad_request(
            "Không thể giữ lại thông tin xác thực cũ khi chuyển nhà cung cấp email; hãy nhập khóa mới hoặc xóa thông tin xác thực.",
        ));
    }

    let replace_secret = match body.password_update.mode {
        PasswordUpdateMode::Keep | PasswordUpdateMode::Clear => None,
        PasswordUpdateMode::Replace => {
            let raw_pw = body
                .password_update
                .value
                .as_deref()
                .ok_or_else(|| ApiError::bad_request("Thiếu mật khẩu mới khi mode=replace."))?;
            if body.provider.is_http_api() {
                validate_http_api_key(raw_pw).map_err(ApiError::bad_request)?;
            } else if raw_pw.len() > MAX_SMTP_PASSWORD_BYTES {
                return Err(ApiError::bad_request(
                    "Mật khẩu SMTP vượt quá giới hạn 1024 byte UTF-8.",
                ));
            }
            Some(raw_pw)
        }
    };

    let will_have_secret = match body.password_update.mode {
        PasswordUpdateMode::Keep => current.secret_ref.is_some(),
        PasswordUpdateMode::Clear => false,
        PasswordUpdateMode::Replace => true,
    };

    let provider_config =
        validate_provider_config(body.provider, &body.provider_config, body.enabled)
            .map_err(ApiError::bad_request)?;

    let (host, port, tls_mode, username) = if body.provider == MailProviderKind::Smtp {
        if body.port == 0 {
            return Err(ApiError::bad_request(
                "Cổng SMTP phải trong khoảng 1..=65535.",
            ));
        }
        if body.username.len() > 256
            || body
                .username
                .chars()
                .any(|c| c == '\r' || c == '\n' || c.is_control())
        {
            return Err(ApiError::bad_request("Tên đăng nhập SMTP không hợp lệ."));
        }
        let host = if body.enabled || !body.host.trim().is_empty() {
            validate_smtp_host(&body.host)?
        } else {
            String::new()
        };
        (
            host,
            body.port,
            body.tls_mode,
            body.username.trim().to_string(),
        )
    } else {
        if body.enabled && !will_have_secret {
            return Err(ApiError::bad_request(
                "Cần nhập API key để bật nhà cung cấp email đã chọn.",
            ));
        }
        (
            current.host,
            current.port,
            current.tls_mode,
            current.username,
        )
    };

    let from_address = if body.enabled || !body.from_address.trim().is_empty() {
        validate_mailbox(&body.from_address, "from_address")?.to_string()
    } else {
        String::new()
    };
    let recipient_address = if body.enabled || !body.recipient_address.trim().is_empty() {
        validate_mailbox(&body.recipient_address, "recipient_address")?.to_string()
    } else {
        String::new()
    };

    if body.enabled {
        secrets.verify_native_acl()?;
    }

    let mut newly_written_ref: Option<String> = None;
    let next_secret_ref = match body.password_update.mode {
        PasswordUpdateMode::Keep => current.secret_ref,
        PasswordUpdateMode::Clear => None,
        PasswordUpdateMode::Replace => {
            let raw_pw = replace_secret.expect("validated replace secret");
            let new_ref = secrets.write_smtp_secret(raw_pw)?;
            let ref_str = new_ref.as_str().to_string();
            newly_written_ref = Some(ref_str.clone());
            Some(ref_str)
        }
    };

    let update_res = smtp_store::put_smtp_settings_cas(
        &db,
        expected_version,
        SmtpSettingsUpdate {
            enabled: body.enabled,
            provider: body.provider,
            provider_config,
            host,
            port,
            tls_mode,
            username,
            secret_ref: next_secret_ref,
            from_address,
            recipient_address,
        },
    )
    .await;

    match update_res {
        Ok(updated) => {
            let ver = updated.version;
            Ok((
                StatusCode::OK,
                no_store_headers(Some(ver)),
                Json(updated.into_public()),
            )
                .into_response())
        }
        Err(err) => {
            if let Some(ref_str) = newly_written_ref {
                secrets.remove_secret_blob(&ref_str);
            }
            Err(err)
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TestRecipient {
    test_recipient: Option<String>,
}

pub async fn test_smtp_settings(
    crate::operations::AdmittedMutation(_lease): crate::operations::AdmittedMutation,
    State(db): State<SqlitePool>,
    Extension(smtp_service): Extension<SmtpService>,
    headers: HeaderMap,
    HostBytes(bytes): HostBytes,
) -> ApiResult<Response> {
    let actor = require_admin_with_csrf(&headers, &db).await?;
    forbid_bearer_token(&actor)?;
    let recipient = if bytes.is_empty() {
        None
    } else {
        serde_json::from_slice::<TestRecipient>(&bytes)
            .map_err(|_| ApiError::bad_request("Invalid SMTP test request."))?
            .test_recipient
    };
    if let Some(r) = recipient.as_deref() {
        validate_mailbox(r, "test_recipient")?;
    }
    smtp_service
        .send_test_email_to(recipient.as_deref())
        .await?;
    Ok((
        no_store_headers(None),
        Json(serde_json::json!({ "ok": true })),
    )
        .into_response())
}

pub async fn notify_submission(
    crate::operations::AdmittedMutation(lease): crate::operations::AdmittedMutation,
    State(db): State<SqlitePool>,
    Extension(smtp_service): Extension<SmtpService>,
    headers: HeaderMap,
    HostPath(id): HostPath<i64>,
    payload: Result<Json<NotifySubmissionBody>, JsonRejection>,
) -> ApiResult<Response> {
    let actor = require_admin_with_csrf(&headers, &db).await?;
    forbid_bearer_token(&actor)?;
    let expected_attempt_version = parse_if_match(&headers)?;
    let body = parse_json(payload)?;

    let claimed = smtp_store::claim_or_create_manual_attempt(
        &db,
        id,
        expected_attempt_version,
        body.acknowledge_duplicate_risk,
    )
    .await?;
    let svc = smtp_service.clone();
    let updated = tokio::spawn(async move {
        let _lease = lease;
        svc.execute_claimed_attempt(claimed).await
    })
    .await
    .map_err(|_| ApiError::internal("Không thể điều phối tác vụ gửi email."))??;
    let ver = updated.version;
    Ok((no_store_headers(Some(ver)), Json(updated)).into_response())
}
