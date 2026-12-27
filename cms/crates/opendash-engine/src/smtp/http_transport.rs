use std::{future::Future, pin::Pin};

use lettre::message::Mailbox;
use opendash_core::mail::MailgunRegion;
use serde::Serialize;

use super::{
    MailDeliveryError, MailDeliveryRequest, MailMessage, MailSender, MailTransport,
    SMTP_TOTAL_DEADLINE,
};

#[derive(Serialize)]
pub(super) struct EmailContact {
    email: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
}

fn mailbox_string(mb: &Mailbox) -> String {
    mb.to_string()
}

pub(super) fn email_contact(mb: &Mailbox) -> EmailContact {
    let name = mb
        .name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    EmailContact {
        email: mb.email.to_string(),
        name,
    }
}

#[derive(Serialize)]
struct ResendPayload<'a> {
    from: String,
    to: [String; 1],
    #[serde(skip_serializing_if = "Option::is_none")]
    reply_to: Option<String>,
    subject: &'a str,
    text: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    html: Option<&'a str>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BrevoPayload<'a> {
    sender: EmailContact,
    to: [EmailContact; 1],
    #[serde(skip_serializing_if = "Option::is_none")]
    reply_to: Option<EmailContact>,
    subject: &'a str,
    text_content: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    html_content: Option<&'a str>,
}

#[derive(Serialize)]
struct SendgridPersonalization {
    to: [EmailContact; 1],
}

#[derive(Serialize)]
struct SendgridContent<'a> {
    #[serde(rename = "type")]
    content_type: &'static str,
    value: &'a str,
}

#[derive(Serialize)]
struct SendgridPayload<'a> {
    personalizations: [SendgridPersonalization; 1],
    from: EmailContact,
    #[serde(skip_serializing_if = "Option::is_none")]
    reply_to: Option<EmailContact>,
    subject: &'a str,
    content: Vec<SendgridContent<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
struct PostmarkPayload<'a> {
    from: String,
    to: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    reply_to: Option<String>,
    subject: &'a str,
    text_body: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    html_body: Option<&'a str>,
}

pub struct HttpMailSender {
    client: Option<reqwest::Client>,
    #[cfg(test)]
    base_url_override: Option<String>,
}

impl HttpMailSender {
    pub fn new() -> Self {
        Self::build_with_override(None)
    }

    #[cfg(test)]
    pub fn with_base_url_override(base_url: impl Into<String>) -> Self {
        Self::build_with_override(Some(base_url.into()))
    }

    fn build_with_override(base_url_override: Option<String>) -> Self {
        #[allow(unused_mut)]
        let mut builder = reqwest::Client::builder()
            .timeout(SMTP_TOTAL_DEADLINE)
            .redirect(reqwest::redirect::Policy::none())
            .no_proxy();
        #[cfg(not(test))]
        {
            builder = builder.https_only(true);
        }
        #[cfg(not(test))]
        let _ = base_url_override;
        let client = builder.build().ok();
        Self {
            client,
            #[cfg(test)]
            base_url_override,
        }
    }

    pub(super) fn endpoint_url(
        transport: &MailTransport,
        base_override: Option<&str>,
    ) -> Result<String, MailDeliveryError> {
        let (default_base, path) = match transport {
            MailTransport::Resend { .. } => ("https://api.resend.com", "/emails".to_string()),
            MailTransport::Brevo { .. } => ("https://api.brevo.com", "/v3/smtp/email".to_string()),
            MailTransport::Mailgun { domain, region, .. } => {
                let base = match region {
                    MailgunRegion::Us => "https://api.mailgun.net",
                    MailgunRegion::Eu => "https://api.eu.mailgun.net",
                };
                (base, format!("/v3/{domain}/messages"))
            }
            MailTransport::Sendgrid { .. } => {
                ("https://api.sendgrid.com", "/v3/mail/send".to_string())
            }
            MailTransport::Postmark { .. } => ("https://api.postmarkapp.com", "/email".to_string()),
            MailTransport::Smtp { .. } => {
                return Err(MailDeliveryError::failed(
                    "invalid_transport",
                    "HttpMailSender does not handle SMTP transport",
                ));
            }
        };
        let base = base_override
            .map(|b| b.trim_end_matches('/'))
            .unwrap_or(default_base);
        Ok(format!("{base}{path}"))
    }

