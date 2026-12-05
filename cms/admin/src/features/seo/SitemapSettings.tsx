import { seoReasonLabel } from "./seoLabels.ts";
import { useEffect, useState } from 'react';
import { __ } from '../../i18n/index.tsx';
import { getSitemapDiagnostics, getSitemapIndexStatus, rebuildSitemapIndex, type SitemapIndexStatus, type SitemapDiagnosticPage } from '../../api/seoAuthoring.ts';
import { AdminBadge, AdminButton } from '../../components/AdminPrimitives.tsx';
import { getPublicSiteSettings } from '../../api/settings.ts';
export function SitemapSettings({ onApiError, csrfToken }: { onApiError: (error: unknown) => void; csrfToken: string | null }) {
  const [status, setStatus] = useState<SitemapIndexStatus | null>(null);
  const [rebuilding, setRebuilding] = useState(false);
  useEffect(() => {
    let stopped = false;
    let timer: ReturnType<typeof setTimeout>;
    async function refreshStatus() {
      try { const next = await getSitemapIndexStatus(); if (!stopped) setStatus(next); }
      catch (error) { if (!stopped) onApiError(error); }
      finally { if (!stopped) timer = setTimeout(() => void refreshStatus(), 2000); }
    }
    void refreshStatus(); return () => { stopped = true; clearTimeout(timer); };
  }, [onApiError]);
  async function rebuild() {
    if (!csrfToken || rebuilding) return;
    setRebuilding(true);
    try { setStatus(await rebuildSitemapIndex(csrfToken)); } catch (error) { onApiError(error); } finally { setRebuilding(false); }
  }
  const statusLabel = status?.failed_count || status?.error_codes.length || status?.phase === 'error' ? __('Needs attention') : status?.phase !== 'ready' ? __('Preparing sitemap') : status?.dirty_count ? __('Updating sitemap') : __('Sitemap is up to date');
  const [page, setPage] = useState<SitemapDiagnosticPage | null>(null); const [cursor, setCursor] = useState(''); const [locale, setLocale] = useState(''); const [type, setType] = useState(''); const [reason, setReason] = useState(''); const [busy, setBusy] = useState(false); const [config, setConfig] = useState<{ public_origin: string | null; indexing_enabled: boolean } | null>(null);
  async function load(next = '') {
    setBusy(true); const query = new URLSearchParams({ limit: '50' }); if (next) query.set('cursor', next); if (locale) query.set('locale', locale); if (type) query.set('content_type', type); if (reason) query.set('reason', reason);
    try { const [value, settings] = await Promise.all([getSitemapDiagnostics(query), getPublicSiteSettings()]); setPage(value); setConfig(settings); setCursor(next); } catch (e) { onApiError(e); } finally { setBusy(false); }
  }
  useEffect(() => { void load(); }, []);
  const CONTROL_CLASS = 'h-9 rounded-md border border-zinc-300 bg-white px-3 text-sm text-zinc-900 focus-visible:outline-2 focus-visible:outline-od-accent disabled:opacity-50';
  return <section className="space-y-4" aria-label={__('Sitemap diagnostics')}>
    <div className="space-y-2.5 rounded-xl border border-zinc-200 bg-zinc-50/50 p-4" data-testid="sitemap-index-status">
      <p role="status" className="text-sm font-semibold text-zinc-950">{statusLabel}</p>
      {status && <p className="text-xs text-zinc-700">{__('Ready URLs')}: {status.ready_count} · {__('Pending changes')}: {status.dirty_count} · {__('Blocked URLs')}: {status.failed_count}</p>}
      <p className="text-xs text-zinc-600">{__('Published pages may appear in the sitemap after background refresh. Withdrawn URLs are excluded immediately.')}</p>
      {status?.error_codes.map(code => <p className="text-xs text-amber-800" key={code}>{code === 'sitemap_source_too_large' ? __('Some content exceeds the sitemap processing limit.') : __('Some URLs need attention before they can appear in the sitemap.')}</p>)}
      <div>
        <AdminButton type="button" variant="secondary" size="sm" loading={rebuilding} disabled={!csrfToken || status?.phase === 'building' || status?.phase === 'unbuilt'} onClick={() => void rebuild()}>{rebuilding ? __('Starting rebuild…') : __('Rebuild sitemap index')}</AdminButton>
      </div>
      <p className="text-xs text-zinc-500">{__('Rebuilding may temporarily make sitemap files unavailable while content is prepared.')}</p>
    </div>
    <div className="space-y-1">
      <h3 className="text-base font-semibold text-zinc-950">{__('Sitemap diagnostics')}</h3>
      <p className="text-xs text-zinc-600">{config?.public_origin || __('Public origin is not configured.')} · {config?.indexing_enabled ? __('Indexing enabled') : __('Indexing disabled')}</p>
    </div>
    <nav className="flex flex-wrap gap-2"><a href="/sitemap.xml" target="_blank" rel="noreferrer" className="inline-flex h-8 items-center rounded-md border border-zinc-300 bg-white px-2.5 text-xs font-medium text-zinc-800 no-underline transition-colors hover:border-zinc-400 hover:bg-zinc-50 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent">XML</a><a href="/sitemaps/html" target="_blank" rel="noreferrer" className="inline-flex h-8 items-center rounded-md border border-zinc-300 bg-white px-2.5 text-xs font-medium text-zinc-800 no-underline transition-colors hover:border-zinc-400 hover:bg-zinc-50 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent">HTML</a></nav>
    <p className="text-sm text-zinc-600">{__('Image URLs are included in XML sitemap parts. Inclusion does not mean a search engine has indexed the URL.')}</p>
    <form className="flex flex-wrap items-center gap-2" onSubmit={e => { e.preventDefault(); void load(); }}><input aria-label={__('Locale')} placeholder={__('Locale')} className={`${CONTROL_CLASS} w-full sm:w-36`} value={locale} onChange={e => setLocale(e.target.value)} /><input aria-label={__('Content type')} placeholder={__('Content type')} className={`${CONTROL_CLASS} w-full sm:w-40`} value={type} onChange={e => setType(e.target.value)} /><select aria-label={__('Exclusion reason')} className={`${CONTROL_CLASS} w-full sm:w-52`} value={reason} onChange={e => setReason(e.target.value)}><option value="">{__('All reasons')}</option>{['unpublished', 'locale_disabled', 'provider_inactive', 'nonpublic_type', 'no_public_route', 'missing_public_origin', 'site_indexing_disabled', 'noindex', 'nonself_canonical', 'sitemap_scope_excluded'].map(r => <option key={r} value={r}>{seoReasonLabel(r)}</option>)}</select><AdminButton type="submit" variant="secondary" size="md" loading={busy}>{__('Filter')}</AdminButton></form>
    <div className="overflow-x-auto rounded-xl border border-zinc-200 bg-white"><table className="w-full min-w-[760px] table-auto text-left text-xs"><thead className="border-b border-zinc-200 bg-zinc-50 text-[11px] font-semibold uppercase tracking-wider text-zinc-600"><tr><th scope="col" className="whitespace-nowrap px-3 py-2.5">{__('Entry')}</th><th scope="col" className="whitespace-nowrap px-3 py-2.5">{__('URL')}</th><th scope="col" className="whitespace-nowrap px-3 py-2.5">{__('Decision')}</th><th scope="col" className="whitespace-nowrap px-3 py-2.5">{__('Reasons')}</th></tr></thead><tbody className="divide-y divide-zinc-100">{page?.items.map(item => <tr key={item.entry_id} className="hover:bg-zinc-50/60"><td className="whitespace-nowrap px-3 py-2.5 font-medium text-zinc-900">{item.content_type} #{item.entry_id} · {item.locale}</td><td className="min-w-[180px] max-w-xs break-words px-3 py-2.5 font-mono text-zinc-700">{item.route.canonical_url ?? item.route.canonical_path ?? '—'}</td><td className="whitespace-nowrap px-3 py-2.5"><AdminBadge tone={item.route.sitemap_included ? 'success' : 'neutral'}>{item.route.sitemap_included ? __('Included') : __('Excluded')}</AdminBadge></td><td className="px-3 py-2.5 text-zinc-600">{item.route.reasons.map(seoReasonLabel).join(', ') || '—'}</td></tr>)}</tbody></table></div>
    <div className="flex flex-wrap gap-2"><AdminButton type="button" variant="secondary" size="sm" loading={busy} onClick={() => void load(cursor)}>{__('Refresh')}</AdminButton>{cursor && <AdminButton type="button" variant="secondary" size="sm" disabled={busy} onClick={() => void load()}>{__('First page')}</AdminButton>}{page?.next_cursor && <AdminButton type="button" variant="secondary" size="sm" disabled={busy} onClick={() => void load(page.next_cursor ?? '')}>{__('Next')}</AdminButton>}</div>
  </section>;
}
