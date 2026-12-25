use axum::{
    Extension, Json, Router,
    extract::State,
    http::{HeaderMap, header},
    response::{IntoResponse, Response},
    routing::get,
};
use opendash_core::{
    admin_ui_slots::{
        AdminLoginSlotMode, AdminRowActionsResponse, AdminUiSlotsResponse, LoginSlotsResponse,
        is_valid_admin_view,
    },
    content::{FieldRole, valid_content_type_key},
    hooks::sanitize_plain_text,
    registry::ProviderStatus,
};
use serde::Deserialize;

use crate::{
    app::AppState,
    auth::{Role, require_session},
    error::{ApiError, ApiResult},
    l10n::host_extractors::{HostPath, HostQuery},
    storage::{admin_extensions::load_entry_row_action_summaries, auth_bootstrap, settings},
};

#[derive(Default, Deserialize)]
pub struct LoginSlotsQuery {
    pub mode: Option<String>,
}

#[derive(Default, Deserialize)]
pub struct AdminUiSlotsQuery {
    pub view: String,
    pub type_key: Option<String>,
}

#[derive(Default, Deserialize)]
pub struct RowActionsQuery {
    pub ids: String,
    pub locale: Option<String>,
}

fn no_store_json<T: serde::Serialize>(val: T) -> Response {
    ([(header::CACHE_CONTROL, "no-store")], Json(val)).into_response()
}

pub async fn get_login_slots(
    State(state): State<AppState>,
    smtp_service: Option<Extension<crate::smtp::SmtpService>>,
    headers: HeaderMap,
    HostQuery(query): HostQuery<LoginSlotsQuery>,
) -> ApiResult<Response> {
    let mode = match query
        .mode
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(raw) => AdminLoginSlotMode::parse(raw)
            .ok_or_else(|| ApiError::bad_request("Chế độ login slot không hợp lệ."))?,
        None => AdminLoginSlotMode::Login,
    };
    if state.recovery.is_safe_mode() {
        return Ok(no_store_json(LoginSlotsResponse::default()));
    }
    let locale = settings::get_cms_locale(&state.db)
        .await
        .unwrap_or_else(|_| "vi".to_owned());
    let setup_required = auth_bootstrap::is_setup_required(&state.db).await;
    let password_reset_available = match smtp_service {
        Some(Extension(svc)) => svc.is_password_reset_available().await,
        None => false,
    };
    let general = settings::get_general_for_locale(&state.db, Some(&locale))
        .await
        .ok();
    let site_title = general
        .as_ref()
        .map(|g| g.site_title.as_str())
        .unwrap_or("OpenDash");
    let site_tagline = general.as_ref().map(|g| g.tagline.as_str()).unwrap_or("");
    let origin_host = headers
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .map(|h| sanitize_plain_text(h, 255))
        .unwrap_or_default();

    let resp = state
        .hooks
        .dispatch_admin_login_slots(
            &state.admin_ui_slot_cache,
            mode,
            &locale,
            setup_required,
            password_reset_available,
            &origin_host,
            site_title,
            site_tagline,
        )
        .await;
    Ok(no_store_json(resp))
}

pub async fn get_admin_ui_slots(
    State(state): State<AppState>,
    headers: HeaderMap,
    HostQuery(query): HostQuery<AdminUiSlotsQuery>,
) -> ApiResult<Response> {
    let session = require_session(&headers, &state.db).await?;
    let view = query.view.trim();
    if !is_valid_admin_view(view) {
        return Err(ApiError::bad_request("Admin view không hợp lệ."));
    }
    let validated_type_key = match query
        .type_key
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(tk) => {
            if !valid_content_type_key(tk) {
                return Err(ApiError::bad_request("Khóa loại nội dung không hợp lệ."));
            }
            let catalog = state.content_registry.read().await;
            if catalog.get(tk).is_none() {
                return Err(ApiError::bad_request(
                    "Loại nội dung không tồn tại trong hệ thống.",
                ));
            }
            Some(tk.to_owned())
        }
        None => None,
    };
    if session.mfa_setup_only || state.recovery.is_safe_mode() {
        return Ok(no_store_json(AdminUiSlotsResponse::default()));
    }
    let locale = settings::get_cms_locale(&state.db)
        .await
        .unwrap_or_else(|_| "vi".to_owned());
    let role = match session.user.role {
        Role::Admin => FieldRole::Admin,
        Role::Editor => FieldRole::Editor,
    };
    let resp = state
        .hooks
        .dispatch_admin_ui_slots(
            &state.admin_ui_slot_cache,
            view,
            validated_type_key.as_deref(),
            &locale,
            role,
        )
        .await;
    Ok(no_store_json(resp))
}

pub async fn get_entry_row_actions(
    State(state): State<AppState>,
    headers: HeaderMap,
    HostPath(type_key): HostPath<String>,
    HostQuery(query): HostQuery<RowActionsQuery>,
) -> ApiResult<Response> {
    let session = require_session(&headers, &state.db).await?;
    if !valid_content_type_key(&type_key) {
        return Err(ApiError::bad_request("Khóa loại nội dung không hợp lệ."));
    }
    let mut ids = Vec::new();
    for part in query.ids.split(',').map(str::trim) {
        if part.is_empty() {
            continue;
        }
        let id = part
            .parse::<i64>()
            .map_err(|_| ApiError::bad_request("Danh sách ids phải là số nguyên dương."))?;
        if id <= 0 {
            return Err(ApiError::bad_request(
                "ID bài viết phải là số nguyên dương.",
            ));
        }
        if !ids.contains(&id) {
            ids.push(id);
        }
        if ids.len() > 100 {
            return Err(ApiError::bad_request(
                "Tối đa 100 IDs mỗi lần truy vấn row-actions.",
            ));
        }
    }
    if ids.is_empty() {
        return Err(ApiError::bad_request("Thiếu danh sách ids hợp lệ."));
    }
    if session.mfa_setup_only || state.recovery.is_safe_mode() {
        return Ok(no_store_json(AdminRowActionsResponse::default()));
    }
    let active_cpt = {
        let catalog = state.content_registry.read().await;
        catalog
            .get(&type_key)
            .is_some_and(|d| d.status == ProviderStatus::Active)
    };
    if !active_cpt {
        return Ok(no_store_json(AdminRowActionsResponse::default()));
    }
    let entries = load_entry_row_action_summaries(&state.db, &type_key, &ids).await?;
    if entries.is_empty() {
        return Ok(no_store_json(AdminRowActionsResponse::default()));
    }
    let locale = match query
        .locale
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(req) => settings::resolve_requested_locale(&state.db, Some(req))
            .await
            .unwrap_or_else(|_| "vi".to_owned()),
        None => settings::get_cms_locale(&state.db)
            .await
            .unwrap_or_else(|_| "vi".to_owned()),
    };
    let role = match session.user.role {
        Role::Admin => FieldRole::Admin,
        Role::Editor => FieldRole::Editor,
    };
    let resp = state
        .hooks
        .dispatch_admin_row_actions(&type_key, &locale, role, &entries)
        .await;
    Ok(no_store_json(resp))
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/auth/login-slots", get(get_login_slots))
        .route("/api/admin/ui-slots", get(get_admin_ui_slots))
        .route(
            "/api/admin/content-types/{type_key}/row-actions",
            get(get_entry_row_actions),
        )
}
