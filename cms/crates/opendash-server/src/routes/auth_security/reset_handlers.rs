use std::net::SocketAddr;

use axum::{
    Extension, Json,
    extract::{ConnectInfo, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};

use crate::{
    app::AppState,
    auth::{
        self, hash_password_blocking,
        rate_limit::{AUTH_WINDOW, AuthRateLimiter, extract_client_ip, rate_limit_response},
        validate_password,
    },
    contact::normalize_peer_ip,
    error::{ApiError, ApiResult},
    l10n::host_extractors::HostJson,
    routes::contact::ExpectedListenerOrigin,
    storage::auth_security::reset_tokens,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PasswordResetRequestInput {
    pub identifier: String,
}

#[derive(Serialize)]
pub struct PasswordResetRequestResponse {
    pub message: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PasswordResetConfirmInput {
    pub token: String,
    pub new_password: String,
}

#[derive(Serialize)]
pub struct PasswordResetConfirmResponse {
    pub message: String,
}

fn is_valid_reset_token_format(token: &str) -> bool {
    token.len() == 64
        && token
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

async fn resolve_reset_origin(state: &AppState, listener_origin: &str) -> String {
    if let Some(trusted) = state.runtime_config.trusted_origin_normalized() {
        return trusted.trim_end_matches('/').to_owned();
    }
    if let Ok(pub_settings) = crate::storage::settings::get_public(&state.db).await
        && let Some(public_origin) = pub_settings.public_origin
    {
        let trimmed = public_origin.trim().trim_end_matches('/');
        if !trimmed.is_empty() {
            return trimmed.to_owned();
        }
    }
    listener_origin.trim_end_matches('/').to_owned()
}

pub async fn auth_password_reset_request(
    crate::operations::AdmittedMutation(lease): crate::operations::AdmittedMutation,
    State(state): State<AppState>,
    Extension(rate_limiter): Extension<AuthRateLimiter>,
    Extension(smtp_service): Extension<crate::smtp::SmtpService>,
    Extension(ExpectedListenerOrigin(listener_origin)): Extension<ExpectedListenerOrigin>,
    connect_info: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    HostJson(input): HostJson<PasswordResetRequestInput>,
) -> ApiResult<Response> {
    let client_ip = extract_client_ip(&headers, connect_info.as_ref());
    let ip_bucket = normalize_peer_ip(client_ip);
    if let Err(retry) =
        rate_limiter.check_and_record(&format!("pwd_reset_ip:{ip_bucket}"), AUTH_WINDOW, 5)
    {
        return Ok(rate_limit_response(retry));
    }

    let trimmed = input.identifier.trim();
    if trimmed.is_empty() || trimmed.chars().count() > 254 {
        return Err(ApiError::bad_request(
            "Vui lòng nhập tên đăng nhập hoặc email hợp lệ.",
        ));
    }
    let norm_id = trimmed.to_ascii_lowercase();
    if let Err(retry) =
        rate_limiter.check_and_record(&format!("pwd_reset_id:{norm_id}"), AUTH_WINDOW, 3)
    {
        return Ok(rate_limit_response(retry));
    }

    let identifier = trimmed.to_owned();
    let requested_ip = client_ip.to_string();
    tokio::spawn(async move {
        let _lease = lease;
        if !smtp_service.is_password_reset_available().await {
            return;
        }
        let Ok(Some(candidate)) =
            reset_tokens::find_user_for_password_reset(&state.db, &identifier).await
        else {
            return;
        };

        let raw_token = auth::generate_random_token();
        let token_hash = auth::hash_token(&raw_token);
        let now_secs = auth::current_time_secs();
        let Ok(true) = reset_tokens::issue_reset_token(
            &state.db,
            candidate.user_id,
            &token_hash,
            Some(&requested_ip),
            now_secs,
        )
        .await
        else {
            return;
        };

        let origin = resolve_reset_origin(&state, &listener_origin).await;
        let reset_url = format!("{origin}/admin/#/reset-password?token={raw_token}");
        let site_title = crate::storage::settings::get_general_for_locale(&state.db, None)
            .await
            .map(|g| g.site_title)
            .unwrap_or_else(|_| "OpenDash".to_owned())
            .replace(['\r', '\n'], " ");
        let subject = format!("[{site_title}] Đặt lại mật khẩu quản trị");
        let text = format!(
            concat!(
                "Xin chào {username},\n\n",
                "Chúng tôi nhận được yêu cầu đặt lại mật khẩu cho tài khoản quản trị của bạn trên {site_title}.\n",
                "Nhấp vào liên kết sau để đặt mật khẩu mới (có hiệu lực 30 phút):\n\n",
                "{reset_url}\n\n",
                "Nếu bạn không yêu cầu đặt lại mật khẩu, hãy bỏ qua email này.\n",
            ),
            username = candidate.username,
            site_title = site_title,
            reset_url = reset_url,
        );

        if let Err(err) = smtp_service
            .send_transactional_email_with_category(
                opendash_core::admin_ui_slots::MailCategory::AuthPasswordReset,
                &candidate.email,
                &subject,
                &text,
                None,
                None,
            )
            .await
        {
            reset_tokens::delete_unused_reset_token(&state.db, &token_hash).await;
            eprintln!(
                "Password reset email delivery failed (non-fatal): {}",
                err.1
            );
            return;
        }

        crate::activity::record_auth_activity(
            &state.db,
            Some(candidate.user_id),
            &candidate.username,
            "password_reset_requested",
            StatusCode::OK,
            Some(requested_ip),
        )
        .await;
    });

    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(PasswordResetRequestResponse {
            message: "Nếu tài khoản tồn tại và đã cấu hình email khôi phục, hướng dẫn đặt lại mật khẩu sẽ được gửi trong ít phút.".to_owned(),
        }),
    )
        .into_response())
}

pub async fn auth_password_reset_confirm(
    crate::operations::AdmittedMutation(lease): crate::operations::AdmittedMutation,
    State(state): State<AppState>,
    Extension(rate_limiter): Extension<AuthRateLimiter>,
    connect_info: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    HostJson(input): HostJson<PasswordResetConfirmInput>,
) -> ApiResult<Response> {
    let client_ip = extract_client_ip(&headers, connect_info.as_ref());
    let ip_bucket = normalize_peer_ip(client_ip);
    if let Err(retry) =
        rate_limiter.check_and_record(&format!("pwd_reset_confirm:{ip_bucket}"), AUTH_WINDOW, 10)
    {
        return Ok(rate_limit_response(retry));
    }

    validate_password(&input.new_password).map_err(ApiError::bad_request)?;
    let token = input.token.trim();
    if !is_valid_reset_token_format(token) {
        return Err(ApiError::bad_request(
            "invalid_or_expired_reset_token: Liên kết đặt lại mật khẩu không hợp lệ hoặc đã hết hạn.",
        ));
    }

    let token_hash = auth::hash_token(token);
    let now_secs = auth::current_time_secs();
    if !reset_tokens::is_reset_token_currently_valid(&state.db, &token_hash, now_secs).await? {
        return Err(ApiError::bad_request(
            "invalid_or_expired_reset_token: Liên kết đặt lại mật khẩu không hợp lệ hoặc đã hết hạn.",
        ));
    }

    let pw_hash = hash_password_blocking(input.new_password).await?;
    let Some(consumed) = reset_tokens::consume_reset_token_and_update_password(
        &state.db,
        &token_hash,
        &pw_hash,
        auth::current_time_secs(),
    )
    .await?
    else {
        return Err(ApiError::bad_request(
            "invalid_or_expired_reset_token: Liên kết đặt lại mật khẩu không hợp lệ hoặc đã hết hạn.",
        ));
    };

    crate::activity::record_auth_activity(
        &state.db,
        Some(consumed.user_id),
        &consumed.username,
        "password_reset",
        StatusCode::OK,
        Some(client_ip.to_string()),
    )
    .await;

    state.hooks.emit_user_after_update(
        lease,
        consumed.user_id,
        &consumed.username,
        &consumed.role,
        consumed.email.as_deref(),
        &["password"],
        None,
    );

    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(PasswordResetConfirmResponse {
            message: "Đặt lại mật khẩu thành công. Vui lòng đăng nhập lại.".to_owned(),
        }),
    )
        .into_response())
}
