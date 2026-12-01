use axum::{
    Json, Router,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde_json::{Value, json};

use crate::{
    api_audit::{ApiAuditEntry, append_audit_entry},
    app::AppState,
    auth::{AuthMethod, SessionContext, current_time_secs},
    error::ApiError,
    paths::SitePaths,
};

pub mod builder;
pub mod design;
pub mod entries;
pub mod media;
pub mod openapi;
pub mod overview;
pub mod site_ops;
pub mod site_ops_ext;

pub struct ApiV1Error {
    pub status: StatusCode,
    pub code: &'static str,
    pub message: String,
    pub hint: Option<&'static str>,
    pub details: Option<Value>,
}

impl ApiV1Error {
    pub fn new(status: StatusCode, code: &'static str, message: impl Into<String>) -> Self {
        Self {
            status,
            code,
            message: message.into(),
            hint: None,
            details: None,
        }
    }

    pub fn with_hint(mut self, hint: &'static str) -> Self {
        self.hint = Some(hint);
        self
    }

    pub fn bad_request(message: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, "bad_request", message)
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new(StatusCode::NOT_FOUND, "not_found", message)
    }

    pub fn precondition_required(message: impl Into<String>) -> Self {
        Self::new(
            StatusCode::PRECONDITION_REQUIRED,
            "precondition_required",
            message,
        )
        .with_hint("Pass If-Match: \"vN\" header from the latest GET response.")
    }
}

impl From<ApiError> for ApiV1Error {
    fn from(err: ApiError) -> Self {
        let code = match err.0 {
            StatusCode::BAD_REQUEST => "bad_request",
            StatusCode::UNAUTHORIZED => "unauthorized",
            StatusCode::FORBIDDEN => "forbidden",
            StatusCode::NOT_FOUND => "not_found",
            StatusCode::CONFLICT => "conflict",
            StatusCode::PRECONDITION_FAILED => "precondition_failed",
            StatusCode::PRECONDITION_REQUIRED => "precondition_required",
            StatusCode::UNPROCESSABLE_ENTITY => "validation_error",
            StatusCode::TOO_MANY_REQUESTS => "rate_limited",
            StatusCode::SERVICE_UNAVAILABLE => "service_unavailable",
            _ => "internal_error",
        };
        let hint = match err.0 {
            StatusCode::PRECONDITION_FAILED => {
                Some("Resource version changed. Re-fetch to get the latest ETag \"vN\".")
            }
            StatusCode::PRECONDITION_REQUIRED => Some("Pass If-Match: \"vN\" header."),
            StatusCode::FORBIDDEN => Some("Check token scopes or role permissions."),
            _ => None,
        };
        Self {
            status: err.0,
            code,
            message: err.1.into_owned(),
            hint,
            details: None,
        }
    }
}

impl From<sqlx::Error> for ApiV1Error {
    fn from(err: sqlx::Error) -> Self {
        ApiError::from(err).into()
    }
}

impl IntoResponse for ApiV1Error {
    fn into_response(self) -> Response {
        let body = json!({
            "error": {
                "code": self.code,
                "message": self.message,
                "hint": self.hint,
                "details": self.details,
            }
        });
        (
            self.status,
            [(header::CACHE_CONTROL, "no-store")],
            Json(body),
        )
            .into_response()
    }
}

pub fn parse_if_match_version(headers: &HeaderMap) -> Result<i64, ApiV1Error> {
    let raw = headers
        .get(header::IF_MATCH)
        .ok_or_else(|| ApiV1Error::precondition_required("Missing If-Match header."))?
        .to_str()
        .map_err(|_| ApiV1Error::bad_request("Invalid If-Match header."))?;
    let digits = raw
        .strip_prefix("\"v")
        .and_then(|s| s.strip_suffix('"'))
        .ok_or_else(|| ApiV1Error::bad_request("If-Match must have format \"vN\"."))?;
    digits
        .parse::<i64>()
        .ok()
        .filter(|v| *v >= 1)
        .ok_or_else(|| ApiV1Error::bad_request("Invalid If-Match version."))
}

pub fn record_bearer_audit(actor: &SessionContext, method: &str, target: &str, status: StatusCode) {
    if actor.auth_method != AuthMethod::BearerToken {
        return;
    }
    let runtime_dir = SitePaths::from_env()
        .map(|p| p.runtime_dir())
        .unwrap_or_else(|_| std::path::PathBuf::from("runtime"));
    append_audit_entry(
        &runtime_dir,
        &ApiAuditEntry {
            timestamp: format!("{}", current_time_secs()),
            token_id: actor.token_id.clone().unwrap_or_default(),
            token_prefix: actor.token_prefix.clone().unwrap_or_default(),
            method: method.to_string(),
            target: target.to_string(),
            status: status.as_u16(),
            outcome: if status.is_success() { "ok" } else { "error" }.to_string(),
        },
    );
}

pub fn router() -> Router<AppState> {
    Router::new()
        .merge(openapi::router())
        .merge(overview::router())
        .merge(entries::router())
        .merge(builder::router())
        .merge(design::router())
        .merge(media::router())
        .merge(site_ops::router())
        .merge(site_ops_ext::router())
}
