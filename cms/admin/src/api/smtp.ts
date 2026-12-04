import { __ } from '../i18n/index.tsx';
import { requestJson } from './client.ts';

export type MailProviderKind = 'smtp' | 'resend' | 'brevo' | 'mailgun' | 'sendgrid' | 'postmark';
export type MailgunRegion = 'us' | 'eu';
export type TlsMode = 'starttls' | 'implicit_tls';
export type PasswordUpdateMode = 'keep' | 'replace' | 'clear';

export interface MailProviderConfig {
  mailgun_domain?: string;
  mailgun_region?: MailgunRegion;
}

export interface SmtpSettingsPublic {
  enabled: boolean;
  provider: MailProviderKind;
  provider_config: MailProviderConfig;
  host: string;
  port: number;
  tls_mode: TlsMode;
  username: string;
  has_password: boolean;
  from_address: string;
  recipient_address: string;
  version: number;
}

export interface SmtpSettingsPutPayload {
  enabled: boolean;
  provider: MailProviderKind;
  provider_config: MailProviderConfig;
  host?: string;
  port?: number;
  tls_mode?: TlsMode;
  username?: string;
  from_address: string;
  recipient_address: string;
  password_update: {
    mode: PasswordUpdateMode;
    value?: string;
  };
}

export interface NotificationAttemptPublic {
  id: number;
  attempt_number: number;
  version: number;
  provider: MailProviderKind;
  state: string;
  diagnostic_code: string | null;
  started_at: string | null;
  finished_at: string | null;
}

export function getSmtpSettings(): Promise<SmtpSettingsPublic> {
  return requestJson<SmtpSettingsPublic>('/api/admin/settings/smtp', {
    defaultErrorMessage: __("Could not load email settings."),
  });
}

export function updateSmtpSettings(
  csrfToken: string | null,
  version: number,
  payload: SmtpSettingsPutPayload,
): Promise<SmtpSettingsPublic> {
  return requestJson<SmtpSettingsPublic>('/api/admin/settings/smtp', {
    method: 'PUT',
    csrfToken,
    contentType: 'application/json',
    ifMatchVersion: version,
    body: JSON.stringify(payload),
    defaultErrorMessage: __("Could not save email settings."),
  });
}

export function testSmtpSettings(csrfToken: string | null, recipient?: string): Promise<{ ok: boolean }> {
  return requestJson<{ ok: boolean }>('/api/admin/settings/smtp/test', {
    method: 'POST',
    csrfToken,
    contentType:'application/json',
    body:JSON.stringify({test_recipient:recipient?.trim()||undefined}),
    defaultErrorMessage: __("Could not send test email."),
  });
}

export function notifyContactSubmission(
  csrfToken: string | null,
  submissionId: number,
  attemptVersion: number,
  acknowledgeDuplicateRisk: boolean,
): Promise<NotificationAttemptPublic> {
  return requestJson<NotificationAttemptPublic>(`/api/admin/contact/submissions/${submissionId}/notify`, {
    method: 'POST',
    csrfToken,
    contentType: 'application/json',
    ifMatchVersion: attemptVersion,
    body: JSON.stringify({ acknowledge_duplicate_risk: acknowledgeDuplicateRisk }),
    defaultErrorMessage: __("Could not resend email notification."),
  });
}
