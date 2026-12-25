//! M3-S24: Admin-only user management. All writes and session revocations
//! are serialized inside storage/auth's SQLite transaction.
use crate::l10n::host_extractors::{HostPath, HostQuery};
use axum::{
    Json,
    extract::{State, rejection::JsonRejection},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::{Deserialize, de::DeserializeOwned};
use sqlx::SqlitePool;

use opendash_core::content::PatchField;

use crate::{
    app::AppState,
    auth::{
        Role, forbid_bearer_token, hash_password_blocking, require_admin, require_admin_with_csrf,
        require_session_allow_mfa_setup, require_session_with_csrf, validate_password,
        validate_username, verify_password_blocking,
    },
    error::{ApiError, ApiResult},
    storage::{
        auth as users,
        auth_security::{account_admin, profile as profile_store},
    },
};

const MAX_USERS_JSON_BYTES: usize = 8 * 1024;

pub fn max_users_json_bytes() -> usize {
    MAX_USERS_JSON_BYTES
}

#[derive(Default, Deserialize)]
pub struct UserPagination {
    q: Option<String>,
    role: Option<String>,
    limit: Option<i64>,
    offset: Option<i64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewUser {
    username: String,
    password: String,
    role: Option<String>,
    #[serde(default)]
    email: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PatchUser {
    username: Option<String>,
    role: Option<String>,
    #[serde(
        default,
        deserialize_with = "opendash_core::content::deserialize_patch_field"
    )]
    email: PatchField<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PasswordReset {
    password: String,
}

fn parse_body<T: DeserializeOwned>(result: Result<Json<T>, JsonRejection>) -> ApiResult<T> {
    result
        .map(|Json(body)| body)
        .map_err(|_| ApiError::bad_request("Dữ liệu JSON không hợp lệ."))
}

fn parse_role(role: &str) -> ApiResult<Role> {
    Role::from_str(role).ok_or_else(|| ApiError::bad_request("Vai trò phải là admin hoặc editor."))
}

pub(crate) fn valid_user_id(id: i64) -> ApiResult<()> {
    if id > 0 {
        Ok(())
    } else {
        Err(ApiError::bad_request(
            "ID người dùng phải là số nguyên dương.",
        ))
    }
}

pub(crate) fn parse_version(headers: &HeaderMap) -> ApiResult<i64> {
    let value = headers
        .get(header::IF_MATCH)
        .ok_or_else(|| ApiError::precondition_required("Cần If-Match phiên bản người dùng."))?
        .to_str()
        .map_err(|_| ApiError::bad_request("If-Match không hợp lệ."))?;
    let digits = value
        .strip_prefix("\"v")
        .and_then(|s| s.strip_suffix('"'))
        .ok_or_else(|| ApiError::bad_request("If-Match must have the format \"v1\"."))?;
    if digits.is_empty() || digits.starts_with('0') || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(ApiError::bad_request("If-Match không hợp lệ."));
    }
    let version = digits
        .parse::<i64>()
        .map_err(|_| ApiError::bad_request("If-Match không hợp lệ."))?;
    if version < 1 {
        return Err(ApiError::bad_request("If-Match không hợp lệ."));
    }
    Ok(version)
}

pub(crate) fn user_summary_response(status: StatusCode, summary: users::UserSummary) -> Response {
    response(status, summary)
}

fn response(status: StatusCode, summary: users::UserSummary) -> Response {
    (
        status,
        [
            (header::ETAG, format!("\"v{}\"", summary.version)),
            (header::CACHE_CONTROL, "no-store".to_string()),
        ],
        Json(summary),
    )
        .into_response()
}

pub async fn user_list(
    State(db): State<SqlitePool>,
    headers: HeaderMap,
    HostQuery(pagination): HostQuery<UserPagination>,
) -> ApiResult<Response> {
    let actor = require_admin(&headers, &db).await?;
    forbid_bearer_token(&actor)?;
    let limit = pagination.limit.unwrap_or(50);
    let offset = pagination.offset.unwrap_or(0);
    if !(1..=100).contains(&limit) || offset < 0 {
        return Err(ApiError::bad_request("Phân trang không hợp lệ."));
    }
    let page = crate::storage::auth_users_query::list(
        &db,
        pagination.q.as_deref(),
        pagination.role.as_deref(),
        limit,
        offset,
    )
    .await?;
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(page)).into_response())
}

