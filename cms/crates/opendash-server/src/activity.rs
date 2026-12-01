use axum::http::StatusCode;
use serde_json::Value;
use sqlx::SqlitePool;

use crate::{
    auth::{AuthMethod, SessionContext},
    storage::activity_logs::{NewActivityLog, insert_activity_log},
};

pub fn outcome_from_status(status: StatusCode) -> &'static str {
    if status.is_success() {
        "ok"
    } else if status == StatusCode::UNAUTHORIZED || status == StatusCode::FORBIDDEN {
        "denied"
    } else {
        "error"
    }
}

pub async fn record_activity(db: &SqlitePool, input: NewActivityLog) {
    if let Err(err) = insert_activity_log(db, &input).await {
        eprintln!("activity_logs insert failed (best-effort): {err:?}");
    }
}

#[allow(clippy::too_many_arguments)]
pub async fn record_session_activity(
    db: &SqlitePool,
    actor: &SessionContext,
    category: &str,
    action: &str,
    target_type: Option<&str>,
    target_id: Option<&str>,
    target_title: Option<&str>,
    locale: Option<&str>,
    status: StatusCode,
    meta: Option<Value>,
) {
    let (actor_type, channel, actor_label) = match actor.auth_method {
        AuthMethod::CookieSession => (
            "user".to_string(),
            "admin_ui".to_string(),
            actor.user.username.clone(),
        ),
        AuthMethod::BearerToken => {
            let prefix = actor.token_prefix.as_deref().unwrap_or("token");
            (
                "agent".to_string(),
                "api_v1".to_string(),
                format!("{} · {prefix}", actor.user.username),
            )
        }
    };

    record_activity(
        db,
        NewActivityLog {
            actor_type,
            actor_user_id: Some(actor.user.id),
            actor_label,
            token_id: actor.token_id.clone(),
            token_prefix: actor.token_prefix.clone(),
            channel,
            category: category.to_string(),
            action: action.to_string(),
            target_type: target_type.map(str::to_string),
            target_id: target_id.map(str::to_string),
            target_title: target_title.map(str::to_string),
            locale: locale.map(str::to_string),
            outcome: outcome_from_status(status).to_string(),
            http_status: status.as_u16() as i64,
            ip_address: None,
            meta_json: meta.and_then(|v| serde_json::to_string(&v).ok()),
        },
    )
    .await;
}

pub async fn record_auth_activity(
    db: &SqlitePool,
    user_id: Option<i64>,
    username: &str,
    action: &str,
    status: StatusCode,
    ip_address: Option<String>,
) {
    let actor_type = if user_id.is_some() {
        "user"
    } else {
        "anonymous"
    };
    record_activity(
        db,
        NewActivityLog {
            actor_type: actor_type.to_string(),
            actor_user_id: user_id,
            actor_label: username.to_string(),
            token_id: None,
            token_prefix: None,
            channel: "admin_ui".to_string(),
            category: "auth".to_string(),
            action: action.to_string(),
            target_type: Some("user".to_string()),
            target_id: user_id.map(|id| id.to_string()),
            target_title: Some(username.to_string()),
            locale: None,
            outcome: outcome_from_status(status).to_string(),
            http_status: status.as_u16() as i64,
            ip_address,
            meta_json: None,
        },
    )
    .await;
}
