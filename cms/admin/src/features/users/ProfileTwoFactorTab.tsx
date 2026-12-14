import React, { useCallback, useEffect, useId, useRef, useState } from 'react';
import {
  confirmOwn2faSetup,
  disableOwn2fa,
  getOwn2faStatus,
  regenerateOwnRecoveryCodes,
  startOwn2faSetup,
  type TwoFactorSetupResponse,
  type TwoFactorStatusResponse,
} from '../../api/users.ts';
import { ADMIN_CONTROL_CLASS, AdminAlert, AdminBadge, AdminButton, AdminSubPanel } from '../../components/AdminPrimitives.tsx';
import { ModalDialog, ModalDialogHeader } from '../../components/ModalDialog.tsx';
import { formatSiteDateTime } from '../../i18n/format.ts';
import { useI18n } from '../../i18n/index.tsx';
import type { Role } from '../../types.ts';

async function copyTextWithFallback(text: string): Promise<boolean> {
  try {
    if (navigator.clipboard?.writeText) {
      await navigator.clipboard.writeText(text);
      return true;
    }
  } catch {
    // Fallback below.
  }
  try {
    const area = document.createElement('textarea');
    area.value = text;
    area.setAttribute('readonly', '');
    area.style.position = 'fixed';
    area.style.opacity = '0';
    document.body.appendChild(area);
    area.select();
    const ok = document.execCommand('copy');
    document.body.removeChild(area);
    return ok;
  } catch {
    return false;
  }
}

