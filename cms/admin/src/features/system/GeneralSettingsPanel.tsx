import { useCallback, useEffect, useRef, useState, type FormEvent } from 'react';
import { ApiClientError } from '../../api/client.ts';
import { EMPTY_ADMIN_LOCALE_STATE, type AdminLocaleState } from '../../api/locales.ts';
import {
  getGeneralSettings,
  getPublicSiteSettings,
  getTimezoneCatalog,
  saveGeneralSettings,
  savePublicSiteSettings,
  type GeneralSettings,
  type GeneralSettingsDraft,
  type PublicSiteSettings,
  type PublicSiteSettingsDraft,
  type TimezoneCatalog,
} from '../../api/settings.ts';
import { useAdminConfirm } from '../../components/AdminConfirmProvider.tsx';
import {
  ADMIN_CHECKBOX_CLASS,
  ADMIN_CONTROL_CLASS,
  AdminAlert,
  AdminButton,
  AdminPageHeader,
  AdminTabPanel,
  AdminTabs,
} from '../../components/AdminPrimitives.tsx';
import { LocaleTabs } from '../../components/LocaleTabs.tsx';
import { useAdminSaveShortcut } from '../../components/useAdminSaveShortcut.ts';
import { __, _x, useI18n } from '../../i18n/index.tsx';
import { HomeIndexingWarning } from '../seo/HomeIndexingWarning.tsx';
import { AuthSecurityPolicyCard } from '../users/AuthSecurityPolicyCard.tsx';
import { GeneralDateTimeFields } from './GeneralDateTimeFields.tsx';
import { GeneralSecurityPolicyFields } from './GeneralSecurityPolicyFields.tsx';

type GeneralTabId = 'general' | 'public';

const TEXTAREA_CLASS =
  'w-full max-w-3xl rounded-md border border-zinc-300 bg-white px-3 py-2 text-sm text-zinc-900 ' +
  'focus:border-od-accent focus:outline-none disabled:opacity-50';
const RELATED_LINK_CLASS =
  'inline-flex items-center rounded-md border border-zinc-200 bg-zinc-50 px-2.5 py-1 text-xs font-medium text-zinc-700 no-underline ' +
  'transition-colors hover:border-zinc-300 hover:bg-zinc-100 hover:text-zinc-950 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent';

interface Props {
  initialTab?: string;
  csrfToken: string | null;
  onApiError?: (error: unknown) => void;
  onDirtyChange?: (dirty: boolean) => void;
  onNavigateHash?: (hash: string) => void;
  localeState?: AdminLocaleState;
  onLocalesChanged?: () => void | Promise<void>;
}

function messageFor(error: unknown): string {
  return error instanceof Error ? error.message : __('An error occurred connecting to the server.');
}

function toGeneralDraft(settings: GeneralSettings): GeneralSettingsDraft {
  return {
    site_title: settings.site_title,
    tagline: settings.tagline,
    timezone: settings.timezone,
    cms_locale: settings.cms_locale,
    date_format: settings.date_format,
    time_format: settings.time_format,
    public_csp_mode: settings.public_csp_mode ?? 'off',
    unfiltered_html_policy: settings.unfiltered_html_policy ?? 'admin_and_editor',
  };
}

