import { useEffect, useState } from 'react';
import { getHomeSeo } from '../../api/seo.ts';
import { AdminAlert } from '../../components/AdminPrimitives.tsx';
import { useI18n } from '../../i18n/index.tsx';

export function HomeIndexingWarning({ indexingEnabled, locale, onApiError }: {
  indexingEnabled: boolean; locale?: string; onApiError?: (reason: unknown) => void;
}) {
  const { __ } = useI18n();
  const [noindex, setNoindex] = useState(false);
  useEffect(() => {
    let active = true;
    void getHomeSeo(locale).then(seo => { if (active) setNoindex(seo.noindex); })
      .catch(reason => { if (active) onApiError?.(reason); });
    return () => { active = false; };
  }, [locale]);
  return indexingEnabled && noindex ? <AdminAlert tone="warning" data-testid="homepage-noindex-warning">
    {__("Website indexing is enabled, but homepage SEO still has noindex enabled.")} <a className="underline" href="#/settings/seo">{__("Review homepage SEO")}</a>
  </AdminAlert> : null;
}
