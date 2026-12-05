import React, { useState } from 'react';
import { __ } from '../../i18n/index.tsx';
import { purgeCommerceData, toggleCommerce } from '../../api/commerce.ts';

interface CommerceToggleCardProps {
  enabled: boolean;
  csrfToken: string | null;
  onStatusChanged: () => void;
  onApiError: (error: unknown, fallback: string) => void;
}

export const CommerceToggleCard: React.FC<CommerceToggleCardProps> = ({
  enabled,
  csrfToken,
  onStatusChanged,
  onApiError,
}) => {
  const [busy, setBusy] = useState(false);
  const [purgeOpen, setPurgeOpen] = useState(false);
  const [confirmText, setConfirmText] = useState('');
  const [notice, setNotice] = useState<string | null>(null);

  const handleToggle = async () => {
    if (!csrfToken || busy) return;
    setBusy(true);
    setNotice(null);
    try {
      const out = await toggleCommerce(!enabled, csrfToken);
      setNotice(
        out.enabled
          ? __("Commerce is now enabled. Products ({{count}}) and checkout routes are live.", { count: out.active_product_count })
          : __("Commerce is disabled. Storefront routes return 404 while catalog and order data are preserved."),
      );
      setPurgeOpen(false);
      onStatusChanged();
    } catch (err) {
      onApiError(err, __("Could not change commerce status."));
    } finally {
      setBusy(false);
    }
  };

  const handlePurge = async () => {
    if (!csrfToken || busy || confirmText.trim() !== 'PURGE COMMERCE DATA') return;
    setBusy(true);
    setNotice(null);
    try {
      await purgeCommerceData(confirmText.trim(), csrfToken);
      setConfirmText('');
      setPurgeOpen(false);
      setNotice(__("All commerce tables, product catalog entries, and orders were permanently purged."));
      onStatusChanged();
    } catch (err) {
      onApiError(err, __("Could not purge commerce data."));
    } finally {
      setBusy(false);
    }
  };

  return (
    <section className="rounded-xl border border-zinc-200 bg-white p-5 space-y-4" data-testid="commerce-toggle-card">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div className="space-y-1">
          <div className="flex items-center gap-2.5">
            <h3 className="text-base font-semibold text-zinc-950">{__("E-commerce Module")}</h3>
            <span
              className={
                enabled
                  ? 'inline-flex items-center rounded-full bg-emerald-100 px-2.5 py-0.5 text-xs font-semibold text-emerald-800'
                  : 'inline-flex items-center rounded-full bg-zinc-100 px-2.5 py-0.5 text-xs font-semibold text-zinc-700'
              }
              data-testid="commerce-status-badge"
            >
              {enabled ? __("Enabled") : __("Disabled")}
            </span>
          </div>
          <p className="text-sm text-zinc-600">
            {__("Turn online store features on or off. Disabling hides /shop, /cart, /checkout, and commerce blocks without deleting your products or order records.")}
          </p>
        </div>
        <button
          type="button"
          data-testid="commerce-toggle-btn"
          disabled={busy || !csrfToken}
          onClick={() => void handleToggle()}
          className={
            enabled
              ? 'inline-flex h-9 items-center rounded-md border border-zinc-300 bg-white px-4 text-sm font-medium text-zinc-800 hover:bg-zinc-50 disabled:opacity-50'
              : 'inline-flex h-9 items-center rounded-md bg-od-accent px-4 text-sm font-medium text-white hover:bg-od-accent-hover disabled:opacity-50'
          }
        >
          {busy ? __("Updating…") : enabled ? __("Disable Commerce") : __("Enable Commerce")}
        </button>
      </div>

      {notice && (
        <div className="rounded-lg border border-emerald-200 bg-emerald-50 px-3 py-2 text-sm text-emerald-900" role="status">
          {notice}
        </div>
      )}

      {!enabled && (
        <div className="border-t border-zinc-200 pt-3">
          {!purgeOpen ? (
            <button
              type="button"
              data-testid="commerce-open-purge"
              onClick={() => setPurgeOpen(true)}
              className="text-xs font-medium text-rose-700 hover:underline"
            >
              {__("Danger Zone: Permanently purge commerce data")}
            </button>
          ) : (
            <div className="space-y-3 rounded-lg border border-rose-200 bg-rose-50 p-4">
              <p className="text-xs font-medium text-rose-900">
                {__("Type PURGE COMMERCE DATA to permanently remove all orders, discounts, shipping zones, carts, and product entries.")}
              </p>
              <div className="flex flex-wrap items-center gap-2">
                <input
                  type="text"
                  value={confirmText}
                  onChange={e => setConfirmText(e.target.value)}
                  placeholder={__("PURGE COMMERCE DATA")}
                  data-testid="commerce-purge-input"
                  className="h-9 rounded-md border border-rose-300 bg-white px-3 text-sm text-zinc-900"
                />
                <button
                  type="button"
                  data-testid="commerce-purge-confirm"
                  disabled={busy || !csrfToken || confirmText.trim() !== 'PURGE COMMERCE DATA'}
                  onClick={() => void handlePurge()}
                  className="inline-flex h-9 items-center rounded-md bg-rose-700 px-3.5 text-sm font-medium text-white hover:bg-rose-800 disabled:opacity-50"
                >
                  {__("Purge Data")}
                </button>
                <button
                  type="button"
                  onClick={() => { setPurgeOpen(false); setConfirmText(''); }}
                  className="inline-flex h-9 items-center rounded-md border border-zinc-300 bg-white px-3 text-sm font-medium text-zinc-700"
                >
                  {__("Cancel")}
                </button>
              </div>
            </div>
          )}
        </div>
      )}
    </section>
  );
};
