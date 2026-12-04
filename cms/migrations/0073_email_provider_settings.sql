ALTER TABLE site_smtp_settings
    ADD COLUMN provider TEXT NOT NULL DEFAULT 'smtp'
    CHECK (provider IN ('smtp', 'resend', 'brevo', 'mailgun', 'sendgrid', 'postmark'));

ALTER TABLE site_smtp_settings
    ADD COLUMN provider_config_json TEXT NOT NULL DEFAULT '{}';
