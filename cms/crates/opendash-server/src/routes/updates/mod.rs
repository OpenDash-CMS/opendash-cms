//! Official OpenDash Update Center HTTP routes.

pub mod actions;
pub mod public_feed;

use axum::{
    Router,
    extract::DefaultBodyLimit,
    routing::{get, post, put},
};

use crate::app::AppState;

pub use actions::{
    updates_apply_post, updates_policy_put, updates_rollback_post, updates_status_get,
    updates_summary_get,
};
pub use public_feed::serve_updates_feed_file;

const MAX_UPDATES_ACTION_JSON_BYTES: usize = 16 * 1024;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/updates/v2/{*rel_path}", get(public_feed::serve_v2))
        .route(
            "/updates/v1/{*rel_path}",
            get(crate::routes::updates::public_feed::serve_updates_feed_file),
        )
        .route(
            "/api/admin/updates",
            get(crate::routes::updates::actions::updates_status_get),
        )
        .route(
            "/api/admin/updates/summary",
            get(crate::routes::updates::actions::updates_summary_get),
        )
        .route(
            "/api/admin/updates/policy",
            put(crate::routes::updates::actions::updates_policy_put)
                .layer(DefaultBodyLimit::max(MAX_UPDATES_ACTION_JSON_BYTES)),
        )
        .route(
            "/api/admin/updates/apply",
            post(crate::routes::updates::actions::updates_apply_post)
                .layer(DefaultBodyLimit::max(MAX_UPDATES_ACTION_JSON_BYTES)),
        )
        .route(
            "/api/admin/updates/rollback",
            post(crate::routes::updates::actions::updates_rollback_post)
                .layer(DefaultBodyLimit::max(MAX_UPDATES_ACTION_JSON_BYTES)),
        )
}

#[cfg(test)]
mod scheduler_tests;
