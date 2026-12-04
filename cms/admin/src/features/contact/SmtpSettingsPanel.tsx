import { ApiClientError } from '../../api/client.ts';
import { rebaseSettingsDraft } from '../shared/settingsDraft.ts';
import { useI18n } from '../../i18n/index.tsx';
import { useEffect, useState } from 'react';
import {
  getSmtpSettings,
  testSmtpSettings,
  updateSmtpSettings,
  type MailgunRegion,
  type MailProviderKind,
  type PasswordUpdateMode,
  type SmtpSettingsPublic,
  type TlsMode,
} from '../../api/smtp.ts';
import { AdminAlert, AdminButton } from '../../components/AdminPrimitives.tsx';
import { EmailProviderFields } from './EmailProviderFields.tsx';

interface Props {
  onDirtyChange?: (dirty: boolean) => void;
  csrfToken: string | null;
  onApiError: (error: unknown) => void;
}

export function SmtpSettingsPanel({ csrfToken, onDirtyChange, onApiError }: Props) {
  const { __ } = useI18n();
  const [settings, setSettings] = useState<SmtpSettingsPublic | null>(null);
  const [enabled, setEnabled] = useState(false);
  const [provider, setProvider] = useState<MailProviderKind>('smtp');
  const [mailgunDomain, setMailgunDomain] = useState('');
  const [mailgunRegion, setMailgunRegion] = useState<MailgunRegion>('us');
  const [host, setHost] = useState('');
  const [portInput, setPortInput] = useState('587');
  const [tlsMode, setTlsMode] = useState<TlsMode>('starttls');
  const [username, setUsername] = useState('');
  const [fromAddress, setFromAddress] = useState('');
  const [recipientAddress, setRecipientAddress] = useState('');
  const [passwordMode, setPasswordMode] = useState<PasswordUpdateMode>('keep');
  const [passwordValue, setPasswordValue] = useState('');
  const [autoSwitchedCredential, setAutoSwitchedCredential] = useState(false);
  const [testRecipient, setTestRecipient] = useState('');
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState('');
  const [conflict, setConflict] = useState(false);
  const [errorMessage, setErrorMessage] = useState('');

  const savedDomain = settings?.provider_config?.mailgun_domain ?? '';
  const savedRegion = settings?.provider_config?.mailgun_region ?? 'us';
  const formDirty = Boolean(
    settings &&
      (enabled !== settings.enabled ||
        provider !== settings.provider ||
        mailgunDomain !== savedDomain ||
        mailgunRegion !== savedRegion ||
        host !== settings.host ||
        portInput !== String(settings.port) ||
        tlsMode !== settings.tls_mode ||
        username !== settings.username ||
        fromAddress !== settings.from_address ||
        recipientAddress !== settings.recipient_address ||
        passwordMode !== 'keep' ||
        passwordValue),
  );
  useEffect(() => { onDirtyChange?.(formDirty); }, [formDirty, onDirtyChange]);
  useEffect(() => () => onDirtyChange?.(false), [onDirtyChange]);

  const reportError = (err: unknown, fallback: string) => {
    setErrorMessage(err instanceof Error ? err.message : fallback);
    onApiError(err);
  };

  const applySettings = (data: SmtpSettingsPublic) => {
    setSettings(data);
    setEnabled(data.enabled);
    setProvider(data.provider);
    setMailgunDomain(data.provider_config?.mailgun_domain ?? '');
    setMailgunRegion(data.provider_config?.mailgun_region ?? 'us');
    setHost(data.host);
    setPortInput(String(data.port));
    setTlsMode(data.tls_mode);
    setUsername(data.username);
    setFromAddress(data.from_address);
    setRecipientAddress(data.recipient_address);
    setPasswordMode('keep');
    setPasswordValue('');
    setAutoSwitchedCredential(false);
  };

  const load = async () => {
    try {
      setErrorMessage('');
      applySettings(await getSmtpSettings());
    } catch (err) {
      reportError(err, __('Could not load email settings.'));
    }
  };
  useEffect(() => { void load(); }, []);

  const handleProviderChange = (next: MailProviderKind) => {
    setProvider(next);
    if (!settings) return;
    if (next !== settings.provider && settings.has_password && passwordMode === 'keep') {
      setPasswordMode('replace');
      setAutoSwitchedCredential(true);
    } else if (next === settings.provider && autoSwitchedCredential && !passwordValue) {
      setPasswordMode('keep');
      setAutoSwitchedCredential(false);
    }
  };

  const handleCredentialModeChange = (mode: PasswordUpdateMode) => {
    setPasswordMode(mode);
    setAutoSwitchedCredential(false);
  };

  const reviewLatest = async () => {
    if (!settings) return;
    setBusy(true);
    try {
      const latest = await getSmtpSettings();
      const editable = (v: SmtpSettingsPublic) => ({
        enabled: v.enabled,
        provider: v.provider,
        mailgunDomain: v.provider_config?.mailgun_domain ?? '',
        mailgunRegion: (v.provider_config?.mailgun_region ?? 'us') as MailgunRegion,
        host: v.host,
        portInput: String(v.port),
        tlsMode: v.tls_mode,
        username: v.username,
        fromAddress: v.from_address,
        recipientAddress: v.recipient_address,
      });
      const merged = rebaseSettingsDraft(
        editable(settings),
        {
          enabled,
          provider,
          mailgunDomain,
          mailgunRegion,
          host,
          portInput,
          tlsMode,
          username,
          fromAddress,
          recipientAddress,
        },
        editable(latest),
      );
      setEnabled(merged.enabled);
      setProvider(merged.provider);
      setMailgunDomain(merged.mailgunDomain);
      setMailgunRegion(merged.mailgunRegion);
      setHost(merged.host);
      setPortInput(merged.portInput);
      setTlsMode(merged.tlsMode);
      setUsername(merged.username);
      setFromAddress(merged.fromAddress);
      setRecipientAddress(merged.recipientAddress);
      if (merged.provider !== latest.provider && latest.has_password && passwordMode === 'keep') {
        setPasswordMode('replace');
        setAutoSwitchedCredential(true);
      } else {
        setAutoSwitchedCredential(false);
      }
      setSettings(latest);
      setConflict(false);
      setErrorMessage('');
      setNotice(__('Latest settings loaded. Review your changes before saving.'));
    } catch (err) {
      reportError(err, __('Could not load email settings.'));
    } finally {
      setBusy(false);
    }
  };

  const handleSave = async (e?: React.FormEvent, sendTest = false) => {
    e?.preventDefault();
    if (!settings) return;
    let parsedPort: number | undefined;
    if (provider === 'smtp') {
      parsedPort = Number(portInput.trim());
      if (!Number.isInteger(parsedPort) || parsedPort < 1 || parsedPort > 65535) {
        setErrorMessage(__("Port must be a number between 1 and 65535."));
        return;
      }
    }
    setBusy(true);
    setNotice('');
    setErrorMessage('');
    try {
      const updated = await updateSmtpSettings(csrfToken, settings.version, {
        enabled,
        provider,
        provider_config:
          provider === 'mailgun'
            ? { mailgun_domain: mailgunDomain.trim(), mailgun_region: mailgunRegion }
            : {},
        ...(provider === 'smtp'
          ? { host, port: parsedPort, tls_mode: tlsMode, username }
          : {}),
        from_address: fromAddress,
        recipient_address: recipientAddress,
        password_update:
          passwordMode === 'replace'
            ? { mode: 'replace', value: passwordValue }
            : { mode: passwordMode },
      });
      applySettings(updated);
      if (sendTest) {
        await testSmtpSettings(csrfToken, testRecipient);
        setNotice(__("Test email sent successfully."));
      } else {
        setNotice(__("Email settings saved."));
      }
    } catch (err) {
      setConflict(err instanceof ApiClientError && (err.status === 409 || err.status === 412));
      reportError(err, __("Could not save email settings."));
    } finally {
      setBusy(false);
    }
  };

  const crossProviderWarning = Boolean(
    settings &&
      provider !== settings.provider &&
      settings.has_password &&
      passwordMode !== 'clear' &&
      !(passwordMode === 'replace' && passwordValue.length > 0),
  );

  return (
    <section id="smtp-settings-panel" className="space-y-4">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <h2 className="text-base font-semibold text-zinc-950">{__("Email notifications")}</h2>
          <p className="mt-0.5 text-sm text-zinc-600">
            {__("Choose an email provider to notify admins on new contact form submissions. Submissions are always stored even if delivery fails.")}
          </p>
        </div>
        <a
          href="#/contact"
          data-testid="smtp-contact-link"
          className="inline-flex h-8 items-center rounded-md border border-zinc-300 bg-white px-2.5 text-xs font-medium text-zinc-800 no-underline hover:bg-zinc-50"
        >{__("Contact forms & inbox")}</a>
      </div>

      {errorMessage && (
        <AdminAlert tone="error" className="mt-3 max-w-2xl">
          {errorMessage}
          {!settings && <AdminButton onClick={() => void load()} disabled={busy}>{__("Retry")}</AdminButton>}
          {conflict && <AdminButton onClick={() => void reviewLatest()} disabled={busy}>{__("Review latest settings and keep changes")}</AdminButton>}
        </AdminAlert>
      )}
      {notice && <AdminAlert tone="success" className="mt-3 max-w-2xl">{notice}</AdminAlert>}

      <form onSubmit={(e) => void handleSave(e)} className="mt-4 max-w-2xl space-y-4 rounded-xl border border-zinc-200 bg-white p-5">
        <fieldset disabled={busy || !settings} className="space-y-4">
          <label className="flex items-center gap-2 text-sm font-medium text-zinc-800">
            <input
              type="checkbox"
              checked={enabled}
              onChange={(e) => setEnabled(e.target.checked)}
            />{__("Enable email notifications")}
          </label>

          <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
            <span>{__("Email provider")}</span>
            <select
              value={provider}
              onChange={(e) => handleProviderChange(e.target.value as MailProviderKind)}
              className="h-9 w-full rounded-md border border-zinc-300 bg-white px-2.5 text-sm text-zinc-900"
            >
              <option value="smtp">SMTP</option>
              <option value="resend">Resend</option>
              <option value="brevo">Brevo</option>
              <option value="mailgun">Mailgun</option>
              <option value="sendgrid">SendGrid</option>
              <option value="postmark">Postmark</option>
            </select>
          </label>

          <EmailProviderFields
            provider={provider}
            host={host} onHostChange={setHost}
            portInput={portInput} onPortInputChange={setPortInput}
            tlsMode={tlsMode} onTlsModeChange={setTlsMode}
            username={username} onUsernameChange={setUsername}
            mailgunDomain={mailgunDomain} onMailgunDomainChange={setMailgunDomain}
            mailgunRegion={mailgunRegion} onMailgunRegionChange={setMailgunRegion}
            hasPassword={Boolean(settings?.has_password)}
            credentialMode={passwordMode} onCredentialModeChange={handleCredentialModeChange}
            credentialValue={passwordValue} onCredentialValueChange={setPasswordValue}
            crossProviderWarning={crossProviderWarning}
          />

          <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
            <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
              <span>{__("Sender address (From)")}</span>
              <input
                type="email"
                value={fromAddress}
                onChange={(e) => setFromAddress(e.target.value)}
                placeholder="noreply@example.com"
                className="h-9 w-full rounded-md border border-zinc-300 bg-white px-2.5 text-sm text-zinc-900"
              />
            </label>
            <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
              <span>{__("Recipient address")}</span>
              <input
                type="email"
                value={recipientAddress}
                onChange={(e) => setRecipientAddress(e.target.value)}
                placeholder="admin@example.com"
                className="h-9 w-full rounded-md border border-zinc-300 bg-white px-2.5 text-sm text-zinc-900"
              />
            </label>
          </div>

          <label className="block text-sm">
            {__("Test recipient (optional)")}
            <input type="email" value={testRecipient} onChange={(e) => setTestRecipient(e.target.value)} className="od-input block" />
          </label>
          <div className="flex flex-wrap items-center gap-2 pt-2">
            <AdminButton type="submit" variant="primary" disabled={busy || !settings}>{__("Save email settings")}</AdminButton>
            <AdminButton variant="secondary" disabled={busy || !settings || !enabled} onClick={() => void handleSave(undefined, true)}>{__("Save & send test")}</AdminButton>
          </div>
        </fieldset>
      </form>
    </section>
  );
}
