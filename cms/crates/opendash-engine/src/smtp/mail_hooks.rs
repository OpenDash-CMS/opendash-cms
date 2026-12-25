//! Pre-send filter and post-send / failure hook orchestration for outbound mail.

use std::sync::Weak;

use axum::http::StatusCode;
use opendash_core::admin_ui_slots::MailCategory;
use opendash_core::hooks::{HookEvent, sanitize_plain_text};
use serde_json::{Value, json};

use super::{
    CommerceOrderEmailJob, MailDeliveryError, MailDeliveryRequest, MailMessage,
    SMTP_TOTAL_DEADLINE, SmtpService, validate_mailbox,
};
use crate::{
    error::{ApiError, ApiResult},
    hooks::{MailBeforeSendOutcome, MailCandidateFields, clamp_utf8_bytes},
    operations::MutationLease,
    storage::smtp as smtp_store,
};

const MAIL_AFTER_SEND_TEXT_PREVIEW_BYTES: usize = 4096;
const MAIL_AFTER_SEND_HTML_PREVIEW_BYTES: usize = 8192;

fn acquire_mail_outcome_lease(svc: &SmtpService) -> Result<Option<MutationLease>, ()> {
    if let Some(coord) = svc.coordinator.get().and_then(Weak::upgrade) {
        coord.admit_mutation().map(Some).map_err(|_| ())
    } else {
        Ok(None)
    }
}

pub(super) fn emit_mail_outcome(
    svc: &SmtpService,
    event: HookEvent,
    mail_hook_depth: u8,
    payload: Value,
) {
    if mail_hook_depth >= 1 {
        return;
    }
    let Some(dispatcher) = svc.dispatcher.get().and_then(Weak::upgrade) else {
        return;
    };
    let Ok(lease) = acquire_mail_outcome_lease(svc) else {
        return;
    };
    dispatcher.enqueue_mail_outcome(event, lease, payload);
}

#[allow(clippy::too_many_arguments)]
pub(super) fn build_after_send_payload(
    category: MailCategory,
    provider: &str,
    resolved: &MailCandidateFields,
    suppressed: bool,
    reason: Option<&str>,
    submission_id: Option<i64>,
    order_id: Option<i64>,
    plugin_id: Option<&str>,
) -> Value {
    let body_redacted = category == MailCategory::AuthPasswordReset;
    let text_preview = if body_redacted {
        Value::Null
    } else {
        Value::String(clamp_utf8_bytes(
            &resolved.text,
            MAIL_AFTER_SEND_TEXT_PREVIEW_BYTES,
        ))
    };
    let html_preview = if body_redacted {
        Value::Null
    } else {
        resolved
            .html
            .as_deref()
            .map(|h| Value::String(clamp_utf8_bytes(h, MAIL_AFTER_SEND_HTML_PREVIEW_BYTES)))
            .unwrap_or(Value::Null)
    };
    json!({
        "category": category.as_str(),
        "provider": provider,
        "to": resolved.to,
        "subject": resolved.subject,
        "suppressed": suppressed,
        "reason": reason,
        "body_redacted": body_redacted,
        "text": text_preview,
        "html": html_preview,
        "submission_id": submission_id,
        "order_id": order_id,
        "plugin_id": plugin_id,
    })
}

#[allow(clippy::too_many_arguments)]
pub(super) fn build_send_failed_payload(
    category: MailCategory,
    provider: &str,
    to: &str,
    subject: &str,
    diagnostic_code: Option<&str>,
    error: &str,
    submission_id: Option<i64>,
    order_id: Option<i64>,
    plugin_id: Option<&str>,
) -> Value {
    json!({
        "category": category.as_str(),
        "provider": provider,
        "to": to,
        "subject": subject,
        "diagnostic_code": diagnostic_code,
        "error": sanitize_plain_text(error, 256),
        "submission_id": submission_id,
        "order_id": order_id,
        "plugin_id": plugin_id,
    })
}

