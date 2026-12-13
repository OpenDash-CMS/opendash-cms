import { useCallback, useEffect, useRef, useState, type FormEvent } from 'react';
import { ApiClientError } from '../../api/client.ts';
import { publishSiteContextSnapshot } from '../../api/dashboard.ts';
import { EMPTY_ADMIN_LOCALE_STATE, type AdminLocaleState } from '../../api/locales.ts';
import {
  getGeneralSettings,
  getTimezoneCatalog,
  saveGeneralSettings,
  type GeneralSettings,
  type GeneralSettingsDraft,
  type TimezoneCatalog,
} from '../../api/settings.ts';
import { useAdminConfirm } from '../../components/AdminConfirmProvider.tsx';
import {
  ADMIN_CONTROL_CLASS,
  ADMIN_RELATED_LINK_CLASS,
  AdminAlert,
  AdminButton,
  AdminPageHeader,
  AdminTabPanel,
  AdminTabs,
} from '../../components/AdminPrimitives.tsx';
import { LocaleTabs } from '../../components/LocaleTabs.tsx';
import { useAdminSaveShortcut } from '../../components/useAdminSaveShortcut.ts';
import { __, _x, useI18n } from '../../i18n/index.tsx';
import { GeneralDateTimeFields } from './GeneralDateTimeFields.tsx';
import { GeneralSecurityTab } from './GeneralSecurityTab.tsx';
import { PublicSiteSettingsSection } from './PublicSiteSettingsSection.tsx';

type GeneralTabId = 'general' | 'public' | 'security';

const TEXTAREA_CLASS =
  'w-full max-w-3xl rounded-md border border-zinc-300 bg-white px-3 py-2 text-sm text-zinc-900 ' +
  'focus:border-od-accent focus:outline-none disabled:opacity-50';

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
  };
}

function resolveTabId(tab?: string): GeneralTabId {
  if (tab === 'public' || tab === 'security') return tab;
  return 'general';
}

export function GeneralSettingsPanel({
  initialTab,
  csrfToken,
  onApiError,
  onDirtyChange,
  onNavigateHash,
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
  const [activeTab, setActiveTab] = useState<GeneralTabId>(() => resolveTabId(initialTab));
  const [publicDirty, setPublicDirty] = useState(false);
  const [securityDirty, setSecurityDirty] = useState(false);
  const [globalSyncSnapshot, setGlobalSyncSnapshot] = useState<GeneralSettings | null>(null);

  useEffect(() => {
    setActiveTab(resolveTabId(initialTab));
  }, [initialTab]);

  const handleTabSelect = (nextTab: GeneralTabId) => {
    setActiveTab(nextTab);
    onNavigateHash?.(nextTab === 'general' ? '#/settings/general' : `#/settings/general?tab=${nextTab}`);
  };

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
    draft.time_format !== saved.time_format
  ));
  useEffect(() => {
    onDirtyChange?.(dirty || publicDirty || securityDirty);
  }, [dirty, publicDirty, securityDirty, onDirtyChange]);
  useEffect(() => () => { onDirtyChange?.(false); }, [onDirtyChange]);

  const handleGlobalGeneralSaved = useCallback((updated: GeneralSettings) => {
    if (isSecondaryLocale || stale) return;
    setSaved(updated);
    if (!dirty) setDraft(toGeneralDraft(updated));
  }, [isSecondaryLocale, stale, dirty]);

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
      if (!isSecondaryLocale) {
        publishSiteContextSnapshot({
          site_title: updated.site_title,
          timezone: updated.timezone,
          date_format: updated.date_format,
          time_format: updated.time_format,
        });
        setGlobalSyncSnapshot(updated);
      }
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
        <a href="#/studio/identity" className={ADMIN_RELATED_LINK_CLASS}>{__('Site identity in Studio')}</a>
        <a href="#/settings/reading" className={ADMIN_RELATED_LINK_CLASS}>{__('Homepage & reading')}</a>
        <a href="#/settings/seo" className={ADMIN_RELATED_LINK_CLASS}>{__('Homepage SEO')}</a>
      </nav>
      <AdminTabs
        tabs={[
          { id: 'general', label: __('General settings'), dirty: dirty || stale },
          { id: 'public', label: __('Public & indexing'), dirty: publicDirty },
          { id: 'security', label: __('Security'), dirty: securityDirty },
        ]}
        activeId={activeTab}
        onChange={handleTabSelect}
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
              if (!dirty || await confirmActionMessage(__('Discard unsaved changes and reload?'))) {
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
                  if (!dirty || await confirmActionMessage(__('Discard unsaved changes and reload?'))) {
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
      <AdminTabPanel
        active={activeTab === 'security'}
        id="general-settings-panel-security"
        labelledBy="general-settings-tab-security"
        className="space-y-6"
      >
        <GeneralSecurityTab
          csrfToken={csrfToken}
          active={activeTab === 'security'}
          globalSyncSnapshot={globalSyncSnapshot}
          onGlobalGeneralSaved={handleGlobalGeneralSaved}
          onDirtyChange={setSecurityDirty}
          onApiError={onApiError}
        />
      </AdminTabPanel>
    </section>
  );
}
