import { useCallback, useEffect, useRef, useState, type FormEvent } from 'react';
import { ApiClientError } from '../../api/client.ts';
import {
  getGeneralSettings,
  saveGeneralSettings,
  type GeneralSettings,
  type GeneralSettingsDraft,
} from '../../api/settings.ts';
import { useAdminConfirm } from '../../components/AdminConfirmProvider.tsx';
import { AdminAlert, AdminButton } from '../../components/AdminPrimitives.tsx';
import { useAdminSaveShortcut } from '../../components/useAdminSaveShortcut.ts';
import { useI18n } from '../../i18n/index.tsx';
import type { PublicCspMode, UnfilteredHtmlPolicy } from '../../types.ts';
import { AuthSecurityPolicyCard } from '../users/AuthSecurityPolicyCard.tsx';
import { GeneralSecurityPolicyFields } from './GeneralSecurityPolicyFields.tsx';

interface GeneralSecurityTabProps {
  csrfToken: string | null;
  active: boolean;
  globalSyncSnapshot: GeneralSettings | null;
  onGlobalGeneralSaved: (updated: GeneralSettings) => void;
  onDirtyChange: (dirty: boolean) => void;
  onApiError?: (error: unknown) => void;
}

type SecurityPolicyDraft = {
  public_csp_mode: PublicCspMode;
  unfiltered_html_policy: UnfilteredHtmlPolicy;
};

function toPolicyDraft(settings: GeneralSettings): SecurityPolicyDraft {
  return {
    public_csp_mode: settings.public_csp_mode ?? 'off',
    unfiltered_html_policy: settings.unfiltered_html_policy ?? 'admin_and_editor',
  };
}

