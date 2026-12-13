import { useCallback, useEffect, useRef, useState, type FormEvent } from 'react';
import { ApiClientError } from '../../api/client.ts';
import {
  getPublicSiteSettings,
  savePublicSiteSettings,
  type PublicSiteSettings,
} from '../../api/settings.ts';
import { useAdminConfirm } from '../../components/AdminConfirmProvider.tsx';
import {
  ADMIN_CHECKBOX_CLASS,
  AdminAlert,
  AdminButton,
  AdminSubPanel,
} from '../../components/AdminPrimitives.tsx';
import { useAdminSaveShortcut } from '../../components/useAdminSaveShortcut.ts';
import { useI18n } from '../../i18n/index.tsx';
import { HomeIndexingWarning } from './HomeIndexingWarning.tsx';

interface SeoGeneralPanelProps {
  csrfToken: string | null;
  active?: boolean;
  onDirtyChange?: (dirty: boolean) => void;
  onApiError?: (error: unknown) => void;
}

export function SeoGeneralPanel({
  csrfToken,
  active = true,
  onDirtyChange,
  onApiError,
}: SeoGeneralPanelProps) {
  const { __ } = useI18n();
  const confirmActionMessage = useAdminConfirm();
  const onApiErrorRef = useRef(onApiError);
  onApiErrorRef.current = onApiError;
  const onDirtyChangeRef = useRef(onDirtyChange);
  onDirtyChangeRef.current = onDirtyChange;

  const [saved, setSaved] = useState<PublicSiteSettings | null>(null);
  const [indexingEnabled, setIndexingEnabled] = useState(false);
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [stale, setStale] = useState(false);

  const messageFor = useCallback(
    (reason: unknown) =>
      reason instanceof Error ? reason.message : __('An error occurred connecting to the server.'),
    [__],
  );

  const load = useCallback(
    async (signal?: AbortSignal) => {
      setLoading(true);
      setError(null);
      setNotice(null);
      try {
        const settings = await getPublicSiteSettings(signal);
        if (signal?.aborted) return;
        setSaved(settings);
        setIndexingEnabled(settings.indexing_enabled);
        setStale(false);
      } catch (reason) {
        if (!signal?.aborted) {
          setError(messageFor(reason));
          onApiErrorRef.current?.(reason);
        }
      } finally {
        if (!signal?.aborted) setLoading(false);
      }
    },
    [messageFor],
  );

  useEffect(() => {
    const controller = new AbortController();
    void load(controller.signal);
    return () => controller.abort();
  }, [load]);

  const dirty = Boolean(saved && indexingEnabled !== saved.indexing_enabled);

  useEffect(() => {
    onDirtyChangeRef.current?.(dirty || stale);
  }, [dirty, stale]);

  useEffect(() => () => {
    onDirtyChangeRef.current?.(false);
  }, []);

  const submitSave = useCallback(async () => {
    if (!saved || !csrfToken || saving || stale || !dirty) return;
    setSaving(true);
    setError(null);
    setNotice(null);
    try {
      const updated = await savePublicSiteSettings(
        {
          public_origin: saved.public_origin,
          content_language: saved.content_language,
          indexing_enabled: indexingEnabled,
        },
        saved.version,
        csrfToken,
      );
      setSaved(updated);
      setIndexingEnabled(updated.indexing_enabled);
      setStale(false);
      setNotice(__('SEO settings saved.'));
    } catch (reason) {
      if (reason instanceof ApiClientError && reason.status === 412) {
        setStale(true);
        setError(
          __('Public settings changed in another tab. Your draft is preserved. Reload to see the latest version.'),
        );
      } else {
        setError(messageFor(reason));
      }
      onApiErrorRef.current?.(reason);
    } finally {
      setSaving(false);
    }
  }, [saved, csrfToken, saving, stale, dirty, indexingEnabled, messageFor, __]);

  const handleSave = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    void submitSave();
  };

  const handleDiscard = async () => {
    if (!saved || !dirty || saving) return;
    if (!(await confirmActionMessage(__('Discard unsaved SEO changes?')))) return;
    setIndexingEnabled(saved.indexing_enabled);
    setStale(false);
    setError(null);
    setNotice(null);
  };

  useAdminSaveShortcut(
    Boolean(active && dirty && !saving && !stale && csrfToken && saved),
    () => {
      void submitSave();
    },
  );

  return (
    <section className="max-w-3xl space-y-5" aria-label={__('Search engine visibility')} data-testid="seo-general-panel">
      <div>
        <h3 className="text-base font-semibold text-zinc-950">{__('Search engine visibility')}</h3>
        <p className="mt-0.5 text-sm text-zinc-600">
          {__('Control whether search engines can crawl and index this website via robots.txt, meta robots, and sitemaps.')}
        </p>
      </div>

      {loading && <p role="status" className="text-sm text-zinc-500">{__('Loading public settings…')}</p>}
      {error && <AdminAlert tone="error">{error}</AdminAlert>}
      {notice && <AdminAlert tone="success">{notice}</AdminAlert>}

      {!loading && !saved && (
        <AdminButton
          variant="primary"
          onClick={async () => {
            if (!dirty || (await confirmActionMessage(__('Discard unsaved changes and reload?')))) {
              await load();
            }
          }}
        >
          {__('Reload')}
        </AdminButton>
      )}

      {!loading && saved && (
        <form className="max-w-3xl space-y-5" onSubmit={handleSave}>
          {!saved.public_origin && (
            <AdminAlert tone="warning" data-testid="missing-origin-prompt">
              {__('Public origin is not configured. Public pages still work but omit absolute canonical/OG URLs and sitemap.xml until a domain is configured.')}{' '}
              <a href="#/settings/general" className="underline">
                {__('Configure Public origin in General settings')}
              </a>
            </AdminAlert>
          )}

          <HomeIndexingWarning
            csrfToken={csrfToken}
            indexingEnabled={indexingEnabled}
            onApiError={onApiError}
          />

          <div className="flex items-start gap-2.5">
            <input
              id="od-indexing-enabled"
              name="indexing_enabled"
              type="checkbox"
              disabled={saving}
              className={`${ADMIN_CHECKBOX_CLASS} mt-0.5`}
              checked={indexingEnabled}
              onChange={(event) => {
                setIndexingEnabled(event.target.checked);
                setNotice(null);
              }}
            />
            <div>
              <label htmlFor="od-indexing-enabled" className="text-sm font-medium text-zinc-800">
                {__('Allow search engines to index the website')}
              </label>
              <p className="text-xs text-zinc-500">
                {__('When disabled, public pages have noindex and robots.txt returns Disallow: /. This is not access control.')}
              </p>
            </div>
          </div>

          <AdminSubPanel as="div" className="flex flex-wrap items-center justify-between gap-2 text-xs text-zinc-600">
            <span>
              {indexingEnabled
                ? __('robots.txt allows crawling')
                : __('robots.txt returns Disallow: /')}
            </span>
            <a
              href="/robots.txt"
              target="_blank"
              rel="noreferrer"
              className="font-medium text-od-accent underline transition-colors hover:text-od-accent-hover focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent"
            >
              {__('View robots.txt ↗')}
            </a>
          </AdminSubPanel>

          <div className="flex flex-wrap items-center gap-2.5 pt-1">
            <AdminButton variant="primary" type="submit" loading={saving} disabled={!dirty || !csrfToken || stale}>
              {saving ? __('Saving…') : __('Save SEO settings')}
            </AdminButton>
            <AdminButton
              variant="secondary"
              disabled={!dirty || saving}
              data-testid="seo-general-discard-btn"
              onClick={() => {
                void handleDiscard();
              }}
            >
              {__('Discard changes')}
            </AdminButton>
            <AdminButton
              variant="secondary"
              disabled={saving}
              onClick={async () => {
                if (!dirty || (await confirmActionMessage(__('Discard unsaved changes and reload?')))) {
                  await load();
                }
              }}
            >
              {__('Reload')}
            </AdminButton>
            {dirty && <span className="text-xs font-medium text-amber-800" role="status">{__('Unsaved changes')}</span>}
          </div>
        </form>
      )}
    </section>
  );
}
