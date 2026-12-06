use axum::{
    Extension, Json,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;

use crate::{
    auth::{forbid_bearer_token, require_admin, require_admin_with_csrf, verify_password_blocking},
    error::{ApiError, ApiResult},
    l10n::host_extractors::{HostJson, HostPath},
    routes::users::{parse_version, user_summary_response, valid_user_id},
    secrets::AuthSecretStore,
    storage::{
        auth as auth_storage,
        auth_security::{TwoFactorPolicy, policy as policy_store, totp as totp_store},
    },
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AdminReset2faInput {
    pub admin_current_password: String,
}

#[derive(Serialize)]
pub struct AuthSecurityPolicyResponse {
    pub two_factor_policy: TwoFactorPolicy,
    pub version: i64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AuthSecurityPolicyInput {
    pub two_factor_policy: TwoFactorPolicy,
}

pub async fn admin_user_2fa_reset(
    crate::operations::AdmittedMutation(_lease): crate::operations::AdmittedMutation,
    State(db): State<SqlitePool>,
    Extension(auth_secrets): Extension<AuthSecretStore>,
    headers: HeaderMap,
    HostPath(id): HostPath<i64>,
    HostJson(input): HostJson<AdminReset2faInput>,
) -> ApiResult<Response> {
    let actor = require_admin_with_csrf(&headers, &db).await?;
    forbid_bearer_token(&actor)?;
    valid_user_id(id)?;
    let version = parse_version(&headers)?;
    if id == actor.user.id {
        return Err(ApiError::conflict(
            "cannot_self_reset_2fa: Không thể tự đặt lại 2FA của chính bạn qua màn quản trị.",
        ));
    }
    let stored_hash = auth_storage::load_user_password_hash(&db, actor.user.id).await?;
    if !verify_password_blocking(input.admin_current_password, stored_hash).await? {
        return Err(ApiError::forbidden(
            "invalid_current_password: Mật khẩu hiện tại không đúng.",
        ));
    }

    let summary =
        totp_store::admin_reset_user_2fa(&db, &auth_secrets, &actor, id, version).await?;
    crate::activity::record_session_activity(
        &db,
        &actor,
        "auth",
        "admin_user_2fa_reset",
        Some("user"),
        Some(&summary.id.to_string()),
        Some(&summary.username),
        None,
        StatusCode::OK,
        None,
    )
    .await;
    Ok(user_summary_response(StatusCode::OK, summary))
}

pub async fn admin_auth_security_get(
    State(db): State<SqlitePool>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    let actor = require_admin(&headers, &db).await?;
    forbid_bearer_token(&actor)?;
    let policy = policy_store::get_auth_security_policy(&db).await?;
    Ok((
        StatusCode::OK,
        [
            (header::ETAG, format!("\"v{}\"", policy.version)),
            (header::CACHE_CONTROL, "no-store".to_owned()),
        ],
        Json(AuthSecurityPolicyResponse {
            two_factor_policy: policy.policy,
            version: policy.version,
        }),
    )
        .into_response())
}

pub async fn admin_auth_security_put(
    crate::operations::AdmittedMutation(_lease): crate::operations::AdmittedMutation,
    State(db): State<SqlitePool>,
    headers: HeaderMap,
    HostJson(input): HostJson<AuthSecurityPolicyInput>,
) -> ApiResult<Response> {
    let actor = require_admin_with_csrf(&headers, &db).await?;
    forbid_bearer_token(&actor)?;
    let version = parse_version(&headers)?;
    let next =
        policy_store::put_auth_security_policy_cas(&db, &actor, version, input.two_factor_policy)
            .await?;
    crate::activity::record_session_activity(
        &db,
        &actor,
        "settings",
        "auth_security_policy_updated",
        Some("settings"),
        Some("auth_security"),
        None,
        None,
        StatusCode::OK,
        Some(serde_json::json!({ "two_factor_policy": next.policy })),
    )
    .await;
    Ok((
        StatusCode::OK,
        [
            (header::ETAG, format!("\"v{}\"", next.version)),
            (header::CACHE_CONTROL, "no-store".to_owned()),
        ],
        Json(AuthSecurityPolicyResponse {
            two_factor_policy: next.policy,
            version: next.version,
        }),
    )
        .into_response())
}
