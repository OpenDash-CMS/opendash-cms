use opendash_core::{
    admin_ui_slots::{AuthGuardDecision, MailCategory},
    hooks::{ExecutionPrincipal, HookEvent},
};
use serde_json::json;

use super::Wave1TestHarness;
use crate::{hooks::MAX_PENDING_LOGIN_FAILED, plugin::PLUGIN_TEST_SERIAL};

#[tokio::test(flavor = "multi_thread")]
async fn test_wave1_auth_and_customer_guard_filters_and_safe_mode() {
    let _serial = PLUGIN_TEST_SERIAL.acquire_many(4).await.unwrap();
    let h = Wave1TestHarness::new("od_w1_auth_guard", false, false).await;
    let js = r#"
        od.addFilter("filter:auth/before_login", (env) => {
            if (env.payload.username === "blocked_user") {
                return { decision: "reject", code: "policy_block", message: "Blocked by plugin" };
            }
            return { decision: "allow" };
        });
        od.addFilter("filter:customer/before_register", (env) => {
            if (env.payload.email.endsWith("@blocked.test")) {
                return { decision: "reject", code: "domain_denied", message: "Domain rejected" };
            }
            return { decision: "allow" };
        });
    "#;
    h.install_and_enable(
        "auth-guards",
        json!({
            "filters": [
                "filter:auth/before_login",
                "filter:customer/before_register"
            ]
        }),
        js,
    )
    .await;

    assert_eq!(
        h.hooks
            .dispatch_auth_before_login(1, "alice", "admin", false, None, None)
            .await,
        AuthGuardDecision::Allow
    );
    assert_eq!(
        h.hooks
            .dispatch_auth_before_login(2, "blocked_user", "editor", false, None, None)
            .await,
        AuthGuardDecision::Reject {
            code: "policy_block".into(),
            message: "Blocked by plugin".into(),
        }
    );
    assert_eq!(
        h.hooks
            .dispatch_customer_before_register("spam@blocked.test", "Spam", None, None)
            .await,
        AuthGuardDecision::Reject {
            code: "domain_denied".into(),
            message: "Domain rejected".into(),
        }
    );
    assert_eq!(
        h.hooks
            .dispatch_customer_before_register("ok@example.com", "Ok", None, None)
            .await,
        AuthGuardDecision::Allow
    );

    let safe = Wave1TestHarness::new("od_w1_auth_safe", true, false).await;
    safe.install_and_enable(
        "auth-safe",
        json!({ "filters": ["filter:auth/before_login"] }),
        "od.addFilter('filter:auth/before_login', () => ({ decision: 'reject', code: 'x', message: 'y' }));",
    )
    .await;
    assert_eq!(
        safe.hooks
            .dispatch_auth_before_login(1, "any", "admin", false, None, None)
            .await,
        AuthGuardDecision::Allow,
        "safe mode must bypass auth/before_login guard"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn test_wave1_async_auth_login_failed_queue_and_backpressure() {
    let _serial = PLUGIN_TEST_SERIAL.acquire_many(4).await.unwrap();
    let h = Wave1TestHarness::new("od_w1_login_fail_q", false, true).await;
    let js = r#"
        od.on("auth/login_failed", (env) => {
            const count = (od.kv.get("failed_count") || 0) + 1;
            od.kv.set("failed_count", count);
            od.kv.set("last_reason", env.payload.reason);
        });
    "#;
    h.install_and_enable(
        "login-fail-audit",
        json!({
            "hooks": ["auth/login_failed"],
            "permissions": { "sqlite": ["kv_read", "kv_write"] }
        }),
        js,
    )
    .await;

    assert!(h.hooks.emit_auth_login_failed(
        Some("bad_user"),
        "invalid_credentials",
        Some("127.0.0.1"),
        Some("TestAgent/1.0"),
    ));
    h.wait_for_kv_json("login-fail-audit", "failed_count", "1")
        .await;
    assert_eq!(
        h.read_kv_json("login-fail-audit", "last_reason")
            .await
            .as_deref(),
        Some("\"invalid_credentials\"")
    );

    // Bounded queue stress: verify MAX_PENDING_LOGIN_FAILED cap prevents unbounded queueing without panic.
    let (_maint_tx, maint_rx) = tokio::sync::watch::channel(false);
    let (shut_tx, shut_rx) = tokio::sync::watch::channel(false);
    let q = crate::hooks::AsyncHookQueue::spawn(std::sync::Arc::clone(&h.pm), maint_rx, shut_rx);
    let mut accepted = 0usize;
    let mut dropped = 0usize;
    for idx in 0..(MAX_PENDING_LOGIN_FAILED + 6) {
        if q.enqueue_unleased(
            HookEvent::AuthLoginFailed,
            ExecutionPrincipal::Public,
            json!({ "reason": format!("r_{idx}") }),
        ) {
            accepted += 1;
        } else {
            dropped += 1;
        }
    }
    let _ = shut_tx.send(true);
    assert!(accepted >= 1 && accepted <= MAX_PENDING_LOGIN_FAILED);
    assert!(
        dropped >= 1,
        "excess unleased login_failed jobs must shed cleanly"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn test_wave1_mail_before_send_capture_redaction_and_test_bypass() {
    let _serial = PLUGIN_TEST_SERIAL.acquire_many(4).await.unwrap();
    let h = Wave1TestHarness::new("od_w1_mail_hooks", false, true).await;
    h.seed_smtp(false).await;

    let js = r#"
        od.addFilter("filter:mail/before_send", (env) => {
            const p = env.payload;
            if (p.category === "auth_password_reset") {
                if (p.body_redacted !== true || p.text !== null || p.html !== null) {
                    return { decision: "suppress", handled: false, reason: "unexpected_unredacted_reset" };
                }
                // Attempt forbidden handled=true for reset mail; host must fail open.
                return { decision: "suppress", handled: true, reason: "forbidden" };
            }
            if (p.category === "plugin_mail") {
                return { decision: "suppress", handled: true, reason: "playground_capture" };
            }
            return { decision: "allow" };
        });
        od.on("mail/after_send", (env) => {
            const p = env.payload;
            if (p.category === "auth_password_reset") {
                od.kv.set("reset_redacted", p.body_redacted === true && p.text === null && p.html === null);
                return;
            }
            od.kv.set("last_after", {
                category: p.category,
                suppressed: p.suppressed,
                reason: p.reason,
                text_len: p.text ? p.text.length : 0,
                html_len: p.html ? p.html.length : 0,
                body_redacted: p.body_redacted
            });
        });
    "#;
    h.install_and_enable(
        "pg-mail-capture",
        json!({
            "filters": ["filter:mail/before_send"],
            "hooks": ["mail/after_send"],
            "permissions": { "sqlite": ["kv_read", "kv_write"] }
        }),
        js,
    )
    .await;

    let big_text = "T".repeat(5000);
    let big_html = format!("<p>{}</p>", "H".repeat(9000));
    h.smtp
        .send_transactional_email_with_category(
            MailCategory::PluginMail,
            "visitor@example.com",
            "Welcome",
            &big_text,
            Some(&big_html),
            None,
        )
        .await
        .expect("suppressed handled=true mail must succeed even when SMTP disabled");
    assert_eq!(
        h.mail_sender.sent_count(),
        0,
        "handled suppress must not hit MockMailSender"
    );

    for _ in 0..80 {
        if h.read_kv_json("pg-mail-capture", "last_after")
            .await
            .is_some()
        {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(25)).await;
    }
    let last_after: serde_json::Value = serde_json::from_str(
        &h.read_kv_json("pg-mail-capture", "last_after")
            .await
            .expect("mail/after_send must fire for handled suppress"),
    )
    .unwrap();
    assert_eq!(last_after["suppressed"], true);
    assert_eq!(last_after["reason"], "playground_capture");
    assert!(last_after["text_len"].as_u64().unwrap() <= 4096);
    assert!(last_after["html_len"].as_u64().unwrap() <= 8192);

    // Enable SMTP to verify auth_password_reset redaction + fail-open + smtp_test bypass.
    h.seed_smtp(true).await;
    h.smtp
        .send_transactional_email_with_category(
            MailCategory::AuthPasswordReset,
            "reset@example.com",
            "Reset Password",
            "secret-reset-token-123",
            None,
            None,
        )
        .await
        .expect("reset mail must fail open when plugin tries handled=true");
    h.wait_for_kv_json("pg-mail-capture", "reset_redacted", "true")
        .await;
    let sent = h.mail_sender.take_sent();
    assert_eq!(sent.len(), 1);
    assert!(sent[0].message.body.contains("secret-reset-token-123"));

    h.smtp
        .send_test_email_to(Some("verify@example.com"))
        .await
        .expect("smtp_test must bypass mail hooks");
    let test_sent = h.mail_sender.take_sent();
    assert_eq!(test_sent.len(), 1);
    assert_eq!(test_sent[0].message.to.to_string(), "verify@example.com");
}

#[tokio::test(flavor = "multi_thread")]
async fn test_wave1_mail_hook_depth_prevents_recursive_loops() {
    let _serial = PLUGIN_TEST_SERIAL.acquire_many(4).await.unwrap();
    let h = Wave1TestHarness::new("od_w1_mail_loop", false, true).await;
    h.seed_smtp(true).await;

    let js = r#"
        od.addFilter("filter:mail/before_send", (env) => {
            return { decision: "allow", subject: env.payload.subject + " [filtered]" };
        });
        od.on("mail/after_send", (env) => {
            const seen = (od.kv.get("after_calls") || 0) + 1;
            od.kv.set("after_calls", seen);
            // Triggers an inner email with mail_hook_depth = 1; must NOT re-enter hooks.
            od.mail.send({
                to: "audit@example.com",
                subject: "Audit Copy #" + seen,
                text: "Original sent to " + env.payload.to
            });
        });
    "#;
    h.install_and_enable(
        "mail-loop-guard",
        json!({
            "filters": ["filter:mail/before_send"],
            "hooks": ["mail/after_send"],
            "permissions": {
                "mail_send": true,
                "sqlite": ["kv_read", "kv_write"]
            }
        }),
        js,
    )
    .await;

    h.smtp
        .send_transactional_email(
            "outer@example.com",
            "Outer Notice",
            "Hello outer",
            None,
            None,
        )
        .await
        .expect("outer mail send");

    h.wait_for_kv_json("mail-loop-guard", "after_calls", "1")
        .await;
    for _ in 0..80 {
        if h.mail_sender.sent_count() >= 2 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(25)).await;
    }
    tokio::time::sleep(std::time::Duration::from_millis(120)).await;

    let sent = h.mail_sender.take_sent();
    assert_eq!(
        sent.len(),
        2,
        "outer mail + 1 inner audit mail must be delivered"
    );
    assert_eq!(sent[0].message.subject, "Outer Notice [filtered]");
    assert_eq!(
        sent[1].message.subject, "Audit Copy #1",
        "inner mail triggered at mail_hook_depth=1 must skip filter:mail/before_send"
    );
    assert_eq!(
        h.read_kv_json("mail-loop-guard", "after_calls")
            .await
            .as_deref(),
        Some("1"),
        "inner mail triggered at mail_hook_depth=1 must not emit another mail/after_send"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn test_sec09_mail_hook_depth_survives_custom_hook_emit() {
    let _serial = PLUGIN_TEST_SERIAL.acquire_many(4).await.unwrap();
    let h = Wave1TestHarness::new("od_sec09_mail_emit", false, true).await;
    h.seed_smtp(true).await;

    let js = r#"
        od.addFilter("filter:mail/before_send", (env) => {
            return { decision: "allow", subject: env.payload.subject + " [filtered]" };
        });
        od.on("mail/after_send", (env) => {
            const seen = (od.kv.get("after_calls") || 0) + 1;
            od.kv.set("after_calls", seen);
            od.emit("mail_guard/audit", { original_to: env.payload.to, seen });
        });
        od.on("mail_guard/audit", (env) => {
            od.mail.send({
                to: "audit@example.com",
                subject: "Custom Emit Audit #" + env.payload.seen,
                text: "Original sent to " + env.payload.original_to
            });
        });
    "#;
    h.install_and_enable(
        "mail-guard",
        json!({
            "manifest_schema": 4,
            "filters": ["filter:mail/before_send"],
            "hooks": ["mail/after_send", "mail_guard/audit"],
            "permissions": {
                "mail_send": true,
                "custom_hooks_emit": ["mail_guard/*"],
                "sqlite": ["kv_read", "kv_write"]
            }
        }),
        js,
    )
    .await;

    h.smtp
        .send_transactional_email(
            "outer@example.com",
            "Outer Notice",
            "Hello outer",
            None,
            None,
        )
        .await
        .expect("outer mail send");

    h.wait_for_kv_json("mail-guard", "after_calls", "1").await;
    for _ in 0..80 {
        if h.mail_sender.sent_count() >= 2 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(25)).await;
    }
    tokio::time::sleep(std::time::Duration::from_millis(120)).await;

    let sent = h.mail_sender.take_sent();
    assert_eq!(
        sent.len(),
        2,
        "mail emitted across od.emit() must not re-enter mail hooks recursively"
    );
    assert_eq!(sent[0].message.subject, "Outer Notice [filtered]");
    assert_eq!(
        sent[1].message.subject, "Custom Emit Audit #1",
        "inner mail triggered via od.emit() must retain mail_hook_depth >= 1"
    );
    assert_eq!(
        h.read_kv_json("mail-guard", "after_calls").await.as_deref(),
        Some("1")
    );
}
