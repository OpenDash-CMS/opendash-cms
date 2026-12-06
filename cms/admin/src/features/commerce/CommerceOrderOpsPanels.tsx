import React, { useState } from 'react';
import { __ } from '../../i18n/index.tsx';
import {
  ADMIN_CONTROL_CLASS,
  AdminAlert,
  AdminBadge,
  AdminButton,
  AdminSubPanel,
} from '../../components/AdminPrimitives.tsx';
import { ModalDialog, ModalDialogHeader } from '../../components/ModalDialog.tsx';
import {
  formatCommerceMoney,
  updateCommerceOrderPayment,
  type OrderDetail,
} from '../../api/commerce.ts';
import {
  orderPrintUrl,
  resendOrderEmail,
  updateOrderShipping,
} from '../../api/commercePhase2.ts';
import { majorStrToMinor, minorToMajorStr } from './commerceLabels.ts';

interface OrderOpsModalsProps {
  detail: OrderDetail;
  csrfToken: string | null;
  isAdmin: boolean;
  onUpdated: (next: OrderDetail) => void;
  onApiError: (error: unknown, fallback: string) => void;
}

export const CommerceOrderOpsPanels: React.FC<OrderOpsModalsProps> = ({
  detail,
  csrfToken,
  isAdmin,
  onUpdated,
  onApiError,
}) => {
  const { order, items, currency, digital_grants = [], refunded_minor = 0 } = detail;
  const orderRequiresShipping = items.some(it => it.requires_shipping_snapshot);
  const [busy, setBusy] = useState(false);
  const [shipOpen, setShipOpen] = useState(false);
  const [refundOpen, setRefundOpen] = useState(false);
  const [emailNotice, setEmailNotice] = useState<string | null>(null);

  const [cName, setCName] = useState(order.customer_name);
  const [cPhone, setCPhone] = useState(order.customer_phone);
  const [cEmail, setCEmail] = useState(order.customer_email ?? '');
  const [addrLine, setAddrLine] = useState(String(order.shipping_address.address_line1 ?? ''));
  const [addrWard, setAddrWard] = useState(String(order.shipping_address.ward_or_district ?? ''));
  const [addrCity, setAddrCity] = useState(String(order.shipping_address.city_or_province ?? ''));
  const [trackNum, setTrackNum] = useState(order.tracking_number ?? '');
  const [trackUrl, setTrackUrl] = useState(order.tracking_url ?? '');

  const remainingMinor = Math.max(0, order.total_minor - refunded_minor);
  const currencyDecimals = currency.decimal_digits ?? 0;
  const [refundAmount, setRefundAmount] = useState(() => minorToMajorStr(remainingMinor, currencyDecimals));
  const [refundNote, setRefundNote] = useState('');
  const [restockMap, setRestockMap] = useState<Record<number, number>>({});

  const openShippingModal = () => {
    setCName(order.customer_name);
    setCPhone(order.customer_phone);
    setCEmail(order.customer_email ?? '');
    setAddrLine(String(order.shipping_address.address_line1 ?? ''));
    setAddrWard(String(order.shipping_address.ward_or_district ?? ''));
    setAddrCity(String(order.shipping_address.city_or_province ?? ''));
    setTrackNum(order.tracking_number ?? '');
    setTrackUrl(order.tracking_url ?? '');
    setShipOpen(true);
  };

  const openRefundModal = () => {
    setRefundAmount(minorToMajorStr(Math.max(0, order.total_minor - refunded_minor), currencyDecimals));
    setRefundNote('');
    setRestockMap({});
    setRefundOpen(true);
  };

  const handleShippingSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!csrfToken || busy) return;
    setBusy(true);
    try {
      const updated = await updateOrderShipping(
        order.id,
        {
          customer_name: cName.trim(),
          customer_phone: cPhone.trim(),
          customer_email: cEmail.trim() || null,
          shipping_address: {
            ...order.shipping_address,
            recipient_name: cName.trim(),
            phone: cPhone.trim(),
            address_line1: addrLine.trim(),
            ward_or_district: addrWard.trim() || null,
            city_or_province: addrCity.trim(),
          },
          tracking_number: trackNum.trim() || null,
          tracking_url: trackUrl.trim() || null,
        },
        order.version,
        csrfToken,
      );
      onUpdated(updated);
      setShipOpen(false);
    } catch (err) {
      onApiError(err, __("Could not update shipping details."));
    } finally {
      setBusy(false);
    }
  };

  const handleRefundSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!csrfToken || !isAdmin || busy) return;
    setBusy(true);
    try {
      const restockItems = Object.entries(restockMap)
        .filter(([, qty]) => qty > 0)
        .map(([id, qty]) => ({ order_item_id: Number(id), qty }));
      const amtMinor = majorStrToMinor(refundAmount, currencyDecimals);
      const updated = await updateCommerceOrderPayment(
        order.id,
        {
          action: 'mark_refunded',
          amount_minor: amtMinor > 0 ? amtMinor : undefined,
          note: refundNote.trim() || null,
          restock_items: restockItems.length > 0 ? restockItems : undefined,
        },
        order.version,
        csrfToken,
      );
      onUpdated(updated);
      setRefundOpen(false);
    } catch (err) {
      onApiError(err, __("Could not process refund."));
    } finally {
      setBusy(false);
    }
  };

  const handleResend = async (kind: 'confirmation' | 'shipped' | 'digital_delivery') => {
    if (!csrfToken || busy) return;
    setBusy(true);
    setEmailNotice(null);
    try {
      const updated = await resendOrderEmail(order.id, kind, csrfToken);
      onUpdated(updated);
      setEmailNotice(__("Order email queued (delivery depends on configured Email settings)."));
    } catch (err) {
      onApiError(err, __("Could not queue order email."));
    } finally {
      setBusy(false);
    }
  };

  return (
    <AdminSubPanel as="section" className="space-y-4" data-testid="order-ops-panel">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <h3 className="text-sm font-semibold text-zinc-900">{__("Documents, Shipping & Notifications")}</h3>
        <div className="flex flex-wrap items-center gap-2">
          <a
            href={orderPrintUrl(order.id, 'invoice')}
            target="_blank"
            rel="noopener noreferrer"
            data-testid="order-print-invoice"
            className="inline-flex h-8 items-center rounded-md border border-zinc-300 bg-white px-2.5 text-xs font-medium text-zinc-800 hover:bg-zinc-50"
          >
            {__("Print Invoice")}
          </a>
          <a
            href={orderPrintUrl(order.id, 'packing_slip')}
            target="_blank"
            rel="noopener noreferrer"
            data-testid="order-print-packing"
            className="inline-flex h-8 items-center rounded-md border border-zinc-300 bg-white px-2.5 text-xs font-medium text-zinc-800 hover:bg-zinc-50"
          >
            {__("Packing Slip")}
          </a>
          {order.fulfillment_status !== 'cancelled' && (
            <AdminButton variant="secondary" size="sm" disabled={!csrfToken} onClick={openShippingModal} data-testid="order-edit-shipping-btn">
              {__("Edit Shipping")}
            </AdminButton>
          )}
          {isAdmin && (order.payment_status === 'paid' || order.payment_status === 'partially_refunded') && (
            <AdminButton variant="danger" size="sm" disabled={!csrfToken} onClick={openRefundModal} data-testid="order-open-refund-btn">
              {__("Partial / Full Refund")}
            </AdminButton>
          )}
        </div>
      </div>

      {refunded_minor > 0 && (
        <div className="text-xs text-zinc-700">
          {__("Refunded to date: {{amount}}", { amount: formatCommerceMoney(refunded_minor, currency) })}
        </div>
      )}

      {order.customer_email && csrfToken && (
        <div className="space-y-2 border-t border-zinc-200 pt-3">
          <div className="flex flex-wrap items-center gap-2">
            <span className="text-xs font-medium text-zinc-600">{__("Resend email:")}</span>
            <AdminButton variant="secondary" size="sm" loading={busy} onClick={() => void handleResend('confirmation')}>{__("Confirmation")}</AdminButton>
            <AdminButton variant="secondary" size="sm" loading={busy} onClick={() => void handleResend('shipped')}>{__("Shipping update")}</AdminButton>
            {digital_grants.some(g => !g.revoked) && (
              <AdminButton variant="secondary" size="sm" loading={busy} onClick={() => void handleResend('digital_delivery')}>{__("Digital links")}</AdminButton>
            )}
          </div>
          {emailNotice && <AdminAlert tone="info">{emailNotice}</AdminAlert>}
        </div>
      )}

      {digital_grants.length > 0 && (
        <div className="border-t border-zinc-100 pt-3 space-y-1.5">
          <div className="text-xs font-semibold text-zinc-700">{__("Digital Download Grants")}</div>
          {digital_grants.map(g => {
            const grantTitle = g.title_snapshot;
            const grantCount = g.max_downloads != null ? `${g.download_count} / ${g.max_downloads}` : String(g.download_count);
            return (
              <div key={g.id} className="flex items-center justify-between text-xs text-zinc-700">
                <span>{grantTitle} ({g.filename_snapshot})</span>
                <div className="flex items-center gap-2">
                  <span>{grantCount}</span>
                  <AdminBadge tone={g.revoked ? 'danger' : 'success'}>
                    {g.revoked ? __("Revoked") : __("Active")}
                  </AdminBadge>
                </div>
              </div>
            );
          })}
        </div>
      )}

      {shipOpen && (
        <ModalDialog testId="order-shipping-modal" title={__("Edit Customer & Shipping")} onClose={() => setShipOpen(false)} busy={busy}>
          <form onSubmit={e => void handleShippingSubmit(e)} className="space-y-3">
            <ModalDialogHeader title={__("Edit Customer & Shipping")} onClose={() => setShipOpen(false)} busy={busy} />
            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
              <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
                <span>{__("Recipient name")}</span>
                <input type="text" required value={cName} onChange={e => setCName(e.target.value)} className={ADMIN_CONTROL_CLASS} />
              </label>
              <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
                <span>{__("Phone")}</span>
                <input type="text" required value={cPhone} onChange={e => setCPhone(e.target.value)} className={ADMIN_CONTROL_CLASS} />
              </label>
              <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
                <span>{__("Email")}</span>
                <input type="email" value={cEmail} onChange={e => setCEmail(e.target.value)} className={ADMIN_CONTROL_CLASS} />
              </label>
              <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
                <span>{__("Ward / District")}</span>
                <input type="text" value={addrWard} onChange={e => setAddrWard(e.target.value)} className={ADMIN_CONTROL_CLASS} />
              </label>
              <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
                <span>{orderRequiresShipping ? __("City / Province") : __("City / Province (optional)")}</span>
                <input type="text" required={orderRequiresShipping} value={addrCity} onChange={e => setAddrCity(e.target.value)} className={ADMIN_CONTROL_CLASS} />
              </label>
            </div>
            <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
              <span>{orderRequiresShipping ? __("Street address") : __("Street address (optional)")}</span>
              <input type="text" required={orderRequiresShipping} value={addrLine} onChange={e => setAddrLine(e.target.value)} className={ADMIN_CONTROL_CLASS} />
            </label>
            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
              <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
                <span>{__("Tracking number")}</span>
                <input type="text" value={trackNum} onChange={e => setTrackNum(e.target.value)} className={ADMIN_CONTROL_CLASS} />
              </label>
              <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
                <span>{__("Tracking URL (HTTPS)")}</span>
                <input type="url" value={trackUrl} onChange={e => setTrackUrl(e.target.value)} className={ADMIN_CONTROL_CLASS} />
              </label>
            </div>
            <div className="flex justify-end gap-2 pt-2">
              <AdminButton variant="secondary" onClick={() => setShipOpen(false)}>{__("Cancel")}</AdminButton>
              <AdminButton variant="primary" type="submit" loading={busy}>{__("Save Changes")}</AdminButton>
            </div>
          </form>
        </ModalDialog>
      )}

      {refundOpen && (
        <ModalDialog testId="order-refund-modal" title={__("Refund & Restock Items")} onClose={() => setRefundOpen(false)} busy={busy}>
          <form onSubmit={e => void handleRefundSubmit(e)} className="space-y-4">
            <ModalDialogHeader title={__("Refund & Restock Items")} onClose={() => setRefundOpen(false)} busy={busy} />
            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
              <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
                <span>{__("Refund amount ({{currency}}, max {{max}})", { currency: currency.code, max: minorToMajorStr(remainingMinor, currencyDecimals) })}</span>
                <input type="number" min={currencyDecimals > 0 ? '0.01' : 1} step={currencyDecimals > 0 ? '0.01' : 1} max={minorToMajorStr(remainingMinor, currencyDecimals)} value={refundAmount} onChange={e => setRefundAmount(e.target.value)} className={ADMIN_CONTROL_CLASS} data-testid="refund-amount-input" />
              </label>
              <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
                <span>{__("Refund reason")}</span>
                <input type="text" value={refundNote} onChange={e => setRefundNote(e.target.value)} className={ADMIN_CONTROL_CLASS} />
              </label>
            </div>
            <div className="space-y-2">
              <div className="text-xs font-semibold text-zinc-700">{__("Restock quantities per line item")}</div>
              {items.map(it => {
                const maxRestock = Math.max(0, it.qty - (it.restocked_qty ?? 0));
                const itTitle = it.product_title_snapshot;
                return (
                  <div key={it.id} className="flex items-center justify-between gap-2 text-xs">
                    <span>{itTitle} ({__("Remaining: {{qty}}", { qty: maxRestock })})</span>
                    <input
                      type="number"
                      min={0}
                      max={maxRestock}
                      disabled={maxRestock === 0}
                      value={restockMap[it.id] ?? 0}
                      aria-label={itTitle}
                      onChange={e => setRestockMap(prev => ({ ...prev, [it.id]: Math.max(0, Math.min(maxRestock, Number(e.target.value) || 0)) }))}
                      className="h-8 w-20 rounded-md border border-zinc-300 bg-white px-2 text-xs text-zinc-900 focus:border-od-accent focus:outline-none"
                    />
                  </div>
                );
              })}
            </div>
            <div className="flex justify-end gap-2">
              <AdminButton variant="secondary" onClick={() => setRefundOpen(false)}>{__("Cancel")}</AdminButton>
              <AdminButton variant="danger" type="submit" loading={busy} data-testid="confirm-refund-btn">{__("Confirm Refund")}</AdminButton>
            </div>
          </form>
        </ModalDialog>
      )}
    </AdminSubPanel>
  );
};
