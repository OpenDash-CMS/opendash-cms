use std::{future::Future, pin::Pin};

use lettre::{
    AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor,
    transport::smtp::{
        authentication::Credentials,
        client::{Tls, TlsParameters},
    },
};

use super::{
    MailDeliveryError, MailDeliveryRequest, MailSender, MailTransport, SMTP_TOTAL_DEADLINE,
};
use crate::storage::smtp::TlsMode;

pub struct LettreSmtpSender {
    #[cfg(test)]
    test_ca_pem: Option<Vec<u8>>,
}

impl LettreSmtpSender {
    pub fn new() -> Self {
        Self {
            #[cfg(test)]
            test_ca_pem: None,
        }
    }

    #[cfg(test)]
    pub fn with_test_ca_pem(ca_pem: Vec<u8>) -> Self {
        Self {
            test_ca_pem: Some(ca_pem),
        }
    }

    fn build_tls_parameters(&self, host: &str) -> Result<TlsParameters, MailDeliveryError> {
        #[allow(unused_mut)]
        let mut builder = TlsParameters::builder(host.to_string());
        #[cfg(test)]
        if let Some(pem) = &self.test_ca_pem {
            let cert =
                lettre::transport::smtp::client::Certificate::from_pem(pem).map_err(|e| {
                    MailDeliveryError::unknown("tls_config", format!("invalid test CA: {e}"))
                })?;
            builder = builder.add_root_certificate(cert);
        }
        builder
            .build()
            .map_err(|e| MailDeliveryError::unknown("tls_config", format!("tls params: {e}")))
    }
}

impl MailSender for LettreSmtpSender {
    fn send_mail<'a>(
        &'a self,
        req: &'a MailDeliveryRequest,
    ) -> Pin<Box<dyn Future<Output = Result<(), MailDeliveryError>> + Send + 'a>> {
        Box::pin(async move {
            let MailTransport::Smtp {
                host,
                port,
                tls_mode,
                username,
                password,
            } = &req.transport
            else {
                return Err(MailDeliveryError::failed(
                    "invalid_transport",
                    "LettreSmtpSender only supports SMTP transport",
                ));
            };

            let msg = &req.message;
            let mut msg_builder = Message::builder()
                .from(msg.from.clone())
                .to(msg.to.clone())
                .subject(&msg.subject);
            if let Some(rt) = &msg.reply_to {
                msg_builder = msg_builder.reply_to(rt.clone());
            }
            let message = if let Some(html_body) = &msg.html {
                msg_builder
                    .multipart(lettre::message::MultiPart::alternative_plain_html(
                        msg.body.clone(),
                        html_body.clone(),
                    ))
                    .map_err(|e| {
                        MailDeliveryError::failed("invalid_message", format!("message build: {e}"))
                    })?
            } else {
                msg_builder.body(msg.body.clone()).map_err(|e| {
                    MailDeliveryError::failed("invalid_message", format!("message build: {e}"))
                })?
            };

            let tls_params = self.build_tls_parameters(host)?;
            let mut transport_builder = match tls_mode {
                TlsMode::ImplicitTls => AsyncSmtpTransport::<Tokio1Executor>::relay(host)
                    .map_err(|e| {
                        MailDeliveryError::unknown(
                            "transport_error_or_timeout",
                            format!("relay init: {e}"),
                        )
                    })?
                    .tls(Tls::Wrapper(tls_params)),
                TlsMode::Starttls => AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(host)
                    .map_err(|e| {
                        MailDeliveryError::unknown(
                            "transport_error_or_timeout",
                            format!("starttls init: {e}"),
                        )
                    })?
                    .tls(Tls::Required(tls_params)),
            }
            .port(*port)
            .timeout(Some(SMTP_TOTAL_DEADLINE));

            if !username.is_empty() || password.is_some() {
                transport_builder = transport_builder.credentials(Credentials::new(
                    username.clone(),
                    password.clone().unwrap_or_default(),
                ));
            }

            let mailer = transport_builder.build();
            mailer.send(message).await.map(|_| ()).map_err(|e| {
                MailDeliveryError::unknown("transport_error_or_timeout", format!("smtp send: {e}"))
            })
        })
    }
}
