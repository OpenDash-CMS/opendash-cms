//! Outbound mail filter (`filter:mail/before_send`) & async outcome dispatchers.

use opendash_core::admin_ui_slots::{MailBeforeSendDecisionRaw, MailCategory};
use opendash_core::hooks::{
    EnvelopeKind, ExecutionPrincipal, HookEvent, HookExecutionMode, sanitize_plain_text,
};
use serde_json::json;

use super::*;
use crate::operations::MutationLease;

#[derive(Debug, Clone)]
pub struct MailCandidateFields {
    pub to: String,
    pub from: Option<String>,
    pub reply_to: Option<String>,
    pub subject: String,
    pub text: String,
    pub html: Option<String>,
}

#[derive(Debug, Clone)]
pub enum MailBeforeSendOutcome {
    Allow(MailCandidateFields),
    Suppress {
        handled: bool,
        reason: Option<String>,
    },
}

pub(crate) fn clamp_utf8_bytes(s: &str, max_bytes: usize) -> String {
    if s.len() <= max_bytes {
        return s.to_owned();
    }
    let mut idx = max_bytes;
    while idx > 0 && !s.is_char_boundary(idx) {
        idx -= 1;
    }
    s[..idx].to_owned()
}

fn apply_mail_overrides(
    owner_id: &str,
    current: &mut MailCandidateFields,
    to: Option<String>,
    reply_to: Option<String>,
    subject: Option<String>,
    text: Option<String>,
    html: Option<String>,
) {
    if let Some(t) = to {
        match crate::smtp::validate_mailbox(&t, "to") {
            Ok(mb) => current.to = mb.to_string(),
            Err(_) => {
                eprintln!("filter:mail/before_send {owner_id}: invalid override 'to' ignored")
            }
        }
    }
    if let Some(rt) = reply_to {
        if rt.trim().is_empty() {
            current.reply_to = None;
        } else {
            match crate::smtp::validate_mailbox(&rt, "reply_to") {
                Ok(mb) => current.reply_to = Some(mb.to_string()),
                Err(_) => eprintln!(
                    "filter:mail/before_send {owner_id}: invalid override 'reply_to' ignored"
                ),
            }
        }
    }
    if let Some(s) = subject {
        let clean = sanitize_plain_text(&s, 250);
        if !clean.is_empty() {
            current.subject = clean;
        }
    }
    if let Some(txt) = text {
        current.text = clamp_utf8_bytes(&txt, crate::smtp::MAX_SMTP_BODY_BYTES);
    }
    if let Some(h) = html {
        if h.trim().is_empty() {
            current.html = None;
        } else {
            current.html = Some(clamp_utf8_bytes(
                &h,
                crate::smtp::MAX_PLUGIN_MAIL_HTML_BYTES,
            ));
        }
    }
}

impl HookDispatcher {
    pub async fn has_core_filter_subscribers(&self, event: HookEvent) -> bool {
        if self.plugin_manager.is_safe_mode() {
            return false;
        }
        matches!(
            tokio::time::timeout(
                Duration::from_millis(500),
                self.plugin_manager.owner_filter_subscriptions(event, None),
            )
            .await,
            Ok(Ok(subs)) if !subs.is_empty()
        )
    }

