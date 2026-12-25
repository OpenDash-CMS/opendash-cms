//! Pre-send filter and post-send/failure hook execution for contact notification attempts.

use lettre::message::Mailbox;
use opendash_core::admin_ui_slots::MailCategory;
use opendash_core::hooks::HookEvent;
use serde_json::Value;

use super::{
    MAX_SMTP_BODY_BYTES, MailDeliveryError, MailDeliveryRequest, MailFailureKind, MailMessage,
    SMTP_TOTAL_DEADLINE, SmtpService,
    mail_hooks::{
        build_after_send_payload, build_send_failed_payload, emit_mail_outcome,
        run_before_send_if_allowed,
    },
    validate_mailbox,
};
use crate::{
    error::ApiResult,
    hooks::{MailBeforeSendOutcome, MailCandidateFields, clamp_utf8_bytes},
    storage::smtp::{self as smtp_store, NotificationAttemptFull, NotificationAttemptPublic},
};

async fn prepare_contact_candidate(
    svc: &SmtpService,
    attempt: &NotificationAttemptFull,
) -> Result<MailCandidateFields, &'static str> {
    let ctx = smtp_store::get_submission_mail_context(&svc.db, attempt.submission_id)
        .await
        .map_err(|_| "db_error")?
        .ok_or("submission_missing")?;
    let payload: serde_json::Map<String, Value> =
        serde_json::from_str(&ctx.values_json).map_err(|_| "invalid_payload")?;
    let schema: opendash_core::contact::FormSchema =
        serde_json::from_str(&ctx.schema_json).map_err(|_| "invalid_schema")?;

    let mut reply_to: Option<String> = None;
    if let Some(rt_email) = ctx.stored_reply_to.as_deref() {
        if let Ok(mb) = validate_mailbox(rt_email, "reply_to") {
            reply_to = Some(mb.to_string());
        }
    } else if let Some(rt_key) = schema.reply_to_field.as_deref() {
        let is_email_field = schema
            .fields
            .iter()
            .any(|f| f.key == rt_key && f.kind == opendash_core::contact::FormKind::Email);
        if is_email_field
            && let Some(val) = payload.get(rt_key).and_then(|v| v.as_str())
            && let Ok(mb) = validate_mailbox(val, "reply_to")
        {
            reply_to = Some(mb.to_string());
        }
    }

    let mut body = format!(
        "Thư liên hệ mới #{}\nForm: {}\nThời gian: {}\n\n",
        attempt.submission_id, ctx.form_title, ctx.created_at
    );
    for field in &schema.fields {
        if let Some(val) = payload.get(&field.key).and_then(|v| v.as_str()) {
            body.push_str(&format!("{}: {}\n", field.label, val));
        }
    }
    let text = clamp_utf8_bytes(&body, MAX_SMTP_BODY_BYTES);
    let snap = &attempt.snapshot;
    Ok(MailCandidateFields {
        to: snap.recipient_address.clone(),
        from: validate_mailbox(&snap.from_address, "from_address")
            .ok()
            .map(|m| m.to_string()),
        reply_to,
        subject: format!("OpenDash contact #{}", attempt.submission_id),
        text,
        html: None,
    })
}

