import React, { useCallback, useEffect, useRef, useState } from 'react';
import { editorDraftStore as store } from '../editor/EditorDraftStore.ts';
import { ApiClientError } from '../../api/client.ts';
import { getThemeOptions, saveThemeOptions, type ThemeOptionsSnapshot } from '../../api/themes.ts';
import { AdminAlert, AdminBadge, AdminButton, AdminSubPanel } from '../../components/AdminPrimitives.tsx';
import { useI18n } from '../../i18n/index.tsx';
import { buildOwnerOptionsSubmitPayload, OwnerOptionsForm } from '../shared/OwnerOptionsForm.tsx';

export interface ThemeOptionsFormProps {
  owner: string;
  guard: import('../../shell/useAdminDirtyNavigation.ts').ThemeGuard;
  activeThemeKey: string | null;
  csrfToken: string | null;
  reloadEpoch: number;
  onSaved?: () => void;
  onApiError: (error: unknown, fallback: string) => void;
  onLoadedState?: (hasOptions: boolean) => void;
}

export const ThemeOptionsForm: React.FC<ThemeOptionsFormProps> = ({
  owner, guard, activeThemeKey,
  csrfToken,
  reloadEpoch,
  onSaved,
  onApiError,
  onLoadedState,
}) => {
  const { __ } = useI18n();
  const [snapshot, setSnapshot] = useState<ThemeOptionsSnapshot | null>(null);
  const [draft, setDraft] = useState<Record<string, unknown>>({});
  const [saving, setSaving] = useState(false);
  const [notice, setNotice] = useState('');
  const [error, setError] = useState('');
  const [staleConflict, setStaleConflict] = useState(false);
  const seqRef = useRef(0);
  const mounted = useRef(true);
  const onErrorRef = useRef(onApiError);
  onErrorRef.current = onApiError;
  const onLoadedRef = useRef(onLoadedState);
  onLoadedRef.current = onLoadedState;

  const key = JSON.stringify([owner, activeThemeKey, 'options']);
  const epoch = store.getSessionEpoch();
  const dirty = snapshot && JSON.stringify(snapshot.values) !== JSON.stringify(draft);
  React.useLayoutEffect(() => {
    if (dirty) return guard.register('themeOptions', () => store.clearThemeDraft(key));
  }, [dirty, guard, key]);

  function updateDraft(next: Record<string, unknown>) {
    if (!snapshot) return;
    if (JSON.stringify(next) === JSON.stringify(snapshot.values)) store.clearThemeDraft(key);
    else store.retainThemeDraft(key, {
      original: JSON.stringify(snapshot.fields), etag: String(snapshot.version), draft: JSON.stringify(next),
    }, epoch);
    setDraft(next);
  }

  const loadOptions = useCallback(async () => {
    const reqSeq = ++seqRef.current;
    if (!activeThemeKey) {
      setSnapshot(null);
      setDraft({});
      setError('');
      setNotice('');
      setStaleConflict(false);
      onLoadedRef.current?.(false);
      return;
    }
    setError('');
    setNotice('');
    setStaleConflict(false);
    try {
      const res = await getThemeOptions(activeThemeKey);
      if (!mounted.current || reqSeq !== seqRef.current) return;
      if (epoch !== store.getSessionEpoch() || res.theme_id !== activeThemeKey) return;
      const saved = store.restoreThemeDraft(key, epoch);
      const compatible = saved?.original === JSON.stringify(res.fields);
      if (saved && !compatible) store.clearThemeDraft(key);
      setSnapshot(res);
      setDraft(compatible && saved ? JSON.parse(saved.draft) : { ...res.values });
      if (saved && compatible && saved.etag !== String(res.version)) {
        setStaleConflict(true);
        setError(__('Theme options changed in another tab (412). Your unsaved changes are retained. Reload to review the latest values before retrying.'));
      }
      onLoadedRef.current?.(res.fields.length > 0);
    } catch (cause) {
      if (!mounted.current || reqSeq !== seqRef.current) return;
      if (cause instanceof ApiClientError && cause.status === 404) {
        setSnapshot(null);
        setDraft({});
        onLoadedRef.current?.(false);
        return;
      }
      setSnapshot(null);
      setError(cause instanceof Error ? cause.message : __('Could not load theme options.'));
      onErrorRef.current(cause, __('Could not load theme options.'));
      onLoadedRef.current?.(true);
    }
  }, [activeThemeKey, key, epoch]);

  useEffect(() => {
    mounted.current = true;
    void loadOptions();
    return () => {
      mounted.current = false;
    };
  }, [loadOptions, reloadEpoch]);

  const handleSave = async () => {
    if (!activeThemeKey || !snapshot || !csrfToken || saving || staleConflict) return;
    setSaving(true);
    setNotice('');
    setError('');
    setStaleConflict(false);
    try {
      const payload = buildOwnerOptionsSubmitPayload(snapshot.fields, draft);
      const saved = await saveThemeOptions(activeThemeKey, payload, snapshot.version, csrfToken);
      if (!mounted.current) return;
      if (epoch !== store.getSessionEpoch()) return;
      store.clearThemeDraft(key);
      setSnapshot(saved);
      setDraft({ ...saved.values });
      setNotice(__('Theme options saved.'));
      onSaved?.();
    } catch (cause) {
      if (!mounted.current) return;
      const stale = cause instanceof ApiClientError && cause.status === 412;
      setStaleConflict(stale);
      setError(
        stale
          ? __('Theme options changed in another tab (412). Your unsaved changes are retained. Reload to review the latest values before retrying.')
          : cause instanceof Error
            ? cause.message
            : __('Could not save theme options.'),
      );
      onErrorRef.current(cause, __('Could not save theme options.'));
    } finally {
      if (mounted.current) setSaving(false);
    }
  };

  if (!snapshot && error) {
    return <AdminAlert tone="error">{error}</AdminAlert>;
  }
  if (!snapshot || snapshot.fields.length === 0) {
    return null;
  }

  return (
    <AdminSubPanel as="section" divider={false} className="space-y-4" aria-label={__('Theme options')} data-testid="theme-options-section">
      <div className="flex flex-wrap items-start justify-between gap-2 border-b border-zinc-200/80 pb-3">
        <div>
          <div className="flex flex-wrap items-center gap-2">
            <h3 className="text-base font-semibold text-zinc-950">{__('Theme options')}</h3>
            <AdminBadge tone="neutral">{snapshot.theme_id}</AdminBadge>
          </div>
          <p className="mt-0.5 text-xs text-zinc-600">
            {__('Configure declared theme options for the active theme.')}
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          {staleConflict && (
            <AdminButton variant="secondary" size="sm" disabled={saving} onClick={() => { store.clearThemeDraft(key); void loadOptions(); }}>
              {__('Reload latest')}
            </AdminButton>
          )}
          <a
            href="#/studio/options/theme"
            data-testid="theme-options-studio-link"
            className="inline-flex h-8 items-center rounded-md border border-zinc-300 bg-white px-2.5 text-xs font-medium text-zinc-800 no-underline transition-colors hover:border-zinc-400 hover:bg-zinc-50 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent"
          >
            {__('Customize in Visual Studio')}
          </a>
        </div>
      </div>

      <OwnerOptionsForm
        ownerKind="theme"
        ownerId={snapshot.theme_id}
        title=""
        fields={snapshot.fields}
        values={draft}
        savedValues={snapshot.values}
        version={snapshot.version}
        csrfToken={csrfToken}
        saving={saving}
        notice={notice}
        error={error}
        embedded
        hideVersionBadge
        testId="theme-options-form"
        onChange={(next) => {
          updateDraft(next);
          setNotice('');
          setError('');
        }}
        onDiscard={() => {
          updateDraft({ ...snapshot.values });
          setNotice('');
          setError('');
          setStaleConflict(false);
        }}
        onSubmit={() => void handleSave()}
        onApiError={onApiError}
      />
    </AdminSubPanel>
  );
};
