use axum::{
    Json, Router,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde_json::{Value, json};

use crate::{
    app::AppState,
    auth::{AuthMethod, SessionContext},
    error::ApiError,
};

pub mod blueprint;
pub mod builder;
pub mod cloud_library;
pub mod commerce;
pub mod commerce_reviews;
pub mod contact_forms;
pub mod design;
pub mod entries;
pub(crate) mod entry_access;
mod field_discovery;
pub mod media;
pub mod openapi;
pub mod overview;
pub mod plugin_ops;
pub mod plugins;
pub(crate) mod portability;
pub mod site_ops;
pub mod site_ops_ext;
pub mod theme_icons;
pub mod themes;
pub mod themes_files;
pub mod themes_overrides;
pub mod themes_preview;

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

    pub fn with_details(mut self, details: Value) -> Self {
        self.details = Some(details);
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
        if let Some(issue) = err.policy_issue() {
            return Self::new(
                err.0,
                "builder_policy_violation",
                "Builder edit violates policy.",
            )
            .with_details(issue);
        }
        let code = match err.0 {
            StatusCode::BAD_REQUEST => "bad_request",
            StatusCode::UNAUTHORIZED => "unauthorized",
            StatusCode::FORBIDDEN => {
                if err.1.starts_with("mfa_setup_required:") {
                    "mfa_setup_required"
                } else {
                    "forbidden"
                }
            }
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

pub async fn record_bearer_audit(
    db: &sqlx::SqlitePool,
    actor: &SessionContext,
    method: &str,
    target: &str,
    status: StatusCode,
) {
    if actor.auth_method != AuthMethod::BearerToken {
        return;
    }
    let channel = if method == "MCP" { "mcp" } else { "api_v1" };
    let category = if target.contains("commerce") {
        "commerce"
    } else if target.contains("entries")
        || target.contains("entry")
        || target.contains("translation")
        || target.contains("term")
        || target.contains("revision")
    {
        "content"
    } else if target.contains("media") {
        "media"
    } else if target.contains("theme")
        || target.contains("builder")
        || target.contains("template")
        || target.contains("cloud-library")
        || target.contains("cloud_template")
        || target.contains("cloud")
        || target.contains("menu")
        || target.contains("design")
        || target.contains("options")
        || target.contains("compose")
        || target.contains("patch_page")
        || target.contains("blueprint")
    {
        "studio"
    } else if target.contains("settings") || target.contains("seo") || target.contains("redirect") {
        "settings"
    } else {
        "system"
    };
    let prefix = actor.token_prefix.as_deref().unwrap_or("token");
    let action = if method == "MCP" {
        format!("mcp.{target}")
    } else {
        format!("api.{}.{}", method.to_lowercase(), target)
    };
    crate::activity::record_activity(
        db,
        crate::storage::activity_logs::NewActivityLog {
            actor_type: "agent".to_string(),
            actor_user_id: Some(actor.user.id),
            actor_label: format!("{} · {prefix}", actor.user.username),
            token_id: actor.token_id.clone(),
            token_prefix: actor.token_prefix.clone(),
            channel: channel.to_string(),
            category: category.to_string(),
            action,
            target_type: None,
            target_id: Some(target.to_string()),
            target_title: Some(target.to_string()),
            locale: None,
            outcome: crate::activity::outcome_from_status(status).to_string(),
            http_status: status.as_u16() as i64,
            ip_address: None,
            meta_json: serde_json::to_string(&json!({
                "method": method,
                "target": target,
            }))
            .ok(),
        },
    )
    .await;
}

pub fn router() -> Router<AppState> {
    Router::new()
        .merge(crate::routes::seo_authoring::api_router())
        .merge(openapi::router())
        .merge(blueprint::router())
        .merge(contact_forms::router())
        .merge(overview::router())
        .merge(field_discovery::router())
        .merge(commerce::router())
        .merge(entries::router())
        .merge(builder::router())
        .merge(cloud_library::router())
        .merge(design::router())
        .merge(media::router())
        .merge(site_ops::router())
        .merge(site_ops_ext::router())
        .merge(themes::router())
        .merge(themes_preview::router())
        .merge(plugin_ops::router())
        .merge(plugins::router())
        .merge(hub::router())
}

mod hub;
mod seo_openapi;
