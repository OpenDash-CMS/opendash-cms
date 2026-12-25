use super::*;
use crate::smtp::{MAX_PLUGIN_MAIL_HTML_BYTES, SmtpService, validate_mailbox};

pub const MAX_MAIL_SENDS_PER_INVOCATION: usize = 5;
const MAX_MAIL_SUBJECT_CHARS: usize = 256;

pub(super) fn check_mail_send_policy(
    manifest: &PluginManifest,
    execution_mode: HookExecutionMode,
    action_caps: Option<&[String]>,
    to: &str,
    subject: &str,
    text: &str,
    html: Option<&str>,
    reply_to: Option<&str>,
) -> Result<(), &'static str> {
    if !matches!(
        execution_mode,
        HookExecutionMode::Standard
            | HookExecutionMode::AsyncPostCommit
            | HookExecutionMode::RoutePost
    ) {
        return Err("od.mail.send is only permitted in action, async hook, or mutation routes.");
    }
    if action_caps.is_some_and(|caps| {
        caps.iter()
            .any(|c| c == "content_restore" || c == "content_purge")
    }) {
        return Err("permission_denied: mail_send_forbidden_with_lifecycle_write");
    }
    if !manifest.permissions.mail_send {
        return Err("permission_denied: mail_send");
    }
    if let Some(caps) = action_caps
        && !caps.iter().any(|c| c == "mail_send")
    {
        return Err("permission_denied: action:mail_send");
    }
    if to.trim().is_empty() || validate_mailbox(to, "to").is_err() {
        return Err("Invalid recipient email address for od.mail.send.");
    }
    if let Some(rt) = reply_to
        && validate_mailbox(rt, "reply_to").is_err()
    {
        return Err("Invalid reply_to email address for od.mail.send.");
    }
    let trimmed_subj = subject.trim();
    if trimmed_subj.is_empty()
        || trimmed_subj.chars().count() > MAX_MAIL_SUBJECT_CHARS
        || trimmed_subj.contains('\r')
        || trimmed_subj.contains('\n')
    {
        return Err("Mail subject must be 1..=256 characters without line breaks.");
    }
    let total_bytes = text.len().saturating_add(html.map_or(0, str::len));
    if text.trim().is_empty() && html.is_none_or(|h| h.trim().is_empty()) {
        return Err("Mail body requires text or html content.");
    }
    if total_bytes > MAX_PLUGIN_MAIL_HTML_BYTES {
        return Err("Combined mail text + html exceeds 128 KiB limit.");
    }
    Ok(())
}

pub(super) fn handle_mail_send(
    ctx: &mut HostContext,
    to: String,
    subject: String,
    text: String,
    html: Option<String>,
    reply_to: Option<String>,
) -> HostOperationResponse {
    if let Err(msg) = check_mail_send_policy(
        &ctx.manifest,
        ctx.execution_mode,
        ctx.action_capabilities.as_deref(),
        &to,
        &subject,
        &text,
        html.as_deref(),
        reply_to.as_deref(),
    ) {
        return HostOperationResponse::err(msg);
    }
    if ctx.mail_calls_count >= MAX_MAIL_SENDS_PER_INVOCATION {
        return HostOperationResponse::err(format!(
            "quota_exceeded: Exceeded maximum of {MAX_MAIL_SENDS_PER_INVOCATION} od.mail.send calls per invocation."
        ));
    }
    ctx.mail_calls_count += 1;

    let req = HostReadRequest::MailSend {
        to,
        subject,
        text,
        html,
        reply_to,
    };

    if let Some(ref ipc) = ctx.read_ipc {
        return match ipc(req) {
            Ok(resp) => resp,
            Err(e) => HostOperationResponse::err(format!("IPC mail_send error: {e}")),
        };
    }

    let Some(ref smtp) = ctx.smtp_service else {
        return HostOperationResponse::err("SMTP mail delivery service is not configured.");
    };
    let remaining = ctx.deadline.saturating_duration_since(Instant::now());
    if remaining.is_zero() {
        return HostOperationResponse::err("Mail send timed out (deadline exceeded).");
    }
    let send_timeout = std::cmp::min(Duration::from_secs(11), remaining);
    let smtp = Arc::clone(smtp);
    let plugin_id = ctx.plugin_id.clone();
    let mail_hook_depth = ctx.mail_hook_depth;

    let res = tokio::runtime::Handle::current().block_on(async move {
        tokio::time::timeout(
            send_timeout,
            execute_plugin_mail_send_with_depth(&smtp, &plugin_id, req, mail_hook_depth),
        )
        .await
    });
    match res {
        Ok(resp) => resp,
        Err(_) => HostOperationResponse::err("Mail delivery timed out."),
    }
}

pub async fn execute_plugin_mail_send(
    smtp: &SmtpService,
    plugin_id: &str,
    req: HostReadRequest,
) -> HostOperationResponse {
    execute_plugin_mail_send_with_depth(smtp, plugin_id, req, 0).await
}

pub async fn execute_plugin_mail_send_with_depth(
    smtp: &SmtpService,
    plugin_id: &str,
    req: HostReadRequest,
    mail_hook_depth: u8,
) -> HostOperationResponse {
    let HostReadRequest::MailSend {
        to,
        subject,
        text,
        html,
        reply_to,
    } = req
    else {
        return HostOperationResponse::err("Unsupported mail request variant.");
    };
    match smtp
        .send_plugin_email_with_depth(
            plugin_id,
            &to,
            &subject,
            &text,
            html.as_deref(),
            reply_to.as_deref(),
            mail_hook_depth,
        )
        .await
    {
        Ok(()) => HostOperationResponse::ok_data(json!({ "sent": true })),
        Err(e) => HostOperationResponse::err(e.1),
    }
}
