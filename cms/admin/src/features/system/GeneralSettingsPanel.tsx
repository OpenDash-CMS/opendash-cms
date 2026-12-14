import { useCallback, useEffect, useRef, useState, type FormEvent } from 'react';
import { ApiClientError } from '../../api/client.ts';
import { publishSiteContextSnapshot } from '../../api/dashboard.ts';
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
  type TimezoneCatalog,
} from '../../api/settings.ts';
import { useAdminConfirm } from '../../components/AdminConfirmProvider.tsx';
import {
  AdminAlert,
  AdminButton,
  AdminPageHeader,
  AdminSubPanel,
  AdminTabPanel,
  AdminTabs,
} from '../../components/AdminPrimitives.tsx';
import { LocaleTabs } from '../../components/LocaleTabs.tsx';
import { useAdminSaveShortcut } from '../../components/useAdminSaveShortcut.ts';
import { __, _x, useI18n } from '../../i18n/index.tsx';
import { GeneralDateTimeFields } from './GeneralDateTimeFields.tsx';
import {
  GeneralIdentityLanguageFields,
  type PublicIdentityDraft,
} from './GeneralIdentityLanguageFields.tsx';
import { GeneralSecurityTab } from './GeneralSecurityTab.tsx';

type GeneralTabId = 'general' | 'security';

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

function toPublicDraft(settings: PublicSiteSettings): PublicIdentityDraft {
  return {
    public_origin: settings.public_origin,
    content_language: settings.content_language,
  };
}

