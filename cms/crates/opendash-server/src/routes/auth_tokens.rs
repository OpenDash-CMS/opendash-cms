use crate::l10n::host_extractors::{HostJson, HostPath, HostQuery};
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Path, Query, State},
    http::{HeaderMap, StatusCode},
    routing::{delete, get},
};
use opendash_core::api_auth::{resolve_requested_scopes, serialize_scopes};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;

use crate::{
    api_audit::{ApiAuditEntry, read_recent_audit_entries},
    app::AppState,
    auth::{
        forbid_bearer_token, generate_random_token, hash_token, require_admin,
        require_admin_with_csrf,
    },
    error::{ApiError, ApiResult},
    operations::AdmittedMutation,
    paths::SitePaths,
    storage::api_tokens::{
        AdminApiTokenSummary, MAX_ACTIVE_TOKENS_PER_USER, count_active_tokens_for_user,
        create_api_token, list_api_tokens, revoke_api_token,
    },
};

pub const API_TOKEN_PREFIX: &str = "od_pat_";

#[derive(Debug, Deserialize)]
pub struct CreateApiTokenInput {
    pub name: String,
    #[serde(default)]
    pub expires_days: Option<i64>,
    #[serde(default)]
    pub preset: Option<String>,
    #[serde(default)]
    pub scopes: Option<Vec<String>>,
}

#[derive(Debug, Deserialize, Default)]
pub struct AuditLogQuery {
    pub limit: Option<usize>,
}

#[derive(Debug, Serialize)]
pub struct ApiAuditLogResponse {
    pub items: Vec<ApiAuditEntry>,
}

#[derive(Debug, Serialize)]
pub struct CreatedApiTokenResponse {
    #[serde(flatten)]
    pub summary: AdminApiTokenSummary,
    pub token: String,
}

#[derive(Debug, Serialize)]
pub struct ApiTokenListResponse {
    pub items: Vec<AdminApiTokenSummary>,
}

pub fn generate_pat_secret() -> (String, String, String) {
    let raw_hex = generate_random_token();
    let full = format!("{API_TOKEN_PREFIX}{raw_hex}");
    let prefix = full.chars().take(15).collect::<String>();
    let hash = hash_token(&full);
    (full, prefix, hash)
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/admin/tokens",
            get(tokens_list)
                .post(tokens_create)
                .layer(DefaultBodyLimit::max(4096)),
        )
        .route("/api/admin/tokens/{id}", delete(tokens_revoke))
        .route("/api/admin/tokens/audit-logs", get(tokens_audit_logs))
}

async fn tokens_list(
    State(db): State<SqlitePool>,
    headers: HeaderMap,
) -> ApiResult<Json<ApiTokenListResponse>> {
    let admin = require_admin(&headers, &db).await?;
    forbid_bearer_token(&admin)?;
    let items = list_api_tokens(&db).await?;
    Ok(Json(ApiTokenListResponse { items }))
}

async fn tokens_audit_logs(
    State(db): State<SqlitePool>,
    headers: HeaderMap,
    HostQuery(query): HostQuery<AuditLogQuery>,
) -> ApiResult<Json<ApiAuditLogResponse>> {
    let admin = require_admin(&headers, &db).await?;
    forbid_bearer_token(&admin)?;
    let items =
        crate::storage::activity_logs::list_agent_audit_compat(&db, query.limit.unwrap_or(50))
            .await?;
    Ok(Json(ApiAuditLogResponse { items }))
}

async fn tokens_create(
    AdmittedMutation(_lease): AdmittedMutation,
    State(db): State<SqlitePool>,
    headers: HeaderMap,
    HostJson(input): HostJson<CreateApiTokenInput>,
) -> ApiResult<(StatusCode, Json<CreatedApiTokenResponse>)> {
    let admin = require_admin_with_csrf(&headers, &db).await?;
    forbid_bearer_token(&admin)?;
    let resolved_scopes =
        resolve_requested_scopes(input.preset.as_deref(), input.scopes.as_deref())
            .map_err(ApiError::bad_request)?;
    let scopes_json = serialize_scopes(&resolved_scopes);
    let name = input.name.trim();
    if name.is_empty() || name.len() > 80 {
        return Err(ApiError::bad_request(
            "The API token name must be 1 to 80 characters.",
        ));
    }
    if let Some(days) = input.expires_days {
        if !(1..=365).contains(&days) {
            return Err(ApiError::bad_request(
                "The token lifetime (expires_days) must be 1 to 365 days.",
            ));
        }
    }

    let active_count = count_active_tokens_for_user(&db, admin.user.id).await?;
    if active_count >= MAX_ACTIVE_TOKENS_PER_USER {
        return Err(ApiError::unprocessable(
            "The maximum of 32 active API tokens for this account has been reached.",
        ));
    }

    let id = format!("tok_{}", &generate_random_token()[..24]);
    let (token, token_prefix, token_hash) = generate_pat_secret();
    let summary = create_api_token(
        &db,
        &id,
        admin.user.id,
        name,
        &token_prefix,
        &token_hash,
        &scopes_json,
        input.expires_days,
    )
    .await?;

    crate::activity::record_session_activity(
        &db,
        &admin,
        "auth",
        "token.create",
        Some("token"),
        Some(&summary.id),
        Some(&summary.name),
        None,
        StatusCode::CREATED,
        None,
    )
    .await;

    Ok((
        StatusCode::CREATED,
        Json(CreatedApiTokenResponse { summary, token }),
    ))
}

async fn tokens_revoke(
    AdmittedMutation(_lease): AdmittedMutation,
    State(db): State<SqlitePool>,
    headers: HeaderMap,
    HostPath(id): HostPath<String>,
) -> ApiResult<StatusCode> {
    let admin = require_admin_with_csrf(&headers, &db).await?;
    forbid_bearer_token(&admin)?;
    if !revoke_api_token(&db, &id).await? {
        return Err(ApiError::not_found("The API token was not found."));
    }
    crate::activity::record_session_activity(
        &db,
        &admin,
        "auth",
        "token.revoke",
        Some("token"),
        Some(&id),
        None,
        None,
        StatusCode::NO_CONTENT,
        None,
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}
