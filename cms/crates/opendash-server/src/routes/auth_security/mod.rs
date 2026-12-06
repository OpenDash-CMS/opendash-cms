pub mod reset_handlers;

use axum::{
    Router,
    extract::DefaultBodyLimit,
    routing::post,
};

use crate::app::AppState;

pub use reset_handlers::*;

const MAX_PUBLIC_AUTH_JSON_BYTES: usize = 2048;

pub fn router() -> Router<AppState> {
    Router::new()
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
}
