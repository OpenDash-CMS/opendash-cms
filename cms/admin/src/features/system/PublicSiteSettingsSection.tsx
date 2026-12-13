import { useCallback, useEffect, useRef, useState, type FormEvent } from 'react';
import { ApiClientError } from '../../api/client.ts';
import { EMPTY_ADMIN_LOCALE_STATE, type AdminLocaleState } from '../../api/locales.ts';
import {
  getPublicSiteSettings,
  savePublicSiteSettings,
  type PublicSiteSettings,
  type PublicSiteSettingsDraft,
} from '../../api/settings.ts';
import { useAdminConfirm } from '../../components/AdminConfirmProvider.tsx';
import {
  ADMIN_CHECKBOX_CLASS,
  ADMIN_CONTROL_CLASS,
  AdminAlert,
  AdminButton,
} from '../../components/AdminPrimitives.tsx';
import { useAdminSaveShortcut } from '../../components/useAdminSaveShortcut.ts';
import { __, useI18n } from '../../i18n/index.tsx';
import { HomeIndexingWarning } from '../seo/HomeIndexingWarning.tsx';

interface PublicSiteSettingsSectionProps {
  csrfToken: string | null;
  onApiError?: (error: unknown) => void;
  localeState?: AdminLocaleState;
  onLocalesChanged?: () => void | Promise<void>;
  onDirtyChange?: (dirty: boolean) => void;
  active?: boolean;
}

function messageFor(error: unknown): string {
  return error instanceof Error ? error.message : __('An error occurred connecting to the server.');
}

