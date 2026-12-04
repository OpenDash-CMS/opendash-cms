use axum::{
    Extension, Json,
    extract::{State, rejection::JsonRejection},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use opendash_core::sheets::{
    validate_apps_script_webhook_url, validate_sheet_name, validate_sheet_shared_secret,
};
use serde::Deserialize;
use sqlx::SqlitePool;

use crate::{
    auth::{forbid_bearer_token, require_admin, require_admin_with_csrf},
    contact_sheets::SheetSyncService,
    error::{ApiError, ApiResult},
    l10n::host_extractors::{HostBytes, HostPath},
    routes::settings::{no_store_headers, parse_if_match_allow_zero},
    secrets::SecretStore,
    storage::contact_sheets::{self as sheet_store, SheetConfigUpdate},
};

pub const MAX_SHEET_CONFIG_JSON_BYTES: usize = 8 * 1024;
pub const MAX_SHEET_ACTION_JSON_BYTES: usize = 4096;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SheetSecretUpdateMode {
    Keep,
    Replace,
    Clear,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SheetSecretUpdate {
    pub mode: SheetSecretUpdateMode,
    pub value: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SheetConfigPutBody {
    pub enabled: bool,
    pub webhook_url: String,
    #[serde(default)]
    pub sheet_name: String,
    pub secret_update: SheetSecretUpdate,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct TestSheetBody {}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SyncSubmissionBody {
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

pub async fn admin_get_form_sheet(
    State(db): State<SqlitePool>,
    headers: HeaderMap,
    HostPath(id): HostPath<i64>,
) -> ApiResult<Response> {
    let actor = require_admin(&headers, &db).await?;
    forbid_bearer_token(&actor)?;
    let cfg = sheet_store::get_sheet_config(&db, id).await?;
    let ver = cfg.version;
    Ok((no_store_headers(Some(ver)), Json(cfg.into_public())).into_response())
}

pub async fn admin_put_form_sheet(
    crate::operations::AdmittedMutation(_lease): crate::operations::AdmittedMutation,
    State(db): State<SqlitePool>,
    Extension(secrets): Extension<SecretStore>,
    headers: HeaderMap,
    HostPath(id): HostPath<i64>,
    payload: Result<Json<SheetConfigPutBody>, JsonRejection>,
) -> ApiResult<Response> {
    let actor = require_admin_with_csrf(&headers, &db).await?;
    forbid_bearer_token(&actor)?;
    let expected_version = parse_if_match_allow_zero(&headers)?;
    let body = parse_json(payload)?;

    let current = sheet_store::get_sheet_config(&db, id).await?;
    if current.version != expected_version {
        return Err(ApiError::conflict(
            "Cấu hình Google Sheets của form đã thay đổi (If-Match không khớp).",
        ));
    }

    let replace_secret = match body.secret_update.mode {
        SheetSecretUpdateMode::Keep | SheetSecretUpdateMode::Clear => None,
        SheetSecretUpdateMode::Replace => {
            let raw = body
                .secret_update
                .value
                .as_deref()
                .ok_or_else(|| ApiError::bad_request("Thiếu secret mới khi mode=replace."))?;
            validate_sheet_shared_secret(raw).map_err(ApiError::bad_request)?;
            Some(raw)
        }
    };

    let sheet_name = validate_sheet_name(&body.sheet_name).map_err(ApiError::bad_request)?;
    let webhook_url = if body.enabled {
        if body.webhook_url.trim().is_empty() {
            return Err(ApiError::bad_request(
                "Cần nhập URL Google Apps Script để bật đồng bộ Google Sheets.",
            ));
        }
        validate_apps_script_webhook_url(&body.webhook_url).map_err(ApiError::bad_request)?
    } else if !body.webhook_url.trim().is_empty() {
        validate_apps_script_webhook_url(&body.webhook_url).map_err(ApiError::bad_request)?
    } else {
        String::new()
    };

    if body.enabled {
        secrets.verify_native_acl()?;
    }

    let old_secret_ref = current.secret_ref.clone();
    let mut newly_written_ref: Option<String> = None;
    let next_secret_ref = match body.secret_update.mode {
        SheetSecretUpdateMode::Keep => current.secret_ref,
        SheetSecretUpdateMode::Clear => None,
        SheetSecretUpdateMode::Replace => {
            let raw = replace_secret.expect("validated secret");
            let new_ref = secrets.write_smtp_secret(raw)?;
            let ref_str = new_ref.as_str().to_string();
            newly_written_ref = Some(ref_str.clone());
            Some(ref_str)
        }
    };

    let update_res = sheet_store::put_sheet_config_cas(
        &db,
        id,
        expected_version,
        SheetConfigUpdate {
            enabled: body.enabled,
            webhook_url,
            sheet_name,
            secret_ref: next_secret_ref.clone(),
        },
    )
    .await;

    match update_res {
        Ok(updated) => {
            if let Some(old_ref) = old_secret_ref
                && next_secret_ref.as_deref() != Some(old_ref.as_str())
            {
                let _ = sheet_store::cleanup_unused_secret_blob(&db, &secrets, &old_ref).await;
            }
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

pub async fn admin_test_form_sheet(
    crate::operations::AdmittedMutation(_lease): crate::operations::AdmittedMutation,
    State(db): State<SqlitePool>,
    Extension(sheet_sync_service): Extension<SheetSyncService>,
    headers: HeaderMap,
    HostPath(id): HostPath<i64>,
    HostBytes(bytes): HostBytes,
) -> ApiResult<Response> {
    let actor = require_admin_with_csrf(&headers, &db).await?;
    forbid_bearer_token(&actor)?;
    if !bytes.is_empty() {
        serde_json::from_slice::<TestSheetBody>(&bytes)
            .map_err(|_| ApiError::bad_request("Yêu cầu kiểm tra Google Sheets không hợp lệ."))?;
    }
    sheet_sync_service.test_form_sheet_connection(id).await?;
    Ok((
        no_store_headers(None),
        Json(serde_json::json!({ "ok": true })),
    )
        .into_response())
}

pub async fn admin_sync_submission_sheet(
    crate::operations::AdmittedMutation(lease): crate::operations::AdmittedMutation,
    State(db): State<SqlitePool>,
    Extension(sheet_sync_service): Extension<SheetSyncService>,
    recovery: Option<Extension<crate::config::RecoveryState>>,
    headers: HeaderMap,
    HostPath(id): HostPath<i64>,
    payload: Result<Json<SyncSubmissionBody>, JsonRejection>,
) -> ApiResult<Response> {
    let actor = require_admin_with_csrf(&headers, &db).await?;
    forbid_bearer_token(&actor)?;
    let expected_attempt_version = parse_if_match_allow_zero(&headers)?;
    let body = parse_json(payload)?;

    if recovery
        .as_ref()
        .is_some_and(|Extension(r)| r.is_safe_mode())
    {
        return Err(ApiError::service_unavailable(
            "Hệ thống đang ở safe mode sau khi khôi phục; đồng bộ Google Sheets đang bị tắt.",
        ));
    }

    let claimed = sheet_store::claim_or_create_manual_attempt(
        &db,
        id,
        expected_attempt_version,
        body.acknowledge_duplicate_risk,
    )
    .await?;
    let svc = sheet_sync_service.clone();
    let updated = tokio::spawn(async move {
        let _lease = lease;
        svc.execute_claimed_attempt(claimed).await
    })
    .await
    .map_err(|_| ApiError::internal("Không thể điều phối tác vụ đồng bộ Google Sheets."))??;
    let ver = updated.version;
    Ok((no_store_headers(Some(ver)), Json(updated)).into_response())
}
