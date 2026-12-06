use std::{collections::HashMap, sync::Arc};

use opendash_core::contact::{FormField, FormKind, FormSchema};
use serde_json::Value;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use super::*;
use crate::secrets::SecretStore;

#[derive(Debug)]
struct CapturedReq {
    method: String,
    path: String,
    headers: HashMap<String, String>,
    body: String,
}

async fn spawn_http_once(
    status_line: &'static str,
    headers: String,
    resp_body: String,
) -> (String, tokio::sync::oneshot::Receiver<CapturedReq>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let (tx, rx) = tokio::sync::oneshot::channel();
    tokio::spawn(async move {
        let (mut tcp, _) = listener.accept().await.unwrap();
        let mut buf = Vec::new();
        let mut tmp = [0u8; 2048];
        let header_end = loop {
            let n = tcp.read(&mut tmp).await.unwrap();
            if n == 0 {
                return;
            }
            buf.extend_from_slice(&tmp[..n]);
            if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                break pos + 4;
            }
        };
        let head = String::from_utf8_lossy(&buf[..header_end]).to_string();
        let mut lines = head.split("\r\n");
        let mut req_parts = lines.next().unwrap().split_whitespace();
        let method = req_parts.next().unwrap().to_string();
        let path = req_parts.next().unwrap().to_string();
        let mut hdrs = HashMap::new();
        let mut content_len = 0usize;
        for line in lines {
            if let Some((k, v)) = line.split_once(':') {
                let key = k.trim().to_ascii_lowercase();
                let val = v.trim().to_string();
                if key == "content-length" {
                    content_len = val.parse().unwrap_or(0);
                }
                hdrs.insert(key, val);
            }
        }
        while buf.len() < header_end + content_len {
            let n = tcp.read(&mut tmp).await.unwrap();
            if n == 0 {
                break;
            }
            buf.extend_from_slice(&tmp[..n]);
        }
        let body = String::from_utf8_lossy(&buf[header_end..header_end + content_len]).to_string();
        let resp = format!(
            "{status_line}\r\n{headers}Content-Length: {}\r\nConnection: close\r\n\r\n{resp_body}",
            resp_body.len()
        );
        let _ = tcp.write_all(resp.as_bytes()).await;
        let _ = tx.send(CapturedReq {
            method,
            path,
            headers: hdrs,
            body,
        });
    });
    (format!("http://127.0.0.1:{port}"), rx)
}

const VALID_URL: &str = "https://script.google.com/macros/s/AKfycbz1234567890_abc-DEF/exec";

fn sample_req(secret: Option<&str>) -> SheetDeliveryRequest {
    SheetDeliveryRequest {
        webhook_url: VALID_URL.into(),
        payload: SheetDeliveryPayload {
            event: "test",
            secret: secret.map(str::to_string),
            sheet_name: "Leads".into(),
            form: Some(SheetTestFormInfo {
                id: 1,
                slug: "contact".into(),
                title: "Contact".into(),
            }),
            submission: None,
        },
    }
}

