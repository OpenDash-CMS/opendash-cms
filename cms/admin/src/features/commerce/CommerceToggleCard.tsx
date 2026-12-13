import React, { useState } from 'react';
import { __ } from '../../i18n/index.tsx';
import {
  ADMIN_CONTROL_CLASS,
  AdminAlert,
  AdminBadge,
  AdminButton,
  AdminSubPanel,
} from '../../components/AdminPrimitives.tsx';
import { purgeCommerceData, toggleCommerce } from '../../api/commerce.ts';

interface CommerceToggleCardProps {
  enabled: boolean;
  csrfToken: string | null;
  onStatusChanged: (nextEnabled: boolean, purged?: boolean) => void;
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
      onStatusChanged(out.enabled, false);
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
      onStatusChanged(false, true);
    } catch (err) {
      onApiError(err, __("Could not purge commerce data."));
    } finally {
      setBusy(false);
    }
  };

  return (
    <AdminSubPanel as="section" divider={false} className="space-y-4" data-testid="commerce-toggle-card">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div className="space-y-1">
          <div className="flex items-center gap-2.5">
            <h3 className="text-base font-semibold text-zinc-950">{__("E-commerce Module")}</h3>
            <AdminBadge tone={enabled ? 'success' : 'neutral'} data-testid="commerce-status-badge">
              {enabled ? __("Enabled") : __("Disabled")}
            </AdminBadge>
          </div>
          <p className="text-sm text-zinc-600">
            {__("Turn online store features on or off. Disabling hides /shop, /cart, /checkout, and commerce blocks without deleting your products or order records.")}
          </p>
        </div>
        <AdminButton
          variant={enabled ? 'secondary' : 'primary'}
          loading={busy}
          data-testid="commerce-toggle-btn"
          disabled={!csrfToken}
          onClick={() => void handleToggle()}
        >
          {busy ? __("Updating…") : enabled ? __("Disable Commerce") : __("Enable Commerce")}
        </AdminButton>
      </div>

      {notice && <AdminAlert tone="success">{notice}</AdminAlert>}

      {!enabled && (
        <div className="border-t border-zinc-200 pt-3">
          {!purgeOpen ? (
            <AdminButton
              variant="ghost"
              size="sm"
              data-testid="commerce-open-purge"
              onClick={() => setPurgeOpen(true)}
              className="text-rose-700 hover:bg-rose-50 hover:text-rose-800"
            >
              {__("Danger Zone: Permanently purge commerce data")}
            </AdminButton>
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
                  className={`${ADMIN_CONTROL_CLASS} max-w-xs border-rose-300`}
                />
                <AdminButton
                  variant="danger"
                  size="md"
                  data-testid="commerce-purge-confirm"
                  disabled={busy || !csrfToken || confirmText.trim() !== 'PURGE COMMERCE DATA'}
                  onClick={() => void handlePurge()}
                >
                  {__("Purge Data")}
                </AdminButton>
                <AdminButton
                  variant="secondary"
                  size="md"
                  onClick={() => { setPurgeOpen(false); setConfirmText(''); }}
                >
                  {__("Cancel")}
                </AdminButton>
              </div>
            </div>
          )}
        </div>
      )}
    </AdminSubPanel>
  );
};
