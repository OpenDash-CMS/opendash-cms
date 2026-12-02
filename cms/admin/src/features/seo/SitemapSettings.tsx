import { seoReasonLabel } from "./seoLabels.ts";
import { useEffect, useState } from 'react';
import { __ } from '../../i18n/index.tsx';
import { getSitemapDiagnostics, type SitemapDiagnosticPage } from '../../api/seoAuthoring.ts';
import { getPublicSiteSettings } from '../../api/settings.ts';
export function SitemapSettings({ onApiError }: { onApiError: (error: unknown) => void }) {
  const [page, setPage] = useState<SitemapDiagnosticPage | null>(null); const [cursor, setCursor] = useState(''); const [locale, setLocale] = useState(''); const [type, setType] = useState(''); const [reason, setReason] = useState(''); const [busy, setBusy] = useState(false); const [config, setConfig] = useState<{ public_origin: string | null; indexing_enabled: boolean } | null>(null);
  async function load(next = '') {
    setBusy(true); const query = new URLSearchParams({ limit: '50' }); if (next) query.set('cursor', next); if (locale) query.set('locale', locale); if (type) query.set('content_type', type); if (reason) query.set('reason', reason);
    try { const [value, settings] = await Promise.all([getSitemapDiagnostics(query), getPublicSiteSettings()]); setPage(value); setConfig(settings); setCursor(next); } catch (e) { onApiError(e); } finally { setBusy(false); }
  }
  useEffect(() => { void load(); }, []);
  return <section className="space-y-4" aria-label={__('Sitemap diagnostics')}>
    <h2 className="font-semibold">{__('Sitemap diagnostics')}</h2>
    <p className="text-sm">{config?.public_origin || __('Public origin is not configured.')} · {config?.indexing_enabled ? __('Indexing enabled') : __('Indexing disabled')}</p>
    <nav className="flex gap-4 text-sm underline"><a href="/sitemap.xml" target="_blank" rel="noreferrer">XML</a><a href="/sitemaps/html" target="_blank" rel="noreferrer">HTML</a></nav>
    <p className="text-sm text-zinc-600">{__('Image URLs are included in XML sitemap parts. Inclusion does not mean a search engine has indexed the URL.')}</p>
    <form className="flex flex-wrap gap-2" onSubmit={e => { e.preventDefault(); void load(); }}><input aria-label={__('Locale')} placeholder={__('Locale')} className="rounded border p-2" value={locale} onChange={e => setLocale(e.target.value)} /><input aria-label={__('Content type')} placeholder={__('Content type')} className="rounded border p-2" value={type} onChange={e => setType(e.target.value)} /><select aria-label={__('Exclusion reason')} className="rounded border p-2" value={reason} onChange={e => setReason(e.target.value)}><option value="">{__('All reasons')}</option>{['unpublished', 'locale_disabled', 'provider_inactive', 'nonpublic_type', 'no_public_route', 'missing_public_origin', 'site_indexing_disabled', 'noindex', 'nonself_canonical', 'sitemap_scope_excluded'].map(r => <option key={r} value={r}>{seoReasonLabel(r)}</option>)}</select><button type="submit" disabled={busy}>{__('Filter')}</button></form>
    <div className="overflow-x-auto"><table className="w-full text-left text-sm"><thead><tr><th>{__('Entry')}</th><th>{__('URL')}</th><th>{__('Decision')}</th><th>{__('Reasons')}</th></tr></thead><tbody>{page?.items.map(item => <tr key={item.entry_id} className="border-t"><td>{item.content_type} #{item.entry_id} · {item.locale}</td><td className="max-w-80 break-all">{item.route.canonical_url ?? item.route.canonical_path ?? '—'}</td><td>{item.route.sitemap_included ? __('Included') : __('Excluded')}</td><td>{item.route.reasons.map(seoReasonLabel).join(', ') || '—'}</td></tr>)}</tbody></table></div>
    <div className="flex gap-3"><button type="button" disabled={busy} onClick={() => void load(cursor)}>{__('Refresh')}</button>{cursor && <button type="button" disabled={busy} onClick={() => void load()}>{__('First page')}</button>}{page?.next_cursor && <button type="button" disabled={busy} onClick={() => void load(page.next_cursor ?? '')}>{__('Next')}</button>}</div>
  </section>;
}
