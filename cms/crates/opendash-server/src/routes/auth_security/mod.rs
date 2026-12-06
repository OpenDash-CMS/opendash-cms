pub mod admin_security_handlers;
pub mod reset_handlers;
pub mod session_handlers;
pub mod totp_handlers;

use axum::{
    Router,
    extract::DefaultBodyLimit,
    routing::{delete, get, post},
};

use crate::app::AppState;

pub use admin_security_handlers::*;
pub use reset_handlers::*;
pub use session_handlers::*;
pub use totp_handlers::*;

const MAX_PUBLIC_AUTH_JSON_BYTES: usize = 2048;
const MAX_AUTH_SECURITY_JSON_BYTES: usize = 8192;

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/auth/login/2fa",
            post(crate::routes::auth_security::auth_login_2fa)
                .layer(DefaultBodyLimit::max(MAX_PUBLIC_AUTH_JSON_BYTES)),
        )
        .route(
            "/auth/password-reset/request",
            post(crate::routes::auth_security::auth_password_reset_request)
                .layer(DefaultBodyLimit::max(MAX_PUBLIC_AUTH_JSON_BYTES)),
        )
        .route(
            "/auth/password-reset/confirm",
            post(crate::routes::auth_security::auth_password_reset_confirm)
                .layer(DefaultBodyLimit::max(MAX_PUBLIC_AUTH_JSON_BYTES)),
        )
        .route(
            "/api/admin/profile/sessions",
            get(crate::routes::auth_security::profile_sessions_list),
        )
        .route(
            "/api/admin/profile/sessions/{session_id}",
            delete(crate::routes::auth_security::profile_session_revoke),
        )
        .route(
            "/api/admin/profile/sessions/revoke-others",
            post(crate::routes::auth_security::profile_sessions_revoke_others)
                .layer(DefaultBodyLimit::max(MAX_AUTH_SECURITY_JSON_BYTES)),
        )
        .route(
            "/api/admin/profile/2fa",
            get(crate::routes::auth_security::profile_2fa_status),
        )
        .route(
            "/api/admin/profile/2fa/setup",
            post(crate::routes::auth_security::profile_2fa_setup)
                .layer(DefaultBodyLimit::max(MAX_AUTH_SECURITY_JSON_BYTES)),
        )
        .route(
            "/api/admin/profile/2fa/confirm",
            post(crate::routes::auth_security::profile_2fa_confirm)
                .layer(DefaultBodyLimit::max(MAX_AUTH_SECURITY_JSON_BYTES)),
        )
        .route(
            "/api/admin/profile/2fa/disable",
            post(crate::routes::auth_security::profile_2fa_disable)
                .layer(DefaultBodyLimit::max(MAX_AUTH_SECURITY_JSON_BYTES)),
        )
        .route(
            "/api/admin/profile/2fa/recovery-codes/regenerate",
            post(crate::routes::auth_security::profile_2fa_recovery_regenerate)
                .layer(DefaultBodyLimit::max(MAX_AUTH_SECURITY_JSON_BYTES)),
        )
        .route(
            "/api/admin/users/{id}/sessions",
            get(crate::routes::auth_security::admin_user_sessions_list),
        )
        .route(
            "/api/admin/users/{id}/sessions/{session_id}",
            delete(crate::routes::auth_security::admin_user_session_revoke),
        )
        .route(
            "/api/admin/users/{id}/sessions/revoke-all",
            post(crate::routes::auth_security::admin_user_sessions_revoke_all)
                .layer(DefaultBodyLimit::max(MAX_AUTH_SECURITY_JSON_BYTES)),
        )
        .route(
            "/api/admin/users/{id}/2fa/reset",
            post(crate::routes::auth_security::admin_user_2fa_reset)
                .layer(DefaultBodyLimit::max(MAX_AUTH_SECURITY_JSON_BYTES)),
        )
        .route(
            "/api/admin/settings/auth-security",
            get(crate::routes::auth_security::admin_auth_security_get)
                .put(crate::routes::auth_security::admin_auth_security_put)
                .layer(DefaultBodyLimit::max(MAX_AUTH_SECURITY_JSON_BYTES)),
        )
}

#[cfg(test)]
mod rate_limit_tests;
#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;
