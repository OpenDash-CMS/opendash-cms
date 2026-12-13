import { useCallback, useEffect, useRef, useState } from 'react';
import { listContentTypes } from '../../api/content.ts';
import { EMPTY_ADMIN_LOCALE_STATE, type AdminLocaleState } from '../../api/locales.ts';
import {
  getSitemapDiagnostics,
  getSitemapIndexStatus,
  rebuildSitemapIndex,
  type SitemapDiagnosticPage,
  type SitemapIndexStatus,
} from '../../api/seoAuthoring.ts';
import { getPublicSiteSettings } from '../../api/settings.ts';
import {
  ADMIN_TOOLBAR_SELECT_CLASS,
  AdminBadge,
  AdminButton,
  AdminEmptyState,
  AdminSubPanel,
} from '../../components/AdminPrimitives.tsx';
import { __ } from '../../i18n/index.tsx';
import { metadataLabel } from '../../i18n/metadata.ts';
import { seoReasonLabel } from './seoLabels.ts';
import { shouldPollSitemapStatus } from './sitemapPolling.ts';

interface FilterValues {
  locale: string;
  type: string;
  reason: string;
}

export function SitemapSettings({
  onApiError,
  csrfToken,
  active = true,
  localeState = EMPTY_ADMIN_LOCALE_STATE,
  onOpenMetadataDefaults,
}: {
  onApiError: (error: unknown) => void;
  csrfToken: string | null;
  active?: boolean;
  localeState?: AdminLocaleState;
  onOpenMetadataDefaults?: () => void;
}) {
  const [status, setStatus] = useState<SitemapIndexStatus | null>(null);
  const [rebuilding, setRebuilding] = useState(false);
  const [visible, setVisible] = useState<boolean>(
    () => (typeof document === 'undefined' ? true : document.visibilityState === 'visible'),
  );
  const [page, setPage] = useState<SitemapDiagnosticPage | null>(null);
  const [cursor, setCursor] = useState('');
  const [locale, setLocale] = useState('');
  const [type, setType] = useState('');
  const [reason, setReason] = useState('');
  const [contentTypes, setContentTypes] = useState<Array<{ key: string; label: string }>>([]);
  const [busy, setBusy] = useState(false);
  const [config, setConfig] = useState<{ public_origin: string | null; indexing_enabled: boolean } | null>(null);
  const initializedRef = useRef(false);
  const onApiErrorRef = useRef(onApiError);
  onApiErrorRef.current = onApiError;

  useEffect(() => {
    if (typeof document === 'undefined') return;
    const handleVisibility = () => {
      setVisible(document.visibilityState === 'visible');
    };
    document.addEventListener('visibilitychange', handleVisibility);
    return () => document.removeEventListener('visibilitychange', handleVisibility);
  }, []);

  const refreshStatus = useCallback(async () => {
    try {
      const next = await getSitemapIndexStatus();
      setStatus(next);
      return next;
    } catch (error) {
      onApiErrorRef.current(error);
      return null;
    }
  }, []);

  useEffect(() => {
    if (!active || !visible) return;
    void refreshStatus();
  }, [active, visible, refreshStatus]);

  const pollEnabled = shouldPollSitemapStatus({ active, visible, status, rebuilding });

  useEffect(() => {
    if (!pollEnabled) return;
    let cancelled = false;
    let timer: ReturnType<typeof setTimeout> | undefined;

    const tick = async () => {
      const next = await refreshStatus();
      if (
        !cancelled &&
        shouldPollSitemapStatus({ active, visible, status: next, rebuilding })
      ) {
        timer = setTimeout(() => { void tick(); }, 2000);
      }
    };

    timer = setTimeout(() => { void tick(); }, 2000);
    return () => {
      cancelled = true;
      if (timer !== undefined) clearTimeout(timer);
    };
  }, [pollEnabled, active, visible, rebuilding, refreshStatus]);

  const load = useCallback(
    async (next = '', overrides?: Partial<FilterValues>) => {
      const effLocale = overrides?.locale ?? locale;
      const effType = overrides?.type ?? type;
      const effReason = overrides?.reason ?? reason;
      setBusy(true);
      const query = new URLSearchParams({ limit: '50' });
      if (next) query.set('cursor', next);
      if (effLocale) query.set('locale', effLocale);
      if (effType) query.set('content_type', effType);
      if (effReason) query.set('reason', effReason);
      try {
        const [value, settings, types] = await Promise.all([
          getSitemapDiagnostics(query),
          getPublicSiteSettings(),
          listContentTypes(),
        ]);
        setPage(value);
        setConfig(settings);
        setContentTypes(
          types
            .filter((item) => item.status === 'active' && !['pattern', 'section'].includes(item.descriptor.key))
            .map((item) => ({ key: item.descriptor.key, label: item.descriptor.label })),
        );
        setCursor(next);
      } catch (e) {
        onApiErrorRef.current(e);
      } finally {
        setBusy(false);
      }
    },
    [locale, type, reason],
  );

  useEffect(() => {
    if (!active || initializedRef.current) return;
    initializedRef.current = true;
    void load('', { locale: '', type: '', reason: '' });
  }, [active, load]);

  async function rebuild() {
    if (!csrfToken || rebuilding) return;
    setRebuilding(true);
    try {
      setStatus(await rebuildSitemapIndex(csrfToken));
    } catch (error) {
      onApiErrorRef.current(error);
    } finally {
      setRebuilding(false);
    }
  }

  const handleResetFilters = () => {
    setLocale('');
    setType('');
    setReason('');
    void load('', { locale: '', type: '', reason: '' });
  };

  const statusLabel = status?.failed_count || status?.error_codes.length || status?.phase === 'error'
    ? __('Needs attention')
    : status?.phase !== 'ready'
      ? __('Preparing sitemap')
      : status?.dirty_count
        ? __('Updating sitemap')
        : __('Sitemap is up to date');

  const hasFilters = Boolean(locale || type || reason);
  const typeLabelMap = new Map(contentTypes.map((item) => [item.key, metadataLabel(item, 'label', item.label)]));

  return (
    <section className="space-y-4" aria-label={__('Sitemap diagnostics')}>
      <AdminSubPanel divider={false} className="space-y-2.5" data-testid="sitemap-index-status">
        <p role="status" className="text-sm font-semibold text-zinc-950">{statusLabel}</p>
        {status && (
          <p className="text-xs text-zinc-700">
            {__('Ready URLs')}: {status.ready_count} · {__('Pending changes')}: {status.dirty_count} · {__('Blocked URLs')}: {status.failed_count}
          </p>
        )}
        <p className="text-xs text-zinc-600">
          {__('Published pages may appear in the sitemap after background refresh. Withdrawn URLs are excluded immediately.')}
        </p>
        {status?.error_codes.map((code) => (
          <p className="text-xs text-amber-800" key={code}>
            {code === 'sitemap_source_too_large'
              ? __('Some content exceeds the sitemap processing limit.')
              : __('Some URLs need attention before they can appear in the sitemap.')}
          </p>
        ))}
        <div className="flex flex-wrap items-center gap-2">
          <AdminButton
            type="button"
            variant="secondary"
            size="sm"
            loading={rebuilding}
            disabled={!csrfToken || status?.phase === 'building' || status?.phase === 'unbuilt'}
            onClick={() => void rebuild()}
          >
            {rebuilding ? __('Starting rebuild…') : __('Rebuild sitemap index')}
          </AdminButton>
          {onOpenMetadataDefaults && (
            <AdminButton
              type="button"
              variant="ghost"
              size="sm"
              data-testid="sitemap-open-metadata-defaults"
              onClick={onOpenMetadataDefaults}
            >
              {__('Edit sitemap inclusion defaults')}
            </AdminButton>
          )}
        </div>
        <p className="text-xs text-zinc-500">
          {__('Rebuilding may temporarily make sitemap files unavailable while content is prepared.')}
        </p>
      </AdminSubPanel>

      <div className="space-y-1">
        <h3 className="text-base font-semibold text-zinc-950">{__('Sitemap diagnostics')}</h3>
        <p className="text-xs text-zinc-600">
          {config?.public_origin || __('Public origin is not configured.')} · {config?.indexing_enabled ? __('Indexing enabled') : __('Indexing disabled')}
        </p>
      </div>

      <nav className="flex flex-wrap gap-2">
        <a href="/sitemap.xml" target="_blank" rel="noreferrer" className="inline-flex h-8 items-center rounded-md border border-zinc-300 bg-white px-2.5 text-xs font-medium text-zinc-800 no-underline transition-colors hover:border-zinc-400 hover:bg-zinc-50 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent">XML</a>
        <a href="/sitemaps/html" target="_blank" rel="noreferrer" className="inline-flex h-8 items-center rounded-md border border-zinc-300 bg-white px-2.5 text-xs font-medium text-zinc-800 no-underline transition-colors hover:border-zinc-400 hover:bg-zinc-50 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent">HTML</a>
      </nav>
      <p className="text-sm text-zinc-600">
        {__('Image URLs are included in XML sitemap parts. Inclusion does not mean a search engine has indexed the URL.')}
      </p>

      <form
        className="flex flex-wrap items-center gap-2"
        onSubmit={(e) => {
          e.preventDefault();
          void load('');
        }}
      >
        <select
          aria-label={__('Locale')}
          data-testid="sitemap-locale-filter"
          className={`${ADMIN_TOOLBAR_SELECT_CLASS} w-full sm:w-44`}
          value={locale}
          disabled={busy}
          onChange={(e) => setLocale(e.target.value)}
        >
          <option value="">{__('All languages')}</option>
          {localeState.allLocales.map((item) => (
            <option key={item.code} value={item.code}>
              {metadataLabel(item, 'label', item.label)} ({item.code})
            </option>
          ))}
        </select>
        <select
          aria-label={__('Content type')}
          data-testid="sitemap-type-filter"
          className={`${ADMIN_TOOLBAR_SELECT_CLASS} w-full sm:w-44`}
          value={type}
          disabled={busy}
          onChange={(e) => setType(e.target.value)}
        >
          <option value="">{__('All content types')}</option>
          {contentTypes.map((item) => (
            <option key={item.key} value={item.key}>
              {metadataLabel(item, 'label', item.label)}
            </option>
          ))}
        </select>
        <select
          aria-label={__('Exclusion reason')}
          data-testid="sitemap-reason-filter"
          className={`${ADMIN_TOOLBAR_SELECT_CLASS} w-full sm:w-52`}
          value={reason}
          disabled={busy}
          onChange={(e) => setReason(e.target.value)}
        >
          <option value="">{__('All reasons')}</option>
          {[
            'unpublished',
            'locale_disabled',
            'provider_inactive',
            'nonpublic_type',
            'no_public_route',
            'missing_public_origin',
            'site_indexing_disabled',
            'noindex',
            'nonself_canonical',
            'sitemap_scope_excluded',
          ].map((r) => (
            <option key={r} value={r}>{seoReasonLabel(r)}</option>
          ))}
        </select>
        <AdminButton type="submit" variant="secondary" size="md" loading={busy}>{__('Filter')}</AdminButton>
        {hasFilters && (
          <AdminButton
            type="button"
            variant="ghost"
            size="sm"
            disabled={busy}
            data-testid="sitemap-reset-filters-btn"
            onClick={handleResetFilters}
          >
            {__('Reset filters')}
          </AdminButton>
        )}
      </form>

      {page && page.items.length === 0 ? (
        <AdminEmptyState
          data-testid="sitemap-diagnostics-empty"
          action={
            hasFilters ? (
              <AdminButton type="button" variant="secondary" size="sm" onClick={handleResetFilters}>
                {__('Reset filters')}
              </AdminButton>
            ) : undefined
          }
        >
          {__('No sitemap URLs match the current filters.')}
        </AdminEmptyState>
      ) : (
        <div className="overflow-x-auto rounded-xl border border-zinc-200 bg-white">
          <table className="w-full min-w-[760px] table-auto text-left text-xs">
            <thead className="border-b border-zinc-200 bg-zinc-50 text-[11px] font-semibold uppercase tracking-wider text-zinc-600">
              <tr>
                <th scope="col" className="whitespace-nowrap px-3 py-2.5">{__('Entry')}</th>
                <th scope="col" className="whitespace-nowrap px-3 py-2.5">{__('URL')}</th>
                <th scope="col" className="whitespace-nowrap px-3 py-2.5">{__('Decision')}</th>
                <th scope="col" className="whitespace-nowrap px-3 py-2.5">{__('Reasons')}</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-zinc-100">
              {page?.items.map((item) => (
                <tr key={item.entry_id} className="hover:bg-zinc-50/60">
                  <td className="whitespace-nowrap px-3 py-2.5 font-medium text-zinc-900">
                    {typeLabelMap.get(item.content_type) ?? item.content_type} #{item.entry_id} · {item.locale}
                  </td>
                  <td className="min-w-[180px] max-w-xs break-words px-3 py-2.5 font-mono text-zinc-700">
                    {item.route.canonical_url ?? item.route.canonical_path ?? '—'}
                  </td>
                  <td className="whitespace-nowrap px-3 py-2.5">
                    <AdminBadge tone={item.route.sitemap_included ? 'success' : 'neutral'}>
                      {item.route.sitemap_included ? __('Included') : __('Excluded')}
                    </AdminBadge>
                  </td>
                  <td className="px-3 py-2.5 text-zinc-600">
                    {item.route.reasons.map(seoReasonLabel).join(', ') || '—'}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}

      <div className="flex flex-wrap gap-2">
        <AdminButton type="button" variant="secondary" size="sm" loading={busy} onClick={() => { void refreshStatus(); void load(cursor); }}>
          {__('Refresh')}
        </AdminButton>
        {cursor && (
          <AdminButton type="button" variant="secondary" size="sm" disabled={busy} onClick={() => void load('')}>
            {__('First page')}
          </AdminButton>
        )}
        {page?.next_cursor && (
          <AdminButton
            type="button"
            variant="secondary"
            size="sm"
            disabled={busy}
            onClick={() => void load(page.next_cursor ?? '')}
          >
            {__('Next')}
          </AdminButton>
        )}
      </div>
    </section>
  );
}