pub async fn user_create(
    crate::operations::AdmittedMutation(lease): crate::operations::AdmittedMutation,
    State(state): State<AppState>,
    headers: HeaderMap,
    payload: Result<Json<NewUser>, JsonRejection>,
) -> ApiResult<Response> {
    let actor = require_admin_with_csrf(&headers, &state.db).await?;
    forbid_bearer_token(&actor)?;
    let input = parse_body(payload)?;
    validate_username(&input.username).map_err(ApiError::bad_request)?;
    validate_password(&input.password).map_err(ApiError::bad_request)?;
    let role = match input.role {
        Some(s) => parse_role(&s)?,
        None => Role::Editor,
    };
    let email = profile_store::normalize_optional_email(input.email.as_deref())?;
    let hash = hash_password_blocking(input.password).await?;
    let summary = users::create_user(
        &state.db,
        &actor,
        &input.username,
        email.as_deref(),
        &hash,
        role,
    )
    .await?;
    state
        .hooks
        .emit_user_after_create(lease, &summary, Some(actor.user.id));
    Ok(response(StatusCode::CREATED, summary))
}

pub async fn user_patch(
    crate::operations::AdmittedMutation(lease): crate::operations::AdmittedMutation,
    State(state): State<AppState>,
    headers: HeaderMap,
    HostPath(id): HostPath<i64>,
    payload: Result<Json<PatchUser>, JsonRejection>,
) -> ApiResult<Response> {
    let actor = require_admin_with_csrf(&headers, &state.db).await?;
    forbid_bearer_token(&actor)?;
    valid_user_id(id)?;
    let version = parse_version(&headers)?;
    let input = parse_body(payload)?;
    if input.username.is_none()
        && input.role.is_none()
        && matches!(input.email, PatchField::Omitted)
    {
        return Err(ApiError::bad_request("Cần username, email hoặc role."));
    }
    if let Some(username) = &input.username {
        validate_username(username).map_err(ApiError::bad_request)?;
    }
    let email = profile_store::normalize_email_patch(input.email)?;
    let role = input.role.as_deref().map(parse_role).transpose()?;
    let receipt = account_admin::patch_user_with_receipt(
        &state.db,
        &actor,
        id,
        version,
        input.username.as_deref(),
        role,
        email,
    )
    .await?;
    state.hooks.emit_user_after_update(
        lease,
        receipt.summary.id,
        &receipt.summary.username,
        receipt.summary.role.as_str(),
        receipt.summary.email.as_deref(),
        &receipt.updated_fields,
        Some(actor.user.id),
    );
    Ok(response(StatusCode::OK, receipt.summary))
}

pub async fn user_reset_password(
    crate::operations::AdmittedMutation(lease): crate::operations::AdmittedMutation,
    State(state): State<AppState>,
    headers: HeaderMap,
    HostPath(id): HostPath<i64>,
    payload: Result<Json<PasswordReset>, JsonRejection>,
) -> ApiResult<Response> {
    let actor = require_admin_with_csrf(&headers, &state.db).await?;
    forbid_bearer_token(&actor)?;
    valid_user_id(id)?;
    let version = parse_version(&headers)?;
    let input = parse_body(payload)?;
    validate_password(&input.password).map_err(ApiError::bad_request)?;
    let hash = hash_password_blocking(input.password).await?;
    let summary = users::reset_password(&state.db, &actor, id, version, &hash).await?;
    state.hooks.emit_user_after_update(
        lease,
        summary.id,
        &summary.username,
        summary.role.as_str(),
        summary.email.as_deref(),
        &["password"],
        Some(actor.user.id),
    );
    Ok(response(StatusCode::OK, summary))
}

