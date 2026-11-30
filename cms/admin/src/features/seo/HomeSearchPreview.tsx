import { useEffect, useState } from 'react';
import { getGeneralSettings, getPublicSiteSettings } from '../../api/settings.ts';
import { AdminAlert } from '../../components/AdminPrimitives.tsx';
import { useI18n } from '../../i18n/index.tsx';

export function HomeSearchPreview({ title, description, canonicalUrl, noindex, locale, onApiError }: {
  title: string; description: string; canonicalUrl: string; noindex: boolean; locale?: string;
  onApiError: (reason: unknown) => void;
}) {
  const { __ } = useI18n();
  const [fallback, setFallback] = useState({ title: '', description: '', origin: '', indexing: false });
  useEffect(() => {
    let active = true;
    void Promise.all([getGeneralSettings(undefined, locale), getPublicSiteSettings()]).then(([general, site]) => {
      if (active) setFallback({ title: general.site_title, description: general.tagline, origin: site.public_origin ?? '', indexing: site.indexing_enabled });
    }).catch(reason => { if (active) onApiError(reason); });
    return () => { active = false; };
  }, [locale]);
  return <div className="space-y-3">
    {noindex && fallback.indexing && <AdminAlert tone="warning" data-testid="seo-homepage-noindex-warning">
      {__("Website indexing is enabled, but homepage SEO still has noindex enabled.")} <a href="#/settings/general" className="underline">{__("Public & indexing")}</a>
    </AdminAlert>}
    <div className="rounded-lg border border-zinc-200 p-4" data-testid="homepage-serp-preview" aria-live="polite">
      <h3 className="mb-2 text-xs font-semibold text-zinc-500">{__("Search result preview")}</h3>
      <p className="break-all text-xs text-zinc-600">{canonicalUrl.trim() || (fallback.origin ? `${fallback.origin}/` : '/')}</p>
      <p className="break-words text-lg text-blue-800">{title.trim() || fallback.title || __("Website title")}</p>
      <p className="break-words text-sm text-zinc-600">{description.trim() || fallback.description}</p>
      <p className="mt-2 text-xs text-zinc-500">{__("Illustrative preview. Search engines may display a different title or description.")}</p>
    </div>
  </div>;
}