pub(super) async fn run_before_send_if_allowed(
    svc: &SmtpService,
    category: MailCategory,
    mail_hook_depth: u8,
    candidate: MailCandidateFields,
    submission_id: Option<i64>,
    order_id: Option<i64>,
    plugin_id: Option<&str>,
) -> MailBeforeSendOutcome {
    if category == MailCategory::SmtpTest || mail_hook_depth >= 1 {
        return MailBeforeSendOutcome::Allow(candidate);
    }
    let Some(dispatcher) = svc.dispatcher.get().and_then(Weak::upgrade) else {
        return MailBeforeSendOutcome::Allow(candidate);
    };
    dispatcher
        .dispatch_mail_before_send(category, candidate, submission_id, order_id, plugin_id)
        .await
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn send_direct_email(
    svc: &SmtpService,
    category: MailCategory,
    require_enabled: bool,
    plugin_id: Option<&str>,
    order_id: Option<i64>,
    to_raw: &str,
    subject: &str,
    text: &str,
    html: Option<&str>,
    reply_to_raw: Option<&str>,
    mail_hook_depth: u8,
) -> ApiResult<()> {
    if svc.recovery.is_safe_mode() {
        return Err(ApiError::service_unavailable(
            "Hệ thống đang ở safe mode sau khi khôi phục; SMTP đang bị tắt.",
        ));
    }
    let settings = smtp_store::get_smtp_settings(&svc.db).await?;
    let provider_str = settings.provider.as_str();
    let candidate = MailCandidateFields {
        to: to_raw.to_owned(),
        from: validate_mailbox(&settings.from_address, "from_address")
            .ok()
            .map(|m| m.to_string()),
        reply_to: reply_to_raw.map(ToOwned::to_owned),
        subject: subject.to_owned(),
        text: text.to_owned(),
        html: html.map(ToOwned::to_owned),
    };

    let resolved = match run_before_send_if_allowed(
        svc,
        category,
        mail_hook_depth,
        candidate.clone(),
        None,
        order_id,
        plugin_id,
    )
    .await
    {
        MailBeforeSendOutcome::Allow(r) => r,
        MailBeforeSendOutcome::Suppress {
            handled: true,
            reason,
        } => {
            let payload = build_after_send_payload(
                category,
                "suppressed_handled",
                &candidate,
                true,
                reason.as_deref(),
                None,
                order_id,
                plugin_id,
            );
            emit_mail_outcome(svc, HookEvent::MailAfterSend, mail_hook_depth, payload);
            return Ok(());
        }
        MailBeforeSendOutcome::Suppress {
            handled: false,
            reason,
        } => {
            let clean_reason =
                reason.unwrap_or_else(|| "Email suppressed by extension policy.".into());
            let payload = build_send_failed_payload(
                category,
                "suppressed",
                &candidate.to,
                &candidate.subject,
                Some("suppressed_by_filter"),
                &clean_reason,
                None,
                order_id,
                plugin_id,
            );
            emit_mail_outcome(svc, HookEvent::MailSendFailed, mail_hook_depth, payload);
            return Err(ApiError::unprocessable(clean_reason));
        }
    };

    if require_enabled && !settings.enabled {
        let msg = "Chưa cấu hình hoặc chưa bật dịch vụ email.";
        let payload = build_send_failed_payload(
            category,
            provider_str,
            &resolved.to,
            &resolved.subject,
            Some("smtp_disabled"),
            msg,
            None,
            order_id,
            plugin_id,
        );
        emit_mail_outcome(svc, HookEvent::MailSendFailed, mail_hook_depth, payload);
        return Err(ApiError::bad_request(msg));
    }

    let validate_and_build = || -> ApiResult<MailDeliveryRequest> {
        let from = validate_mailbox(&settings.from_address, "from_address")?;
        let to = validate_mailbox(&resolved.to, "to")?;
        let reply_to = match resolved.reply_to.as_deref() {
            Some(rt) => Some(validate_mailbox(rt, "reply_to")?),
            None => None,
        };
        let transport = svc
            .build_attempt_transport(
                settings.provider,
                &settings.provider_config,
                &settings.host,
                settings.port,
                settings.tls_mode,
                &settings.username,
                settings.secret_ref.as_deref(),
            )
            .map_err(|code| {
                ApiError::bad_request(format!("Chưa cấu hình đầy đủ email transport ({code})."))
            })?;
        Ok(MailDeliveryRequest {
            transport,
            message: MailMessage {
                from,
                to,
                reply_to,
                subject: resolved.subject.clone(),
                body: resolved.text.clone(),
                html: resolved.html.clone(),
            },
        })
    };

    let req = match validate_and_build() {
        Ok(r) => r,
        Err(err) => {
            let payload = build_send_failed_payload(
                category,
                provider_str,
                &resolved.to,
                &resolved.subject,
                Some("invalid_configuration"),
                &err.1,
                None,
                order_id,
                plugin_id,
            );
            emit_mail_outcome(svc, HookEvent::MailSendFailed, mail_hook_depth, payload);
            return Err(err);
        }
    };

    let send_res = tokio::time::timeout(SMTP_TOTAL_DEADLINE, async {
        let _permit = svc.permits.acquire().await.map_err(|_| {
            MailDeliveryError::unknown("transport_error_or_timeout", "semaphore closed")
        })?;
        svc.sender.send_mail(&req).await
    })
    .await;

    match send_res {
        Ok(Ok(())) => {
            let payload = build_after_send_payload(
                category,
                provider_str,
                &resolved,
                false,
                None,
                None,
                order_id,
                plugin_id,
            );
            emit_mail_outcome(svc, HookEvent::MailAfterSend, mail_hook_depth, payload);
            Ok(())
        }
        Ok(Err(err)) => {
            let payload = build_send_failed_payload(
                category,
                provider_str,
                &resolved.to,
                &resolved.subject,
                Some(err.diagnostic_code),
                &err.detail,
                None,
                order_id,
                plugin_id,
            );
            emit_mail_outcome(svc, HookEvent::MailSendFailed, mail_hook_depth, payload);
            Err(ApiError(StatusCode::BAD_GATEWAY, err.detail.into()))
        }
        Err(_) => {
            let msg = "Hết thời gian chờ gửi email (10s).";
            let payload = build_send_failed_payload(
                category,
                provider_str,
                &resolved.to,
                &resolved.subject,
                Some("transport_error_or_timeout"),
                msg,
                None,
                order_id,
                plugin_id,
            );
            emit_mail_outcome(svc, HookEvent::MailSendFailed, mail_hook_depth, payload);
            Err(ApiError(StatusCode::BAD_GATEWAY, msg.into()))
        }
    }
}

pub(super) async fn send_commerce_order_email(svc: &SmtpService, job: &CommerceOrderEmailJob) {
    if svc.recovery.is_safe_mode() || job.to_email.trim().is_empty() {
        return;
    }
    let Ok(settings) = smtp_store::get_smtp_settings(&svc.db).await else {
        return;
    };
    if !settings.enabled && !svc.has_before_send_subscribers().await {
        return;
    }
    match send_direct_email(
        svc,
        MailCategory::CommerceOrder,
        false,
        None,
        Some(job.order_id),
        &job.to_email,
        &job.subject,
        &job.text_body,
        job.html_body.as_deref(),
        None,
        0,
    )
    .await
    {
        Ok(()) => {
            let _ = crate::storage::commerce::append_order_event(
                &svc.db,
                job.order_id,
                "system",
                "smtp",
                "order_email_sent",
                &format!("Đã gửi email thông báo tới {}.", job.to_email),
                None,
            )
            .await;
        }
        Err(err) => {
            let _ = crate::storage::commerce::append_order_event(
                &svc.db,
                job.order_id,
                "system",
                "smtp",
                "order_email_failed",
                &format!("Không thể gửi email tới {}: {}", job.to_email, err.1),
                None,
            )
            .await;
        }
    }
}
