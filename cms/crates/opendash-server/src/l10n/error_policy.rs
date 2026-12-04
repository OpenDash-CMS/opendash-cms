//! Server-only localization provenance. Wire codes/text never confer trust.
use crate::error::ApiError;
use axum::{
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use std::borrow::Cow;

#[derive(Debug, Clone)]
pub struct HostErrorCode(pub &'static str);

#[derive(Debug, Clone)]
pub enum ErrorLocalizationPolicy {
    CoreText,
    CoreJson { pointers: Vec<String> },
    Opaque,
}

pub fn core_json_error(mut response: Response, pointers: Vec<String>) -> Response {
    response
        .extensions_mut()
        .insert(ErrorLocalizationPolicy::CoreJson { pointers });
    response
}

pub fn opaque_error_response(mut response: Response) -> Response {
    response
        .extensions_mut()
        .insert(ErrorLocalizationPolicy::Opaque);
    response
}

/// A narrow hook transport adapter; ApiError itself and its tuple ABI stay intact.
#[derive(Debug)]
pub struct PrepareSaveError(
    pub StatusCode,
    pub Cow<'static, str>,
    pub ErrorLocalizationPolicy,
);
impl From<ApiError> for PrepareSaveError {
    fn from(error: ApiError) -> Self {
        Self(error.0, error.1, ErrorLocalizationPolicy::CoreText)
    }
}
impl From<sqlx::Error> for PrepareSaveError {
    fn from(error: sqlx::Error) -> Self {
        ApiError::from(error).into()
    }
}
impl PrepareSaveError {
    pub fn opaque(error: ApiError) -> Self {
        Self(error.0, error.1, ErrorLocalizationPolicy::Opaque)
    }
}
impl IntoResponse for PrepareSaveError {
    fn into_response(self) -> Response {
        let mut response = ApiError(self.0, self.1).into_response();
        response.extensions_mut().insert(self.2);
        response
    }
}

pub fn veto_response(
    veto: crate::hooks::ContentBeforeSaveVeto,
    mut response_headers: axum::http::HeaderMap,
) -> Response {
    let mut pointers = Vec::new();
    if veto.core_origin {
        pointers.push("/message".to_owned());
        pointers.extend(veto.field_errors.keys().map(|key| {
            format!(
                "/field_errors/{}",
                super::metadata_projection::pointer_segment(key)
            )
        }));
    }
    // This identity comes from the host veto adapter, independently of guest text/code.
    response_headers.insert(
        header::HeaderName::from_static("x-opendash-error-code"),
        header::HeaderValue::from_static("hook.before_save_veto"),
    );
    let code = if veto.core_origin {
        match veto.code.as_str() {
            "required_field_missing" => "revision.required_field_missing",
            "builder_disabled" => "revision.builder_disabled",
            "restore_validation_failed" => "revision.restore_validation_failed",
            _ => "hook.before_save_veto",
        }
    } else {
        "hook.before_save_veto"
    };
    let mut response = core_json_error(
        (
            StatusCode::UNPROCESSABLE_ENTITY,
            response_headers,
            axum::Json(veto),
        )
            .into_response(),
        pointers,
    );
    response.extensions_mut().insert(HostErrorCode(code));
    response
}

pub fn plugin_error_response(
    response: Response,
    host_code: Option<&str>,
    core_origin: bool,
) -> Response {
    let code = match host_code {
        Some("confirmation_required") => "confirmation_required",
        Some("confirmation_invalid") => "confirmation_invalid",
        _ => "plugin.error",
    };
    let mut response = if core_origin {
        core_json_error(response, vec!["/error".to_owned()])
    } else {
        opaque_error_response(response)
    };
    response.extensions_mut().insert(HostErrorCode(code));
    response
}

/// Payload-bearing runtime errors remain opaque, even when they mimic a Core message.
pub fn runtime_error_is_core(error: &crate::plugin::PluginError) -> bool {
    use crate::plugin::PluginError;
    matches!(
        error,
        PluginError::Disabled
            | PluginError::NotFound
            | PluginError::OutOfFuel
            | PluginError::Timeout
            | PluginError::BadPointer
            | PluginError::ConcurrencyLimit
    )
}
