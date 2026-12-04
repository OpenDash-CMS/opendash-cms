import { useI18n } from '../../i18n/index.tsx';
import type {
  MailgunRegion,
  MailProviderKind,
  PasswordUpdateMode,
  TlsMode,
} from '../../api/smtp.ts';
import { AdminAlert } from '../../components/AdminPrimitives.tsx';

export interface EmailProviderFieldsProps {
  provider: MailProviderKind;
  host: string; onHostChange: (v: string) => void;
  portInput: string; onPortInputChange: (v: string) => void;
  tlsMode: TlsMode; onTlsModeChange: (v: TlsMode) => void;
  username: string; onUsernameChange: (v: string) => void;
  mailgunDomain: string; onMailgunDomainChange: (v: string) => void;
  mailgunRegion: MailgunRegion; onMailgunRegionChange: (v: MailgunRegion) => void;
  hasPassword: boolean;
  credentialMode: PasswordUpdateMode; onCredentialModeChange: (v: PasswordUpdateMode) => void;
  credentialValue: string; onCredentialValueChange: (v: string) => void;
  crossProviderWarning: boolean;
}

const HTTP_ENDPOINTS: Record<Exclude<MailProviderKind, 'smtp' | 'mailgun'>, string> = {
  resend: 'https://api.resend.com/emails',
  brevo: 'https://api.brevo.com/v3/smtp/email',
  sendgrid: 'https://api.sendgrid.com/v3/mail/send',
  postmark: 'https://api.postmarkapp.com/email',
};

export function mailProviderDisplayLabel(provider: MailProviderKind): string {
  switch (provider) {
    case 'smtp':
      return 'SMTP';
    case 'resend':
      return 'Resend';
    case 'brevo':
      return 'Brevo';
    case 'mailgun':
      return 'Mailgun';
    case 'sendgrid':
      return 'SendGrid';
    case 'postmark':
      return 'Postmark';
  }
}

export function EmailProviderFields({
  provider,
  host,
  onHostChange,
  portInput,
  onPortInputChange,
  tlsMode,
  onTlsModeChange,
  username,
  onUsernameChange,
  mailgunDomain,
  onMailgunDomainChange,
  mailgunRegion,
  onMailgunRegionChange,
  hasPassword,
  credentialMode,
  onCredentialModeChange,
  credentialValue,
  onCredentialValueChange,
  crossProviderWarning,
}: EmailProviderFieldsProps) {
  const { __ } = useI18n();
  const statusLabel = hasPassword ? __("configured") : __("not set");
  const isSmtp = provider === 'smtp';
  const endpointUrl =
    provider === 'mailgun'
      ? (mailgunRegion === 'eu' ? 'https://api.eu.mailgun.net/v3' : 'https://api.mailgun.net/v3')
      : !isSmtp
        ? HTTP_ENDPOINTS[provider]
        : null;

  return (
    <>
      {isSmtp ? (
        <>
          <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
            <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700 sm:col-span-2">
              <span>{__("SMTP host")}</span>
              <input
                type="text"
                value={host}
                onChange={(e) => onHostChange(e.target.value)}
                placeholder="smtp.example.com"
                className="h-9 w-full rounded-md border border-zinc-300 bg-white px-2.5 text-sm text-zinc-900"
              />
            </label>
            <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
              <span>{__("Port")}</span>
              <input
                type="number"
                min={1}
                max={65535}
                value={portInput}
                onChange={(e) => onPortInputChange(e.target.value)}
                className="h-9 w-full rounded-md border border-zinc-300 bg-white px-2.5 text-sm text-zinc-900"
              />
            </label>
          </div>

          <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
            <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
              <span>{__("TLS mode")}</span>
              <select
                value={tlsMode}
                onChange={(e) => {
                  const mode = e.target.value as TlsMode;
                  onTlsModeChange(mode);
                  if (portInput === '587' || portInput === '465') {
                    onPortInputChange(mode === 'starttls' ? '587' : '465');
                  }
                }}
                className="h-9 w-full rounded-md border border-zinc-300 bg-white px-2.5 text-sm text-zinc-900"
              >
                <option value="starttls">{__("Required STARTTLS (port 587)")}</option>
                <option value="implicit_tls">{__("Implicit TLS (port 465)")}</option>
              </select>
            </label>
            <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
              <span>{__("Username")}</span>
              <input
                type="text"
                value={username}
                onChange={(e) => onUsernameChange(e.target.value)}
                className="h-9 w-full rounded-md border border-zinc-300 bg-white px-2.5 text-sm text-zinc-900"
              />
            </label>
          </div>
        </>
      ) : (
        <>
          {provider === 'mailgun' && (
            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
              <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
                <span>{__("Mailgun domain")}</span>
                <input
                  type="text"
                  value={mailgunDomain}
                  onChange={(e) => onMailgunDomainChange(e.target.value)}
                  placeholder="mg.example.com"
                  className="h-9 w-full rounded-md border border-zinc-300 bg-white px-2.5 text-sm text-zinc-900"
                />
              </label>
              <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
                <span>{__("Mailgun region")}</span>
                <select
                  value={mailgunRegion}
                  onChange={(e) => onMailgunRegionChange(e.target.value as MailgunRegion)}
                  className="h-9 w-full rounded-md border border-zinc-300 bg-white px-2.5 text-sm text-zinc-900"
                >
                  <option value="us">{__("US (api.mailgun.net)")}</option>
                  <option value="eu">{__("EU (api.eu.mailgun.net)")}</option>
                </select>
              </label>
            </div>
          )}
          {endpointUrl && (
            <p className="rounded-md border border-zinc-200 bg-zinc-50 px-3 py-2 text-xs text-zinc-600">
              {__("Fixed HTTPS endpoint:")}{' '}<code className="font-mono text-zinc-800">{endpointUrl}</code>
            </p>
          )}
        </>
      )}

      {crossProviderWarning && (
        <AdminAlert tone="warning">
          {__("Provider changed. Enter a new credential for the selected provider or clear the saved credential before saving.")}
        </AdminAlert>
      )}

      <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
        <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
          <span>
            {isSmtp
              ? __("SMTP password ({{status}})", { status: statusLabel })
              : __("API key ({{status}})", { status: statusLabel })}
          </span>
          <select
            value={credentialMode}
            onChange={(e) => onCredentialModeChange(e.target.value as PasswordUpdateMode)}
            className="h-9 w-full rounded-md border border-zinc-300 bg-white px-2.5 text-sm text-zinc-900"
          >
            <option value="keep">
              {isSmtp ? __("Keep current password") : __("Keep current API key")}
            </option>
            <option value="replace">
              {isSmtp ? __("Set a new password") : __("Set a new API key")}
            </option>
            <option value="clear">
              {isSmtp ? __("Clear password") : __("Clear API key")}
            </option>
          </select>
        </label>
        {credentialMode === 'replace' && (
          <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
            <span>{isSmtp ? __("New password") : __("New API key")}</span>
            <input
              type="password"
              value={credentialValue}
              onChange={(e) => onCredentialValueChange(e.target.value)}
              autoComplete="new-password"
              className="h-9 w-full rounded-md border border-zinc-300 bg-white px-2.5 text-sm text-zinc-900"
            />
          </label>
        )}
      </div>
    </>
  );
}
