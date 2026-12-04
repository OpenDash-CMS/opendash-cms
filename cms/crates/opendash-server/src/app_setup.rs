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