export const ProfileTwoFactorTab: React.FC<{
  csrfToken: string | null;
  username: string;
  userRole: Role;
  onApiError: (error: unknown, fallback: string) => void;
  onTwoFactorChanged: () => Promise<void> | void;
}> = ({ csrfToken, username, userRole, onApiError, onTwoFactorChanged }) => {
  const { __ } = useI18n();
  const recoveryTitleId = useId();
  const [status, setStatus] = useState<TwoFactorStatusResponse | null>(null);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const [notice, setNotice] = useState('');
  const [setupPassword, setSetupPassword] = useState('');
  const [setupData, setSetupData] = useState<TwoFactorSetupResponse | null>(null);
  const [confirmCode, setConfirmCode] = useState('');
  const [recoveryModalCodes, setRecoveryModalCodes] = useState<string[] | null>(null);
  const [actionMode, setActionMode] = useState<'none' | 'regenerate' | 'disable'>('none');
  const [actionPassword, setActionPassword] = useState('');
  const [actionCode, setActionCode] = useState('');
  const [copiedTarget, setCopiedTarget] = useState<'secret' | 'codes' | null>(null);
  const copyTimerRef = useRef<number | null>(null);

  useEffect(() => () => {
    if (copyTimerRef.current !== null) window.clearTimeout(copyTimerRef.current);
  }, []);

  const triggerCopy = async (target: 'secret' | 'codes', value: string) => {
    const ok = await copyTextWithFallback(value);
    if (!ok) return;
    setCopiedTarget(target);
    if (copyTimerRef.current !== null) window.clearTimeout(copyTimerRef.current);
    copyTimerRef.current = window.setTimeout(() => setCopiedTarget(null), 2000);
  };

  const load = useCallback(async () => {
    setLoading(true);
    setError('');
    try {
      const next = await getOwn2faStatus();
      setStatus(next);
    } catch (err) {
      const msg = err instanceof Error ? err.message : __('Could not load two-factor status.');
      setError(msg);
      onApiError(err, msg);
    } finally {
      setLoading(false);
    }
  }, [onApiError, __]);

  useEffect(() => {
    void load();
  }, [load]);

  const handleStartSetup = async (event: React.FormEvent) => {
    event.preventDefault();
    if (!csrfToken || busy || !setupPassword) return;
    setBusy(true);
    setError('');
    setNotice('');
    try {
      const started = await startOwn2faSetup(setupPassword, csrfToken);
      setSetupData(started);
      setSetupPassword('');
    } catch (err) {
      const msg = err instanceof Error ? err.message : __('Could not start two-factor setup.');
      setError(msg);
      onApiError(err, msg);
    } finally {
      setBusy(false);
    }
  };

  const handleConfirmSetup = async (event: React.FormEvent) => {
    event.preventDefault();
    if (!csrfToken || busy || !confirmCode.trim()) return;
    setBusy(true);
    setError('');
    try {
      const res = await confirmOwn2faSetup(confirmCode.trim(), csrfToken);
      setSetupData(null);
      setConfirmCode('');
      setRecoveryModalCodes(res.recovery_codes);
      setNotice(__('Two-factor authentication is now enabled. Save your recovery codes.'));
      await load();
      await onTwoFactorChanged();
    } catch (err) {
      const msg = err instanceof Error ? err.message : __('Could not verify two-factor code.');
      setError(msg);
      onApiError(err, msg);
    } finally {
      setBusy(false);
    }
  };

  const handleActionSubmit = async (event: React.FormEvent) => {
    event.preventDefault();
    if (!csrfToken || busy || actionMode === 'none') return;
    setBusy(true);
    setError('');
    setNotice('');
    try {
      if (actionMode === 'regenerate') {
        const res = await regenerateOwnRecoveryCodes(actionPassword, actionCode.trim(), csrfToken);
        setRecoveryModalCodes(res.recovery_codes);
        setNotice(__('Generated fresh recovery codes. Previous codes no longer work.'));
      } else {
        await disableOwn2fa(actionPassword, actionCode.trim(), csrfToken);
        setNotice(__('Two-factor authentication has been disabled.'));
        await onTwoFactorChanged();
      }
      setActionMode('none');
      setActionPassword('');
      setActionCode('');
      await load();
    } catch (err) {
      const msg = err instanceof Error ? err.message : __('Action failed.');
      setError(msg);
      onApiError(err, msg);
    } finally {
      setBusy(false);
    }
  };

  const downloadRecoveryTxt = (codes: string[]) => {
    const content = `OpenDash Recovery Codes (${username})\n\n${codes.join('\n')}\n`;
    const blob = new Blob([content], { type: 'text/plain;charset=utf-8' });
    const url = URL.createObjectURL(blob);
    const link = document.createElement('a');
    link.href = url;
    link.download = `opendash-recovery-codes-${username}.txt`;
    link.click();
    window.setTimeout(() => URL.revokeObjectURL(url), 1000);
  };

  if (loading && !status) {
    return <p className="text-sm text-zinc-500">{__('Loading two-factor status...')}</p>;
  }

  const policyLocked = Boolean(
    status && (status.policy === 'require_all' || (status.policy === 'require_admin' && userRole === 'admin')),
  );

  return (
    <div className="max-w-2xl space-y-4" data-testid="profile-2fa-section">
      {notice && <AdminAlert tone="success">{notice}</AdminAlert>}
      {error && <AdminAlert tone="error">{error}</AdminAlert>}

      {status && (
        <AdminSubPanel divider={false} className="space-y-2">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <span className="text-sm font-semibold text-zinc-900">{__('Two-factor authentication (TOTP)')}</span>
            <AdminBadge tone={status.enabled ? 'success' : status.setup_required ? 'danger' : 'warning'}>
              {status.enabled ? __('Enabled') : __('Disabled')}
            </AdminBadge>
          </div>
          {status.enabled && (
            <p className="text-xs text-zinc-600">
              {status.confirmed_at ? `${__('Confirmed')}: ${formatSiteDateTime(status.confirmed_at)} · ` : ''}
              {__('Unused recovery codes: {{count}}', { count: status.recovery_codes_remaining })}
            </p>
          )}
        </AdminSubPanel>
      )}

      {status?.enabled && policyLocked && (
        <AdminAlert tone="info" data-testid="2fa-policy-locked-notice">
          {__('Two-factor authentication cannot be disabled because your site security policy requires it for your role.')}
        </AdminAlert>
      )}

      {!status?.enabled && !setupData && (
        <AdminSubPanel as="div">
          <form onSubmit={e => void handleStartSetup(e)} className="space-y-3">
            <p className="text-sm text-zinc-700">
              {__('Protect your account with an authenticator app (Google Authenticator, 1Password, Authy).')}
            </p>
            <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
              <span>{__('Current password')}</span>
              <input
                type="password"
                className={ADMIN_CONTROL_CLASS}
                value={setupPassword}
                autoComplete="current-password"
                disabled={busy}
                required
                onChange={event => setSetupPassword(event.target.value)}
              />
            </label>
            <AdminButton type="submit" variant="primary" data-testid="2fa-start-setup" loading={busy} disabled={!csrfToken || !setupPassword}>
              {__('Start 2FA setup')}
            </AdminButton>
          </form>
        </AdminSubPanel>
      )}

      {!status?.enabled && setupData && (
        <AdminSubPanel as="div">
          <form onSubmit={e => void handleConfirmSetup(e)} className="space-y-4">
            <h3 className="text-sm font-semibold text-zinc-950">{__('Scan QR code with your authenticator app')}</h3>
            <div className="flex flex-wrap items-start gap-4">
              <img
                src={`data:image/svg+xml;utf8,${encodeURIComponent(setupData.qr_svg)}`}
                alt={__('Two-factor authentication QR code')}
                data-testid="2fa-qr-image"
                className="h-44 w-44 rounded-lg border border-zinc-200 bg-white p-2"
              />
              <div className="min-w-0 flex-1 space-y-2">
                <p className="text-xs text-zinc-600">{__('Or enter this setup key manually:')}</p>
                <div className="flex flex-wrap items-center gap-2">
                  <code data-testid="2fa-secret-base32" className="break-all rounded bg-zinc-100 px-2 py-1 font-mono text-xs text-zinc-900">
                    {setupData.secret_base32}
                  </code>
                  <AdminButton
                    type="button"
                    size="sm"
                    variant="secondary"
                    data-testid="2fa-copy-secret-btn"
                    onClick={() => void triggerCopy('secret', setupData.secret_base32)}
                  >
                    {copiedTarget === 'secret' ? __('Copied!') : __('Copy key')}
                  </AdminButton>
                </div>
              </div>
            </div>
            <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
              <span>{__('Enter 6-digit code from app to confirm')}</span>
              <input
                type="text"
                data-testid="2fa-confirm-code"
                inputMode="numeric"
                className={ADMIN_CONTROL_CLASS}
                value={confirmCode}
                disabled={busy}
                required
                onChange={event => setConfirmCode(event.target.value)}
              />
            </label>
            <div className="flex flex-wrap gap-2">
              <AdminButton type="submit" variant="primary" data-testid="2fa-confirm-submit" loading={busy} disabled={!csrfToken || !confirmCode.trim()}>
                {__('Enable 2FA')}
              </AdminButton>
              <AdminButton type="button" variant="ghost" disabled={busy} onClick={() => { setSetupData(null); setConfirmCode(''); }}>
                {__('Cancel')}
              </AdminButton>
            </div>
          </form>
        </AdminSubPanel>
      )}

      {status?.enabled && actionMode === 'none' && (
        <div className="flex flex-wrap gap-2">
          <AdminButton
            type="button"
            variant="secondary"
            data-testid="2fa-open-regenerate"
            disabled={busy || !csrfToken}
            onClick={() => { setActionMode('regenerate'); setActionPassword(''); setActionCode(''); setError(''); }}
          >
            {__('Regenerate recovery codes')}
          </AdminButton>
          <AdminButton
            type="button"
            variant="danger"
            data-testid="2fa-open-disable"
            disabled={busy || !csrfToken || policyLocked}
            onClick={() => { setActionMode('disable'); setActionPassword(''); setActionCode(''); setError(''); }}
          >
            {__('Disable 2FA')}
          </AdminButton>
        </div>
      )}

      {status?.enabled && actionMode !== 'none' && (
        <AdminSubPanel as="div">
          <form onSubmit={e => void handleActionSubmit(e)} className="space-y-3">
            <h3 className="text-sm font-semibold text-zinc-950">
              {actionMode === 'regenerate' ? __('Regenerate recovery codes') : __('Disable two-factor authentication')}
            </h3>
            <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
              <span>{__('Current password')}</span>
              <input type="password" className={ADMIN_CONTROL_CLASS} value={actionPassword} required disabled={busy} onChange={e => setActionPassword(e.target.value)} />
            </label>
            <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
              <span>{actionMode === 'regenerate' ? __('6-digit authenticator code') : __('Authenticator or recovery code')}</span>
              <input type="text" className={ADMIN_CONTROL_CLASS} value={actionCode} required disabled={busy} onChange={e => setActionCode(e.target.value)} />
            </label>
            <div className="flex flex-wrap gap-2">
              <AdminButton type="submit" variant={actionMode === 'disable' ? 'danger' : 'primary'} loading={busy} disabled={!csrfToken}>
                {actionMode === 'regenerate' ? __('Generate new codes') : __('Confirm disable')}
              </AdminButton>
              <AdminButton type="button" variant="ghost" disabled={busy} onClick={() => setActionMode('none')}>
                {__('Cancel')}
              </AdminButton>
            </div>
          </form>
        </AdminSubPanel>
      )}

      {recoveryModalCodes && (
        <ModalDialog
          testId="2fa-recovery-codes-dialog"
          ariaLabelledBy={recoveryTitleId}
          onClose={() => setRecoveryModalCodes(null)}
        >
          <ModalDialogHeader
            titleId={recoveryTitleId}
            title={__('Save your 2FA recovery codes')}
            onClose={() => setRecoveryModalCodes(null)}
          />
          <div className="space-y-4">
            <p className="text-xs text-zinc-600">
              {__('Each code can only be used once if you lose access to your authenticator app. Store them securely offline.')}
            </p>
            <pre data-testid="2fa-recovery-codes" className="grid grid-cols-2 gap-1.5 rounded-lg border border-zinc-200 bg-zinc-50 p-3 font-mono text-xs text-zinc-900">
              {recoveryModalCodes.map(code => <span key={code}>{code}</span>)}
            </pre>
            <div className="flex flex-wrap justify-end gap-2">
              <AdminButton
                type="button"
                variant="secondary"
                data-testid="2fa-copy-codes-btn"
                onClick={() => void triggerCopy('codes', recoveryModalCodes.join('\n'))}
              >
                {copiedTarget === 'codes' ? __('Copied!') : __('Copy all')}
              </AdminButton>
              <AdminButton type="button" variant="secondary" onClick={() => downloadRecoveryTxt(recoveryModalCodes)}>
                {__('Download .txt')}
              </AdminButton>
              <AdminButton type="button" variant="primary" onClick={() => setRecoveryModalCodes(null)}>
                {__('Done')}
              </AdminButton>
            </div>
          </div>
        </ModalDialog>
      )}
    </div>
  );
};
