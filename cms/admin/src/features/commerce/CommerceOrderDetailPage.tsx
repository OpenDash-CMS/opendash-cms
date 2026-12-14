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
import {
  ADMIN_CHECKBOX_CLASS,
  ADMIN_CONTROL_CLASS,
  AdminBadge,
  AdminButton,
  AdminSubPanel,
} from '../../components/AdminPrimitives.tsx';
import { mediaThumbnailUrl } from '../../api/media.ts';
import { CommerceOrderOpsPanels } from './CommerceOrderOpsPanels.tsx';
import {
  allowedNextFulfillmentStatuses,
  formatAdminDateTime,
  fulfillmentStatusInline,
  fulfillmentStatusLabel,
  fulfillmentStatusTone,
  paymentStatusInline,
  paymentStatusLabel,
  paymentStatusTone,
} from './commerceLabels.ts';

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
      const allowed = allowedNextFulfillmentStatuses(f);
      if (allowed.length > 0) setNextFulfillment(allowed[0]);
    } catch (err) {
      onApiError(err, __("Could not load order details."));
    } finally {
      setLoading(false);
    }
  }, [orderId, onApiError]);

  useEffect(() => {
    void load();
  }, [load]);

  useEffect(() => {
    if (!detail) return;
    const allowed = allowedNextFulfillmentStatuses(detail.order.fulfillment_status);
    if (allowed.length > 0 && !allowed.includes(nextFulfillment)) {
      setNextFulfillment(allowed[0]);
    }
  }, [detail, nextFulfillment]);

  if (loading || !detail) {
    return <p className="text-sm text-zinc-500">{__("Loading order details…")}</p>;
  }

  const { order, items, events, currency, vietqr_svg, bank_transfer, refunded_minor = 0, tax_label } = detail;
  const allowedFulfillments = allowedNextFulfillmentStatuses(order.fulfillment_status);
  const alreadyRestocked = events.some(
    ev => ev.event_type === 'fulfillment_changed' && Boolean((ev.meta_json as Record<string, unknown> | null)?.restocked),
  );
  const qrSrc = vietqr_svg ? `data:image/svg+xml;utf8,${encodeURIComponent(vietqr_svg)}` : null;
  const custName = order.customer_name;
  const custPhone = order.customer_phone;
  const addrLine = String(order.shipping_address.address_line1 ?? '');
  const addrWard = String(order.shipping_address.ward_or_district ?? '');
  const addrCity = String(order.shipping_address.city_or_province ?? '');
  const netPaidMinor = Math.max(0, order.total_minor - refunded_minor);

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
          <div className="mt-1 flex flex-wrap items-center gap-2">
            <h2 className="text-2xl font-bold tracking-tight text-zinc-950">{order.order_number}</h2>
            <AdminBadge tone={paymentStatusTone(order.payment_status)}>{paymentStatusLabel(order.payment_status)}</AdminBadge>
            <AdminBadge tone={fulfillmentStatusTone(order.fulfillment_status)}>{fulfillmentStatusLabel(order.fulfillment_status)}</AdminBadge>
          </div>
          <p className="text-xs text-zinc-500">
            {__("Created {{date}} · Payment: {{pay}} · Fulfillment: {{ful}}", {
              date: formatAdminDateTime(order.created_at),
              pay: paymentStatusInline(order.payment_status),
              ful: fulfillmentStatusInline(order.fulfillment_status),
            })}
          </p>
        </div>
        {isAdmin && (
          <div className="flex flex-wrap gap-2">
            {(order.payment_status === 'unpaid' || order.payment_status === 'pending' || order.payment_status === 'failed') && (
              <AdminButton
                variant="primary"
                size="sm"
                loading={busy}
                disabled={!csrfToken}
                data-testid="order-mark-paid"
                onClick={() => void handlePayment('mark_paid')}
              >
                {__("Mark Paid")}
              </AdminButton>
            )}
            {(order.payment_status === 'unpaid' || order.payment_status === 'pending') && (
              <AdminButton
                variant="danger"
                size="sm"
                loading={busy}
                disabled={!csrfToken}
                onClick={() => void handlePayment('mark_failed')}
              >
                {__("Mark Failed")}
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
          <section className="border-t border-zinc-200 pt-5 space-y-3">
            <h3 className="text-sm font-semibold text-zinc-900">{__("Order Items")}</h3>
            <div className="divide-y divide-zinc-100 rounded-lg border border-zinc-200 bg-white px-4 text-sm">
              {items.map(it => {
                const itTitle = it.product_title_snapshot;
                const showVariant = it.variant_title_snapshot && it.variant_title_snapshot !== 'Default';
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
                          {showVariant ? `${it.variant_title_snapshot} ` : ''}{it.sku_snapshot ?? ''} × {it.qty}
                        </div>
                      </div>
                    </div>
                    <div className="font-semibold text-zinc-900 shrink-0 tabular-nums">
                      {formatCommerceMoney(it.line_total_minor, currency)}
                    </div>
                  </div>
                );
              })}
            </div>
            <dl className="space-y-1 pt-2 text-sm">
              <div className="flex justify-between"><dt>{__("Subtotal")}</dt><dd className="tabular-nums">{formatCommerceMoney(order.subtotal_minor, currency)}</dd></div>
              {order.discount_minor > 0 && <div className="flex justify-between"><dt>{__("Discount")}</dt><dd className="tabular-nums">-{formatCommerceMoney(order.discount_minor, currency)}</dd></div>}
              <div className="flex justify-between"><dt>{__("Shipping")}</dt><dd className="tabular-nums">{formatCommerceMoney(order.shipping_minor, currency)}</dd></div>
              {order.tax_minor > 0 && (
                <div className="flex justify-between">
                  <dt>{tax_label ? __("Tax ({{label}})", { label: tax_label }) : __("Tax")}</dt>
                  <dd className="tabular-nums">{formatCommerceMoney(order.tax_minor, currency)}</dd>
                </div>
              )}
              <div className="flex justify-between border-t border-zinc-200 pt-2 text-base font-bold"><dt>{__("Total")}</dt><dd className="tabular-nums">{formatCommerceMoney(order.total_minor, currency)}</dd></div>
              {refunded_minor > 0 && (
                <>
                  <div className="flex justify-between text-rose-700"><dt>{__("Refunded")}</dt><dd className="tabular-nums">-{formatCommerceMoney(refunded_minor, currency)}</dd></div>
                  <div className="flex justify-between font-semibold text-zinc-950"><dt>{__("Net Paid")}</dt><dd className="tabular-nums">{formatCommerceMoney(netPaidMinor, currency)}</dd></div>
                </>
              )}
            </dl>
          </section>

          <section className="border-t border-zinc-200 pt-5 space-y-3">
            <h3 className="text-sm font-semibold text-zinc-900">{__("Fulfillment")}</h3>
            {allowedFulfillments.length === 0 ? (
              <p className="text-xs text-zinc-500" data-testid="order-fulfillment-terminal">
                {__("Order fulfillment is in terminal status ({{status}}).", { status: fulfillmentStatusInline(order.fulfillment_status) })}
              </p>
            ) : (
            <form onSubmit={e => void handleFulfillment(e)} className="grid grid-cols-1 gap-3 sm:grid-cols-3">
              <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
                <span>{__("Next status")}</span>
                <select
                  className={ADMIN_CONTROL_CLASS}
                  value={nextFulfillment}
                  onChange={e => setNextFulfillment(e.target.value as FulfillmentStatus)}
                  data-testid="order-fulfillment-select"
                >
                  {allowedFulfillments.map(st => (
                    <option key={st} value={st}>{fulfillmentStatusLabel(st)}</option>
                  ))}
                </select>
              </label>
              <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
                <span>{__("Tracking number")}</span>
                <input
                  type="text"
                  value={trackingNumber}
                  onChange={e => setTrackingNumber(e.target.value)}
                  data-testid="order-tracking-number"
                  className={ADMIN_CONTROL_CLASS}
                />
              </label>
              <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
                <span>{__("Tracking URL")}</span>
                <input
                  type="url"
                  value={trackingUrl}
                  onChange={e => setTrackingUrl(e.target.value)}
                  className={ADMIN_CONTROL_CLASS}
                />
              </label>
              {(nextFulfillment === 'cancelled' || nextFulfillment === 'returned') && (
                <label className="flex items-center gap-2 text-xs text-zinc-700 sm:col-span-3">
                  <input
                    type="checkbox"
                    className={ADMIN_CHECKBOX_CLASS}
                    checked={alreadyRestocked || restock}
                    disabled={alreadyRestocked}
                    onChange={e => setRestock(e.target.checked)}
                  />
                  <span>{alreadyRestocked ? __("Inventory already restocked") : __("Restock item quantities to inventory")}</span>
                </label>
              )}
              <div className="sm:col-span-3">
                <AdminButton
                  type="submit"
                  variant="primary"
                  size="md"
                  loading={busy}
                  disabled={!csrfToken}
                  data-testid="order-fulfillment-submit"
                >
                  {__("Update Fulfillment")}
                </AdminButton>
              </div>
            </form>
            )}
          </section>

          <section className="border-t border-zinc-200 pt-5 space-y-3">
            <h3 className="text-sm font-semibold text-zinc-900">{__("Order Timeline & Internal Notes")}</h3>
            <form onSubmit={e => void handleSaveNote(e)} className="space-y-3">
              <textarea
                rows={2}
                className="w-full rounded-md border border-zinc-300 bg-white p-2.5 text-sm text-zinc-900 focus:border-od-accent focus:outline-none"
                value={internalNote}
                onChange={e => setInternalNote(e.target.value)}
                placeholder={__("Internal note pinned to this order…")}
              />
              <div className="flex gap-2">
                <input
                  type="text"
                  value={noteText}
                  onChange={e => setNoteText(e.target.value)}
                  placeholder={__("Add timeline log message…")}
                  className={`${ADMIN_CONTROL_CLASS} flex-1`}
                />
                <AdminButton
                  type="submit"
                  variant="secondary"
                  size="md"
                  loading={busy}
                  disabled={!csrfToken}
                >
                  {__("Save Note")}
                </AdminButton>
              </div>
            </form>
            <ul className="divide-y divide-zinc-100 text-xs">
              {events.map(ev => {
                const evMsg = ev.message;
                return (
                  <li key={ev.id} className="py-2">
                    <span className="font-semibold text-zinc-900">{ev.actor_label}</span>
                    <span className="mx-1.5 text-zinc-400">·</span>
                    <span className="text-zinc-500" title={ev.created_at}>{formatAdminDateTime(ev.created_at)}</span>
                    <p className="mt-0.5 text-zinc-700">{evMsg}</p>
                  </li>
                );
              })}
            </ul>
          </section>
        </div>

        <aside className="space-y-4 lg:col-span-4">
          <AdminSubPanel as="section" divider={false} className="space-y-2 border-t border-zinc-200 pt-5 lg:border-t-0 lg:pt-0 text-sm">
            <h3 className="font-semibold text-zinc-900">{__("Customer & Shipping")}</h3>
            <p className="font-medium text-zinc-900">{custName}</p>
            <p className="text-zinc-600">{custPhone}</p>
            {order.customer_email && <p className="text-zinc-600">{order.customer_email}</p>}
            {addrLine && <p className="pt-1 text-zinc-700">{addrLine}</p>}
            {(addrWard || addrCity) && (
              <p className="text-zinc-700">{[addrWard, addrCity].filter(Boolean).join(', ')}</p>
            )}
            {order.customer_note && (
              <p className="rounded bg-white border border-zinc-200 p-2 text-xs text-zinc-700">{order.customer_note}</p>
            )}
          </AdminSubPanel>

          {bank_transfer && qrSrc && (
            <AdminSubPanel as="section" className="space-y-3 text-sm">
              <h3 className="font-semibold text-zinc-900">{__("VietQR Transfer Preview")}</h3>
              <img src={qrSrc} alt={__("VietQR payment code")} className="mx-auto h-44 w-44 rounded border border-zinc-200 bg-white" />
              <div className="text-xs text-zinc-600 space-y-1">
                <p>{bank_transfer.bank_name} ({bank_transfer.bank_bin})</p>
                <p>{bank_transfer.account_number} — {bank_transfer.account_name}</p>
                <p className="font-mono font-semibold text-zinc-900">{bank_transfer.transfer_note}</p>
              </div>
            </AdminSubPanel>
          )}
        </aside>
      </div>
    </div>
  );
};
