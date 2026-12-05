import React, { useCallback, useEffect, useState } from 'react';
import { __ } from '../../i18n/index.tsx';
import { AdminBadge, AdminButton } from '../../components/AdminPrimitives.tsx';
import {
  formatCommerceMoney,
  getCommerceSettings,
  listCommerceOrders,
  type CurrencyConfig,
  type OrderDto,
} from '../../api/commerce.ts';
import { exportOrdersCsvUrl } from '../../api/commercePhase2.ts';

interface CommerceOrdersPageProps {
  isAdmin?: boolean;
  onNavigateHash: (hash: string) => void;
  onApiError: (error: unknown, fallback: string) => void;
}

export const CommerceOrdersPage: React.FC<CommerceOrdersPageProps> = ({
  isAdmin = false,
  onNavigateHash,
  onApiError,
}) => {
  const [items, setItems] = useState<OrderDto[]>([]);
  const [total, setTotal] = useState(0);
  const [page, setPage] = useState(1);
  const [q, setQ] = useState('');
  const [paymentStatus, setPaymentStatus] = useState('');
  const [fulfillmentStatus, setFulfillmentStatus] = useState('');
  const [currency, setCurrency] = useState<CurrencyConfig | undefined>(undefined);
  const [loading, setLoading] = useState(true);

  const load = useCallback(async () => {
    setLoading(true);
    try {
      const [res, snap] = await Promise.all([
        listCommerceOrders({
          q: q.trim() || undefined,
          payment_status: paymentStatus || undefined,
          fulfillment_status: fulfillmentStatus || undefined,
          page,
          limit: 20,
        }),
        getCommerceSettings().catch(() => null),
      ]);
      setItems(res.items);
      setTotal(res.total);
      if (snap?.settings?.currency) setCurrency(snap.settings.currency);
    } catch (err) {
      onApiError(err, __("Could not load orders."));
    } finally {
      setLoading(false);
    }
  }, [q, paymentStatus, fulfillmentStatus, page, onApiError]);

  useEffect(() => {
    void load();
  }, [load]);

  const totalPages = Math.max(1, Math.ceil(total / 20));

  return (
    <div className="space-y-5" data-testid="commerce-orders-page">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-xl font-semibold text-zinc-950">{__("Orders")}</h2>
          <p className="text-sm text-zinc-600">{__("Review customer orders, payment status, and shipping fulfillment.")}</p>
        </div>
        {isAdmin && (
          <a
            href={exportOrdersCsvUrl}
            className="inline-flex h-9 items-center rounded-md border border-zinc-300 bg-white px-3 text-sm font-medium text-zinc-700 hover:bg-zinc-50"
            data-testid="orders-export-csv"
          >
            {__("Export Orders CSV")}
          </a>
        )}
      </div>

      <div className="flex flex-wrap items-center gap-3 rounded-xl border border-zinc-200 bg-zinc-50/70 p-3">
        <input
          type="search"
          value={q}
          onChange={e => { setQ(e.target.value); setPage(1); }}
          placeholder={__("Search order #, name, phone, email…")}
          aria-label={__("Search orders")}
          className="od-input h-9 min-w-[220px] flex-1 px-3 text-sm"
        />
        <select
          value={paymentStatus}
          onChange={e => { setPaymentStatus(e.target.value); setPage(1); }}
          aria-label={__("Filter by payment status")}
          className="od-input h-9 px-3 text-sm"
        >
          <option value="">{__("All payments")}</option>
          <option value="unpaid">{__("Unpaid")}</option>
          <option value="pending">{__("Pending")}</option>
          <option value="paid">{__("Paid")}</option>
          <option value="failed">{__("Failed")}</option>
          <option value="partially_refunded">{__("Partially refunded")}</option>
          <option value="refunded">{__("Refunded")}</option>
        </select>
        <select
          value={fulfillmentStatus}
          onChange={e => { setFulfillmentStatus(e.target.value); setPage(1); }}
          aria-label={__("Filter by fulfillment status")}
          className="od-input h-9 px-3 text-sm"
        >
          <option value="">{__("All fulfillment")}</option>
          <option value="unfulfilled">{__("Unfulfilled")}</option>
          <option value="processing">{__("Processing")}</option>
          <option value="shipped">{__("Shipped")}</option>
          <option value="delivered">{__("Delivered")}</option>
          <option value="cancelled">{__("Cancelled")}</option>
          <option value="returned">{__("Returned")}</option>
        </select>
      </div>

      {loading ? (
        <p className="text-sm text-zinc-500">{__("Loading orders…")}</p>
      ) : items.length === 0 ? (
        <div className="rounded-xl border border-dashed border-zinc-300 p-8 text-center text-sm text-zinc-600">
          {__("No orders found.")}
        </div>
      ) : (
        <div className="overflow-x-auto rounded-xl border border-zinc-200 bg-white">
          <table className="w-full min-w-[640px] text-left text-sm">
            <thead className="border-b border-zinc-200 bg-zinc-50 text-xs uppercase text-zinc-500">
              <tr>
                <th className="px-4 py-3">{__("Order")}</th>
                <th className="px-4 py-3">{__("Customer")}</th>
                <th className="px-4 py-3">{__("Payment")}</th>
                <th className="px-4 py-3">{__("Fulfillment")}</th>
                <th className="px-4 py-3 text-right">{__("Total")}</th>
                <th className="px-4 py-3 text-right">{__("Date")}</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-zinc-100">
              {items.map(o => {
                const detailHash = `#/commerce/orders/${o.id}`;
                const custName = o.customer_name;
                const payTone = o.payment_status === 'paid' ? 'success' : o.payment_status === 'failed' ? 'danger' : 'warning';
                const fulTone = o.fulfillment_status === 'delivered' ? 'success' : o.fulfillment_status === 'cancelled' ? 'danger' : 'neutral';
                const payText = o.payment_status;
                const fulText = o.fulfillment_status;
                return (
                  <tr key={o.id} className="hover:bg-zinc-50/70">
                    <td className="px-4 py-3 font-mono font-semibold">
                      <a href={detailHash} onClick={e => { e.preventDefault(); onNavigateHash(detailHash); }} className="text-od-accent hover:underline">
                        {o.order_number}
                      </a>
                    </td>
                    <td className="px-4 py-3">
                      <div className="font-medium text-zinc-900">{custName}</div>
                      <div className="text-xs text-zinc-500">{o.customer_phone}</div>
                    </td>
                    <td className="px-4 py-3"><AdminBadge tone={payTone}>{payText}</AdminBadge></td>
                    <td className="px-4 py-3"><AdminBadge tone={fulTone}>{fulText}</AdminBadge></td>
                    <td className="px-4 py-3 text-right font-semibold text-zinc-900">{formatCommerceMoney(o.total_minor, currency)}</td>
                    <td className="px-4 py-3 text-right text-xs text-zinc-500">{o.created_at.slice(0, 10)}</td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      )}

      {totalPages > 1 && (
        <div className="flex items-center justify-between text-sm text-zinc-600">
          <span>{__("Page {{page}} of {{total}}", { page, total: totalPages })}</span>
          <div className="flex gap-2">
            <AdminButton variant="secondary" size="sm" disabled={page <= 1} onClick={() => setPage(p => Math.max(1, p - 1))}>{__("Previous")}</AdminButton>
            <AdminButton variant="secondary" size="sm" disabled={page >= totalPages} onClick={() => setPage(p => p + 1)}>{__("Next")}</AdminButton>
          </div>
        </div>
      )}
    </div>
  );
};