#[tokio::test]
async fn hop1_redirect_to_googleusercontent_succeeds_and_drops_secret_on_hop2() {
    let (echo_origin, echo_rx) =
        spawn_http_once("HTTP/1.1 200 OK", String::new(), r#"{"ok":true}"#.into()).await;
    let location =
        format!("https://script.googleusercontent.com/macros/echo?user_content_key=test123\r\n");
    let (post_origin, post_rx) = spawn_http_once(
        "HTTP/1.1 302 Found",
        format!("Location: {location}"),
        String::new(),
    )
    .await;

    let sender = AppsScriptSheetSender::with_test_base_urls(post_origin, echo_origin, true);
    sender
        .send_sheet(&sample_req(Some("my-secret-xyz")))
        .await
        .unwrap();

    let post = post_rx.await.unwrap();
    assert_eq!(post.method, "POST");
    assert_eq!(post.path, "/macros/s/AKfycbz1234567890_abc-DEF/exec");
    let parsed: Value = serde_json::from_str(&post.body).unwrap();
    assert_eq!(parsed["secret"], "my-secret-xyz");
    assert_eq!(parsed["sheet_name"], "Leads");

    let echo = echo_rx.await.unwrap();
    assert_eq!(echo.method, "GET");
    assert_eq!(echo.path, "/macros/echo?user_content_key=test123");
    assert!(echo.body.is_empty());
    assert!(!echo.headers.contains_key("authorization"));
    assert!(!echo.headers.contains_key("cookie"));
}

#[tokio::test]
async fn invalid_secret_auth_wall_html_and_hop2_failures_classify_correctly() {
    let (echo_origin, _) = spawn_http_once(
        "HTTP/1.1 200 OK",
        String::new(),
        r#"{"ok":false,"error":"invalid_secret"}"#.into(),
    )
    .await;
    let (post_origin, _) = spawn_http_once(
        "HTTP/1.1 302 Found",
        "Location: https://script.googleusercontent.com/macros/echo?k=1\r\n".into(),
        String::new(),
    )
    .await;
    let sender = AppsScriptSheetSender::with_test_base_urls(post_origin, echo_origin, true);
    let err = sender
        .send_sheet(&sample_req(Some("bad")))
        .await
        .unwrap_err();
    assert_eq!(err.kind, SheetFailureKind::Failed);
    assert_eq!(err.diagnostic_code, "invalid_secret");

    // Redirect to accounts.google.com -> apps_script_auth_required (Failed, never contacted)
    let (post_auth, _) = spawn_http_once(
        "HTTP/1.1 302 Found",
        "Location: https://accounts.google.com/ServiceLogin\r\n".into(),
        String::new(),
    )
    .await;
    let sender_auth =
        AppsScriptSheetSender::with_test_base_urls(post_auth, "http://127.0.0.1:1", true);
    let err = sender_auth.send_sheet(&sample_req(None)).await.unwrap_err();
    assert_eq!(err.kind, SheetFailureKind::Failed);
    assert_eq!(err.diagnostic_code, "apps_script_auth_required");

    // HTML response -> apps_script_html_response (Failed)
    let (post_html, _) = spawn_http_once(
        "HTTP/1.1 200 OK",
        String::new(),
        "<!DOCTYPE html><html>Permission required</html>".into(),
    )
    .await;
    let sender_html =
        AppsScriptSheetSender::with_test_base_urls(post_html, "http://127.0.0.1:1", true);
    let err = sender_html.send_sheet(&sample_req(None)).await.unwrap_err();
    assert_eq!(err.kind, SheetFailureKind::Failed);
    assert_eq!(err.diagnostic_code, "apps_script_html_response");

    // Hop-2 non-200 after Hop-1 302 -> Unknown("redirect_followup_unknown")
    let (echo_err, _) = spawn_http_once("HTTP/1.1 404 Not Found", String::new(), "no".into()).await;
    let (post_ok, _) = spawn_http_once(
        "HTTP/1.1 302 Found",
        "Location: https://script.googleusercontent.com/macros/echo?k=2\r\n".into(),
        String::new(),
    )
    .await;
    let sender_h2 = AppsScriptSheetSender::with_test_base_urls(post_ok, echo_err, true);
    let err = sender_h2.send_sheet(&sample_req(None)).await.unwrap_err();
    assert_eq!(err.kind, SheetFailureKind::Unknown);
    assert_eq!(err.diagnostic_code, "redirect_followup_unknown");

    // Loopback blocked when allow_loopback=false -> Failed("ssrf_blocked")
    let sender_ssrf = AppsScriptSheetSender::with_test_base_urls(
        "http://127.0.0.1:9",
        "http://127.0.0.1:9",
        false,
    );
    let err = sender_ssrf.send_sheet(&sample_req(None)).await.unwrap_err();
    assert_eq!(err.kind, SheetFailureKind::Failed);
    assert_eq!(err.diagnostic_code, "ssrf_blocked");
}

#[tokio::test]
async fn sync_service_serializes_checkbox_and_formula_neutralization() {
    let tmp = std::fs::canonicalize(std::env::temp_dir())
        .unwrap()
        .join(format!(
            "sheet-svc-{}",
            crate::auth::generate_random_token()
        ));
    std::fs::create_dir_all(&tmp).unwrap();
    let db = crate::storage::init_db(&tmp.join("site.sqlite"))
        .await
        .unwrap();
    let secrets = SecretStore::new(tmp.join("database").join("secrets").join("smtp"));
    let sec_ref = secrets.write_smtp_secret("sec_123").unwrap();

    let schema = FormSchema {
        version: 1,
        fields: vec![
            FormField {
                key: "name".into(),
                label: "=Label".into(),
                kind: FormKind::Text,
                required: true,
                options: None,
                placeholder: None,
                default_value: None,
                col_span: None,
            },
            FormField {
                key: "agree".into(),
                label: "Agree".into(),
                kind: FormKind::Checkbox,
                required: false,
                options: None,
                placeholder: None,
                default_value: None,
                col_span: None,
            },
            FormField {
                key: "note".into(),
                label: "Note".into(),
                kind: FormKind::Textarea,
                required: false,
                options: None,
                placeholder: None,
                default_value: None,
                col_span: None,
            },
        ],
        reply_to_field: None,
    };
    let form = crate::storage::contact::create_form(&db, "leads", "Leads Form", "active", &schema)
        .await
        .unwrap();
    crate::storage::contact_sheets::put_sheet_config_cas(
        &db,
        form.id,
        0,
        crate::storage::contact_sheets::SheetConfigUpdate {
            enabled: true,
            webhook_url: VALID_URL.into(),
            sheet_name: "Tab1".into(),
            secret_ref: Some(sec_ref.as_str().to_string()),
        },
    )
    .await
    .unwrap();

    let mut conn = db.acquire().await.unwrap();
    let (_sub_id, _dup, _mail_att, sheet_att) = crate::storage::contact::record_submission_in_tx(
        &mut conn,
        form.id,
        form.version,
        &"a".repeat(64),
        &"b".repeat(64),
        &serde_json::to_string(&schema).unwrap(),
        r#"{"name":"=HYPERLINK(\"http://x\")","agree":true}"#,
        None,
        1_700_000_000,
    )
    .await
    .unwrap();
    drop(conn);

    let (echo_origin, echo_rx) =
        spawn_http_once("HTTP/1.1 200 OK", String::new(), r#"{"ok":true}"#.into()).await;
    let (post_origin, post_rx) = spawn_http_once(
        "HTTP/1.1 302 Found",
        "Location: https://script.googleusercontent.com/macros/echo?x=1\r\n".into(),
        String::new(),
    )
    .await;
    let sender = Arc::new(AppsScriptSheetSender::with_test_base_urls(
        post_origin,
        echo_origin,
        true,
    ));
    let svc = SheetSyncService::with_sender(db.clone(), secrets, sender);
    let claimed = crate::storage::contact_sheets::claim_pending_attempt(&db, sheet_att.unwrap())
        .await
        .unwrap()
        .unwrap();
    let done = svc.execute_claimed_attempt(claimed).await.unwrap();
    assert_eq!(done.state, "sent");

    let req = post_rx.await.unwrap();
    let _ = echo_rx.await.unwrap();
    let body: Value = serde_json::from_str(&req.body).unwrap();
    assert_eq!(body["secret"], "sec_123");
    assert_eq!(body["submission"]["row_headers"][3], "'=Label");
    assert_eq!(
        body["submission"]["row_values"][3],
        "'=HYPERLINK(\"http://x\")"
    );
    assert_eq!(body["submission"]["row_values"][4], "true");
    assert_eq!(body["submission"]["row_values"][5], "");

    db.close().await;
    let _ = std::fs::remove_dir_all(&tmp);
}

#[tokio::test]
async fn sending_attempt_blocks_delete_and_sanitize_restore_resets_state() {
    let db = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    crate::storage::migrator().run(&db).await.unwrap();

    let schema = FormSchema {
        version: 1,
        fields: vec![FormField {
            key: "name".into(),
            label: "Name".into(),
            kind: FormKind::Text,
            required: true,
            options: None,
            placeholder: None,
            default_value: None,
            col_span: None,
        }],
        reply_to_field: None,
    };
    let form = crate::storage::contact::create_form(&db, "leads2", "Leads2", "active", &schema)
        .await
        .unwrap();
    crate::storage::contact_sheets::put_sheet_config_cas(
        &db,
        form.id,
        0,
        crate::storage::contact_sheets::SheetConfigUpdate {
            enabled: true,
            webhook_url: VALID_URL.into(),
            sheet_name: "Leads".into(),
            secret_ref: None,
        },
    )
    .await
    .unwrap();

    let mut conn = db.acquire().await.unwrap();
    let (sub_id, _dup, _mail_att, sheet_att) = crate::storage::contact::record_submission_in_tx(
        &mut conn,
        form.id,
        form.version,
        &"d".repeat(64),
        &"e".repeat(64),
        &serde_json::to_string(&schema).unwrap(),
        r#"{"name":"Sam"}"#,
        None,
        1_700_000_000,
    )
    .await
    .unwrap();
    drop(conn);

    // Transition to 'sending' and verify both single delete and bulk delete fail with 409.
    let claimed = crate::storage::contact_sheets::claim_pending_attempt(&db, sheet_att.unwrap())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(claimed.state, "sending");
    assert!(
        crate::storage::contact::delete_submission(&db, sub_id)
            .await
            .is_err()
    );
    assert!(
        crate::storage::contact_triage::bulk(&db, &[sub_id], "delete")
            .await
            .is_err()
    );

    // Restore sanitization disables auto-sync (enabled = 0) and marks sending/pending attempts 'unknown'.
    let mut rconn = db.acquire().await.unwrap();
    crate::storage::contact_sheets::sanitize_restored_sheets_in_conn(&mut rconn)
        .await
        .unwrap();
    drop(rconn);

    let cfg = crate::storage::contact_sheets::get_sheet_config(&db, form.id)
        .await
        .unwrap();
    assert!(!cfg.enabled);
    let detail = crate::storage::contact::get_submission(&db, sub_id)
        .await
        .unwrap();
    assert_eq!(detail.sheet_sync_state, "unknown");
    assert_eq!(detail.sheet_delivery_attempts[0].state, "unknown");
    assert_eq!(
        detail.sheet_delivery_attempts[0].diagnostic_code.as_deref(),
        Some("restored_unknown")
    );

    // Once settled out of 'sending', submission deletion succeeds.
    crate::storage::contact::delete_submission(&db, sub_id)
        .await
        .unwrap();
}
