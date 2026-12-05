import React, { useCallback, useEffect, useState } from 'react';
import { __ } from '../../i18n/index.tsx';
import { AdminBadge, AdminTabs } from '../../components/AdminPrimitives.tsx';
import { formatCommerceMoney } from '../../api/commerce.ts';
import {
  getCommerceOverview,
  type CommerceOverviewDto,
  type OverviewRange,
} from '../../api/commercePhase2.ts';

interface CommerceOverviewPageProps {
  onNavigateHash: (hash: string) => void;
  onApiError: (error: unknown, fallback: string) => void;
}

export const CommerceOverviewPage: React.FC<CommerceOverviewPageProps> = ({
  onNavigateHash,
  onApiError,
}) => {
  const [range, setRange] = useState<OverviewRange>('30d');
  const [data, setData] = useState<CommerceOverviewDto | null>(null);
  const [loading, setLoading] = useState(true);

  const load = useCallback(async () => {
    setLoading(true);
    try {
      const dto = await getCommerceOverview(range);
      setData(dto);
    } catch (err) {
      onApiError(err, __("Could not load commerce overview."));
    } finally {
      setLoading(false);
    }
  }, [range, onApiError]);

  useEffect(() => {
    void load();
  }, [load]);

  const series = data?.series ?? [];
  const maxRev = Math.max(1, ...series.map(pt => pt.revenue_minor));
  const chartW = Math.max(320, series.length * 24);
  const chartH = 140;

  return (
    <div className="space-y-6" data-testid="commerce-overview-page">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-xl font-semibold text-zinc-950">{__("Store Overview")}</h2>
          <p className="text-sm text-zinc-600">{__("Net revenue, fulfillment backlog, stock alerts, and recent store activity.")}</p>
        </div>
        <AdminTabs
          ariaLabel={__("Overview date range")}
          testId="commerce-overview-range"
          activeId={range}
          onChange={id => setRange(id as OverviewRange)}
          tabs={[
            { id: '7d', label: __("7 days") },
            { id: '30d', label: __("30 days") },
            { id: '90d', label: __("90 days") },
            { id: 'all', label: __("All time") },
          ]}
        />
      </div>

      {loading || !data ? (
        <p className="text-sm text-zinc-500">{__("Loading store overview…")}</p>
      ) : (
        <>
          <div className="grid grid-cols-2 gap-4 lg:grid-cols-5">
            <div className="rounded-xl border border-zinc-200 bg-white p-4">
              <div className="text-xs text-zinc-500">{__("Net revenue")}</div>
              <div className="mt-1 text-lg font-semibold text-zinc-950" data-testid="overview-net-revenue">
                {formatCommerceMoney(data.net_revenue_minor, data.currency)}
              </div>
              <div className="mt-0.5 text-xs text-zinc-500">{__("Paid orders: {{count}}", { count: data.paid_orders_count })}</div>
            </div>
            <div className="rounded-xl border border-zinc-200 bg-white p-4">
              <div className="text-xs text-zinc-500">{__("Total orders")}</div>
              <div className="mt-1 text-lg font-semibold text-zinc-950">{data.orders_count}</div>
              <div className="mt-0.5 text-xs text-zinc-500">{__("Pending payment: {{count}}", { count: data.pending_payment_count })}</div>
            </div>
            <div className="rounded-xl border border-zinc-200 bg-white p-4">
              <div className="text-xs text-zinc-500">{__("Awaiting fulfillment")}</div>
              <div className="mt-1 text-lg font-semibold text-zinc-950">{data.awaiting_fulfillment_count}</div>
            </div>
            <div className="rounded-xl border border-zinc-200 bg-white p-4">
              <div className="text-xs text-zinc-500">{__("Low stock variants")}</div>
              <div className="mt-1 text-lg font-semibold text-amber-700">{data.low_stock_variants_count}</div>
            </div>
            <div className="rounded-xl border border-zinc-200 bg-white p-4">
              <div className="text-xs text-zinc-500">{__("Out of stock products")}</div>
              <div className="mt-1 text-lg font-semibold text-rose-700">{data.out_of_stock_products_count}</div>
            </div>
          </div>

          <section className="rounded-xl border border-zinc-200 bg-white p-5 space-y-3">
            <h3 className="text-sm font-semibold text-zinc-950">{__("Daily Revenue Trend")}</h3>
            {series.length === 0 ? (
              <p className="text-xs text-zinc-500">{__("No paid orders in this period yet.")}</p>
            ) : (
              <div className="overflow-x-auto">
                <svg
                  viewBox={`0 0 ${chartW} ${chartH}`}
                  className="h-36 w-full min-w-[320px]"
                  role="img"
                  aria-label={__("Daily net revenue chart")}
                  data-testid="overview-revenue-chart"
                >
                  {series.map((pt, idx) => {
                    const barW = Math.max(10, Math.floor((chartW - 16) / series.length) - 4);
                    const barH = Math.max(4, Math.round((pt.revenue_minor / maxRev) * (chartH - 28)));
                    const x = 8 + idx * ((chartW - 16) / series.length);
                    const y = chartH - 18 - barH;
                    const tip = `${pt.date}: ${formatCommerceMoney(pt.revenue_minor, data.currency)}`;
                    return (
                      <g key={pt.date}>
                        <rect x={x} y={y} width={barW} height={barH} rx={3} className="fill-od-accent/85">
                          <title>{tip}</title>
                        </rect>
                      </g>
                    );
                  })}
                </svg>
              </div>
            )}
          </section>

          <div className="grid grid-cols-1 gap-6 lg:grid-cols-2">
            <section className="rounded-xl border border-zinc-200 bg-white p-5 space-y-3">
              <h3 className="text-sm font-semibold text-zinc-950">{__("Top Products")}</h3>
              {data.top_products.length === 0 ? (
                <p className="text-xs text-zinc-500">{__("No sales recorded yet.")}</p>
              ) : (
                <div className="overflow-x-auto">
                  <table className="w-full min-w-[340px] text-left text-xs">
                    <thead className="border-b border-zinc-200 text-zinc-500">
                      <tr>
                        <th className="py-2">{__("Product")}</th>
                        <th className="py-2 text-right">{__("Sold")}</th>
                        <th className="py-2 text-right">{__("Revenue")}</th>
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-zinc-100">
                      {data.top_products.map((tp, idx) => {
                        const prodTitle = tp.title;
                        return (
                          <tr key={idx}>
                            <td className="py-2 font-medium text-zinc-900">
                              {tp.entry_id ? (
                                <a
                                  href={`#/cpt/product/${tp.entry_id}/edit`}
                                  onClick={e => { e.preventDefault(); onNavigateHash(`#/cpt/product/${tp.entry_id}/edit`); }}
                                  className="hover:text-od-accent"
                                >
                                  {prodTitle}
                                </a>
                              ) : prodTitle}
                            </td>
                            <td className="py-2 text-right">{tp.qty_sold}</td>
                            <td className="py-2 text-right font-semibold">{formatCommerceMoney(tp.revenue_minor, data.currency)}</td>
                          </tr>
                        );
                      })}
                    </tbody>
                  </table>
                </div>
              )}
            </section>

            <section className="rounded-xl border border-zinc-200 bg-white p-5 space-y-3">
              <h3 className="text-sm font-semibold text-zinc-950">{__("Low Stock Variants (1-5 units)")}</h3>
              {data.low_stock_variants.length === 0 ? (
                <p className="text-xs text-zinc-500">{__("No low stock alerts right now.")}</p>
              ) : (
                <div className="overflow-x-auto">
                  <table className="w-full min-w-[340px] text-left text-xs">
                    <thead className="border-b border-zinc-200 text-zinc-500">
                      <tr>
                        <th className="py-2">{__("Variant")}</th>
                        <th className="py-2">{__("SKU")}</th>
                        <th className="py-2 text-right">{__("Stock")}</th>
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-zinc-100">
                      {data.low_stock_variants.map(v => {
                        const pHeading = v.product_title;
                        const vSub = v.variant_title;
                        return (
                          <tr key={v.variant_id}>
                            <td className="py-2">
                              <a
                                href={`#/cpt/product/${v.entry_id}/edit`}
                                onClick={e => { e.preventDefault(); onNavigateHash(`#/cpt/product/${v.entry_id}/edit`); }}
                                className="font-medium text-zinc-900 hover:text-od-accent"
                              >
                                {pHeading}
                              </a>
                              <div className="text-zinc-500">{vSub}</div>
                            </td>
                            <td className="py-2 font-mono text-zinc-600">{v.sku ?? '-'}</td>
                            <td className="py-2 text-right">
                              <AdminBadge tone="warning">{v.stock_qty}</AdminBadge>
                            </td>
                          </tr>
                        );
                      })}
                    </tbody>
                  </table>
                </div>
              )}
            </section>
          </div>

          <section className="rounded-xl border border-zinc-200 bg-white p-5 space-y-3">
            <div className="flex items-center justify-between">
              <h3 className="text-sm font-semibold text-zinc-950">{__("Recent Orders")}</h3>
              <a
                href="#/commerce/orders"
                onClick={e => { e.preventDefault(); onNavigateHash('#/commerce/orders'); }}
                className="text-xs font-medium text-od-accent hover:underline"
              >
                {__("View all orders →")}
              </a>
            </div>
            {data.recent_orders.length === 0 ? (
              <p className="text-xs text-zinc-500">{__("No orders yet.")}</p>
            ) : (
              <div className="overflow-x-auto">
                <table className="w-full min-w-[520px] text-left text-xs">
                  <thead className="border-b border-zinc-200 text-zinc-500">
                    <tr>
                      <th className="py-2">{__("Order")}</th>
                      <th className="py-2">{__("Customer")}</th>
                      <th className="py-2">{__("Payment")}</th>
                      <th className="py-2">{__("Fulfillment")}</th>
                      <th className="py-2 text-right">{__("Total")}</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-zinc-100">
                    {data.recent_orders.map(o => {
                      const buyer = o.customer_name;
                      const payState = o.payment_status;
                      const fulState = o.fulfillment_status;
                      return (
                        <tr key={o.id}>
                          <td className="py-2 font-mono font-semibold">
                            <a
                              href={`#/commerce/orders/${o.id}`}
                              onClick={e => { e.preventDefault(); onNavigateHash(`#/commerce/orders/${o.id}`); }}
                              className="text-od-accent hover:underline"
                            >
                              {o.order_number}
                            </a>
                          </td>
                          <td className="py-2 text-zinc-800">{buyer}</td>
                          <td className="py-2"><AdminBadge tone={payState === 'paid' ? 'success' : 'neutral'}>{payState}</AdminBadge></td>
                          <td className="py-2"><AdminBadge tone={fulState === 'delivered' ? 'success' : 'neutral'}>{fulState}</AdminBadge></td>
                          <td className="py-2 text-right font-semibold">{formatCommerceMoney(o.total_minor, data.currency)}</td>
                        </tr>
                      );
                    })}
                  </tbody>
                </table>
              </div>
            )}
          </section>
        </>
      )}
    </div>
  );
};
