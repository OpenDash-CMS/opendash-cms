import React, { useCallback, useEffect, useState } from 'react';
import { __ } from '../../i18n/index.tsx';
import {
  formatCommerceMoney,
  getCommerceSettings,
  listAdminCommerceProducts,
  type CommerceProductSummaryRow,
  type CurrencyConfig,
} from '../../api/commerce.ts';
import { mediaThumbnailUrl } from '../../api/media.ts';

interface CommerceProductsPageProps {
  onNavigateHash: (hash: string) => void;
  onApiError: (error: unknown, fallback: string) => void;
}

export const CommerceProductsPage: React.FC<CommerceProductsPageProps> = ({
  onNavigateHash,
  onApiError,
}) => {
  const [items, setItems] = useState<CommerceProductSummaryRow[]>([]);
  const [total, setTotal] = useState(0);
  const [page, setPage] = useState(1);
  const [q, setQ] = useState('');
  const [status, setStatus] = useState('');
  const [stock, setStock] = useState('');
  const [currency, setCurrency] = useState<CurrencyConfig | undefined>(undefined);
  const [loading, setLoading] = useState(true);

  const load = useCallback(async () => {
    setLoading(true);
    try {
      const [res, snap] = await Promise.all([
        listAdminCommerceProducts({ q: q.trim() || undefined, status: status || undefined, stock: stock || undefined, page, limit: 20 }),
        getCommerceSettings().catch(() => null),
      ]);
      setItems(res.items);
      setTotal(res.total);
      if (snap?.settings?.currency) setCurrency(snap.settings.currency);
    } catch (err) {
      onApiError(err, __("Could not load products."));
    } finally {
      setLoading(false);
    }
  }, [q, status, stock, page, onApiError]);

  useEffect(() => {
    void load();
  }, [load]);

  const totalPages = Math.max(1, Math.ceil(total / 20));

  return (
    <div className="space-y-5" data-testid="commerce-products-page">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-xl font-semibold text-zinc-950">{__("Products")}</h2>
          <p className="text-sm text-zinc-600">{__("Manage product catalog, pricing, SKUs, variants, and inventory.")}</p>
        </div>
        <div className="flex items-center gap-2">
          <a
            href="/shop"
            target="_blank"
            rel="noopener noreferrer"
            className="inline-flex h-9 items-center rounded-md border border-zinc-300 bg-white px-3 text-sm font-medium text-zinc-700 hover:bg-zinc-50"
          >
            {__("View shop ↗")}
          </a>
          <button
            type="button"
            data-testid="commerce-add-product-btn"
            onClick={() => onNavigateHash('#/cpt/product/new')}
            className="inline-flex h-9 items-center rounded-md bg-od-accent px-4 text-sm font-medium text-white hover:bg-od-accent-hover"
          >
            {__("+ Add product")}
          </button>
        </div>
      </div>

      <div className="flex flex-wrap items-center gap-3 rounded-xl border border-zinc-200 bg-zinc-50/70 p-3">
        <input
          type="search"
          value={q}
          onChange={e => { setQ(e.target.value); setPage(1); }}
          placeholder={__("Search products…")}
          aria-label={__("Search products")}
          className="h-9 min-w-[200px] flex-1 rounded-md border border-zinc-300 bg-white px-3 text-sm"
        />
        <select
          value={status}
          onChange={e => { setStatus(e.target.value); setPage(1); }}
          aria-label={__("Filter by status")}
          className="h-9 rounded-md border border-zinc-300 bg-white px-3 text-sm"
        >
          <option value="">{__("All statuses")}</option>
          <option value="published">{__("Published")}</option>
          <option value="draft">{__("Draft")}</option>
        </select>
        <select
          value={stock}
          onChange={e => { setStock(e.target.value); setPage(1); }}
          aria-label={__("Filter by stock")}
          className="h-9 rounded-md border border-zinc-300 bg-white px-3 text-sm"
        >
          <option value="">{__("All stock levels")}</option>
          <option value="in_stock">{__("In stock")}</option>
          <option value="low_stock">{__("Low stock")}</option>
          <option value="out_of_stock">{__("Out of stock")}</option>
        </select>
      </div>

      {loading ? (
        <p className="text-sm text-zinc-500">{__("Loading products…")}</p>
      ) : items.length === 0 ? (
        <div className="rounded-xl border border-dashed border-zinc-300 p-8 text-center text-sm text-zinc-600">
          {__("No products found. Click Add product to create your first item.")}
        </div>
      ) : (
        <div className="overflow-x-auto rounded-xl border border-zinc-200 bg-white">
          <table className="w-full text-left text-sm">
            <thead className="border-b border-zinc-200 bg-zinc-50 text-xs uppercase text-zinc-500">
              <tr>
                <th className="px-4 py-3">{__("Product")}</th>
                <th className="px-4 py-3">{__("Type")}</th>
                <th className="px-4 py-3">{__("Price")}</th>
                <th className="px-4 py-3">{__("Stock")}</th>
                <th className="px-4 py-3">{__("Status")}</th>
                <th className="px-4 py-3 text-right">{__("Actions")}</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-zinc-100">
              {items.map(row => {
                const rowTitle = row.title;
                const priceText = row.price_min_minor === row.price_max_minor
                  ? formatCommerceMoney(row.price_min_minor, currency)
                  : `${formatCommerceMoney(row.price_min_minor, currency)} - ${formatCommerceMoney(row.price_max_minor, currency)}`;
                const editHash = `#/cpt/product/${row.entry_id}/edit`;
                return (
                  <tr key={row.entry_id} className="hover:bg-zinc-50/70">
                    <td className="px-4 py-3">
                      <div className="flex items-center gap-3">
                        {row.thumbnail_media_id ? (
                          <img
                            src={mediaThumbnailUrl(row.thumbnail_media_id)}
                            alt={rowTitle}
                            className="h-10 w-10 rounded border border-zinc-200 object-cover"
                          />
                        ) : (
                          <div className="h-10 w-10 rounded border border-zinc-200 bg-zinc-100" />
                        )}
                        <div>
                          <a
                            href={editHash}
                            onClick={e => { e.preventDefault(); onNavigateHash(editHash); }}
                            className="font-semibold text-zinc-900 hover:text-od-accent"
                          >
                            {rowTitle}
                          </a>
                          <div className="text-xs text-zinc-500">{row.slug}</div>
                        </div>
                      </div>
                    </td>
                    <td className="px-4 py-3 text-xs text-zinc-700">
                      {row.product_kind === 'variable'
                        ? __("Variable ({{count}})", { count: row.variant_count })
                        : __("Simple")}
                    </td>
                    <td className="px-4 py-3 font-medium text-zinc-900">{priceText}</td>
                    <td className="px-4 py-3">
                      <span
                        className={
                          row.in_stock
                            ? 'inline-flex rounded-full bg-emerald-100 px-2 py-0.5 text-xs font-medium text-emerald-800'
                            : 'inline-flex rounded-full bg-rose-100 px-2 py-0.5 text-xs font-medium text-rose-800'
                        }
                      >
                        {row.in_stock ? __("In stock ({{qty}})", { qty: row.total_stock }) : __("Out of stock")}
                      </span>
                    </td>
                    <td className="px-4 py-3 text-xs">
                      {row.publication_status === 'published' ? __("Published") : __("Draft")}
                    </td>
                    <td className="px-4 py-3 text-right">
                      <button
                        type="button"
                        onClick={() => onNavigateHash(editHash)}
                        className="rounded border border-zinc-300 px-2.5 py-1 text-xs font-medium text-zinc-700 hover:bg-zinc-100"
                      >
                        {__("Edit")}
                      </button>
                    </td>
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
            <button
              type="button"
              disabled={page <= 1}
              onClick={() => setPage(p => Math.max(1, p - 1))}
              className="rounded border border-zinc-300 px-3 py-1 disabled:opacity-50"
            >
              {__("Previous")}
            </button>
            <button
              type="button"
              disabled={page >= totalPages}
              onClick={() => setPage(p => p + 1)}
              className="rounded border border-zinc-300 px-3 py-1 disabled:opacity-50"
            >
              {__("Next")}
            </button>
          </div>
        </div>
      )}
    </div>
  );
};
