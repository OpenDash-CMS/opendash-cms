import React, { useCallback, useEffect, useState } from 'react';
import { __, _x } from '../../i18n/index.tsx';
import {
  AdminBadge,
  AdminEmptyState,
  AdminPageHeader,
  AdminTabs,
} from '../../components/AdminPrimitives.tsx';
import { formatCommerceMoney } from '../../api/commerce.ts';
import {
  getCommerceOverview,
  type CommerceOverviewDto,
  type OverviewRange,
} from '../../api/commercePhase2.ts';
import {
  fulfillmentStatusLabel,
  fulfillmentStatusTone,
  paymentStatusLabel,
  paymentStatusTone,
} from './commerceLabels.ts';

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
  const chartW = Math.max(480, series.length * 44);
  const chartH = 168;
  const padLeft = 64;
  const padRight = 16;
  const padTop = 16;
  const padBottom = 28;
  const innerW = chartW - padLeft - padRight;
  const innerH = chartH - padTop - padBottom;

  return (
    <div className="space-y-6" data-testid="commerce-overview-page">
      <AdminPageHeader
        eyebrow={__("Commerce")}
        title={__("Store Overview")}
        description={__("Net revenue, fulfillment backlog, stock alerts, and recent store activity.")}
        actions={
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
        }
      />

      {loading || !data ? (
        <p className="text-sm text-zinc-500">{__("Loading store overview…")}</p>
      ) : (
        <>
          <div className="grid grid-cols-2 divide-y divide-zinc-200 border-y border-zinc-200 lg:grid-cols-5 lg:divide-x lg:divide-y-0">
            <div className="py-3 lg:px-4 first:lg:pl-0">
              <div className="text-xs text-zinc-500">{__("Net revenue")}</div>
              <div className="mt-1 text-lg font-semibold text-zinc-950" data-testid="overview-net-revenue">
                {formatCommerceMoney(data.net_revenue_minor, data.currency)}
              </div>
              <div className="mt-0.5 text-xs text-zinc-500">{__("Paid orders: {{count}}", { count: data.paid_orders_count })}</div>
            </div>
            <div className="py-3 lg:px-4">
              <div className="text-xs text-zinc-500">{__("Total orders")}</div>
              <div className="mt-1 text-lg font-semibold text-zinc-950">{data.orders_count}</div>
              <div className="mt-0.5 text-xs text-zinc-500">{__("Pending payment: {{count}}", { count: data.pending_payment_count })}</div>
            </div>
            <div className="py-3 lg:px-4">
              <div className="text-xs text-zinc-500">{__("Awaiting fulfillment")}</div>
              <div className="mt-1 text-lg font-semibold text-zinc-950">{data.awaiting_fulfillment_count}</div>
            </div>
            <div className="py-3 lg:px-4">
              <div className="text-xs text-zinc-500">{__("Low stock variants")}</div>
              <div className="mt-1 text-lg font-semibold text-amber-700">{data.low_stock_variants_count}</div>
            </div>
            <div className="py-3 lg:px-4 last:lg:pr-0">
              <div className="text-xs text-zinc-500">{__("Out of stock products")}</div>
              <div className="mt-1 text-lg font-semibold text-rose-700">{data.out_of_stock_products_count}</div>
            </div>
          </div>

          <section className="border-t border-zinc-200 pt-5 space-y-3">
            <h3 className="text-sm font-semibold text-zinc-950">{__("Daily Revenue Trend")}</h3>
            {series.length === 0 ? (
              <AdminEmptyState>{__("No paid orders in this period yet.")}</AdminEmptyState>
            ) : (
              <div className="overflow-x-auto pt-2">
                <svg
                  viewBox={`0 0 ${chartW} ${chartH}`}
                  className="h-44 w-full min-w-[440px]"
                  role="img"
                  aria-label={__("Daily net revenue chart")}
                  data-testid="overview-revenue-chart"
                >
                  {[0, 0.5, 1].map(frac => {
                    const gy = padTop + Math.round((1 - frac) * innerH);
                    return (
                      <g key={frac}>
                        <line x1={padLeft} x2={chartW - padRight} y1={gy} y2={gy} stroke="#e4e4e7" strokeDasharray={frac > 0 ? '3 3' : undefined} />
                        <text x={padLeft - 8} y={gy + 3} textAnchor="end" className="fill-zinc-400 text-[10px]">
                          {frac === 0 ? '0' : formatCommerceMoney(Math.round(maxRev * frac), data.currency)}
                        </text>
                      </g>
                    );
                  })}
                  {series.map((pt, idx) => {
                    const step = innerW / series.length;
                    const barW = Math.min(40, Math.max(12, Math.floor(step) - 10));
                    const barH = pt.revenue_minor > 0 ? Math.max(6, Math.round((pt.revenue_minor / maxRev) * innerH)) : 0;
                    const cx = padLeft + idx * step + step / 2;
                    const x = Math.round(cx - barW / 2);
                    const y = padTop + innerH - barH;
                    const tip = `${pt.date}: ${formatCommerceMoney(pt.revenue_minor, data.currency)}`;
                    const labelEvery = series.length > 10 ? Math.ceil(series.length / 8) : 1;
                    return (
                      <g key={pt.date}>
                        {barH > 0 && (
                          <rect x={x} y={y} width={barW} height={barH} rx={4} className="fill-od-accent">
                            <title>{tip}</title>
                          </rect>
                        )}
                        {idx % labelEvery === 0 && (
                          <text x={Math.round(cx)} y={chartH - 8} textAnchor="middle" className="fill-zinc-500 text-[10px]">
                            {pt.date.slice(5)}
                          </text>
                        )}
                      </g>
                    );
                  })}
                </svg>
              </div>
            )}
          </section>

          <div className="grid grid-cols-1 gap-6 border-t border-zinc-200 pt-5 lg:grid-cols-2">
            <section className="space-y-3">
              <h3 className="text-sm font-semibold text-zinc-950">{__("Top Products")}</h3>
              {data.top_products.length === 0 ? (
                <AdminEmptyState>{__("No sales recorded yet.")}</AdminEmptyState>
              ) : (
                <div className="overflow-x-auto rounded-lg border border-zinc-200 bg-white">
                  <table className="w-full min-w-[340px] text-left text-xs">
                    <thead className="border-b border-zinc-200 bg-zinc-50 text-zinc-500">
                      <tr>
                        <th className="px-3 py-2">{__("Product")}</th>
                        <th className="px-3 py-2 text-right">{__("Sold")}</th>
                        <th className="px-3 py-2 text-right">{__("Revenue")}</th>
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-zinc-100">
                      {data.top_products.map((tp, idx) => {
                        const prodTitle = tp.title;
                        return (
                          <tr key={idx}>
                            <td className="px-3 py-2 font-medium text-zinc-900">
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
                            <td className="px-3 py-2 text-right tabular-nums">{tp.qty_sold}</td>
                            <td className="px-3 py-2 text-right font-semibold tabular-nums">{formatCommerceMoney(tp.revenue_minor, data.currency)}</td>
                          </tr>
                        );
                      })}
                    </tbody>
                  </table>
                </div>
              )}
            </section>

            <section className="space-y-3">
              <h3 className="text-sm font-semibold text-zinc-950">{__("Low Stock Variants (1-5 units)")}</h3>
              {data.low_stock_variants.length === 0 ? (
                <AdminEmptyState>{__("No low stock alerts right now.")}</AdminEmptyState>
              ) : (
                <div className="overflow-x-auto rounded-lg border border-zinc-200 bg-white">
                  <table className="w-full min-w-[340px] text-left text-xs">
                    <thead className="border-b border-zinc-200 bg-zinc-50 text-zinc-500">
                      <tr>
                        <th className="px-3 py-2">{__("Variant")}</th>
                        <th className="px-3 py-2">{__("SKU")}</th>
                        <th className="px-3 py-2 text-right">{__("Stock")}</th>
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-zinc-100">
                      {data.low_stock_variants.map(v => {
                        const pHeading = v.product_title;
                        const vSub = v.variant_title;
                        return (
                          <tr key={v.variant_id}>
                            <td className="px-3 py-2">
                              <a
                                href={`#/cpt/product/${v.entry_id}/edit`}
                                onClick={e => { e.preventDefault(); onNavigateHash(`#/cpt/product/${v.entry_id}/edit`); }}
                                className="font-medium text-zinc-900 hover:text-od-accent"
                              >
                                {pHeading}
                              </a>
                              <div className="text-zinc-500">{vSub}</div>
                            </td>
                            <td className="px-3 py-2 font-mono text-zinc-600">{v.sku ?? '-'}</td>
                            <td className="px-3 py-2 text-right">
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

          <section className="border-t border-zinc-200 pt-5 space-y-3">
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
              <AdminEmptyState>{__("No orders yet.")}</AdminEmptyState>
            ) : (
              <div className="overflow-x-auto rounded-lg border border-zinc-200 bg-white">
                <table className="w-full min-w-[520px] text-left text-xs">
                  <thead className="border-b border-zinc-200 bg-zinc-50 text-zinc-500">
                    <tr>
                      <th className="px-3 py-2">{_x("Order", "commerce")}</th>
                      <th className="px-3 py-2">{__("Customer")}</th>
                      <th className="px-3 py-2">{__("Payment")}</th>
                      <th className="px-3 py-2">{__("Fulfillment")}</th>
                      <th className="px-3 py-2 text-right">{__("Total")}</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-zinc-100">
                    {data.recent_orders.map(o => {
                      const buyer = o.customer_name;
                      return (
                        <tr key={o.id}>
                          <td className="px-3 py-2 font-mono font-semibold">
                            <a
                              href={`#/commerce/orders/${o.id}`}
                              onClick={e => { e.preventDefault(); onNavigateHash(`#/commerce/orders/${o.id}`); }}
                              className="text-od-accent hover:underline"
                            >
                              {o.order_number}
                            </a>
                          </td>
                          <td className="px-3 py-2 text-zinc-800">{buyer}</td>
                          <td className="px-3 py-2"><AdminBadge tone={paymentStatusTone(o.payment_status)}>{paymentStatusLabel(o.payment_status)}</AdminBadge></td>
                          <td className="px-3 py-2"><AdminBadge tone={fulfillmentStatusTone(o.fulfillment_status)}>{fulfillmentStatusLabel(o.fulfillment_status)}</AdminBadge></td>
                          <td className="px-3 py-2 text-right font-semibold tabular-nums">{formatCommerceMoney(o.total_minor, data.currency)}</td>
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
