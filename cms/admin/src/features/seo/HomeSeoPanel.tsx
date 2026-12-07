import React, { useEffect, useState } from 'react';
import { getHomeSeo, putHomeSeo } from '../../api/seo.ts';
import type { RobotsPolicy } from '../../api/seoAuthoring.ts';
import {
  EMPTY_ADMIN_LOCALE_STATE,
  type AdminLocaleState,
} from '../../api/locales.ts';
import { ApiClientError } from '../../api/client.ts';
import { mediaThumbnailUrl } from '../../api/media.ts';
import { useAdminConfirm } from '../../components/AdminConfirmProvider.tsx';
import {
  ADMIN_CHECKBOX_CLASS,
  ADMIN_CONTROL_CLASS,
  AdminAlert,
  AdminButton,
  AdminSubPanel,
} from '../../components/AdminPrimitives.tsx';
import { LocaleTabs } from '../../components/LocaleTabs.tsx';
import { useAdminSaveShortcut } from '../../components/useAdminSaveShortcut.ts';
import { useI18n } from '../../i18n/index.tsx';
import { MediaPicker } from '../media/MediaPicker.tsx';
import { HomeSearchPreview } from './HomeSearchPreview.tsx';
import { RobotsFields } from './RobotsFields.tsx';

export interface SeoPanelProps {
  csrfToken: string | null;
  onApiError: (error: unknown) => void;
  onDirtyChange?: (dirty: boolean) => void;
  localeState?: AdminLocaleState;
  active?: boolean;
}