export function PublicSiteSettingsSection({
  csrfToken,
  onApiError,
  localeState = EMPTY_ADMIN_LOCALE_STATE,
  onLocalesChanged,
  onDirtyChange,
  active = false,
}: PublicSiteSettingsSectionProps) {
  const confirmActionMessage = useAdminConfirm();
  const { __, refreshBootstrap } = useI18n();
  const contentLanguageLocked = localeState.multilingualEnabled || localeState.hasStoredSecondaryLocales;
  const onApiErrorRef = useRef(onApiError);
  onApiErrorRef.current = onApiError;
  const onDirtyChangeRef = useRef(onDirtyChange);
  onDirtyChangeRef.current = onDirtyChange;
  const [saved, setSaved] = useState<PublicSiteSettings | null>(null);
  const [draft, setDraft] = useState<PublicSiteSettingsDraft | null>(null);
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [stale, setStale] = useState(false);

  const load = useCallback(async (signal?: AbortSignal) => {
    setLoading(true); setError(null); setNotice(null);
    try {
      const settings = await getPublicSiteSettings(signal);
      if (signal?.aborted) return;
      setSaved(settings);
      setDraft({ public_origin: settings.public_origin, content_language: settings.content_language, indexing_enabled: settings.indexing_enabled });
      setStale(false);
    } catch (reason) {
      if (!signal?.aborted) { setError(messageFor(reason)); onApiErrorRef.current?.(reason); }
    } finally {
      if (!signal?.aborted) setLoading(false);
    }
  }, []);

  useEffect(() => {
    const controller = new AbortController();
    void load(controller.signal);
    return () => controller.abort();
  }, [load]);

  const normalizedDraftOrigin = draft?.public_origin?.trim() ? draft.public_origin.trim() : null;
  const dirty = Boolean(saved && draft && (
    normalizedDraftOrigin !== saved.public_origin ||
    draft.content_language !== saved.content_language ||
    draft.indexing_enabled !== saved.indexing_enabled
  ));

  useEffect(() => { onDirtyChangeRef.current?.(dirty || stale); }, [dirty, stale]);

  const submitPublicSave = useCallback(async () => {
    if (!saved || !draft || !csrfToken || saving || stale || !dirty) return;
    setSaving(true); setError(null); setNotice(null);
    const payload: PublicSiteSettingsDraft = {
      public_origin: draft.public_origin === null || draft.public_origin === '' ? null : draft.public_origin,
      content_language: draft.content_language,
      indexing_enabled: draft.indexing_enabled,
    };
    try {
      const updated = await savePublicSiteSettings(payload, saved.version, csrfToken);
      setSaved(updated);
      setDraft({ public_origin: updated.public_origin, content_language: updated.content_language, indexing_enabled: updated.indexing_enabled });
      setStale(false);
      setNotice('saved');
      if (!contentLanguageLocked) { await onLocalesChanged?.(); await refreshBootstrap(); }
    } catch (reason) {
      if (reason instanceof ApiClientError && reason.status === 412) {
        setStale(true);
        setError(__('Public settings changed in another tab. Your draft is preserved. Reload to see the latest version.'));
      } else {
        setError(messageFor(reason));
      }
      onApiErrorRef.current?.(reason);
    } finally {
      setSaving(false);
    }
  }, [saved, draft, csrfToken, saving, stale, dirty, contentLanguageLocked, onLocalesChanged, refreshBootstrap, __]);

  function handleSave(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    void submitPublicSave();
  }

  async function handleDiscardPublic() {
    if (!saved || !dirty || saving) return;
    if (!(await confirmActionMessage(__('Discard unsaved public settings changes?')))) return;
    setDraft({ public_origin: saved.public_origin, content_language: saved.content_language, indexing_enabled: saved.indexing_enabled });
    setStale(false);
    setError(null);
    setNotice(null);
  }

  useAdminSaveShortcut(
    Boolean(active && dirty && !saving && !stale && csrfToken && saved),
    () => { void submitPublicSave(); },
  );

  return (
    <div className="max-w-3xl space-y-5" data-testid="public-settings">
      <div>
        <h3 className="text-base font-semibold text-zinc-950">{__('Public settings & indexing')}</h3>
        <p className="mt-1 text-sm text-zinc-600">{__('Configure the public origin, HTML language tag and search indexing permission.')}</p>
      </div>
      {loading && <p role="status" className="text-sm text-zinc-500">{__('Loading public settings…')}</p>}
      {error && <AdminAlert tone="error">{error}</AdminAlert>}
      {notice && <AdminAlert tone="success">{__('Public settings saved.')}</AdminAlert>}
      {!loading && (!draft || !saved) && (
        <AdminButton variant="primary" onClick={async () => { if (!dirty || await confirmActionMessage(__('Discard unsaved changes and reload?'))) await load(); }}>
          {__('Retry loading public settings')}
        </AdminButton>
      )}
      {!loading && draft && saved && (
        <form className="space-y-4" onSubmit={handleSave}>
          {!saved.public_origin && (
            <AdminAlert tone="warning" data-testid="missing-origin-prompt">
              {__('Public origin is not configured. Public pages still work but omit absolute canonical/OG URLs and sitemap.xml until a domain is configured.')}
            </AdminAlert>
          )}
          <div>
            <label htmlFor="od-public-origin" className="mb-1 block text-sm font-medium text-zinc-800">{__('Public origin')}</label>
            <input
              id="od-public-origin" name="public_origin" type="text" placeholder="https://example.com" disabled={saving}
              className={ADMIN_CONTROL_CLASS}
              value={draft.public_origin ?? ''}
              onChange={(event) => setDraft({ ...draft, public_origin: event.target.value === '' ? null : event.target.value })}
              aria-describedby="od-public-origin-help"
            />
            <p id="od-public-origin-help" className="mt-1 text-xs text-zinc-500">{__('Enter only scheme + host (+ optional port), e.g. https://example.com. Leave blank to clear.')}</p>
          </div>
          <div>
            <label htmlFor="od-content-language" className="mb-1 block text-sm font-medium text-zinc-800">{__('Content Language (HTML lang)')}</label>
            <input
              id="od-content-language" name="content_language" type="text" required maxLength={35}
              className={ADMIN_CONTROL_CLASS}
              disabled={contentLanguageLocked || saving}
              value={draft.content_language}
              onChange={(event) => setDraft({ ...draft, content_language: event.target.value })}
              aria-describedby="od-content-language-help"
            />
            <p id="od-content-language-help" className="mt-1 text-xs text-zinc-500">
              {contentLanguageLocked
                ? __('Multilingual support is enabled or secondary languages are stored. Manage the default language in Settings → Multilingual.')
                : __('ASCII BCP47 code (e.g. vi, en, en-US), up to 35 bytes. Does not change the Admin language.')}
            </p>
          </div>
          <HomeIndexingWarning indexingEnabled={draft.indexing_enabled} onApiError={onApiError} />
          <div className="flex items-start gap-2.5">
            <input
              id="od-indexing-enabled" name="indexing_enabled" type="checkbox" disabled={saving}
              className={`${ADMIN_CHECKBOX_CLASS} mt-0.5`}
              checked={draft.indexing_enabled}
              onChange={(event) => setDraft({ ...draft, indexing_enabled: event.target.checked })}
            />
            <div>
              <label htmlFor="od-indexing-enabled" className="text-sm font-medium text-zinc-800">{__('Allow search engines to index the website')}</label>
              <p className="text-xs text-zinc-500">{__('When disabled, public pages have noindex and robots.txt returns Disallow: /. This is not access control.')}</p>
            </div>
          </div>
          <div className="flex flex-wrap items-center gap-2.5 pt-1">
            <AdminButton variant="primary" type="submit" loading={saving} disabled={!dirty || !csrfToken || stale}>
              {saving ? __('Saving…') : __('Save public settings')}
            </AdminButton>
            <AdminButton variant="secondary" disabled={!dirty || saving} data-testid="public-discard-btn" onClick={() => { void handleDiscardPublic(); }}>
              {__('Discard changes')}
            </AdminButton>
            <AdminButton variant="secondary" disabled={saving} onClick={async () => { if (!dirty || await confirmActionMessage(__('Discard unsaved changes and reload?'))) await load(); }}>
              {__('Reload public settings')}
            </AdminButton>
            {dirty && <span className="text-xs font-medium text-amber-800" role="status">{__('Unsaved changes')}</span>}
          </div>
        </form>
      )}
    </div>
  );
}