export function GeneralSecurityTab({
  csrfToken,
  active,
  globalSyncSnapshot,
  onGlobalGeneralSaved,
  onDirtyChange,
  onApiError,
}: GeneralSecurityTabProps) {
  const { __, _x } = useI18n();
  const confirmActionMessage = useAdminConfirm();
  const onApiErrorRef = useRef(onApiError);
  onApiErrorRef.current = onApiError;
  const onDirtyChangeRef = useRef(onDirtyChange);
  onDirtyChangeRef.current = onDirtyChange;

  const [saved, setSaved] = useState<GeneralSettings | null>(null);
  const [policyDraft, setPolicyDraft] = useState<SecurityPolicyDraft | null>(null);
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [stale, setStale] = useState(false);
  const [authPolicyDirty, setAuthPolicyDirty] = useState(false);
  const [authResetSignal, setAuthResetSignal] = useState(0);

  const messageFor = useCallback(
    (reason: unknown) => (reason instanceof Error ? reason.message : __('An error occurred connecting to the server.')),
    [__],
  );

  const load = useCallback(async (signal?: AbortSignal, opts?: { preserveDraft?: boolean }) => {
    const preserveDraft = Boolean(opts?.preserveDraft);
    setLoading(true);
    if (!preserveDraft) setError(null);
    setNotice(null);
    try {
      const settings = await getGeneralSettings(signal, undefined);
      if (signal?.aborted) return;
      setSaved(settings);
      if (!preserveDraft) setPolicyDraft(toPolicyDraft(settings));
      setStale(false);
      if (preserveDraft) setError(null);
    } catch (reason) {
      if (!signal?.aborted) {
        setError(messageFor(reason));
        onApiErrorRef.current?.(reason);
      }
    } finally {
      if (!signal?.aborted) setLoading(false);
    }
  }, [messageFor]);

  useEffect(() => {
    const controller = new AbortController();
    void load(controller.signal);
    return () => controller.abort();
  }, [load]);

  const policyDirty = Boolean(
    saved &&
    policyDraft &&
    (policyDraft.public_csp_mode !== (saved.public_csp_mode ?? 'off') ||
      policyDraft.unfiltered_html_policy !== (saved.unfiltered_html_policy ?? 'admin_and_editor')),
  );

  // Rebase Tab 3's global version when Tab 1 saves the default locale without changing policies.
  useEffect(() => {
    if (!globalSyncSnapshot) return;
    setSaved((prev) => {
      if (!prev || prev.version >= globalSyncSnapshot.version) return prev;
      const prevCsp = prev.public_csp_mode ?? 'off';
      const prevHtml = prev.unfiltered_html_policy ?? 'admin_and_editor';
      const nextCsp = globalSyncSnapshot.public_csp_mode ?? 'off';
      const nextHtml = globalSyncSnapshot.unfiltered_html_policy ?? 'admin_and_editor';
      if (policyDirty && (prevCsp !== nextCsp || prevHtml !== nextHtml)) {
        setStale(true);
        return prev;
      }
      if (!policyDirty) {
        setPolicyDraft({ public_csp_mode: nextCsp, unfiltered_html_policy: nextHtml });
      }
      return globalSyncSnapshot;
    });
  }, [globalSyncSnapshot, policyDirty]);

  useEffect(() => {
    onDirtyChangeRef.current(policyDirty || stale || authPolicyDirty);
  }, [policyDirty, stale, authPolicyDirty]);

  useEffect(() => () => { onDirtyChangeRef.current(false); }, []);

  const submitSave = useCallback(async () => {
    if (!saved || !policyDraft || !csrfToken || saving || stale || !policyDirty) return;
    setSaving(true);
    setError(null);
    setNotice(null);
    const payload: GeneralSettingsDraft = {
      site_title: saved.site_title,
      tagline: saved.tagline,
      timezone: saved.timezone,
      cms_locale: saved.cms_locale,
      date_format: saved.date_format,
      time_format: saved.time_format,
      public_csp_mode: policyDraft.public_csp_mode,
      unfiltered_html_policy: policyDraft.unfiltered_html_policy,
    };
    try {
      const updated = await saveGeneralSettings(payload, saved.version, csrfToken, undefined);
      setSaved(updated);
      setPolicyDraft(toPolicyDraft(updated));
      setStale(false);
      setNotice('saved');
      onGlobalGeneralSaved(updated);
    } catch (reason) {
      if (reason instanceof ApiClientError && reason.status === 412) {
        setStale(true);
        setError(__('Security settings changed in another tab. Your draft is preserved. Reload to see the latest version.'));
      } else {
        setError(messageFor(reason));
      }
      onApiErrorRef.current?.(reason);
    } finally {
      setSaving(false);
    }
  }, [saved, policyDraft, csrfToken, saving, stale, policyDirty, onGlobalGeneralSaved, __, messageFor]);

  function handleSave(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    void submitSave();
  }

  async function handleDiscard() {
    if (!saved || !policyDirty || saving) return;
    if (!(await confirmActionMessage(__('Discard unsaved security policy changes?')))) return;
    setPolicyDraft(toPolicyDraft(saved));
    setStale(false);
    setError(null);
    setNotice(null);
  }

  useAdminSaveShortcut(
    Boolean(active && policyDirty && !saving && !stale && csrfToken && saved),
    () => { void submitSave(); },
  );

  return (
    <div className="max-w-3xl space-y-6" data-testid="general-security-settings">
      <div>
        <h3 className="text-base font-semibold text-zinc-950">{__('Site-wide security policies')}</h3>
        <p className="mt-1 text-sm text-zinc-600">
          {__('Security policies apply globally to the whole website across every language.')}
        </p>
      </div>
      {loading && <p role="status" className="text-sm text-zinc-500">{__('Loading security settings…')}</p>}
      {stale && error && (
        <AdminAlert tone="warning" className="space-y-2">
          <p>{error}</p>
          <div className="flex flex-wrap gap-2">
            <AdminButton size="sm" variant="secondary" disabled={saving || loading} onClick={() => void load(undefined, { preserveDraft: true })}>
              {__('Refresh version (keep draft)')}
            </AdminButton>
            <AdminButton size="sm" variant="secondary" disabled={saving || loading} onClick={() => void load(undefined, { preserveDraft: false })}>
              {__('Discard & reload')}
            </AdminButton>
          </div>
        </AdminAlert>
      )}
      {!stale && error && <AdminAlert tone="error">{error}</AdminAlert>}
      {notice && <AdminAlert tone="success">{__('Website settings saved.')}</AdminAlert>}
      {!loading && (!saved || !policyDraft) && (
        <AdminButton
          variant="primary"
          onClick={async () => {
            if ((!policyDirty && !authPolicyDirty) || await confirmActionMessage(__('Discard unsaved changes and reload?'))) {
              setAuthResetSignal((v) => v + 1);
              await load();
            }
          }}
        >
          {_x('Retry', 'general.retry')}
        </AdminButton>
      )}
      {!loading && saved && policyDraft && (
        <form className="space-y-4" onSubmit={handleSave}>
          <GeneralSecurityPolicyFields
            draft={{ site_title: saved.site_title, tagline: saved.tagline, timezone: saved.timezone, ...policyDraft }}
            saving={saving}
            recoverySafeMode={Boolean(saved.recovery_safe_mode)}
            onChange={(patch) => setPolicyDraft((prev) => (prev ? { ...prev, ...patch } : prev))}
          />
          <div className="flex flex-wrap items-center gap-2.5 pt-1">
            <AdminButton variant="primary" type="submit" loading={saving} disabled={!policyDirty || !csrfToken || stale}>
              {saving ? __('Saving…') : __('Save settings')}
            </AdminButton>
            <AdminButton variant="secondary" disabled={!policyDirty || saving} data-testid="security-discard-btn" onClick={() => { void handleDiscard(); }}>
              {__('Discard changes')}
            </AdminButton>
            <AdminButton
              variant="secondary"
              disabled={saving}
              onClick={async () => {
                if (!policyDirty || await confirmActionMessage(__('Discard unsaved security policy changes and reload?'))) {
                  await load();
                }
              }}
            >
              {__('Reload from server')}
            </AdminButton>
            {policyDirty && <span className="text-xs font-medium text-amber-800" role="status">{__('Unsaved changes')}</span>}
          </div>
        </form>
      )}
      <div className="border-t border-zinc-200 pt-5">
        <AuthSecurityPolicyCard
          csrfToken={csrfToken}
          onApiError={onApiError}
          onDirtyChange={setAuthPolicyDirty}
          resetSignal={authResetSignal}
        />
      </div>
    </div>
  );
}
