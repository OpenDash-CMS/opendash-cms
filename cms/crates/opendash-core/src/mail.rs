//! Core multi-provider email configuration and pure validation contracts.

use serde::{Deserialize, Serialize};

pub const MAX_MAIL_API_KEY_BYTES: usize = 1024;
pub const MAX_MAILGUN_DOMAIN_BYTES: usize = 253;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MailProviderKind {
    #[default]
    Smtp,
    Resend,
    Brevo,
    Mailgun,
    Sendgrid,
    Postmark,
}

impl MailProviderKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Smtp => "smtp",
            Self::Resend => "resend",
            Self::Brevo => "brevo",
            Self::Mailgun => "mailgun",
            Self::Sendgrid => "sendgrid",
            Self::Postmark => "postmark",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, String> {
        match raw.trim() {
            "smtp" => Ok(Self::Smtp),
            "resend" => Ok(Self::Resend),
            "brevo" => Ok(Self::Brevo),
            "mailgun" => Ok(Self::Mailgun),
            "sendgrid" => Ok(Self::Sendgrid),
            "postmark" => Ok(Self::Postmark),
            _ => Err("Nhà cung cấp email không hợp lệ.".to_string()),
        }
    }

    pub const fn display_label(self) -> &'static str {
        match self {
            Self::Smtp => "SMTP",
            Self::Resend => "Resend",
            Self::Brevo => "Brevo",
            Self::Mailgun => "Mailgun",
            Self::Sendgrid => "SendGrid",
            Self::Postmark => "Postmark",
        }
    }

    pub const fn is_http_api(self) -> bool {
        !matches!(self, Self::Smtp)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MailgunRegion {
    #[default]
    Us,
    Eu,
}

impl MailgunRegion {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Us => "us",
            Self::Eu => "eu",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, String> {
        match raw.trim() {
            "us" => Ok(Self::Us),
            "eu" => Ok(Self::Eu),
            _ => Err("Khu vực Mailgun phải là us hoặc eu.".to_string()),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MailProviderConfig {
    #[serde(default)]
    pub mailgun_domain: String,
    #[serde(default)]
    pub mailgun_region: MailgunRegion,
}

/// Validates an HTTP mail provider API key without trimming whitespace.
pub fn validate_http_api_key(raw: &str) -> Result<String, String> {
    if raw.is_empty()
        || raw.len() > MAX_MAIL_API_KEY_BYTES
        || !raw.bytes().all(|b| b.is_ascii_graphic())
    {
        return Err(
            "API key không hợp lệ (1..=1024 ký tự ASCII, không chứa khoảng trắng hoặc ký tự điều khiển)."
                .to_string(),
        );
    }
    Ok(raw.to_string())
}

/// Validates and ASCII-lowercases a Mailgun sending domain (pure string validation without `std::net`).
pub fn validate_mailgun_domain(raw: &str) -> Result<String, String> {
    let domain = raw.trim().to_ascii_lowercase();
    if domain.is_empty() || domain.len() > MAX_MAILGUN_DOMAIN_BYTES || !domain.is_ascii() {
        return Err("Tên miền Mailgun không hợp lệ.".to_string());
    }
    if domain.contains("://")
        || domain.contains('/')
        || domain.contains('\\')
        || domain.contains('@')
        || domain.contains('?')
        || domain.contains('#')
        || domain.contains(':')
        || domain.contains('[')
        || domain.contains(']')
        || domain
            .chars()
            .any(|c| c.is_ascii_whitespace() || c.is_ascii_control())
    {
        return Err("Tên miền Mailgun không hợp lệ.".to_string());
    }
    let labels: Vec<&str> = domain.split('.').collect();
    if labels.len() < 2
        || labels.iter().any(|l| {
            l.is_empty()
                || l.len() > 63
                || l.starts_with('-')
                || l.ends_with('-')
                || !l
                    .bytes()
                    .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'-'))
        })
    {
        return Err("Tên miền Mailgun không hợp lệ.".to_string());
    }
    if labels
        .last()
        .is_some_and(|tld| tld.bytes().all(|b| b.is_ascii_digit()))
    {
        return Err("Tên miền Mailgun không hợp lệ.".to_string());
    }
    Ok(domain)
}

/// Validates and normalizes `MailProviderConfig` for the selected `MailProviderKind`.
pub fn validate_provider_config(
    provider: MailProviderKind,
    cfg: &MailProviderConfig,
    enabled: bool,
) -> Result<MailProviderConfig, String> {
    match provider {
        MailProviderKind::Mailgun => {
            if enabled || !cfg.mailgun_domain.trim().is_empty() {
                let mailgun_domain = validate_mailgun_domain(&cfg.mailgun_domain)?;
                Ok(MailProviderConfig {
                    mailgun_domain,
                    mailgun_region: cfg.mailgun_region,
                })
            } else {
                Ok(MailProviderConfig {
                    mailgun_domain: String::new(),
                    mailgun_region: cfg.mailgun_region,
                })
            }
        }
        _ => {
            if !cfg.mailgun_domain.trim().is_empty() {
                return Err(
                    "Cấu hình Mailgun chỉ áp dụng khi chọn nhà cung cấp Mailgun.".to_string(),
                );
            }
            Ok(MailProviderConfig::default())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_provider_and_region_parsing() {
        assert_eq!(
            MailProviderKind::parse("smtp").unwrap(),
            MailProviderKind::Smtp
        );
        assert_eq!(
            MailProviderKind::parse("sendgrid").unwrap(),
            MailProviderKind::Sendgrid
        );
        assert!(!MailProviderKind::Smtp.is_http_api());
        assert!(MailProviderKind::Resend.is_http_api());
        assert_eq!(MailProviderKind::Sendgrid.display_label(), "SendGrid");
        assert!(MailProviderKind::parse("ses").is_err());

        assert_eq!(MailgunRegion::parse("us").unwrap(), MailgunRegion::Us);
        assert_eq!(MailgunRegion::parse("eu").unwrap(), MailgunRegion::Eu);
        assert!(MailgunRegion::parse("ap").is_err());
    }

    #[test]
    fn validates_http_api_key_strictly_without_trimming() {
        assert_eq!(
            validate_http_api_key("re_123_ABC-xyz").unwrap(),
            "re_123_ABC-xyz"
        );
        assert!(validate_http_api_key("").is_err());
        assert!(validate_http_api_key(" re_123").is_err());
        assert!(validate_http_api_key("re_123 ").is_err());
        assert!(validate_http_api_key("re_123\r\n").is_err());
        assert!(validate_http_api_key("re_123\t456").is_err());
        assert!(validate_http_api_key("re_khóa").is_err());
        assert!(validate_http_api_key(&"k".repeat(MAX_MAIL_API_KEY_BYTES + 1)).is_err());
        assert!(validate_http_api_key(&"k".repeat(MAX_MAIL_API_KEY_BYTES)).is_ok());
    }

    #[test]
    fn validates_and_normalizes_mailgun_domain() {
        assert_eq!(
            validate_mailgun_domain("  MG.Example-Mail.COM ").unwrap(),
            "mg.example-mail.com"
        );
        assert!(validate_mailgun_domain("localhost").is_err());
        assert!(validate_mailgun_domain("127.0.0.1").is_err());
        assert!(validate_mailgun_domain("https://mg.example.com").is_err());
        assert!(validate_mailgun_domain("mg.example.com/v3").is_err());
        assert!(validate_mailgun_domain("mg.example.com:443").is_err());
        assert!(validate_mailgun_domain("[::1]").is_err());
        assert!(validate_mailgun_domain("-bad.example.com").is_err());
    }

    #[test]
    fn validates_provider_config_by_provider_kind() {
        let valid_mg = validate_provider_config(
            MailProviderKind::Mailgun,
            &MailProviderConfig {
                mailgun_domain: "MG.Example.com".into(),
                mailgun_region: MailgunRegion::Eu,
            },
            true,
        )
        .unwrap();
        assert_eq!(valid_mg.mailgun_domain, "mg.example.com");
        assert_eq!(valid_mg.mailgun_region, MailgunRegion::Eu);

        let disabled_empty_mg = validate_provider_config(
            MailProviderKind::Mailgun,
            &MailProviderConfig::default(),
            false,
        )
        .unwrap();
        assert_eq!(disabled_empty_mg.mailgun_domain, "");

        assert!(
            validate_provider_config(
                MailProviderKind::Mailgun,
                &MailProviderConfig::default(),
                true,
            )
            .is_err()
        );

        assert!(
            validate_provider_config(
                MailProviderKind::Resend,
                &MailProviderConfig {
                    mailgun_domain: "mg.example.com".into(),
                    mailgun_region: MailgunRegion::Us,
                },
                false,
            )
            .is_err()
        );

        let cleaned = validate_provider_config(
            MailProviderKind::Resend,
            &MailProviderConfig {
                mailgun_domain: String::new(),
                mailgun_region: MailgunRegion::Eu,
            },
            true,
        )
        .unwrap();
        assert_eq!(cleaned, MailProviderConfig::default());
    }
}
