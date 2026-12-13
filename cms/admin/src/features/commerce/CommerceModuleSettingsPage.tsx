import React, { useCallback, useEffect, useRef, useState } from 'react';
import { __ } from '../../i18n/index.tsx';
import { getCommerceSettings } from '../../api/commerce.ts';
import {
  AdminAlert,
  AdminButton,
  AdminPageHeader,
  AdminSubPanel,
} from '../../components/AdminPrimitives.tsx';
import { CommerceToggleCard } from './CommerceToggleCard.tsx';

interface CommerceModuleSettingsPageProps {
  csrfToken: string | null;
  onNavigateHash: (hash: string) => void;
  onStatusChanged: () => void;
  onApiError: (error: unknown, fallback: string) => void;
}

export const CommerceModuleSettingsPage: React.FC<CommerceModuleSettingsPageProps> = ({
  csrfToken,
  onNavigateHash,
  onStatusChanged,
  onApiError,
}) => {
  const [enabled, setEnabled] = useState<boolean | null>(null);
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState<string | null>(null);
  const onApiErrorRef = useRef(onApiError);
  onApiErrorRef.current = onApiError;

  const load = useCallback(async () => {
    setLoading(true);
    setLoadError(null);
    try {
      const snap = await getCommerceSettings();
      setEnabled(Boolean(snap.enabled));
    } catch (err) {
      const msg = err instanceof Error ? err.message : __('Could not load commerce settings.');
      setLoadError(msg);
      onApiErrorRef.current(err, __('Could not load commerce settings.'));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  return (
    <div className="space-y-6" data-testid="commerce-module-settings-page">
      <AdminPageHeader title={__('Commerce')} />

      {loading && enabled === null && (
        <p role="status" className="text-sm text-zinc-500">
          {__('Loading commerce settings…')}
        </p>
      )}

      {!loading && enabled === null && (
        <div className="space-y-4">
          <AdminAlert tone="error">{loadError ?? __('Could not load commerce settings.')}</AdminAlert>
          <AdminButton variant="primary" onClick={() => void load()}>
            {__('Retry')}
          </AdminButton>
        </div>
      )}

      {enabled !== null && (
        <>
          <CommerceToggleCard
            enabled={enabled}
            csrfToken={csrfToken}
            onStatusChanged={(nextEnabled, purged) => {
              setEnabled(nextEnabled);
              onStatusChanged();
              if (purged) void load();
            }}
            onApiError={onApiError}
          />

          {enabled && (
            <AdminSubPanel as="section" className="flex flex-wrap items-center justify-between gap-3">
              <p className="text-sm text-zinc-600">
                {__('Configure currency, tax, product attributes, payments, and shipping inside Commerce.')}
              </p>
              <AdminButton
                variant="secondary"
                size="sm"
                data-testid="open-store-settings-btn"
                onClick={() => onNavigateHash('#/commerce/settings')}
              >
                {__('Open Store settings →')}
              </AdminButton>
            </AdminSubPanel>
          )}
        </>
      )}
    </div>
  );
};
