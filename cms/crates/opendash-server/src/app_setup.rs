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
