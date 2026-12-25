//! Shared HTTP layers; route registrations remain visible in app.rs.
use crate::app::AppState;
use axum::{
    extract::{Request, State},
    http::header,
    middleware::Next,
    response::Response,
};
pub async fn safe_mode_robots(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Response {
    let public = !request.uri().path().starts_with("/api/admin/");
    let mut response = next.run(request).await;
    if state.recovery.is_safe_mode() && public {
        response.headers_mut().insert(
            header::HeaderName::from_static("x-robots-tag"),
            header::HeaderValue::from_static("noindex, nofollow"),
        );
    }
    response
}

pub fn build_contact_delivery_services(
    state: &AppState,
) -> (
    crate::secrets::SecretStore,
    crate::smtp::SmtpService,
    crate::contact_sheets::SheetSyncService,
) {
    let smtp_secrets_dir = state.coordinator.paths().smtp_secrets_dir();
    let secret_store = crate::secrets::SecretStore::new(smtp_secrets_dir);
    let smtp_service = crate::smtp::SmtpService::with_recovery_state(
        state.db.clone(),
        secret_store.clone(),
        state.recovery.clone(),
    );
    smtp_service.attach_dispatcher(&state.hooks);
    smtp_service.attach_coordinator(&state.coordinator);
    let sheet_sync_service = crate::contact_sheets::SheetSyncService::with_recovery_state(
        state.db.clone(),
        secret_store.clone(),
        state.recovery.clone(),
    );
    opendash_engine::hub::ensure_hub_worker_attached(state);
    (secret_store, smtp_service, sheet_sync_service)
}

pub fn build_auth_secret_store(state: &AppState) -> crate::secrets::AuthSecretStore {
    crate::secrets::AuthSecretStore::new(state.coordinator.paths().auth_secrets_dir())
}

pub(crate) fn resolve_telemetry_buffer(
    state: &AppState,
    telemetry: Option<std::sync::Arc<crate::redirects::RedirectTelemetryBuffer>>,
) -> (
    std::sync::Arc<crate::redirects::RedirectTelemetryBuffer>,
    Option<std::sync::Arc<crate::redirects::RedirectTelemetryDropGuard>>,
) {
    match telemetry {
        Some(existing) => (existing, None),
        None => {
            let (buf, guard) = crate::redirects::RedirectTelemetryBuffer::spawn_with_coordinator(
                state.db.clone(),
                state.coordinator.clone(),
            );
            (buf, Some(std::sync::Arc::new(guard)))
        }
    }
}

pub(crate) fn attach_pre_origin_extensions(
    router: axum::Router<crate::state::AppState>,
    state: &AppState,
    secret_store: crate::secrets::SecretStore,
    auth_secret_store: crate::secrets::AuthSecretStore,
    smtp_service: crate::smtp::SmtpService,
    sheet_sync_service: crate::contact_sheets::SheetSyncService,
    ext_rate_limiter: crate::routes::extensions::ExtensionRouteRateLimiter,
) -> axum::Router<crate::state::AppState> {
    router
        .layer(axum::Extension(secret_store))
        .layer(axum::Extension(auth_secret_store))
        .layer(axum::Extension(smtp_service))
        .layer(axum::Extension(sheet_sync_service))
        .layer(axum::Extension(std::sync::Arc::new(
            crate::cloud_library::CloudLibraryService::from_env(state.recovery.clone()),
        )))
        .layer(axum::Extension(state.recovery.clone()))
        .layer(axum::Extension(state.runtime_config.clone()))
        .layer(axum::Extension(
            crate::auth::rate_limit::AuthRateLimiter::new(),
        ))
        .layer(axum::Extension(
            crate::contact::ContactAdmissionLimiter::new(),
        ))
        .layer(axum::Extension(ext_rate_limiter))
        .layer(axum::Extension(
            crate::routes::search::SearchRateLimiter::new(),
        ))
        .layer(axum::Extension(
            crate::routes::commerce::CommerceRateLimiter::new(),
        ))
        .layer(axum::Extension(
            crate::routes::commerce::PublicCatalogRateLimiter::new(),
        ))
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn finalize_app_router(
    router: axum::Router<crate::state::AppState>,
    state: AppState,
    secret_store: crate::secrets::SecretStore,
    smtp_service: crate::smtp::SmtpService,
    sheet_sync_service: crate::contact_sheets::SheetSyncService,
    ext_rate_limiter: crate::routes::extensions::ExtensionRouteRateLimiter,
    telemetry_buf: std::sync::Arc<crate::redirects::RedirectTelemetryBuffer>,
    telemetry_drop_guard: Option<std::sync::Arc<crate::redirects::RedirectTelemetryDropGuard>>,
    themes_root: std::path::PathBuf,
    expected_host: String,
    trusted_host: Option<String>,
    trusted_origin: Option<String>,
    trusted_is_https: bool,
) -> axum::Router {
    let expected_origin_host = expected_host.clone();
    let auth_secret_store = build_auth_secret_store(&state);
    let trusted_origin_fallback = trusted_origin.clone();
    let bind_mode = state.runtime_config.bind_mode;
    let router_without_telemetry = attach_pre_origin_extensions(
        router,
        &state,
        secret_store,
        auth_secret_store,
        smtp_service,
        sheet_sync_service,
        ext_rate_limiter.clone(),
    );
    let router_without_telemetry = crate::routes::operations::mount_dx_routes(
        router_without_telemetry,
    )
    .layer(axum::middleware::from_fn_with_state(
        state.clone(),
        crate::routes::public_content::warm::after_write,
    ));
    let router_without_telemetry = crate::app_origin::attach_host_origin_guards(
        router_without_telemetry,
        expected_host,
        trusted_host,
        trusted_origin,
        trusted_is_https,
        bind_mode,
    )
    .layer(axum::middleware::from_fn_with_state(
        state.clone(),
        crate::error_middleware::localize_error_response,
    ))
    .layer(axum::middleware::from_fn_with_state(
        state.clone(),
        crate::metadata_response::metadata_response,
    ))
    .fallback(crate::routes::public::public_fallback_with_admin_bar)
    .layer(axum::middleware::from_fn_with_state(
        state.clone(),
        crate::app_setup::safe_mode_robots,
    ));
    let router = attach_fallback_extensions(
        router_without_telemetry,
        telemetry_buf,
        themes_root,
        ext_rate_limiter,
        &expected_origin_host,
        trusted_origin_fallback.as_deref(),
        bind_mode,
    );
    let router = if let Some(guard) = telemetry_drop_guard {
        router.layer(axum::Extension(guard))
    } else {
        router
    };
    router.with_state(state)
}

pub(crate) fn attach_fallback_extensions(
    router: axum::Router<crate::state::AppState>,
    telemetry_buf: std::sync::Arc<crate::redirects::RedirectTelemetryBuffer>,
    themes_root: std::path::PathBuf,
    ext_rate_limiter: crate::routes::extensions::ExtensionRouteRateLimiter,
    expected_host: &str,
    trusted_origin: Option<&str>,
    bind_mode: crate::config::BindMode,
) -> axum::Router<crate::state::AppState> {
    let listener_origin = if bind_mode == crate::config::BindMode::ContainerProxy {
        trusted_origin
            .map(str::to_owned)
            .unwrap_or_else(|| format!("http://{expected_host}"))
    } else {
        format!("http://{expected_host}")
    };
    router
        .layer(axum::Extension(telemetry_buf))
        .layer(axum::Extension(crate::routes::themes::ThemeStoreRoot(
            themes_root,
        )))
        .layer(axum::Extension(ext_rate_limiter))
        .layer(axum::Extension(
            crate::routes::contact::ExpectedListenerOrigin(listener_origin),
        ))
}
