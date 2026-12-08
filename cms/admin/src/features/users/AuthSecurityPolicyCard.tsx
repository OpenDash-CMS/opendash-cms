import React, { useCallback, useEffect, useState } from 'react';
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
  const { __ } = useI18n();
  const confirmAction = useAdminConfirm();
  const [savedPolicy, setSavedPolicy] = useState<TwoFactorPolicy>('optional');
  const [draftPolicy, setDraftPolicy] = useState<TwoFactorPolicy>('optional');
  const [version, setVersion] = useState<number>(1);
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [notice, setNotice] = useState('');
  const [error, setError] = useState('');
  const mountedRef = React.useRef(false);

  const load = useCallback(async (signal?: AbortSignal) => {
    setLoading(true);
    setError('');
    try {
      const data = await getAuthSecurityPolicy(signal);
      if (signal?.aborted) return;
      setSavedPolicy(data.two_factor_policy);
      setDraftPolicy(data.two_factor_policy);
      setVersion(data.version);
    } catch (err) {
      if (!signal?.aborted) {
        const msg = err instanceof Error ? err.message : __('Could not load authentication security policy.');
        setError(msg);
        onApiError?.(err, msg);
      }
    } finally {
      if (!signal?.aborted) setLoading(false);
    }
  }, [onApiError, __]);

  useEffect(() => {
    const controller = new AbortController();
    void load(controller.signal);
    return () => controller.abort();
  }, [load]);

  const dirty = !loading && draftPolicy !== savedPolicy;
  useEffect(() => { onDirtyChange?.(dirty); }, [dirty, onDirtyChange]);
  useEffect(() => () => { onDirtyChange?.(false); }, [onDirtyChange]);

  useEffect(() => {
    if (!mountedRef.current) {
      mountedRef.current = true;
      return;
    }
    setDraftPolicy(savedPolicy);
    setError('');
    setNotice('');
  }, [resetSignal]);

  const handleDiscard = async () => {
    if (!dirty || saving) return;
    if (!(await confirmAction(__('Discard unsaved 2FA policy changes?')))) return;
    setDraftPolicy(savedPolicy);
    setError('');
    setNotice('');
  };

  const handleSave = async (event: React.FormEvent) => {
    event.preventDefault();
    if (!csrfToken || saving || !dirty) return;
    setSaving(true);
    setError('');
    setNotice('');
    try {
      const saved = await saveAuthSecurityPolicy(draftPolicy, version, csrfToken);
      setSavedPolicy(saved.two_factor_policy);
      setDraftPolicy(saved.two_factor_policy);
      setVersion(saved.version);
      setNotice(__('Authentication security policy updated.'));
    } catch (err) {
      const msg = err instanceof Error ? err.message : __('Could not save authentication security policy.');
      setError(msg);
      onApiError?.(err, msg);
    } finally {
      setSaving(false);
    }
  };

  return (
    <AdminSubPanel
      as="section"
      className="mt-6 max-w-3xl space-y-3 border border-zinc-200"
      data-testid="auth-security-policy-card"
    >
      <div>
        <h3 className="text-sm font-semibold text-zinc-950">{__('Two-factor authentication policy (2FA)')}</h3>
        <p className="mt-0.5 text-xs text-zinc-600">
          {__('Enable 2FA on your Admin account before requiring it site-wide.')}
        </p>
      </div>
      {notice && <AdminAlert tone="success">{notice}</AdminAlert>}
      {error && <AdminAlert tone="error">{error}</AdminAlert>}
      {loading ? (
        <p className="text-xs text-zinc-500">{__('Loading security policy...')}</p>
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
              disabled={!csrfToken || !dirty}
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
          </div>
        </form>
      )}
    </AdminSubPanel>
  );
};