    pub async fn dispatch_mail_before_send(
        &self,
        category: MailCategory,
        mut current: MailCandidateFields,
        submission_id: Option<i64>,
        order_id: Option<i64>,
        plugin_id: Option<&str>,
    ) -> MailBeforeSendOutcome {
        if self.plugin_manager.is_safe_mode() || category == MailCategory::SmtpTest {
            return MailBeforeSendOutcome::Allow(current);
        }
        let Ok(Ok(subs)) = tokio::time::timeout(
            Duration::from_millis(500),
            self.plugin_manager
                .owner_filter_subscriptions(HookEvent::FilterMailBeforeSend, None),
        )
        .await
        else {
            return MailBeforeSendOutcome::Allow(current);
        };
        if subs.is_empty() {
            return MailBeforeSendOutcome::Allow(current);
        }
        let body_redacted = category == MailCategory::AuthPasswordReset;
        let started = Instant::now();
        for sub in subs.into_iter().take(MAX_MAIL_BEFORE_SEND_PLUGINS) {
            let remaining = MAIL_BEFORE_SEND_PHASE_BUDGET.saturating_sub(started.elapsed());
            if remaining.is_zero() {
                break;
            }
            let payload = json!({
                "category": category.as_str(),
                "to": current.to,
                "from": current.from,
                "reply_to": current.reply_to,
                "subject": current.subject,
                "text": if body_redacted { Value::Null } else { Value::String(current.text.clone()) },
                "html": if body_redacted {
                    Value::Null
                } else {
                    current.html.clone().map(Value::String).unwrap_or(Value::Null)
                },
                "body_redacted": body_redacted,
                "submission_id": submission_id,
                "order_id": order_id,
                "plugin_id": plugin_id,
            });
            let envelope = Self::envelope(HookEvent::FilterMailBeforeSend, payload);
            let legacy_env = serde_json::to_value(&envelope).unwrap_or(Value::Null);
            let run_res = self
                .plugin_manager
                .run_owner_dispatch(
                    &sub.owner,
                    EnvelopeKind::Filter,
                    legacy_env,
                    HookEvent::FilterMailBeforeSend.as_str(),
                    envelope.occurred_at_ms,
                    envelope.correlation_id.clone(),
                    None,
                    ExecutionPrincipal::System,
                    0,
                    envelope.payload,
                    HookExecutionMode::FilterMailBeforeSend,
                    Some(remaining),
                )
                .await;
            let raw = match run_res {
                Ok(resp) => match resp.data {
                    Some(Value::Null) | None => continue,
                    Some(v) => v,
                },
                Err((_, _)) => {
                    eprintln!(
                        "filter:mail/before_send {} ({}) failed; failing open",
                        sub.owner.id, envelope.correlation_id
                    );
                    continue;
                }
            };
            match serde_json::from_value::<MailBeforeSendDecisionRaw>(raw) {
                Ok(MailBeforeSendDecisionRaw::Allow {
                    to,
                    reply_to,
                    subject,
                    text,
                    html,
                }) => {
                    if body_redacted
                        && (to.is_some()
                            || reply_to.is_some()
                            || subject.is_some()
                            || text.is_some()
                            || html.is_some())
                    {
                        eprintln!(
                            "filter:mail/before_send {}: payload edits rejected for auth_password_reset",
                            sub.owner.id
                        );
                        continue;
                    }
                    apply_mail_overrides(
                        &sub.owner.id,
                        &mut current,
                        to,
                        reply_to,
                        subject,
                        text,
                        html,
                    );
                }
                Ok(MailBeforeSendDecisionRaw::Suppress { handled, reason }) => {
                    if body_redacted && handled {
                        eprintln!(
                            "filter:mail/before_send {}: handled=true rejected for auth_password_reset",
                            sub.owner.id
                        );
                        continue;
                    }
                    let clean_reason = reason
                        .map(|r| sanitize_plain_text(&r, 256))
                        .filter(|r| !r.is_empty());
                    return MailBeforeSendOutcome::Suppress {
                        handled,
                        reason: clean_reason,
                    };
                }
                Err(_) => {
                    eprintln!(
                        "filter:mail/before_send invalid output schema from {}",
                        sub.owner.id
                    );
                }
            }
        }
        MailBeforeSendOutcome::Allow(current)
    }

    pub fn enqueue_mail_outcome(
        &self,
        event: HookEvent,
        lease: Option<MutationLease>,
        payload: Value,
    ) {
        if let Some(l) = lease {
            let _ = self.enqueue_async(AsyncHookJob {
                event,
                principal: ExecutionPrincipal::System,
                locale: None,
                type_key: None,
                payload,
                dispatch_depth: 0,
                lease: l,
            });
        } else {
            let _ = self.try_enqueue_unleased(event, ExecutionPrincipal::System, payload);
        }
    }
}
