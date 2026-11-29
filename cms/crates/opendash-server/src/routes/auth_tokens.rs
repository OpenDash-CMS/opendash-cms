use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Path, State},
    http::{HeaderMap, StatusCode},
    routing::{delete, get},
};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;

use crate::{
    app::AppState,
    auth::{generate_random_token, hash_token, require_admin, require_admin_with_csrf},
    error::{ApiError, ApiResult},
    operations::AdmittedMutation,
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
}

async fn tokens_list(
    State(db): State<SqlitePool>,
    headers: HeaderMap,
) -> ApiResult<Json<ApiTokenListResponse>> {
    let _admin = require_admin(&headers, &db).await?;
    let items = list_api_tokens(&db).await?;
    Ok(Json(ApiTokenListResponse { items }))
}

async fn tokens_create(
    AdmittedMutation(_lease): AdmittedMutation,
    State(db): State<SqlitePool>,
    headers: HeaderMap,
    Json(input): Json<CreateApiTokenInput>,
) -> ApiResult<(StatusCode, Json<CreatedApiTokenResponse>)> {
    let admin = require_admin_with_csrf(&headers, &db).await?;
    let name = input.name.trim();
    if name.is_empty() || name.len() > 80 {
        return Err(ApiError::bad_request(
            "Tên API token phải từ 1 đến 80 ký tự.",
        ));
    }
    if let Some(days) = input.expires_days {
        if !(1..=365).contains(&days) {
            return Err(ApiError::bad_request(
                "Thời hạn token (expires_days) phải từ 1 đến 365 ngày.",
            ));
        }
    }

    let active_count = count_active_tokens_for_user(&db, admin.user.id).await?;
    if active_count >= MAX_ACTIVE_TOKENS_PER_USER {
        return Err(ApiError::unprocessable(
            "Đã đạt giới hạn tối đa 32 API token đang hoạt động cho tài khoản này.",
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
        input.expires_days,
    )
    .await?;

    Ok((
        StatusCode::CREATED,
        Json(CreatedApiTokenResponse { summary, token }),
    ))
}

async fn tokens_revoke(
    AdmittedMutation(_lease): AdmittedMutation,
    State(db): State<SqlitePool>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<StatusCode> {
    let _admin = require_admin_with_csrf(&headers, &db).await?;
    if !revoke_api_token(&db, &id).await? {
        return Err(ApiError::not_found("Không tìm thấy API token."));
    }
    Ok(StatusCode::NO_CONTENT)
}