export function GeneralSettingsPanel({
  csrfToken,
  onApiError,
  onDirtyChange,
  localeState = EMPTY_ADMIN_LOCALE_STATE,
  onLocalesChanged,
}: Props) {
  const confirmActionMessage = useAdminConfirm();
  const { __, _x, bootstrap, refreshBootstrap, uiLocale } = useI18n();
  const onApiErrorRef = useRef(onApiError);
  onApiErrorRef.current = onApiError;
  const defaultLocaleCode = localeState.defaultLocale?.code ?? '';
  const [activeLocale, setActiveLocale] = useState<string>(defaultLocaleCode);
  useEffect(() => {
    if (!localeState.hasMultipleLocales) {
      setActiveLocale(defaultLocaleCode);
      return;
    }
    if (!activeLocale || !localeState.allLocales.some((l) => l.code === activeLocale)) {
      setActiveLocale(defaultLocaleCode);
    }
  }, [localeState, activeLocale, defaultLocaleCode]);

  const effectiveLocale =
    localeState.hasMultipleLocales && activeLocale ? activeLocale : undefined;
  const isSecondaryLocale = Boolean(
    localeState.hasMultipleLocales &&
      effectiveLocale &&
      defaultLocaleCode &&
      effectiveLocale !== defaultLocaleCode,
  );

  const [saved, setSaved] = useState<GeneralSettings | null>(null);
  const [draft, setDraft] = useState<GeneralSettingsDraft | null>(null);
  const [catalog, setCatalog] = useState<TimezoneCatalog | null>(null);
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [stale, setStale] = useState(false);
  const [activeTab, setActiveTab] = useState<GeneralTabId>('general');
  const [publicDirty, setPublicDirty] = useState(false);
  const [authPolicyDirty, setAuthPolicyDirty] = useState(false);
  const [authResetSignal, setAuthResetSignal] = useState(0);

  const load = useCallback(async (signal?: AbortSignal) => {
    setLoading(true);
    setError(null);
    setNotice(null);
    try {
      const [settings, timezones] = await Promise.all([
        getGeneralSettings(signal, effectiveLocale),
        getTimezoneCatalog(signal),
      ]);
      if (signal?.aborted) return;
      setSaved(settings);
      setDraft(toGeneralDraft(settings));
      setCatalog(timezones);
      setStale(false);
    } catch (reason) {
      if (!signal?.aborted) {
        setError(messageFor(reason));
        onApiErrorRef.current?.(reason);
      }
    } finally {
      if (!signal?.aborted) setLoading(false);
    }
  }, [effectiveLocale]);

  useEffect(() => {
    const controller = new AbortController();
    void load(controller.signal);
    return () => controller.abort();
  }, [load]);

  const dirty = Boolean(saved && draft && (
    draft.site_title !== saved.site_title ||
    draft.tagline !== saved.tagline ||
    draft.timezone !== saved.timezone ||
    draft.cms_locale !== saved.cms_locale ||
    draft.date_format !== saved.date_format ||
    draft.time_format !== saved.time_format ||
    draft.public_csp_mode !== (saved.public_csp_mode ?? 'off') ||
    draft.unfiltered_html_policy !== (saved.unfiltered_html_policy ?? 'admin_and_editor')
  ));
  useEffect(() => {
    onDirtyChange?.(dirty || publicDirty || authPolicyDirty);
  }, [dirty, publicDirty, authPolicyDirty, onDirtyChange]);
  useEffect(() => () => { onDirtyChange?.(false); }, [onDirtyChange]);

  const submitGeneralSave = useCallback(async () => {
    if (!saved || !draft || !csrfToken || saving || stale || !dirty) return;
    setSaving(true);
    setError(null);
    setNotice(null);
    try {
      const updated = await saveGeneralSettings(
        isSecondaryLocale ? { site_title: draft.site_title, tagline: draft.tagline, timezone: draft.timezone } : draft,
        saved.version,
        csrfToken,
        effectiveLocale,
      );
      setSaved(updated);
      setDraft(toGeneralDraft(updated));
      setStale(false);
      await refreshBootstrap();
      setNotice('saved');
    } catch (reason) {
      if (reason instanceof ApiClientError && reason.status === 412) {
        setStale(true);
        setError(__('Settings changed in another tab. Your draft is preserved. Reload to see the latest version.'));
      } else {
        setError(messageFor(reason));
      }
      onApiError?.(reason);
    } finally {
      setSaving(false);
    }
  }, [saved, draft, csrfToken, saving, stale, dirty, isSecondaryLocale, effectiveLocale, refreshBootstrap, __, onApiError]);

  function handleSave(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    void submitGeneralSave();
  }

  async function handleDiscardGeneral() {
    if (!saved || !dirty || saving) return;
    if (!(await confirmActionMessage(__('Discard unsaved general settings changes?')))) return;
    setDraft(toGeneralDraft(saved));
    setStale(false);
    setError(null);
    setNotice(null);
  }

  useAdminSaveShortcut(
    Boolean(activeTab === 'general' && dirty && !saving && !stale && csrfToken && saved),
    () => { void submitGeneralSave(); },
  );

  return (
    <section className="min-w-0 space-y-6" aria-labelledby="general-settings-heading" data-testid="general-settings">
      <AdminPageHeader
        eyebrow={__('Settings')}
        title={<span id="general-settings-heading">{__('General settings')}</span>}
        description={__('The website title and tagline appear on supported public content pages. The time zone only changes how times are displayed.')}
      />
      <nav className="flex flex-wrap gap-2" aria-label={__('Related settings')}>
        <a href="#/studio/identity" className={RELATED_LINK_CLASS}>{__('Site identity in Studio')}</a>
        <a href="#/settings/reading" className={RELATED_LINK_CLASS}>{__('Homepage and posts page')}</a>
        <a href="#/settings/seo" className={RELATED_LINK_CLASS}>{__('Homepage SEO')}</a>
      </nav>
      <AdminTabs
        tabs={[
          { id: 'general', label: __('General settings'), dirty: dirty || stale || authPolicyDirty },
          { id: 'public', label: __('Public & indexing'), dirty: publicDirty },
        ]}
        activeId={activeTab}
        onChange={setActiveTab}
        ariaLabel={__('General settings sections')}
        testId="general-settings-tabs"
        idPrefix="general-settings"
        wrap
      />
      <AdminTabPanel
        active={activeTab === 'general'}
        id="general-settings-panel-general"
        labelledBy="general-settings-tab-general"
        className="space-y-6"
      >
        <LocaleTabs
          localeState={localeState}
          activeLocale={effectiveLocale ?? defaultLocaleCode}
          dirtyByLocale={effectiveLocale && (dirty || stale) ? { [effectiveLocale]: true } : undefined}
          onSelectLocale={async (code) => {
            if (saving || code === (effectiveLocale ?? defaultLocaleCode)) return;
            if (dirty && !(await confirmActionMessage(__('Switch language and discard unsaved changes in this tab?')))) return;
            setActiveLocale(code);
          }}
          testId="general-locale-tabs"
        />
        {loading && <p role="status" className="text-sm text-zinc-500">{__('Loading settings and time zones…')}</p>}
        {error && <AdminAlert tone="error" className="max-w-3xl">{error}</AdminAlert>}
        {notice && <AdminAlert tone="success" className="max-w-3xl">{__('Website settings saved.')}</AdminAlert>}
        {stale && (
          <p className="max-w-3xl text-sm text-zinc-700">
            {__('To continue with the latest version, select Reload after copying any unsaved content if necessary.')}
          </p>
        )}
        {!loading && (!draft || !saved || !catalog) && (
          <AdminButton
            variant="primary"
            onClick={async () => {
              if ((!dirty && !authPolicyDirty) || await confirmActionMessage(__('Discard unsaved changes and reload?'))) {
                setAuthResetSignal((v) => v + 1);
                await load();
              }
            }}
          >
            {_x('Retry', 'general.retry')}
          </AdminButton>
        )}
        {!loading && draft && saved && catalog && (
          <form className="max-w-3xl space-y-4" onSubmit={handleSave}>
            <div>
              <label htmlFor="od-site-title" className="mb-1 block text-sm font-medium text-zinc-800">{__('Website title')}</label>
              <input
                id="od-site-title" name="site_title" autoComplete="organization" required disabled={saving}
                className={ADMIN_CONTROL_CLASS}
                value={draft.site_title}
                onChange={(event) => setDraft({ ...draft, site_title: event.target.value })}
                aria-describedby="od-site-title-help"
              />
              <p id="od-site-title-help" className="mt-1 text-xs text-zinc-500">{__('1–120 Unicode characters, no control characters.')}</p>
            </div>
            <div>
              <label htmlFor="od-tagline" className="mb-1 block text-sm font-medium text-zinc-800">{__('Tagline')}</label>
              <textarea
                id="od-tagline" name="tagline" rows={3} disabled={saving}
                className={TEXTAREA_CLASS}
                value={draft.tagline}
                onChange={(event) => setDraft({ ...draft, tagline: event.target.value })}
                aria-describedby="od-tagline-help"
              />
              <p id="od-tagline-help" className="mt-1 text-xs text-zinc-500">{__('Short description, up to 240 Unicode characters.')}</p>
            </div>
            <GeneralDateTimeFields
              draft={draft}
              catalog={catalog}
              isSecondaryLocale={isSecondaryLocale}
              saving={saving}
              uiLocale={uiLocale}
              onChange={(patch) => setDraft({ ...draft, ...patch })}
            />
            <div>
              <label htmlFor="od-cms-locale" className="mb-1 block text-sm font-medium text-zinc-800">{__('CMS Language')}</label>
              <select
                id="od-cms-locale"
                data-testid="cms-locale-select"
                className={ADMIN_CONTROL_CLASS}
                value={draft.cms_locale}
                disabled={isSecondaryLocale || saving}
                onChange={(event) => setDraft({ ...draft, cms_locale: event.target.value })}
                aria-describedby="od-cms-locale-help"
              >
                {draft.cms_locale && !bootstrap.available_locales.some((option) => option.code === draft.cms_locale) && (
                  <option value={draft.cms_locale}>{draft.cms_locale}</option>
                )}
                {bootstrap.available_locales.map((option) => (
                  <option key={option.code} value={option.code}>{option.native_name} — {option.english_name} ({option.code})</option>
                ))}
              </select>
              <p id="od-cms-locale-help" className="mt-1 text-xs text-zinc-500">
                {isSecondaryLocale
                  ? __('CMS Language applies to the whole website and can only be edited in the default content language.')
                  : __('Changes the admin interface language, independently of the website content language.')}
              </p>
              {bootstrap.available_locales.some((option) => option.code === draft.cms_locale && !option.installed) && (
                <AdminAlert tone="warning" className="mt-2 max-w-3xl" data-testid="cms-locale-fallback">
                  {__('This translation is not installed. The CMS will use English until the translation is available.')}
                </AdminAlert>
              )}
            </div>
            <GeneralSecurityPolicyFields
              draft={draft}
              isSecondaryLocale={isSecondaryLocale}
              saving={saving}
              recoverySafeMode={Boolean(saved.recovery_safe_mode)}
              onChange={(patch) => setDraft({ ...draft, ...patch })}
            />
            <div className="flex flex-wrap items-center gap-2.5 pt-1">
              <AdminButton variant="primary" type="submit" loading={saving} disabled={!dirty || !csrfToken || stale}>
                {saving ? __('Saving…') : __('Save settings')}
              </AdminButton>
              <AdminButton variant="secondary" disabled={!dirty || saving} data-testid="general-discard-btn" onClick={() => { void handleDiscardGeneral(); }}>
                {__('Discard changes')}
              </AdminButton>
              <AdminButton
                variant="secondary"
                disabled={saving}
                onClick={async () => {
                  if ((!dirty && !authPolicyDirty) || await confirmActionMessage(__('Discard unsaved changes and reload?'))) {
                    setAuthResetSignal((v) => v + 1);
                    await load();
                  }
                }}
              >
                {__('Reload from server')}
              </AdminButton>
              {dirty && <span className="text-xs font-medium text-amber-800" role="status">{__('Unsaved changes')}</span>}
            </div>
          </form>
        )}
        <AuthSecurityPolicyCard
          csrfToken={csrfToken}
          onApiError={onApiError}
          onDirtyChange={setAuthPolicyDirty}
          resetSignal={authResetSignal}
        />
      </AdminTabPanel>
      <AdminTabPanel
        active={activeTab === 'public'}
        id="general-settings-panel-public"
        labelledBy="general-settings-tab-public"
        className="space-y-4"
      >
        <PublicSiteSettingsSection
          csrfToken={csrfToken}
          onApiError={onApiError}
          localeState={localeState}
          onLocalesChanged={onLocalesChanged}
          onDirtyChange={setPublicDirty}
          active={activeTab === 'public'}
        />
        <div>
          <a href="#/settings/multilingual" className="text-sm text-od-accent underline transition-colors hover:text-od-accent-hover focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent">
            {__('Manage content languages in Settings → Multilingual.')}
          </a>
        </div>
      </AdminTabPanel>
    </section>
  );
}

function PublicSiteSettingsSection({
  csrfToken,
  onApiError,
  localeState = EMPTY_ADMIN_LOCALE_STATE,
  onLocalesChanged,
  onDirtyChange,
  active = false,
}: Props & { onDirtyChange?: (dirty: boolean) => void; active?: boolean }) {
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
