use crate::{
    app::HostOriginRejected,
    i18n::{
        MAX_LOCALIZED_ERROR_BYTES, UNKNOWN_ERROR_CODE, effective_locale_for_error,
        empty_error_message, is_localized_admin_path, localize_json_error, read_bounded_body,
        status_error_code, translate_api_message_with_registry,
    },
    l10n::error_policy::{ErrorLocalizationPolicy, HostErrorCode},
    state::AppState,
};

#[derive(Clone, Copy)]
pub(crate) struct PrelocalizedErrorResponse;

pub(crate) async fn localize_error_response(
    axum::extract::State(state): axum::extract::State<AppState>,
    request: axum::extract::Request,
    next: axum::middleware::Next,
) -> axum::response::Response {
    use axum::http::{Method, StatusCode, header};
    let method = request.method().clone();
    let admin = is_localized_admin_path(request.uri().path());
    let mut response = next.run(request).await;
    if response
        .extensions()
        .get::<PrelocalizedErrorResponse>()
        .is_some()
    {
        return response;
    }
    let policy = response
        .extensions()
        .get::<ErrorLocalizationPolicy>()
        .cloned();
    let status = response.status();
    if !status.is_client_error() && !status.is_server_error() {
        return response;
    }
    let guard = response.extensions().get::<HostOriginRejected>().is_some();
    if !guard && !admin {
        return response;
    }
    let content_type = response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    if content_type == "text/html"
        || response
            .headers()
            .get(header::CONTENT_ENCODING)
            .is_some_and(|v| v.as_bytes() != b"identity")
    {
        return response;
    }
    let error_header = header::HeaderName::from_static("x-opendash-error-code");
    let host_code = response.extensions().get::<HostErrorCode>().map(|v| v.0);
    let fallback_code = if guard {
        if status == StatusCode::BAD_REQUEST {
            "request.bad_host"
        } else {
            "request.bad_origin"
        }
    } else {
        host_code.unwrap_or_else(|| status_error_code(status))
    };
    if !response.headers().contains_key(&error_header) {
        response.headers_mut().insert(
            error_header.clone(),
            header::HeaderValue::from_static(fallback_code),
        );
    }
    if method == Method::HEAD {
        return response;
    }
    let (mut parts, body) = response.into_parts();
    let original = match read_bounded_body(body, MAX_LOCALIZED_ERROR_BYTES).await {
        Ok(bytes) => bytes,
        Err(body) => return axum::response::Response::from_parts(parts, body),
    };
    let locale = effective_locale_for_error(&state.db, &state.ui_locale).await;
    let reg = Some(state.catalog_registry.as_ref());
    if matches!(policy, Some(ErrorLocalizationPolicy::Opaque)) {
        return axum::response::Response::from_parts(parts, axum::body::Body::from(original));
    }
    let (replacement, code) = if original.is_empty() {
        let translated =
            translate_api_message_with_registry(empty_error_message(status, guard), &locale, reg);
        parts.headers.insert(
            header::CONTENT_TYPE,
            header::HeaderValue::from_static("text/plain; charset=utf-8"),
        );
        (Some(translated.message.into_bytes()), translated.code)
    } else if content_type == "application/json" {
        match serde_json::from_slice::<serde_json::Value>(&original) {
            Ok(mut value) => {
                let before = value.clone();
                let code = if let Some(ErrorLocalizationPolicy::CoreJson { pointers }) = &policy {
                    let mut recognized = None;
                    for pointer in pointers {
                        if let Some(leaf) = value.pointer_mut(pointer)
                            && let Some(raw) = leaf.as_str()
                        {
                            let translated = translate_api_message_with_registry(raw, &locale, reg);
                            if translated.code != UNKNOWN_ERROR_CODE {
                                recognized.get_or_insert(translated.code);
                                *leaf = serde_json::Value::String(translated.message);
                            }
                        }
                    }
                    localize_json_error(&mut value, &locale, reg).or(recognized)
                } else {
                    None
                };
                let replacement = if value != before {
                    serde_json::to_vec(&value).ok()
                } else {
                    None
                };
                (replacement, code.unwrap_or(fallback_code))
            }
            Err(_) => (None, fallback_code),
        }
    } else if (guard || matches!(policy, Some(ErrorLocalizationPolicy::CoreText)))
        && let Ok(raw) = std::str::from_utf8(&original)
    {
        let translated = translate_api_message_with_registry(raw, &locale, reg);
        (Some(translated.message.into_bytes()), translated.code)
    } else {
        (None, fallback_code)
    };
    let code = if guard
        || code == UNKNOWN_ERROR_CODE
        || code.starts_with("cms.message.")
        || code.starts_with("cms.template.")
    {
        fallback_code
    } else if let Some(host) = host_code {
        host
    } else if code == "entry.confirmation_required" {
        "confirmation_required"
    } else {
        code
    };
    parts
        .headers
        .insert(error_header, header::HeaderValue::from_static(code));
    if let Some(bytes) = replacement
        && bytes.as_slice() != original.as_ref()
    {
        parts.headers.remove(header::CONTENT_LENGTH);
        parts.headers.remove(header::TRANSFER_ENCODING);
        parts.headers.insert(
            header::CONTENT_LENGTH,
            header::HeaderValue::from(bytes.len()),
        );
        return axum::response::Response::from_parts(parts, axum::body::Body::from(bytes));
    }
    axum::response::Response::from_parts(parts, axum::body::Body::from(original))
}