pub async fn user_delete(
    crate::operations::AdmittedMutation(lease): crate::operations::AdmittedMutation,
    auth_secrets: Option<axum::Extension<crate::secrets::AuthSecretStore>>,
    State(state): State<AppState>,
    headers: HeaderMap,
    HostPath(id): HostPath<i64>,
) -> ApiResult<Response> {
    let actor = require_admin_with_csrf(&headers, &state.db).await?;
    forbid_bearer_token(&actor)?;
    valid_user_id(id)?;
    let version = parse_version(&headers)?;
    let secret_refs = users::delete_user(&state.db, &actor, id, version).await?;
    if let Some(axum::Extension(store)) = auth_secrets {
        for secret_ref in secret_refs {
            let _ = store.remove_totp_secret(&secret_ref);
        }
    }
    state.hooks.emit_user_after_delete(lease, id, actor.user.id);
    Ok((
        StatusCode::NO_CONTENT,
        [(header::CACHE_CONTROL, "no-store")],
    )
        .into_response())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpdateProfileInput {
    pub username: Option<String>,
    #[serde(
        default,
        deserialize_with = "opendash_core::content::deserialize_patch_field"
    )]
    pub email: PatchField<String>,
    pub current_password: Option<String>,
    pub new_password: Option<String>,
}

pub async fn profile_get(State(db): State<SqlitePool>, headers: HeaderMap) -> ApiResult<Response> {
    let actor = require_session_allow_mfa_setup(&headers, &db).await?;
    let summary = users::get_profile(&db, actor.user.id).await?;
    Ok(response(StatusCode::OK, summary))
}

pub async fn profile_put(
    crate::operations::AdmittedMutation(lease): crate::operations::AdmittedMutation,
    State(state): State<AppState>,
    headers: HeaderMap,
    payload: Result<Json<UpdateProfileInput>, JsonRejection>,
) -> ApiResult<Response> {
    let actor = require_session_with_csrf(&headers, &state.db).await?;
    forbid_bearer_token(&actor)?;
    let version = parse_version(&headers)?;
    let input = parse_body(payload)?;
    if input.username.is_none()
        && input.new_password.is_none()
        && matches!(input.email, PatchField::Omitted)
    {
        return Err(ApiError::bad_request(
            "Cần username, email hoặc new_password.",
        ));
    }
    if let Some(username) = &input.username {
        validate_username(username).map_err(ApiError::bad_request)?;
    }
    let email = profile_store::normalize_email_patch(input.email)?;
    let current_password_verified = if let Some(curr_pw) = input.current_password.as_deref() {
        let stored_hash = users::load_user_password_hash(&state.db, actor.user.id).await?;
        let ok = verify_password_blocking(curr_pw.to_owned(), stored_hash).await?;
        if !ok {
            return Err(ApiError::forbidden(
                "invalid_current_password: Mật khẩu hiện tại không đúng.",
            ));
        }
        true
    } else {
        false
    };
    let new_hash = if let Some(new_pw) = &input.new_password {
        if !current_password_verified {
            return Err(ApiError::forbidden(
                "invalid_current_password: Phải nhập mật khẩu hiện tại khi đổi mật khẩu.",
            ));
        }
        validate_password(new_pw).map_err(ApiError::bad_request)?;
        Some(hash_password_blocking(new_pw.clone()).await?)
    } else {
        None
    };
    let receipt = profile_store::update_own_profile_with_receipt(
        &state.db,
        &actor,
        version,
        input.username.as_deref(),
        email,
        new_hash.as_deref(),
        current_password_verified,
    )
    .await?;
    state.hooks.emit_user_after_update(
        lease,
        receipt.summary.id,
        &receipt.summary.username,
        receipt.summary.role.as_str(),
        receipt.summary.email.as_deref(),
        &receipt.updated_fields,
        Some(actor.user.id),
    );
    Ok(response(StatusCode::OK, receipt.summary))
}
