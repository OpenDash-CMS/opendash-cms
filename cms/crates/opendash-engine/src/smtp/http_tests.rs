use std::collections::HashMap;

use opendash_core::mail::MailgunRegion;
use serde_json::Value;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use super::*;

#[derive(Debug)]
struct CapturedHttpRequest {
    method: String,
    path: String,
    headers: HashMap<String, String>,
    body: String,
}

async fn spawn_responding_http(
    status_line: &'static str,
    extra_headers: &'static str,
) -> (String, tokio::sync::oneshot::Receiver<CapturedHttpRequest>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let (tx, rx) = tokio::sync::oneshot::channel();
    tokio::spawn(async move {
        let (mut tcp, _) = listener.accept().await.unwrap();
        let mut buf = Vec::new();
        let mut tmp = [0u8; 2048];
        let header_end = loop {
            let n = tcp.read(&mut tmp).await.unwrap();
            assert!(n > 0);
            buf.extend_from_slice(&tmp[..n]);
            if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                break pos + 4;
            }
        };
        let head_str = String::from_utf8_lossy(&buf[..header_end]).to_string();
        let mut lines = head_str.split("\r\n");
        let mut req_parts = lines.next().unwrap().split_whitespace();
        let method = req_parts.next().unwrap().to_string();
        let path = req_parts.next().unwrap().to_string();
        let mut headers = HashMap::new();
        let mut content_len = 0usize;
        for line in lines {
            if let Some((k, v)) = line.split_once(':') {
                let key = k.trim().to_ascii_lowercase();
                let val = v.trim().to_string();
                if key == "content-length" {
                    content_len = val.parse().unwrap_or(0);
                }
                headers.insert(key, val);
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
        let resp = format!("{status_line}\r\n{extra_headers}Content-Length: 2\r\n\r\nok");
        let _ = tcp.write_all(resp.as_bytes()).await;
        let _ = tx.send(CapturedHttpRequest {
            method,
            path,
            headers,
            body,
        });
    });
    (format!("http://127.0.0.1:{port}"), rx)
}

fn sample_message(from: &str, reply_to: Option<&str>) -> MailMessage {
    MailMessage {
        from: from.parse().unwrap(),
        to: "Admin <admin@example.com>".parse().unwrap(),
        reply_to: reply_to.map(|r| r.parse().unwrap()),
        subject: "Test subject".into(),
        body: "Hello body".into(),
        html: None,
    }
}

#[test]
fn endpoint_url_selects_hardcoded_endpoints_and_mailgun_regions() {
    assert_eq!(
        HttpMailSender::endpoint_url(
            &MailTransport::Resend {
                api_key: "k".into()
            },
            None
        )
        .unwrap(),
        "https://api.resend.com/emails"
    );
    assert_eq!(
        HttpMailSender::endpoint_url(
            &MailTransport::Brevo {
                api_key: "k".into()
            },
            None
        )
        .unwrap(),
        "https://api.brevo.com/v3/smtp/email"
    );
    assert_eq!(
        HttpMailSender::endpoint_url(
            &MailTransport::Mailgun {
                api_key: "k".into(),
                domain: "mg.example.com".into(),
                region: MailgunRegion::Us,
            },
            None
        )
        .unwrap(),
        "https://api.mailgun.net/v3/mg.example.com/messages"
    );
    assert_eq!(
        HttpMailSender::endpoint_url(
            &MailTransport::Mailgun {
                api_key: "k".into(),
                domain: "mg.example.com".into(),
                region: MailgunRegion::Eu,
            },
            None
        )
        .unwrap(),
        "https://api.eu.mailgun.net/v3/mg.example.com/messages"
    );
    assert_eq!(
        HttpMailSender::endpoint_url(
            &MailTransport::Sendgrid {
                api_key: "k".into()
            },
            None
        )
        .unwrap(),
        "https://api.sendgrid.com/v3/mail/send"
    );
    assert_eq!(
        HttpMailSender::endpoint_url(
            &MailTransport::Postmark {
                api_key: "k".into()
            },
            None
        )
        .unwrap(),
        "https://api.postmarkapp.com/email"
    );
}

#[test]
fn mail_transport_debug_redacts_credentials() {
    let smtp_dbg = format!(
        "{:?}",
        MailTransport::Smtp {
            host: "smtp.example.com".into(),
            port: 587,
            tls_mode: TlsMode::Starttls,
            username: "mailer".into(),
            password: Some("super-secret-pw".into()),
        }
    );
    assert!(!smtp_dbg.contains("super-secret-pw"));
    assert!(smtp_dbg.contains("[REDACTED]"));

    let resend_dbg = format!(
        "{:?}",
        MailTransport::Resend {
            api_key: "re_secret_token".into(),
        }
    );
    assert!(!resend_dbg.contains("re_secret_token"));
    assert!(resend_dbg.contains("[REDACTED]"));
}

#[tokio::test]
async fn http_sender_formats_all_five_providers_and_classifies_responses() {
    // 1. Resend
    let (base, rx) = spawn_responding_http("HTTP/1.1 200 OK", "").await;
    HttpMailSender::with_base_url_override(base)
        .send_mail(&MailDeliveryRequest {
            transport: MailTransport::Resend {
                api_key: "re_test_123".into(),
            },
            message: sample_message("noreply@example.com", Some("visitor@example.com")),
        })
        .await
        .unwrap();
    let req = rx.await.unwrap();
    assert_eq!(req.method, "POST");
    assert_eq!(req.path, "/emails");
    assert_eq!(
        req.headers.get("authorization").unwrap(),
        "Bearer re_test_123"
    );
    let json: Value = serde_json::from_str(&req.body).unwrap();
    assert_eq!(json["from"], "noreply@example.com");
    assert_eq!(json["to"][0], "Admin <admin@example.com>");
    assert_eq!(json["reply_to"], "visitor@example.com");

    // 2. Brevo (omits empty name on `"" <noreply@example.com>`)
    let (base, rx) = spawn_responding_http("HTTP/1.1 201 Created", "").await;
    HttpMailSender::with_base_url_override(base)
        .send_mail(&MailDeliveryRequest {
            transport: MailTransport::Brevo {
                api_key: "xkeysib-123".into(),
            },
            message: sample_message("\"\" <noreply@example.com>", None),
        })
        .await
        .unwrap();
    let req = rx.await.unwrap();
    assert_eq!(req.path, "/v3/smtp/email");
    assert_eq!(req.headers.get("api-key").unwrap(), "xkeysib-123");
    let json: Value = serde_json::from_str(&req.body).unwrap();
    assert_eq!(json["sender"]["email"], "noreply@example.com");
    assert!(json["sender"].get("name").is_none());
    assert_eq!(json["to"][0]["name"], "Admin");
    assert!(json.get("replyTo").is_none());

    // 3. Mailgun (Basic Auth + urlencoded form)
    let (base, rx) = spawn_responding_http("HTTP/1.1 200 OK", "").await;
    HttpMailSender::with_base_url_override(base)
        .send_mail(&MailDeliveryRequest {
            transport: MailTransport::Mailgun {
                api_key: "mg-secret".into(),
                domain: "mg.example.com".into(),
                region: MailgunRegion::Eu,
            },
            message: sample_message("noreply@example.com", Some("visitor@example.com")),
        })
        .await
        .unwrap();
    let req = rx.await.unwrap();
    assert_eq!(req.path, "/v3/mg.example.com/messages");
    assert!(
        req.headers
            .get("authorization")
            .unwrap()
            .starts_with("Basic ")
    );
    assert_eq!(
        req.headers.get("content-type").unwrap(),
        "application/x-www-form-urlencoded"
    );
    let pairs: HashMap<String, String> = url::form_urlencoded::parse(req.body.as_bytes())
        .into_owned()
        .collect();
    assert_eq!(pairs.get("h:Reply-To").unwrap(), "visitor@example.com");
    assert_eq!(pairs.get("subject").unwrap(), "Test subject");

    // 4. SendGrid
    let (base, rx) = spawn_responding_http("HTTP/1.1 202 Accepted", "").await;
    HttpMailSender::with_base_url_override(base)
        .send_mail(&MailDeliveryRequest {
            transport: MailTransport::Sendgrid {
                api_key: "SG.abc".into(),
            },
            message: sample_message("noreply@example.com", Some("visitor@example.com")),
        })
        .await
        .unwrap();
    let req = rx.await.unwrap();
    assert_eq!(req.path, "/v3/mail/send");
    assert_eq!(req.headers.get("authorization").unwrap(), "Bearer SG.abc");
    let json: Value = serde_json::from_str(&req.body).unwrap();
    assert_eq!(
        json["personalizations"][0]["to"][0]["email"],
        "admin@example.com"
    );
    assert_eq!(json["content"][0]["type"], "text/plain");
    assert_eq!(json["reply_to"]["email"], "visitor@example.com");

    // 5. Postmark
    let (base, rx) = spawn_responding_http("HTTP/1.1 200 OK", "").await;
    HttpMailSender::with_base_url_override(base)
        .send_mail(&MailDeliveryRequest {
            transport: MailTransport::Postmark {
                api_key: "pm-tok".into(),
            },
            message: sample_message("noreply@example.com", None),
        })
        .await
        .unwrap();
    let req = rx.await.unwrap();
    assert_eq!(req.path, "/email");
    assert_eq!(
        req.headers.get("x-postmark-server-token").unwrap(),
        "pm-tok"
    );
    let json: Value = serde_json::from_str(&req.body).unwrap();
    assert_eq!(json["From"], "noreply@example.com");
    assert!(json.get("ReplyTo").is_none());
}

#[tokio::test]
async fn http_sender_classifies_failures_without_following_redirects() {
    for (status_line, extra, expected_kind, expected_code) in [
        (
            "HTTP/1.1 401 Unauthorized",
            "",
            MailFailureKind::Failed,
            "provider_auth_failed",
        ),
        (
            "HTTP/1.1 422 Unprocessable Entity",
            "",
            MailFailureKind::Failed,
            "provider_rejected_request",
        ),
        (
            "HTTP/1.1 429 Too Many Requests",
            "",
            MailFailureKind::Failed,
            "provider_rate_limited",
        ),
        (
            "HTTP/1.1 302 Found",
            "Location: https://evil.example/\r\n",
            MailFailureKind::Failed,
            "provider_unexpected_redirect",
        ),
        (
            "HTTP/1.1 503 Service Unavailable",
            "",
            MailFailureKind::Unknown,
            "provider_server_error",
        ),
    ] {
        let (base, _rx) = spawn_responding_http(status_line, extra).await;
        let err = HttpMailSender::with_base_url_override(base)
            .send_mail(&MailDeliveryRequest {
                transport: MailTransport::Resend {
                    api_key: "re_test".into(),
                },
                message: sample_message("noreply@example.com", None),
            })
            .await
            .unwrap_err();
        assert_eq!(err.kind, expected_kind, "status={status_line}");
        assert_eq!(err.diagnostic_code, expected_code, "status={status_line}");
    }

    assert_eq!(
        HttpMailSender::classify_status(199)
            .unwrap_err()
            .diagnostic_code,
        "provider_unexpected_status"
    );

    // Closed port -> Unknown transport_error_or_timeout
    let closed = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let closed_port = closed.local_addr().unwrap().port();
    drop(closed);
    let err = HttpMailSender::with_base_url_override(format!("http://127.0.0.1:{closed_port}"))
        .send_mail(&MailDeliveryRequest {
            transport: MailTransport::Resend {
                api_key: "re_test".into(),
            },
            message: sample_message("noreply@example.com", None),
        })
        .await
        .unwrap_err();
    assert_eq!(err.kind, MailFailureKind::Unknown);
    assert_eq!(err.diagnostic_code, "transport_error_or_timeout");
}