export function HomeSeoPanel({
  csrfToken,
  onApiError,
  onDirtyChange,
  localeState = EMPTY_ADMIN_LOCALE_STATE,
  active = true,
}: SeoPanelProps) {
  const confirmActionMessage = useAdminConfirm();
  const { __ } = useI18n();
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

  const [version, setVersion] = useState<number>(1);
  const [title, setTitle] = useState('');
  const [description, setDescription] = useState('');
  const [ogImageId, setOgImageId] = useState('');
  const [canonicalUrl, setCanonicalUrl] = useState('');
  const [noindex, setNoindex] = useState(false);
  const [robots, setRobots] = useState<RobotsPolicy>({});
  const [savedRobots, setSavedRobots] = useState<RobotsPolicy>({});
  const [savedSnapshot, setSavedSnapshot] = useState({
    title: '', description: '', ogImageId: '', canonicalUrl: '', noindex: false,
  });
  const [pickerOpen, setPickerOpen] = useState(false);
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [status, setStatus] = useState<string | null>(null);
  const [staleConflict, setStaleConflict] = useState(false);

  const dirty = !loading && (
    title !== savedSnapshot.title ||
    description !== savedSnapshot.description ||
    ogImageId !== savedSnapshot.ogImageId ||
    canonicalUrl !== savedSnapshot.canonicalUrl ||
    noindex !== savedSnapshot.noindex ||
    JSON.stringify(robots) !== JSON.stringify(savedRobots)
  );

  useEffect(() => {
    onDirtyChange?.(dirty);
  }, [dirty, onDirtyChange]);

  useEffect(() => () => { onDirtyChange?.(false); }, [onDirtyChange]);

  const load = async () => {
    setLoading(true);
    setStaleConflict(false);
    setStatus(null);
    try {
      const snap = await getHomeSeo(effectiveLocale);
      const next = {
        title: snap.title ?? '',
        description: snap.description ?? '',
        ogImageId: snap.og_image_id ?? '',
        canonicalUrl: snap.canonical_url ?? '',
        noindex: snap.noindex,
      };
      setRobots(snap.robots ?? {});
      setSavedRobots(snap.robots ?? {});
      setVersion(snap.version);
      setTitle(next.title);
      setDescription(next.description);
      setOgImageId(next.ogImageId);
      setCanonicalUrl(next.canonicalUrl);
      setNoindex(next.noindex);
      setSavedSnapshot(next);
    } catch (error) {
      onApiError(error);
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    void load();
  }, [effectiveLocale]);

  const submitSave = async () => {
    if (!csrfToken || saving || staleConflict || loading) return;
    setSaving(true);
    setStatus(null);
    setStaleConflict(false);
    try {
      const saved = await putHomeSeo(
        version,
        {
          title: title.trim() || null,
          description: description.trim() || null,
          og_image_id: ogImageId.trim() || null,
          canonical_url: canonicalUrl.trim() || null,
          noindex,
          robots,
        },
        csrfToken,
        effectiveLocale,
      );
      setSavedRobots(saved.robots ?? {});
      setVersion(saved.version);
      setSavedSnapshot({
        title: title.trim(),
        description: description.trim(),
        ogImageId: ogImageId.trim(),
        canonicalUrl: canonicalUrl.trim(),
        noindex,
      });
      setStatus(__("Homepage SEO saved (v{{value1}}).", { value1: saved.version }));
    } catch (error) {
      if (error instanceof ApiClientError && error.status === 412) {
        setStaleConflict(true);
        setStatus(__("The homepage SEO version changed. Your draft has been retained."));
      } else {
        onApiError(error);
      }
    } finally {
      setSaving(false);
    }
  };

  const handleSave = (event: React.FormEvent) => {
    event.preventDefault();
    void submitSave();
  };

  const handleDiscard = async () => {
    if (!dirty || loading || saving) return;
    if (!(await confirmActionMessage(__("Discard unsaved homepage SEO changes?")))) return;
    setTitle(savedSnapshot.title);
    setDescription(savedSnapshot.description);
    setOgImageId(savedSnapshot.ogImageId);
    setCanonicalUrl(savedSnapshot.canonicalUrl);
    setNoindex(savedSnapshot.noindex);
    setRobots(savedRobots);
    setStaleConflict(false);
    setStatus(null);
  };

  useAdminSaveShortcut(
    Boolean(active && dirty && !saving && !loading && !staleConflict && csrfToken),
    () => { void submitSave(); },
  );

  return (
    <section className="space-y-4" aria-label={__("Homepage SEO")}>
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h3 className="text-base font-semibold text-zinc-950">{__("Homepage SEO")}</h3>
          <p className="mt-0.5 text-sm text-zinc-600">
            {__("Public metadata for the homepage (v{{version}}).", { version })}
          </p>
        </div>
        <AdminButton
          variant="secondary"
          size="sm"
          loading={loading}
          disabled={saving}
          onClick={async () => {
            if (!dirty || await confirmActionMessage(__("Discard unsaved changes and reload?"))) {
              await load();
            }
          }}
        >
          {__("Reload")}
        </AdminButton>
      </div>
      <LocaleTabs
        localeState={localeState}
        activeLocale={effectiveLocale ?? defaultLocaleCode}
        onSelectLocale={async (code) => {
          if (code === (effectiveLocale ?? defaultLocaleCode) || saving) return;
          if (dirty && !(await confirmActionMessage(__("Switch language and discard unsaved changes in this tab?")))) return;
          setActiveLocale(code);
        }}
        testId="seo-locale-tabs"
      />
      {status && (
        <AdminAlert tone={staleConflict ? 'error' : 'success'}>
          {status}
        </AdminAlert>
      )}
      <nav className="flex flex-wrap items-center gap-2" aria-label={__("Related settings")}>
        <a href="#/settings/general" className="inline-flex h-8 items-center rounded-md border border-zinc-200 bg-zinc-50 px-2.5 text-xs font-medium text-od-accent no-underline transition-colors hover:border-zinc-300 hover:bg-zinc-100 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent">{__("General settings")}</a>
        <a href="#/settings/reading" className="inline-flex h-8 items-center rounded-md border border-zinc-200 bg-zinc-50 px-2.5 text-xs font-medium text-od-accent no-underline transition-colors hover:border-zinc-300 hover:bg-zinc-100 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent">{__("Homepage and posts page")}</a>
        <a href="#/studio" className="inline-flex h-8 items-center rounded-md border border-zinc-200 bg-zinc-50 px-2.5 text-xs font-medium text-od-accent no-underline transition-colors hover:border-zinc-300 hover:bg-zinc-100 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent">{__("Open Studio")}</a>
      </nav>
      <div className="grid gap-6 lg:grid-cols-12 lg:items-start">
        <form className="w-full space-y-4 lg:col-span-7" onSubmit={handleSave}>
          <label className="flex flex-col gap-1 text-sm">
            <span className="font-medium text-zinc-800">{__("SEO title (up to 120 characters)")}</span>
            <input
              type="text"
              className={ADMIN_CONTROL_CLASS}
              value={title}
              maxLength={120}
              disabled={loading || saving}
              onChange={(e) => setTitle(e.target.value)}
            />
          </label>
          <label className="flex flex-col gap-1 text-sm">
            <span className="font-medium text-zinc-800">{__("SEO description (up to 320 characters)")}</span>
            <textarea
              className="w-full rounded-md border border-zinc-300 bg-white px-3 py-2 text-sm text-zinc-900 focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-od-accent disabled:opacity-50"
              rows={3}
              value={description}
              maxLength={320}
              disabled={loading || saving}
              onChange={(e) => setDescription(e.target.value)}
            />
          </label>
          <div className="grid gap-4 md:grid-cols-2">
            <div className="flex flex-col gap-1.5 text-sm">
              <span className="font-medium text-zinc-800">{__("OG image")}</span>
              <div className="flex flex-wrap items-center gap-2">
                <AdminButton
                  variant="secondary"
                  size="sm"
                  disabled={loading || saving}
                  data-testid="seo-choose-og-image"
                  onClick={() => setPickerOpen(true)}
                >
                  {__("Choose OG image")}
                </AdminButton>
                {ogImageId && (
                  <AdminButton
                    variant="ghost"
                    size="sm"
                    disabled={loading || saving}
                    onClick={() => setOgImageId('')}
                  >
                    {__("Clear")}
                  </AdminButton>
                )}
              </div>
              {ogImageId && /^[0-9a-f]{64}$/i.test(ogImageId.trim()) && (
                <img
                  src={mediaThumbnailUrl(ogImageId.trim())}
                  alt={__("OG image preview")}
                  className="h-16 w-28 rounded-md border border-zinc-200 bg-zinc-100 object-cover"
                />
              )}
              <details className="pt-0.5">
                <summary className="cursor-pointer text-xs font-medium text-zinc-600 hover:text-zinc-900">
                  {__("Advanced media ID")}
                </summary>
                <div className="mt-1.5">
                  <label htmlFor="seo-og-image-input" className="sr-only">
                    {__("SHA-256 media ID (optional)")}
                  </label>
                  <input
                    id="seo-og-image-input"
                    type="text"
                    placeholder={__("SHA-256 media ID (optional)")}
                    className="h-9 w-full rounded-md border border-zinc-300 bg-white px-3 font-mono text-xs text-zinc-900 focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-od-accent"
                    value={ogImageId}
                    disabled={loading || saving}
                    onChange={(e) => setOgImageId(e.target.value)}
                  />
                </div>
              </details>
            </div>
            <label className="flex flex-col gap-1 text-sm">
              <span className="font-medium text-zinc-800">{__("Custom canonical URL")}</span>
              <input
                type="url"
                className={ADMIN_CONTROL_CLASS}
                value={canonicalUrl}
                disabled={loading || saving}
                onChange={(e) => setCanonicalUrl(e.target.value)}
              />
            </label>
          </div>
          <AdminSubPanel as="div" className="space-y-3 border border-zinc-200">
            <label className="flex items-center gap-2 text-sm font-medium text-zinc-800">
              <input
                type="checkbox"
                className={ADMIN_CHECKBOX_CLASS}
                checked={noindex}
                disabled={loading || saving}
                onChange={(e) => setNoindex(e.target.checked)}
              />
              <span>{__("Prevent search engines from indexing (noindex)")}</span>
            </label>
            <div className="border-t border-zinc-200 pt-2.5">
              <RobotsFields
                embedded
                value={robots}
                onChange={setRobots}
                disabled={loading || saving}
              />
            </div>
          </AdminSubPanel>
          <div className="flex flex-wrap items-center gap-2 pt-1">
            <AdminButton
              type="submit"
              variant="primary"
              size="md"
              loading={saving}
              disabled={loading || !csrfToken || staleConflict || !dirty}
            >
              {saving ? __("Saving…") : __("Save homepage SEO")}
            </AdminButton>
            <AdminButton
              type="button"
              variant="secondary"
              size="md"
              disabled={loading || saving || !dirty}
              data-testid="home-seo-discard-btn"
              onClick={() => void handleDiscard()}
            >
              {__("Discard changes")}
            </AdminButton>
          </div>
        </form>
        <div className="lg:col-span-5 lg:sticky lg:top-20">
          <HomeSearchPreview
            csrfToken={csrfToken}
            robots={robots}
            title={title}
            description={description}
            canonicalUrl={canonicalUrl}
            noindex={noindex}
            locale={effectiveLocale}
            onApiError={onApiError}
          />
        </div>
      </div>
      {pickerOpen && (
        <MediaPicker
          mode="image"
          acceptKind="image"
          selectedIds={ogImageId ? [ogImageId] : []}
          csrfToken={csrfToken}
          onApply={(ids) => {
            setOgImageId(ids[0] ?? '');
            setPickerOpen(false);
          }}
          onClose={() => setPickerOpen(false)}
          onError={(err) => onApiError(err)}
        />
      )}
    </section>
  );
}
