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
    let smtp_secrets_dir = crate::paths::SitePaths::from_env()
        .map(|p| p.smtp_secrets_dir())
        .unwrap_or_else(|_| std::path::PathBuf::from("database/secrets/smtp"));
    let secret_store = crate::secrets::SecretStore::new(smtp_secrets_dir);
    let smtp_service = crate::smtp::SmtpService::with_recovery_state(
        state.db.clone(),
        secret_store.clone(),
        state.recovery.clone(),
    );
    let sheet_sync_service = crate::contact_sheets::SheetSyncService::with_recovery_state(
        state.db.clone(),
        secret_store.clone(),
        state.recovery.clone(),
    );
    (secret_store, smtp_service, sheet_sync_service)
}

pub fn build_auth_secret_store(themes_root: &std::path::Path) -> crate::secrets::AuthSecretStore {
    let auth_secrets_dir = if std::env::var_os("OPENDASH_DB_PATH").is_some()
        || std::env::var_os("OPENDASH_DATA_DIR").is_some()
    {
        crate::paths::SitePaths::from_env()
            .map(|p| p.auth_secrets_dir())
            .unwrap_or_else(|_| std::path::PathBuf::from("database/secrets/auth"))
    } else {
        themes_root
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .map(|root| root.join("database/secrets/auth"))
            .unwrap_or_else(|| std::path::PathBuf::from("database/secrets/auth"))
    };
    crate::secrets::AuthSecretStore::new(auth_secrets_dir)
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
    let auth_secret_store = build_auth_secret_store(&themes_root);
    let router_without_telemetry = attach_pre_origin_extensions(
        router,
        &state,
        secret_store,
        auth_secret_store,
        smtp_service,
        sheet_sync_service,
        ext_rate_limiter.clone(),
    );
    let router_without_telemetry =
        crate::routes::operations::mount_dx_routes(router_without_telemetry);
    let router_without_telemetry = crate::app_origin::attach_host_origin_guards(
        router_without_telemetry,
        expected_host,
        trusted_host,
        trusted_origin,
        trusted_is_https,
    )
    .layer(axum::middleware::from_fn_with_state(
        state.clone(),
        crate::i18n::localize_error_response,
    ))
    .layer(axum::middleware::from_fn_with_state(
        state.clone(),
        crate::l10n::metadata_response::metadata_response,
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
) -> axum::Router<crate::state::AppState> {
    router
        .layer(axum::Extension(telemetry_buf))
        .layer(axum::Extension(crate::routes::themes::ThemeStoreRoot(
            themes_root,
        )))
        .layer(axum::Extension(ext_rate_limiter))
        .layer(axum::Extension(
            crate::routes::contact::ExpectedListenerOrigin(format!("http://{expected_host}")),
        ))
}
