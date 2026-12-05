import { useEffect, useState } from 'react';
import { requestJson } from '../../api/client.ts';
import type { RobotsPolicy } from '../../api/seoAuthoring.ts';
import { AdminAlert } from '../../components/AdminPrimitives.tsx';
import { useI18n } from '../../i18n/index.tsx';
export function HomeSearchPreview({ title, description, canonicalUrl, noindex, robots, csrfToken, locale, onApiError }: {
  title: string; description: string; canonicalUrl: string; noindex: boolean; robots?: RobotsPolicy; csrfToken?: string | null; locale?: string;
  onApiError: (reason: unknown) => void;
}) {
  const { __ } = useI18n(); const [resolved, setResolved] = useState<{ title: string; description: string | null; canonical_url: string | null; robots: string } | null>(null);
  const snapshot = JSON.stringify({ title: title.trim() || null, description: description.trim() || null, canonical_url: canonicalUrl.trim() || null, og_image_id: null, noindex, robots: robots ?? {} });
  useEffect(() => {
    if (!csrfToken) return; const controller = new AbortController();
    const timer = window.setTimeout(() => { void requestJson<NonNullable<typeof resolved>>(`/api/admin/seo/home/preview${locale ? `?locale=${encodeURIComponent(locale)}` : ''}`, { method: 'POST', csrfToken, signal: controller.signal, contentType: 'application/json', body: snapshot, defaultErrorMessage: __('Could not preview homepage SEO.') }).then(value => { if (!controller.signal.aborted) setResolved(value); }).catch(e => { if (!controller.signal.aborted) onApiError(e); }); }, 500);
    return () => { window.clearTimeout(timer); controller.abort(); };
  }, [snapshot, csrfToken, locale]);
  return <div className="space-y-3">
    {resolved?.robots.split(',').includes('noindex') && <AdminAlert tone="warning" data-testid="seo-homepage-noindex-warning">{__('The homepage has an effective noindex restriction.')} <a href="#/settings/general" className="rounded font-medium underline focus-visible:outline-2 focus-visible:outline-od-accent">{__('Public & indexing')}</a></AdminAlert>}
    <div className="space-y-1 rounded-xl border border-zinc-200 bg-zinc-50/50 p-4" data-testid="homepage-serp-preview" aria-live="polite"><h3 className="text-xs font-semibold uppercase tracking-wide text-zinc-500">{__('Search result preview')}</h3><p className="break-all text-xs text-zinc-600">{resolved?.canonical_url || '/'}</p><p className="break-words text-lg font-medium text-od-accent">{resolved?.title || title}</p><p className="break-words text-sm text-zinc-600">{resolved?.description ?? description}</p><p className="pt-1 text-xs text-zinc-500">{__('Illustrative preview. Search engines may display a different title or description.')}</p></div>
  </div>;
}
