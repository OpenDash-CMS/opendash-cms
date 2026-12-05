import React, { useCallback, useEffect, useState } from 'react';
import { __ } from '../../i18n/index.tsx';
import {
  addCommerceOrderNote,
  formatCommerceMoney,
  getCommerceOrder,
  updateCommerceOrderFulfillment,
  updateCommerceOrderPayment,
  type FulfillmentStatus,
  type OrderDetail,
  type PaymentAction,
} from '../../api/commerce.ts';
import { AdminButton } from '../../components/AdminPrimitives.tsx';
import { mediaThumbnailUrl } from '../../api/media.ts';
import { CommerceOrderOpsPanels } from './CommerceOrderOpsPanels.tsx';

interface CommerceOrderDetailPageProps {
  orderId: number;
  isAdmin: boolean;
  csrfToken: string | null;
  onNavigateHash: (hash: string) => void;
  onApiError: (error: unknown, fallback: string) => void;
}

export const CommerceOrderDetailPage: React.FC<CommerceOrderDetailPageProps> = ({
  orderId,
  isAdmin,
  csrfToken,
  onNavigateHash,
  onApiError,
}) => {
  const [detail, setDetail] = useState<OrderDetail | null>(null);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [nextFulfillment, setNextFulfillment] = useState<FulfillmentStatus>('processing');
  const [trackingNumber, setTrackingNumber] = useState('');
  const [trackingUrl, setTrackingUrl] = useState('');
  const [restock, setRestock] = useState(false);
  const [noteText, setNoteText] = useState('');
  const [internalNote, setInternalNote] = useState('');

  const load = useCallback(async () => {
    setLoading(true);
    try {
      const res = await getCommerceOrder(orderId);
      setDetail(res);
      setTrackingNumber(res.order.tracking_number ?? '');
      setTrackingUrl(res.order.tracking_url ?? '');
      setInternalNote(res.order.internal_note ?? '');
      const f = res.order.fulfillment_status;
      setNextFulfillment(
        f === 'unfulfilled' ? 'processing' : f === 'processing' ? 'shipped' : f === 'shipped' ? 'delivered' : f,
      );
    } catch (err) {
      onApiError(err, __("Could not load order details."));
    } finally {
      setLoading(false);
    }
  }, [orderId, onApiError]);

  useEffect(() => {
    void load();
  }, [load]);

  if (loading || !detail) {
    return <p className="text-sm text-zinc-500">{__("Loading order details…")}</p>;
  }

  const { order, items, events, currency, vietqr_svg, bank_transfer } = detail;
  const alreadyRestocked = events.some(
    ev => ev.event_type === 'fulfillment_changed' && Boolean((ev.meta_json as Record<string, unknown> | null)?.restocked),
  );
  const qrSrc = vietqr_svg ? `data:image/svg+xml;utf8,${encodeURIComponent(vietqr_svg)}` : null;
  const custName = order.customer_name;
  const custPhone = order.customer_phone;
  const addrLine = String(order.shipping_address.address_line1 ?? '');
  const addrCity = String(order.shipping_address.city_or_province ?? '');

  const handleFulfillment = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!csrfToken || busy) return;
    setBusy(true);
    try {
      const updated = await updateCommerceOrderFulfillment(
        order.id,
        {
          status: nextFulfillment,
          tracking_number: trackingNumber.trim() || null,
          tracking_url: trackingUrl.trim() || null,
          restock: (nextFulfillment === 'cancelled' || nextFulfillment === 'returned') && !alreadyRestocked ? restock : undefined,
        },
        order.version,
        csrfToken,
      );
      setDetail(updated);
    } catch (err) {
      onApiError(err, __("Could not update fulfillment status."));
    } finally {
      setBusy(false);
    }
  };

  const handlePayment = async (action: PaymentAction) => {
    if (!csrfToken || busy || !isAdmin) return;
    setBusy(true);
    try {
      const updated = await updateCommerceOrderPayment(order.id, { action }, order.version, csrfToken);
      setDetail(updated);
    } catch (err) {
      onApiError(err, __("Could not update payment status."));
    } finally {
      setBusy(false);
    }
  };

  const handleSaveNote = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!csrfToken || busy) return;
    setBusy(true);
    try {
      const updated = await addCommerceOrderNote(
        order.id,
        { internal_note: internalNote, message: noteText.trim() || null },
        order.version,
        csrfToken,
      );
      setNoteText('');
      setDetail(updated);
    } catch (err) {
      onApiError(err, __("Could not save order note."));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="space-y-6" data-testid="commerce-order-detail">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <AdminButton
            variant="ghost"
            size="sm"
            onClick={() => onNavigateHash('#/commerce/orders')}
          >
            {__("← Back to Orders")}
          </AdminButton>
          <h2 className="mt-1 text-xl font-bold text-zinc-950">{order.order_number}</h2>
          <p className="text-xs text-zinc-500">
            {__("Created {{date}} · Payment: {{pay}} · Fulfillment: {{ful}}", {
              date: order.created_at,
              pay: order.payment_status,
              ful: order.fulfillment_status,
            })}
          </p>
        </div>
        {isAdmin && (
          <div className="flex flex-wrap gap-2">
            {(order.payment_status === 'unpaid' || order.payment_status === 'pending' || order.payment_status === 'failed') && (
              <button
                type="button"
                disabled={busy || !csrfToken}
                data-testid="order-mark-paid"
                onClick={() => void handlePayment('mark_paid')}
                className="rounded-md bg-emerald-600 px-3.5 py-2 text-xs font-semibold text-white hover:bg-emerald-700 disabled:opacity-50"
              >
                {__("Mark Paid")}
              </button>
            )}
            {(order.payment_status === 'unpaid' || order.payment_status === 'pending') && (
              <button
                type="button"
                disabled={busy || !csrfToken}
                onClick={() => void handlePayment('mark_failed')}
                className="rounded-md border border-rose-300 px-3.5 py-2 text-xs font-semibold text-rose-700"
              >
                {__("Mark Failed")}
              </button>
            )}
            {(order.payment_status === 'paid' || order.payment_status === 'partially_refunded') && (
              <AdminButton
                variant="secondary"
                size="sm"
                disabled={busy || !csrfToken}
                onClick={() => void handlePayment('mark_refunded')}
              >
                {__("Mark Refunded")}
              </AdminButton>
            )}
          </div>
        )}
      </div>

      <CommerceOrderOpsPanels
        detail={detail}
        csrfToken={csrfToken}
        isAdmin={isAdmin}
        onUpdated={setDetail}
        onApiError={onApiError}
      />

      <div className="grid grid-cols-1 gap-6 lg:grid-cols-12">
        <div className="space-y-6 lg:col-span-8">
          <section className="rounded-xl border border-zinc-200 bg-white p-5 space-y-3">
            <h3 className="text-sm font-semibold text-zinc-900">{__("Order Items")}</h3>
            <div className="divide-y divide-zinc-100 text-sm">
              {items.map(it => {
                const itTitle = it.product_title_snapshot;
                return (
                  <div key={it.id} className="flex items-center justify-between gap-3 py-2.5">
                    <div className="flex items-center gap-3 min-w-0">
                      {it.image_media_id_snapshot && (
                        <img
                          src={mediaThumbnailUrl(it.image_media_id_snapshot)}
                          alt={itTitle}
                          className="h-10 w-10 rounded border border-zinc-200 object-cover"
                        />
                      )}
                      <div className="min-w-0">
                        <div className="font-medium text-zinc-900 truncate">{itTitle}</div>
                        <div className="text-xs text-zinc-500">
                          {it.variant_title_snapshot ?? ''} {it.sku_snapshot ?? ''} × {it.qty}
                        </div>
                      </div>
                    </div>
                    <div className="font-semibold text-zinc-900 shrink-0">
                      {formatCommerceMoney(it.line_total_minor, currency)}
                    </div>
                  </div>
                );
              })}
            </div>
            <dl className="space-y-1 border-t border-zinc-200 pt-3 text-sm">
              <div className="flex justify-between"><dt>{__("Subtotal")}</dt><dd>{formatCommerceMoney(order.subtotal_minor, currency)}</dd></div>
              {order.discount_minor > 0 && <div className="flex justify-between"><dt>{__("Discount")}</dt><dd>-{formatCommerceMoney(order.discount_minor, currency)}</dd></div>}
              <div className="flex justify-between"><dt>{__("Shipping")}</dt><dd>{formatCommerceMoney(order.shipping_minor, currency)}</dd></div>
              {order.tax_minor > 0 && <div className="flex justify-between"><dt>{__("Tax")}</dt><dd>{formatCommerceMoney(order.tax_minor, currency)}</dd></div>}
              <div className="flex justify-between border-t border-zinc-200 pt-2 text-base font-bold"><dt>{__("Total")}</dt><dd>{formatCommerceMoney(order.total_minor, currency)}</dd></div>
            </dl>
          </section>

          <section className="rounded-xl border border-zinc-200 bg-white p-5 space-y-3">
            <h3 className="text-sm font-semibold text-zinc-900">{__("Fulfillment")}</h3>
            <form onSubmit={e => void handleFulfillment(e)} className="grid grid-cols-1 gap-3 sm:grid-cols-3">
              <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
                <span>{__("Next status")}</span>
                <select
                  value={nextFulfillment}
                  onChange={e => setNextFulfillment(e.target.value as FulfillmentStatus)}
                  data-testid="order-fulfillment-select"
                  className="h-9 rounded-md border border-zinc-300 px-3 text-sm"
                >
                  <option value="processing">{__("Processing")}</option>
                  <option value="shipped">{__("Shipped")}</option>
                  <option value="delivered">{__("Delivered")}</option>
                  <option value="cancelled">{__("Cancelled")}</option>
                  <option value="returned">{__("Returned")}</option>
                </select>
              </label>
              <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
                <span>{__("Tracking number")}</span>
                <input
                  type="text"
                  value={trackingNumber}
                  onChange={e => setTrackingNumber(e.target.value)}
                  data-testid="order-tracking-number"
                  className="h-9 rounded-md border border-zinc-300 px-3 text-sm"
                />
              </label>
              <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
                <span>{__("Tracking URL")}</span>
                <input
                  type="url"
                  value={trackingUrl}
                  onChange={e => setTrackingUrl(e.target.value)}
                  className="h-9 rounded-md border border-zinc-300 px-3 text-sm"
                />
              </label>
              {(nextFulfillment === 'cancelled' || nextFulfillment === 'returned') && (
                <label className="flex items-center gap-2 text-xs text-zinc-700 sm:col-span-3">
                  <input
                    type="checkbox"
                    checked={alreadyRestocked || restock}
                    disabled={alreadyRestocked}
                    onChange={e => setRestock(e.target.checked)}
                  />
                  <span>{alreadyRestocked ? __("Inventory already restocked") : __("Restock item quantities to inventory")}</span>
                </label>
              )}
              <div className="sm:col-span-3">
                <button
                  type="submit"
                  disabled={busy || !csrfToken}
                  data-testid="order-fulfillment-submit"
                  className="inline-flex h-9 items-center rounded-md bg-od-accent px-4 text-sm font-medium text-white hover:bg-od-accent-hover disabled:opacity-50"
                >
                  {__("Update Fulfillment")}
                </button>
              </div>
            </form>
          </section>

          <section className="rounded-xl border border-zinc-200 bg-white p-5 space-y-3">
            <h3 className="text-sm font-semibold text-zinc-900">{__("Order Timeline & Internal Notes")}</h3>
            <form onSubmit={e => void handleSaveNote(e)} className="space-y-3">
              <textarea
                rows={2}
                value={internalNote}
                onChange={e => setInternalNote(e.target.value)}
                placeholder={__("Internal note pinned to this order…")}
                className="w-full rounded-md border border-zinc-300 p-2.5 text-sm"
              />
              <div className="flex gap-2">
                <input
                  type="text"
                  value={noteText}
                  onChange={e => setNoteText(e.target.value)}
                  placeholder={__("Add timeline log message…")}
                  className="h-9 flex-1 rounded-md border border-zinc-300 px-3 text-sm"
                />
                <button
                  type="submit"
                  disabled={busy || !csrfToken}
                  className="rounded-md border border-zinc-300 px-3.5 text-sm font-medium text-zinc-800"
                >
                  {__("Save Note")}
                </button>
              </div>
            </form>
            <ul className="divide-y divide-zinc-100 text-xs">
              {events.map(ev => {
                const evMsg = ev.message;
                return (
                  <li key={ev.id} className="py-2">
                    <span className="font-semibold text-zinc-900">{ev.actor_label}</span>
                    <span className="mx-1.5 text-zinc-400">·</span>
                    <span className="text-zinc-500">{ev.created_at}</span>
                    <p className="mt-0.5 text-zinc-700">{evMsg}</p>
                  </li>
                );
              })}
            </ul>
          </section>
        </div>

        <aside className="space-y-4 lg:col-span-4">
          <section className="rounded-xl border border-zinc-200 bg-white p-5 space-y-2 text-sm">
            <h3 className="font-semibold text-zinc-900">{__("Customer & Shipping")}</h3>
            <p className="font-medium text-zinc-900">{custName}</p>
            <p className="text-zinc-600">{custPhone}</p>
            {order.customer_email && <p className="text-zinc-600">{order.customer_email}</p>}
            <p className="pt-1 text-zinc-700">{addrLine}</p>
            <p className="text-zinc-700">{addrCity}</p>
            {order.customer_note && (
              <p className="rounded bg-zinc-50 p-2 text-xs text-zinc-700">{order.customer_note}</p>
            )}
          </section>

          {bank_transfer && qrSrc && (
            <section className="rounded-xl border border-zinc-200 bg-white p-5 space-y-3 text-sm">
              <h3 className="font-semibold text-zinc-900">{__("VietQR Transfer Preview")}</h3>
              <img src={qrSrc} alt={__("VietQR payment code")} className="mx-auto h-44 w-44 rounded border border-zinc-200" />
              <div className="text-xs text-zinc-600 space-y-1">
                <p>{bank_transfer.bank_name} ({bank_transfer.bank_bin})</p>
                <p>{bank_transfer.account_number} — {bank_transfer.account_name}</p>
                <p className="font-mono font-semibold text-zinc-900">{bank_transfer.transfer_note}</p>
              </div>
            </section>
          )}
        </aside>
      </div>
    </div>
  );
};