    fn build_request(
        &self,
        transport: &MailTransport,
        msg: &MailMessage,
    ) -> Result<reqwest::RequestBuilder, MailDeliveryError> {
        #[cfg(test)]
        let override_ref = self.base_url_override.as_deref();
        #[cfg(not(test))]
        let override_ref: Option<&str> = None;

        let client = self.client.as_ref().ok_or_else(|| {
            MailDeliveryError::failed(
                "http_client_init",
                "HTTP mail client initialization failed.",
            )
        })?;
        let url = Self::endpoint_url(transport, override_ref)?;
        match transport {
            MailTransport::Resend { api_key } => {
                Ok(client.post(url).bearer_auth(api_key).json(&ResendPayload {
                    from: mailbox_string(&msg.from),
                    to: [mailbox_string(&msg.to)],
                    reply_to: msg.reply_to.as_ref().map(mailbox_string),
                    subject: &msg.subject,
                    text: &msg.body,
                    html: msg.html.as_deref(),
                }))
            }
            MailTransport::Brevo { api_key } => Ok(client
                .post(url)
                .header("api-key", api_key)
                .header(reqwest::header::ACCEPT, "application/json")
                .json(&BrevoPayload {
                    sender: email_contact(&msg.from),
                    to: [email_contact(&msg.to)],
                    reply_to: msg.reply_to.as_ref().map(email_contact),
                    subject: &msg.subject,
                    text_content: &msg.body,
                    html_content: msg.html.as_deref(),
                })),
            MailTransport::Mailgun { api_key, .. } => {
                let mut serializer = url::form_urlencoded::Serializer::new(String::new());
                serializer.append_pair("from", &mailbox_string(&msg.from));
                serializer.append_pair("to", &mailbox_string(&msg.to));
                serializer.append_pair("subject", &msg.subject);
                serializer.append_pair("text", &msg.body);
                if let Some(h) = &msg.html {
                    serializer.append_pair("html", h);
                }
                if let Some(rt) = &msg.reply_to {
                    serializer.append_pair("h:Reply-To", &mailbox_string(rt));
                }
                Ok(client
                    .post(url)
                    .basic_auth("api", Some(api_key))
                    .header(
                        reqwest::header::CONTENT_TYPE,
                        "application/x-www-form-urlencoded",
                    )
                    .body(serializer.finish()))
            }
            MailTransport::Sendgrid { api_key } => {
                Ok(client
                    .post(url)
                    .bearer_auth(api_key)
                    .json(&SendgridPayload {
                        personalizations: [SendgridPersonalization {
                            to: [email_contact(&msg.to)],
                        }],
                        from: email_contact(&msg.from),
                        reply_to: msg.reply_to.as_ref().map(email_contact),
                        subject: &msg.subject,
                        content: {
                            let mut parts = vec![SendgridContent {
                                content_type: "text/plain",
                                value: &msg.body,
                            }];
                            if let Some(h) = &msg.html {
                                parts.push(SendgridContent {
                                    content_type: "text/html",
                                    value: h,
                                });
                            }
                            parts
                        },
                    }))
            }
            MailTransport::Postmark { api_key } => Ok(client
                .post(url)
                .header("X-Postmark-Server-Token", api_key)
                .header(reqwest::header::ACCEPT, "application/json")
                .json(&PostmarkPayload {
                    from: mailbox_string(&msg.from),
                    to: mailbox_string(&msg.to),
                    reply_to: msg.reply_to.as_ref().map(mailbox_string),
                    subject: &msg.subject,
                    text_body: &msg.body,
                    html_body: msg.html.as_deref(),
                })),
            MailTransport::Smtp { .. } => Err(MailDeliveryError::failed(
                "invalid_transport",
                "HttpMailSender does not handle SMTP transport",
            )),
        }
    }

    pub(super) fn classify_status(status: u16) -> Result<(), MailDeliveryError> {
        match status {
            200..=299 => Ok(()),
            401 | 403 => Err(MailDeliveryError::failed(
                "provider_auth_failed",
                format!("http status {status}"),
            )),
            400 | 404 | 422 => Err(MailDeliveryError::failed(
                "provider_rejected_request",
                format!("http status {status}"),
            )),
            429 => Err(MailDeliveryError::failed(
                "provider_rate_limited",
                format!("http status {status}"),
            )),
            300..=399 => Err(MailDeliveryError::failed(
                "provider_unexpected_redirect",
                format!("http status {status}"),
            )),
            400..=499 => Err(MailDeliveryError::failed(
                "provider_client_error",
                format!("http status {status}"),
            )),
            500..=599 => Err(MailDeliveryError::unknown(
                "provider_server_error",
                format!("http status {status}"),
            )),
            _ => Err(MailDeliveryError::unknown(
                "provider_unexpected_status",
                format!("http status {status}"),
            )),
        }
    }
}

impl MailSender for HttpMailSender {
    fn send_mail<'a>(
        &'a self,
        req: &'a MailDeliveryRequest,
    ) -> Pin<Box<dyn Future<Output = Result<(), MailDeliveryError>> + Send + 'a>> {
        Box::pin(async move {
            let builder = self.build_request(&req.transport, &req.message)?;
            match builder.send().await {
                Ok(resp) => {
                    let status = resp.status().as_u16();
                    drop(resp);
                    Self::classify_status(status)
                }
                Err(_) => Err(MailDeliveryError::unknown(
                    "transport_error_or_timeout",
                    "http mail transport error",
                )),
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn http_mail_sender_fails_closed_without_client() {
        assert!(HttpMailSender::new().client.is_some());
        let sender = HttpMailSender {
            client: None,
            base_url_override: None,
        };
        let msg = MailMessage {
            from: Mailbox::new(None, "a@example.com".parse().unwrap()),
            to: Mailbox::new(None, "b@example.com".parse().unwrap()),
            reply_to: None,
            subject: "hi".into(),
            body: "hello".into(),
            html: None,
        };
        let err = sender
            .build_request(
                &MailTransport::Resend {
                    api_key: "re_test".into(),
                },
                &msg,
            )
            .unwrap_err();
        assert_eq!(err.diagnostic_code, "http_client_init");
    }
}