pub(super) async fn execute_contact_attempt(
    svc: &SmtpService,
    attempt: NotificationAttemptFull,
) -> ApiResult<NotificationAttemptPublic> {
    if svc.recovery.is_safe_mode() {
        return smtp_store::finish_attempt(&svc.db, attempt.id, "failed", Some("safe_mode")).await;
    }
    let sub_id = Some(attempt.submission_id);
    let provider_str = attempt.snapshot.provider.as_str();
    let candidate = match prepare_contact_candidate(svc, &attempt).await {
        Ok(c) => c,
        Err(code) => {
            return smtp_store::finish_attempt(&svc.db, attempt.id, "failed", Some(code)).await;
        }
    };

    let resolved = match run_before_send_if_allowed(
        svc,
        MailCategory::ContactNotification,
        0,
        candidate.clone(),
        sub_id,
        None,
        None,
    )
    .await
    {
        MailBeforeSendOutcome::Allow(r) => r,
        MailBeforeSendOutcome::Suppress {
            handled: true,
            reason,
        } => {
            let payload = build_after_send_payload(
                MailCategory::ContactNotification,
                "suppressed_handled",
                &candidate,
                true,
                reason.as_deref(),
                sub_id,
                None,
                None,
            );
            emit_mail_outcome(svc, HookEvent::MailAfterSend, 0, payload);
            return smtp_store::finish_attempt(&svc.db, attempt.id, "sent", None).await;
        }
        MailBeforeSendOutcome::Suppress {
            handled: false,
            reason,
        } => {
            let clean = reason.unwrap_or_else(|| "Suppressed by extension policy.".into());
            let payload = build_send_failed_payload(
                MailCategory::ContactNotification,
                "suppressed",
                &candidate.to,
                &candidate.subject,
                Some("suppressed_by_filter"),
                &clean,
                sub_id,
                None,
                None,
            );
            emit_mail_outcome(svc, HookEvent::MailSendFailed, 0, payload);
            return smtp_store::finish_attempt(
                &svc.db,
                attempt.id,
                "failed",
                Some("suppressed_by_filter"),
            )
            .await;
        }
    };

    let snap = &attempt.snapshot;
    let build_req = || -> Result<MailDeliveryRequest, &'static str> {
        if !snap.enabled {
            return Err("smtp_disabled");
        }
        let from =
            validate_mailbox(&snap.from_address, "from_address").map_err(|_| "invalid_from")?;
        let to = validate_mailbox(&resolved.to, "to").map_err(|_| "invalid_recipient")?;
        let reply_to: Option<Mailbox> = match resolved.reply_to.as_deref() {
            Some(rt) => Some(validate_mailbox(rt, "reply_to").map_err(|_| "invalid_reply_to")?),
            None => None,
        };
        let transport = svc.build_attempt_transport(
            snap.provider,
            &snap.provider_config,
            &snap.host,
            snap.port,
            snap.tls_mode,
            &snap.username,
            snap.secret_ref.as_deref(),
        )?;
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

    let req = match build_req() {
        Ok(r) => r,
        Err(code) => {
            let payload = build_send_failed_payload(
                MailCategory::ContactNotification,
                provider_str,
                &resolved.to,
                &resolved.subject,
                Some(code),
                code,
                sub_id,
                None,
                None,
            );
            emit_mail_outcome(svc, HookEvent::MailSendFailed, 0, payload);
            return smtp_store::finish_attempt(&svc.db, attempt.id, "failed", Some(code)).await;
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
                MailCategory::ContactNotification,
                provider_str,
                &resolved,
                false,
                None,
                sub_id,
                None,
                None,
            );
            emit_mail_outcome(svc, HookEvent::MailAfterSend, 0, payload);
            smtp_store::finish_attempt(&svc.db, attempt.id, "sent", None).await
        }
        Ok(Err(err)) => {
            let state = match err.kind {
                MailFailureKind::Failed => "failed",
                MailFailureKind::Unknown => "unknown",
            };
            let payload = build_send_failed_payload(
                MailCategory::ContactNotification,
                provider_str,
                &resolved.to,
                &resolved.subject,
                Some(err.diagnostic_code),
                &err.detail,
                sub_id,
                None,
                None,
            );
            emit_mail_outcome(svc, HookEvent::MailSendFailed, 0, payload);
            smtp_store::finish_attempt(&svc.db, attempt.id, state, Some(err.diagnostic_code)).await
        }
        Err(_) => {
            let payload = build_send_failed_payload(
                MailCategory::ContactNotification,
                provider_str,
                &resolved.to,
                &resolved.subject,
                Some("transport_error_or_timeout"),
                "SMTP timeout",
                sub_id,
                None,
                None,
            );
            emit_mail_outcome(svc, HookEvent::MailSendFailed, 0, payload);
            smtp_store::finish_attempt(
                &svc.db,
                attempt.id,
                "unknown",
                Some("transport_error_or_timeout"),
            )
            .await
        }
    }
}
