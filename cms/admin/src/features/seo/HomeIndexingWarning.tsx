import { useEffect, useState } from 'react';
import { getHomeSeo, putHomeSeo, type HomeSeoSnapshot } from '../../api/seo.ts';
import { AdminAlert, AdminButton } from '../../components/AdminPrimitives.tsx';
import { useI18n } from '../../i18n/index.tsx';

export function HomeIndexingWarning({
  csrfToken,
  indexingEnabled,
  locale,
  onApiError,
}: {
  csrfToken: string | null;
  indexingEnabled: boolean;
  locale?: string;
  onApiError?: (reason: unknown) => void;
}) {
  const { __ } = useI18n();
  const [snap, setSnap] = useState<HomeSeoSnapshot | null>(null);
  const [clearing, setClearing] = useState(false);

  useEffect(() => {
    let active = true;
    void getHomeSeo(locale)
      .then((seo) => {
        if (active) setSnap(seo);
      })
      .catch((reason) => {
        if (active) onApiError?.(reason);
      });
    return () => {
      active = false;
    };
  }, [locale]);

  if (!indexingEnabled || !snap?.noindex) return null;

  const handleClearNoindex = async () => {
    if (!csrfToken || clearing) return;
    setClearing(true);
    try {
      const updated = await putHomeSeo(
        snap.version,
        {
          title: snap.title,
          description: snap.description,
          og_image_id: snap.og_image_id,
          canonical_url: snap.canonical_url,
          noindex: false,
          robots: snap.robots,
        },
        csrfToken,
        locale,
      );
      setSnap(updated);
    } catch (reason) {
      onApiError?.(reason);
    } finally {
      setClearing(false);
    }
  };

  return (
    <AdminAlert
      tone="warning"
      data-testid="homepage-noindex-warning"
      className="flex flex-wrap items-center justify-between gap-2.5"
    >
      <span>
        {__('Website indexing is enabled, but legacy homepage SEO still has noindex enabled.')}
      </span>
      <AdminButton
        type="button"
        variant="secondary"
        size="sm"
        loading={clearing}
        disabled={!csrfToken || clearing}
        data-testid="clear-home-noindex-btn"
        onClick={() => void handleClearNoindex()}
      >
        {__('Clear homepage noindex')}
      </AdminButton>
    </AdminAlert>
  );
}
