import React, { useCallback, useEffect, useRef, useState } from 'react';
import { ApiClientError } from '../../api/client.ts';
import { getAuthSecurityPolicy, saveAuthSecurityPolicy } from '../../api/auth.ts';
import { useAdminConfirm } from '../../components/AdminConfirmProvider.tsx';
import {
  ADMIN_CONTROL_CLASS,
  AdminAlert,
  AdminButton,
  AdminSubPanel,
} from '../../components/AdminPrimitives.tsx';
import { useI18n } from '../../i18n/index.tsx';
import type { TwoFactorPolicy } from '../../types.ts';

export const AuthSecurityPolicyCard: React.FC<{
  csrfToken: string | null;
  onApiError?: (error: unknown, fallback: string) => void;
  onDirtyChange?: (dirty: boolean) => void;
  resetSignal?: number;
}> = ({ csrfToken, onApiError, onDirtyChange, resetSignal = 0 }) => {
  const { __, _x } = useI18n();
  const confirmAction = useAdminConfirm();
  const [savedPolicy, setSavedPolicy] = useState<TwoFactorPolicy>('optional');
  const [draftPolicy, setDraftPolicy] = useState<TwoFactorPolicy>('optional');
  const [version, setVersion] = useState<number>(1);
  const [loaded, setLoaded] = useState(false);
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [stale, setStale] = useState(false);
  const [notice, setNotice] = useState('');
  const [error, setError] = useState('');
  const [loadError, setLoadError] = useState('');
  const onApiErrorRef = useRef(onApiError);
  onApiErrorRef.current = onApiError;

  const load = useCallback(async (signal?: AbortSignal, opts?: { preserveDraft?: boolean }) => {
    const preserveDraft = Boolean(opts?.preserveDraft);
    setLoading(true);
    setLoadError('');
    if (!preserveDraft) setError('');
    try {
      const data = await getAuthSecurityPolicy(signal);
      if (signal?.aborted) return;
      setSavedPolicy(data.two_factor_policy);
      if (!preserveDraft) setDraftPolicy(data.two_factor_policy);
      setVersion(data.version);
      setLoaded(true);
      setStale(false);
      if (preserveDraft) setError('');
    } catch (err) {
      if (!signal?.aborted) {
        const msg = err instanceof Error ? err.message : __('Could not load authentication security policy.');
        setLoadError(msg);
        if (preserveDraft) setError(msg);
        onApiErrorRef.current?.(err, msg);
      }
    } finally {
      if (!signal?.aborted) setLoading(false);
    }
  }, [__]);

  useEffect(() => {
    const controller = new AbortController();
    void load(controller.signal, { preserveDraft: false });
    return () => controller.abort();
  }, [load]);

  const dirty = loaded && draftPolicy !== savedPolicy;
  useEffect(() => { onDirtyChange?.(dirty || stale); }, [dirty, stale, onDirtyChange]);
  useEffect(() => () => { onDirtyChange?.(false); }, [onDirtyChange]);

  useEffect(() => {
    if (resetSignal === 0) return;
    const controller = new AbortController();
    setError('');
    setNotice('');
    void load(controller.signal, { preserveDraft: false });
    return () => controller.abort();
  }, [resetSignal, load]);

  const handleDiscard = async () => {
    if (!dirty || saving) return;
    if (!(await confirmAction(__('Discard unsaved 2FA policy changes?')))) return;
    setDraftPolicy(savedPolicy);
    setStale(false);
    setError('');
    setNotice('');
  };

  const handleReload = async () => {
    if (saving || loading) return;
    if (dirty && !(await confirmAction(__('Discard unsaved 2FA policy changes and reload?')))) return;
    setNotice('');
    await load(undefined, { preserveDraft: false });
  };

  const handleSave = async (event: React.FormEvent) => {
    event.preventDefault();
    if (!csrfToken || saving || !dirty || stale || !loaded) return;
    setSaving(true);
    setError('');
    setNotice('');
    try {
      const saved = await saveAuthSecurityPolicy(draftPolicy, version, csrfToken);
      setSavedPolicy(saved.two_factor_policy);
      setDraftPolicy(saved.two_factor_policy);
      setVersion(saved.version);
      setStale(false);
      setNotice(__('Authentication security policy updated.'));
    } catch (err) {
      const msg = err instanceof Error ? err.message : __('Could not save authentication security policy.');
      if (err instanceof ApiClientError && err.status === 412) {
        setStale(true);
        setError(__('Security policy changed in another session. Your selection is retained. Refresh the latest version before saving again.'));
      } else {
        setError(msg);
      }
      onApiErrorRef.current?.(err, msg);
    } finally {
      setSaving(false);
    }
  };

  return (
    <AdminSubPanel
      as="section"
      className="max-w-3xl space-y-3 border border-zinc-200"
      data-testid="auth-security-policy-card"
    >
      <div>
        <h3 className="text-sm font-semibold text-zinc-950">{__('Two-factor authentication policy (2FA)')}</h3>
        <p className="mt-0.5 text-xs text-zinc-600">
          {__('Enable 2FA on your Admin account before requiring it site-wide.')}
        </p>
      </div>
      {notice && <AdminAlert tone="success">{notice}</AdminAlert>}
      {stale && error && (
        <AdminAlert tone="warning" className="space-y-2">
          <p>{error}</p>
          <div className="flex flex-wrap gap-2">
            <AdminButton
              size="sm"
              variant="secondary"
              disabled={saving || loading}
              onClick={() => void load(undefined, { preserveDraft: true })}
            >
              {__('Refresh version (keep draft)')}
            </AdminButton>
            <AdminButton
              size="sm"
              variant="secondary"
              disabled={saving || loading}
              onClick={() => void load(undefined, { preserveDraft: false })}
            >
              {__('Discard & reload')}
            </AdminButton>
          </div>
        </AdminAlert>
      )}
      {!stale && (error || loadError) && <AdminAlert tone="error">{error || loadError}</AdminAlert>}
      {loading && !loaded ? (
        <p className="text-xs text-zinc-500">{__('Loading security policy…')}</p>
      ) : !loaded ? (
        <div>
          <AdminButton size="sm" variant="primary" disabled={loading} onClick={() => void load(undefined, { preserveDraft: false })}>
            {_x('Retry', 'general.retry')}
          </AdminButton>
        </div>
      ) : (
        <form onSubmit={handleSave} className="space-y-3">
          <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
            <span>{__('Enforcement mode')}</span>
            <select
              data-testid="auth-2fa-policy-select"
              className={ADMIN_CONTROL_CLASS}
              value={draftPolicy}
              disabled={saving}
              onChange={(event) => setDraftPolicy(event.target.value as TwoFactorPolicy)}
            >
              <option value="optional">{__('Optional per account')}</option>
              <option value="require_admin">{__('Required for Admins')}</option>
              <option value="require_all">{__('Required for all accounts (Admin & Editor)')}</option>
            </select>
          </label>
          <div className="flex flex-wrap items-center gap-2">
            <AdminButton
              type="submit"
              size="sm"
              variant="primary"
              data-testid="auth-2fa-policy-save"
              loading={saving}
              disabled={!csrfToken || !dirty || stale || loading}
            >
              {__('Save 2FA policy')}
            </AdminButton>
            <AdminButton
              type="button"
              size="sm"
              variant="secondary"
              data-testid="auth-2fa-policy-discard"
              disabled={saving || !dirty}
              onClick={() => { void handleDiscard(); }}
            >
              {__('Discard')}
            </AdminButton>
            <AdminButton
              type="button"
              size="sm"
              variant="secondary"
              data-testid="auth-2fa-policy-reload"
              disabled={saving || loading}
              onClick={() => { void handleReload(); }}
            >
              {__('Reload')}
            </AdminButton>
            {dirty && <span className="text-xs font-medium text-amber-800" role="status">{__('Unsaved changes')}</span>}
          </div>
        </form>
      )}
    </AdminSubPanel>
  );
};