function resolveTabId(tab?: string): GeneralTabId {
  return tab === 'security' ? 'security' : 'general';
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
  const { __, bootstrap, refreshBootstrap, uiLocale } = useI18n();
  const onApiErrorRef = useRef(onApiError);
  onApiErrorRef.current = onApiError;
  const contentLanguageLocked = localeState.multilingualEnabled || localeState.hasStoredSecondaryLocales;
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
  const [savedPublic, setSavedPublic] = useState<PublicSiteSettings | null>(null);
  const [publicDraft, setPublicDraft] = useState<PublicIdentityDraft | null>(null);
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [stale, setStale] = useState(false);
  const [activeTab, setActiveTab] = useState<GeneralTabId>(() => resolveTabId(initialTab));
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
      const [settings, timezones, pub] = await Promise.all([
        getGeneralSettings(signal, effectiveLocale),
        getTimezoneCatalog(signal),
        getPublicSiteSettings(signal),
      ]);
      if (signal?.aborted) return;
      setSaved(settings);
      setDraft(toGeneralDraft(settings));
      setCatalog(timezones);
      setSavedPublic(pub);
      setPublicDraft(toPublicDraft(pub));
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

  const generalDirty = Boolean(saved && draft && (
    draft.site_title !== saved.site_title ||
    draft.tagline !== saved.tagline ||
    draft.timezone !== saved.timezone ||
    draft.cms_locale !== saved.cms_locale ||
    draft.date_format !== saved.date_format ||
    draft.time_format !== saved.time_format
  ));
  const normalizedDraftOrigin = publicDraft?.public_origin?.trim() ? publicDraft.public_origin.trim() : null;
  const publicDirty = Boolean(!isSecondaryLocale && savedPublic && publicDraft && (
    normalizedDraftOrigin !== savedPublic.public_origin ||
    publicDraft.content_language !== savedPublic.content_language
  ));
  const dirty = generalDirty || publicDirty;

  useEffect(() => {
    onDirtyChange?.(dirty || stale || securityDirty);
  }, [dirty, stale, securityDirty, onDirtyChange]);
  useEffect(() => () => { onDirtyChange?.(false); }, [onDirtyChange]);

  const handleGlobalGeneralSaved = useCallback((updated: GeneralSettings) => {
    if (isSecondaryLocale || stale) return;
    setSaved(updated);
    if (!generalDirty) setDraft(toGeneralDraft(updated));
  }, [isSecondaryLocale, stale, generalDirty]);

  const submitGeneralSave = useCallback(async () => {
    if (!saved || !draft || !savedPublic || !publicDraft || !csrfToken || saving || stale || !dirty) return;
    setSaving(true);
    setError(null);
    setNotice(null);
    try {
      if (generalDirty) {
        const updated = await saveGeneralSettings(
          isSecondaryLocale ? { site_title: draft.site_title, tagline: draft.tagline, timezone: draft.timezone } : draft,
          saved.version,
          csrfToken,
          effectiveLocale,
        );
        setSaved(updated);
        setDraft(toGeneralDraft(updated));
        if (!isSecondaryLocale) {
          publishSiteContextSnapshot({
            site_title: updated.site_title,
            timezone: updated.timezone,
            date_format: updated.date_format,
            time_format: updated.time_format,
          });
          setGlobalSyncSnapshot(updated);
        }
      }
      if (publicDirty) {
        const updatedPublic = await savePublicSiteSettings(
          {
            public_origin: normalizedDraftOrigin,
            content_language: publicDraft.content_language,
            indexing_enabled: savedPublic.indexing_enabled,
          },
          savedPublic.version,
          csrfToken,
        );
        setSavedPublic(updatedPublic);
        setPublicDraft(toPublicDraft(updatedPublic));
        if (!contentLanguageLocked) {
          await onLocalesChanged?.();
        }
      }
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
  }, [
    saved, draft, savedPublic, publicDraft, csrfToken, saving, stale, dirty,
    generalDirty, publicDirty, normalizedDraftOrigin, isSecondaryLocale, effectiveLocale,
    contentLanguageLocked, onLocalesChanged, refreshBootstrap, __, onApiError,
  ]);

  function handleSave(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    void submitGeneralSave();
  }

  async function handleDiscardGeneral() {
    if (!saved || !savedPublic || !dirty || saving) return;
    if (!(await confirmActionMessage(__('Discard unsaved general settings changes?')))) return;
    setDraft(toGeneralDraft(saved));
    setPublicDraft(toPublicDraft(savedPublic));
    setStale(false);
    setError(null);
    setNotice(null);
  }

  useAdminSaveShortcut(
    Boolean(activeTab === 'general' && dirty && !saving && !stale && csrfToken && saved && savedPublic),
    () => { void submitGeneralSave(); },
  );

  return (
    <section className="min-w-0 space-y-6" aria-labelledby="general-settings-heading" data-testid="general-settings">
      <AdminPageHeader
        eyebrow={__('Settings')}
        title={<span id="general-settings-heading">{__('General settings')}</span>}
        description={__('The website title and tagline appear on supported public content pages. The time zone only changes how times are displayed.')}
      />
      <AdminTabs
        tabs={[
          { id: 'general', label: __('General'), dirty: dirty || stale },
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
        {!loading && (!draft || !saved || !catalog || !savedPublic || !publicDraft) && (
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
        {!loading && draft && saved && catalog && savedPublic && publicDraft && (
          <form className="max-w-3xl space-y-6" onSubmit={handleSave}>
            <GeneralIdentityLanguageFields
              draft={draft}
              savedPublic={savedPublic}
              publicDraft={publicDraft}
              availableLocales={bootstrap.available_locales}
              contentLanguageLocked={contentLanguageLocked}
              isSecondaryLocale={isSecondaryLocale}
              saving={saving}
              onGeneralChange={(patch) => setDraft({ ...draft, ...patch })}
              onPublicChange={(patch) => setPublicDraft({ ...publicDraft, ...patch })}
            />

            <AdminSubPanel
              as="section"
              aria-label={__('Date & time')}
              className="space-y-4"
              data-testid="general-section-datetime"
            >
              <div>
                <h3 className="text-base font-semibold text-zinc-950">{__('Date & time')}</h3>
                <p className="mt-0.5 text-xs text-zinc-500">
                  {__('Configure how dates and times are formatted across Admin and public pages.')}
                </p>
              </div>
              <GeneralDateTimeFields
                draft={draft}
                catalog={catalog}
                isSecondaryLocale={isSecondaryLocale}
                saving={saving}
                uiLocale={uiLocale}
                onChange={(patch) => setDraft({ ...draft, ...patch })}
              />
            </AdminSubPanel>

            <div className="flex flex-wrap items-center gap-2.5 border-t border-zinc-200 pt-4">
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
