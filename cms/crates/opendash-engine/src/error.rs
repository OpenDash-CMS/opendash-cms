use std::borrow::Cow;

use axum::{
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};

#[derive(Debug, Clone)]
pub struct ApiError(pub StatusCode, pub Cow<'static, str>);
pub type ApiResult<T> = Result<T, ApiError>;

impl ApiError {
    pub fn policy_issue(&self) -> Option<serde_json::Value> {
        if !self.1.starts_with("{") {
            return None;
        }
        let value: serde_json::Value = serde_json::from_str(&self.1).ok()?;
        (value["code"] == "builder_policy_violation").then_some(value)
    }
    pub fn bad_request(message: impl Into<Cow<'static, str>>) -> Self {
        Self(StatusCode::BAD_REQUEST, message.into())
    }

    pub fn unauthorized(message: impl Into<Cow<'static, str>>) -> Self {
        Self(StatusCode::UNAUTHORIZED, message.into())
    }

    pub fn forbidden(message: impl Into<Cow<'static, str>>) -> Self {
        Self(StatusCode::FORBIDDEN, message.into())
    }

    pub fn conflict(message: impl Into<Cow<'static, str>>) -> Self {
        Self(StatusCode::CONFLICT, message.into())
    }

    pub fn not_found(message: impl Into<Cow<'static, str>>) -> Self {
        Self(StatusCode::NOT_FOUND, message.into())
    }

    pub fn precondition_failed(message: impl Into<Cow<'static, str>>) -> Self {
        Self(StatusCode::PRECONDITION_FAILED, message.into())
    }

    pub fn precondition_required(message: impl Into<Cow<'static, str>>) -> Self {
        Self(StatusCode::PRECONDITION_REQUIRED, message.into())
    }

    pub fn unsupported_media_type(message: impl Into<Cow<'static, str>>) -> Self {
        Self(StatusCode::UNSUPPORTED_MEDIA_TYPE, message.into())
    }

    pub fn internal(message: impl Into<Cow<'static, str>>) -> Self {
        Self(StatusCode::INTERNAL_SERVER_ERROR, message.into())
    }

    pub fn unprocessable(message: impl Into<Cow<'static, str>>) -> Self {
        Self(StatusCode::UNPROCESSABLE_ENTITY, message.into())
    }

    pub fn too_many_requests(message: impl Into<Cow<'static, str>>) -> Self {
        Self(StatusCode::TOO_MANY_REQUESTS, message.into())
    }

    pub fn service_unavailable(message: impl Into<Cow<'static, str>>) -> Self {
        Self(StatusCode::SERVICE_UNAVAILABLE, message.into())
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        if let Some(issue) = self.policy_issue() {
            return (self.0, axum::Json(issue)).into_response();
        }
        let retry = self.0 == StatusCode::SERVICE_UNAVAILABLE && self.1.starts_with("sitemap_");
        let mut response = (
            self.0,
            [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
            self.1,
        )
            .into_response();
        response
            .extensions_mut()
            .insert(crate::l10n::error_policy::ErrorLocalizationPolicy::CoreText);
        if retry {
            response.headers_mut().insert(
                header::RETRY_AFTER,
                axum::http::HeaderValue::from_static("5"),
            );
        }
        response
    }
}

impl From<sqlx::Error> for ApiError {
    fn from(error: sqlx::Error) -> Self {
        eprintln!("SQLite: {error}");
        Self::internal("Không truy cập được dữ liệu.")
    }
}

impl From<serde_json::Error> for ApiError {
    fn from(error: serde_json::Error) -> Self {
        eprintln!("JSON: {error}");
        Self::internal("Dữ liệu block không hợp lệ.")
    }
}
