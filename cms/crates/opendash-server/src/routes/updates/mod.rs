//! Official OpenDash Update Center HTTP routes.

pub mod public_feed;

use axum::{Router, routing::get};

use crate::app::AppState;

pub use public_feed::serve_updates_feed_file;

pub fn router() -> Router<AppState> {
    Router::new().route(
        "/updates/v1/{*rel_path}",
        get(crate::routes::updates::serve_updates_feed_file),
    )
}
