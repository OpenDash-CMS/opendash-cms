import { useEffect, useState } from 'react';
import { ApiClientError } from '../../api/client.ts';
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
import { useAdminConfirm } from '../../components/AdminConfirmProvider.tsx';
import {
  ADMIN_CHECKBOX_CLASS,
  ADMIN_CONTROL_CLASS,
  AdminAlert,
  AdminButton,
  AdminPageHeader,
} from '../../components/AdminPrimitives.tsx';
import { useAdminSaveShortcut } from '../../components/useAdminSaveShortcut.ts';
import { useI18n } from '../../i18n/index.tsx';
import { rebaseSettingsDraft } from '../shared/settingsDraft.ts';
import { EmailProviderFields } from './EmailProviderFields.tsx';

interface Props {
  onDirtyChange?: (dirty: boolean) => void;
  csrfToken: string | null;
  onApiError: (error: unknown) => void;
}

export function SmtpSettingsPanel({ csrfToken, onDirtyChange, onApiError }: Props) {
  const { __ } = useI18n();
  const confirmAction = useAdminConfirm();
  const [settings, setSettings] = useState<SmtpSettingsPublic | null>(null);
  const [loading, setLoading] = useState(true);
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
  const [activeAction, setActiveAction] = useState<'save' | 'test' | 'review' | null>(null);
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
    setConflict(false);
  };

  const load = async () => {
    setLoading(true);
    try {
      setErrorMessage('');
      applySettings(await getSmtpSettings());
    } catch (err) {
      reportError(err, __('Could not load email settings.'));
    } finally {
      setLoading(false);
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
    setActiveAction('review');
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
          enabled, provider, mailgunDomain, mailgunRegion,
          host, portInput, tlsMode, username, fromAddress, recipientAddress,
        },
        editable(latest),
      );
      setEnabled(merged.enabled); setProvider(merged.provider);
      setMailgunDomain(merged.mailgunDomain); setMailgunRegion(merged.mailgunRegion);
      setHost(merged.host); setPortInput(merged.portInput); setTlsMode(merged.tlsMode);
      setUsername(merged.username); setFromAddress(merged.fromAddress); setRecipientAddress(merged.recipientAddress);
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
      setActiveAction(null);
    }
  };

  const handleSave = async (e?: React.FormEvent, sendTest = false) => {
    e?.preventDefault();
    if (!settings || loading || busy) return;
    let parsedPort: number | undefined;
    if (provider === 'smtp') {
      parsedPort = Number(portInput.trim());
      if (!Number.isInteger(parsedPort) || parsedPort < 1 || parsedPort > 65535) {
        setErrorMessage(__('Port must be a number between 1 and 65535.'));
        return;
      }
    }
    setBusy(true);
    setActiveAction(sendTest ? 'test' : 'save');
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
        ...(provider === 'smtp' ? { host, port: parsedPort, tls_mode: tlsMode, username } : {}),
        from_address: fromAddress,
        recipient_address: recipientAddress,
        password_update:
          passwordMode === 'replace' ? { mode: 'replace', value: passwordValue } : { mode: passwordMode },
      });
      applySettings(updated);
      if (sendTest) {
        await testSmtpSettings(csrfToken, testRecipient);
        setNotice(__('Test email sent successfully.'));
      } else {
        setNotice(__('Email settings saved.'));
      }
    } catch (err) {
      setConflict(err instanceof ApiClientError && (err.status === 409 || err.status === 412));
      reportError(err, __('Could not save email settings.'));
    } finally {
      setBusy(false);
      setActiveAction(null);
    }
  };

  const handleSendTestOnly = async () => {
    if (!settings || !settings.enabled || !csrfToken || busy || loading || formDirty) return;
    setBusy(true);
    setActiveAction('test');
    setNotice('');
    setErrorMessage('');
    try {
      await testSmtpSettings(csrfToken, testRecipient);
      setNotice(__('Test email sent successfully.'));
    } catch (err) {
      reportError(err, __('Could not send test email.'));
    } finally {
      setBusy(false);
      setActiveAction(null);
    }
  };

  const handleDiscard = async () => {
    if (!settings || !formDirty || busy) return;
    if (!(await confirmAction(__('Discard unsaved email settings changes?')))) return;
    applySettings(settings);
    setErrorMessage('');
    setNotice('');
  };

  useAdminSaveShortcut(
    Boolean(formDirty && !busy && !loading && settings && csrfToken),
    () => { void handleSave(); },
  );

  const crossProviderWarning = Boolean(
    settings &&
      provider !== settings.provider &&
      settings.has_password &&
      passwordMode !== 'clear' &&
      !(passwordMode === 'replace' && passwordValue.length > 0),
  );

  return (
    <section id="smtp-settings-panel" className="min-w-0 space-y-5">
      <AdminPageHeader
        eyebrow={__('Settings')}
        title={__('Email notifications')}
        description={__('Choose an email provider to notify admins on new contact form submissions. Submissions are always stored even if delivery fails.')}
        actions={
          <a
            href="#/contact"
            data-testid="smtp-contact-link"
            className="inline-flex h-8 shrink-0 items-center rounded-md border border-zinc-300 bg-white px-2.5 text-xs font-medium text-zinc-800 no-underline transition-colors hover:border-zinc-400 hover:bg-zinc-50 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent"
          >
            {__('Contact forms & inbox')}
          </a>
        }
      />

      {loading && <p role="status" className="text-sm text-zinc-500">{__('Loading email settings…')}</p>}

      {errorMessage && (
        <AdminAlert tone="error" className="max-w-3xl">
          <p>{errorMessage}</p>
          {(!settings || conflict) && (
            <div className="mt-2 flex flex-wrap gap-2">
              {!settings && <AdminButton size="sm" onClick={() => void load()} disabled={busy || loading}>{__('Retry')}</AdminButton>}
              {conflict && (
                <AdminButton size="sm" loading={activeAction === 'review'} onClick={() => void reviewLatest()} disabled={busy}>
                  {__('Review latest settings and keep changes')}
                </AdminButton>
              )}
            </div>
          )}
        </AdminAlert>
      )}
      {notice && <AdminAlert tone="success" className="max-w-3xl">{notice}</AdminAlert>}

      <form onSubmit={(e) => void handleSave(e)} className="max-w-3xl space-y-5">
        <fieldset disabled={busy || loading || !settings} className="m-0 min-w-0 space-y-5 border-0 p-0">
          <label className="flex cursor-pointer items-center gap-2.5 text-sm font-medium text-zinc-900">
            <input
              type="checkbox"
              className={ADMIN_CHECKBOX_CLASS}
              checked={enabled}
              onChange={(e) => setEnabled(e.target.checked)}
            />
            {__('Enable email notifications')}
          </label>

          <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
            <span>{__('Email provider')}</span>
            <select
              className={ADMIN_CONTROL_CLASS}
              value={provider}
              onChange={(e) => handleProviderChange(e.target.value as MailProviderKind)}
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
              <span>{__('Sender address (From)')}</span>
              <input
                type="email"
                className={ADMIN_CONTROL_CLASS}
                value={fromAddress}
                placeholder="noreply@example.com"
                onChange={(e) => setFromAddress(e.target.value)}
              />
            </label>
            <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
              <span>{__('Recipient address')}</span>
              <input
                type="email"
                className={ADMIN_CONTROL_CLASS}
                value={recipientAddress}
                placeholder="admin@example.com"
                onChange={(e) => setRecipientAddress(e.target.value)}
              />
            </label>
          </div>

          <div className="space-y-4 border-t border-zinc-200 pt-4">
            <label className="flex max-w-md flex-col gap-1 text-xs font-medium text-zinc-700">
              <span>{__('Test recipient (optional)')}</span>
              <input
                type="email"
                className={ADMIN_CONTROL_CLASS}
                value={testRecipient}
                placeholder={recipientAddress || undefined}
                onChange={(e) => setTestRecipient(e.target.value)}
              />
            </label>
            <div className="flex flex-wrap items-center gap-2">
              <AdminButton type="submit" variant="primary" loading={activeAction === 'save'} disabled={busy || loading || !settings || !formDirty}>
                {__('Save email settings')}
              </AdminButton>
              <AdminButton type="button" variant="secondary" disabled={busy || loading || !settings || !formDirty} data-testid="smtp-discard-btn" onClick={() => { void handleDiscard(); }}>
                {__('Discard changes')}
              </AdminButton>
              {formDirty ? (
                <AdminButton variant="secondary" loading={activeAction === 'test'} disabled={busy || loading || !settings || !enabled} onClick={() => void handleSave(undefined, true)}>
                  {__('Save & send test')}
                </AdminButton>
              ) : (
                <AdminButton
                  type="button"
                  variant="secondary"
                  loading={activeAction === 'test'}
                  disabled={busy || loading || !settings || !settings.enabled || !csrfToken}
                  data-testid="smtp-send-test-btn"
                  onClick={() => { void handleSendTestOnly(); }}
                >
                  {__('Send test email')}
                </AdminButton>
              )}
            </div>
          </div>
        </fieldset>
      </form>
    </section>
  );
}
