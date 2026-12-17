import React, { useState } from 'react';
import { __ } from '../../i18n/index.tsx';
import {
  ADMIN_CONTROL_CLASS,
  AdminButton,
  AdminSubPanel,
} from '../../components/AdminPrimitives.tsx';
import {
  formatCommerceMoney,
  getAdminProductCommerce,
  listAdminCommerceProducts,
  type CommerceProductSummaryRow,
  type CurrencyConfig,
  type ProductVariantDto,
} from '../../api/commerce.ts';
import type { FlashSaleInput, FlashSaleStatus } from '../../api/commerceFlashSales.ts';
import { majorStrToMinor, minorToMajorStr } from './commerceLabels.ts';

export interface FlashSaleDraftItem {
  variant_id: number;
  product_title: string;
  variant_title: string;
  sku: string | null;
  regular_price_minor: number;
  sale_price_input: string;
  quota_total: number;
  quota_sold: number;
  per_customer_limit: string;
}

export interface FlashSaleEditorState {
  id: number | null;
  version: number | null;
  name: string;
  slug: string;
  starts_at: string;
  ends_at: string;
  status: FlashSaleStatus;
  priority: number;
  items: FlashSaleDraftItem[];
}

export function isoToLocalInput(iso: string): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return '';
  const pad = (n: number) => String(n).padStart(2, '0');
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

export function localInputToUtcIso(raw: string): string {
  const trimmed = raw.trim();
  if (!trimmed) return '';
  const parsed = new Date(trimmed);
  if (!Number.isNaN(parsed.getTime())) {
    return parsed.toISOString().replace(/\.\d{3}Z$/, 'Z');
  }
  return trimmed;
}

function slugifyCampaign(raw: string): string {
  return raw
    .toLowerCase()
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-+|-+$/g, '')
    .replace(/-{2,}/g, '-')
    .slice(0, 80);
}

interface FlashSaleEditorFormProps {
  editor: FlashSaleEditorState;
  setEditor: React.Dispatch<React.SetStateAction<FlashSaleEditorState>>;
  currency?: CurrencyConfig;
  csrfToken: string | null;
  saving: boolean;
  onSave: (payload: FlashSaleInput, editingId: number | null, version: number | null) => Promise<void>;
  onCancel: () => void;
  onApiError: (error: unknown, fallback: string) => void;
}

export const FlashSaleEditorForm: React.FC<FlashSaleEditorFormProps> = ({
  editor,
  setEditor,
  currency,
  csrfToken,
  saving,
  onSave,
  onCancel,
  onApiError,
}) => {
  const [slugTouched, setSlugTouched] = useState(Boolean(editor.id));
  const [searchQuery, setSearchQuery] = useState('');
  const [searching, setSearching] = useState(false);
  const [products, setProducts] = useState<CommerceProductSummaryRow[]>([]);
  const [selectedProduct, setSelectedProduct] = useState<CommerceProductSummaryRow | null>(null);
  const [variants, setVariants] = useState<ProductVariantDto[]>([]);
  const decimals = currency?.decimal_digits ?? 0;

  const handleSearchProducts = async () => {
    setSearching(true);
    try {
      const res = await listAdminCommerceProducts({ q: searchQuery.trim() || undefined, limit: 15 });
      setProducts(res.items);
    } catch (err) {
      onApiError(err, __("Could not search products."));
    } finally {
      setSearching(false);
    }
  };

  const handleSelectProduct = async (product: CommerceProductSummaryRow) => {
    setSelectedProduct(product);
    try {
      const detail = await getAdminProductCommerce(product.entry_id);
      setVariants(detail.variants);
    } catch (err) {
      onApiError(err, __("Could not load product variants."));
    }
  };

  const handleAddVariant = (v: ProductVariantDto) => {
    if (!selectedProduct) return;
    if (editor.items.some(item => item.variant_id === v.id)) return;
    const defaultSale = Math.max(1, Math.round(v.price_minor * 0.8));
    setEditor(prev => ({
      ...prev,
      items: [
        ...prev.items,
        {
          variant_id: v.id,
          product_title: selectedProduct.title,
          variant_title: v.title,
          sku: v.sku,
          regular_price_minor: v.price_minor,
          sale_price_input: minorToMajorStr(defaultSale, decimals),
          quota_total: Math.max(1, Math.min(20, v.track_inventory ? Math.max(1, v.stock_qty) : 20)),
          quota_sold: 0,
          per_customer_limit: '1',
        },
      ],
    }));
  };

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!csrfToken || saving) return;
    const payload: FlashSaleInput = {
      name: editor.name.trim(),
      slug: editor.slug.trim(),
      starts_at: localInputToUtcIso(editor.starts_at),
      ends_at: localInputToUtcIso(editor.ends_at),
      status: editor.status,
      priority: Number(editor.priority) || 0,
      items: editor.items.map((item, idx) => ({
        variant_id: item.variant_id,
        sale_price_minor: majorStrToMinor(item.sale_price_input, decimals),
        quota_total: Math.max(1, Math.trunc(Number(item.quota_total) || 1)),
        per_customer_limit: item.per_customer_limit.trim()
          ? Math.max(1, Math.trunc(Number(item.per_customer_limit)))
          : null,
        position: idx,
      })),
    };
    await onSave(payload, editor.id, editor.version);
  };

  return (
    <AdminSubPanel>
      <form onSubmit={e => void handleSubmit(e)} className="space-y-5">
        <div className="grid grid-cols-1 gap-4 sm:grid-cols-3">
          <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
            <span>{__("Campaign name")}</span>
            <input
              type="text"
              required
              value={editor.name}
              onChange={e => {
                const name = e.target.value;
                setEditor(prev => ({
                  ...prev,
                  name,
                  slug: prev.id === null && !slugTouched ? slugifyCampaign(name) : prev.slug,
                }));
              }}
              placeholder={__("Weekend Flash Deal")}
              data-testid="flash-sale-name-input"
              className={ADMIN_CONTROL_CLASS}
            />
          </label>
          <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
            <span>{__("Campaign slug")}</span>
            <input
              type="text"
              required
              value={editor.slug}
              onChange={e => {
                setSlugTouched(true);
                setEditor(prev => ({ ...prev, slug: e.target.value.toLowerCase() }));
              }}
              placeholder="weekend-flash-deal"
              data-testid="flash-sale-slug-input"
              className={`${ADMIN_CONTROL_CLASS} font-mono`}
            />
          </label>
          <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
            <span>{__("Status")}</span>
            <select
              className={ADMIN_CONTROL_CLASS}
              value={editor.status}
              onChange={e => setEditor(prev => ({ ...prev, status: e.target.value as FlashSaleStatus }))}
              data-testid="flash-sale-status-select"
            >
              <option value="draft">{__("Draft")}</option>
              <option value="active">{__("Active")}</option>
              <option value="ended">{__("Ended")}</option>
            </select>
          </label>
          <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
            <span>{__("Start time")}</span>
            <input
              type="datetime-local"
              required
              value={editor.starts_at}
              onChange={e => setEditor(prev => ({ ...prev, starts_at: e.target.value }))}
              data-testid="flash-sale-starts-at"
              className={ADMIN_CONTROL_CLASS}
            />
          </label>
          <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
            <span>{__("End time")}</span>
            <input
              type="datetime-local"
              required
              value={editor.ends_at}
              onChange={e => setEditor(prev => ({ ...prev, ends_at: e.target.value }))}
              data-testid="flash-sale-ends-at"
              className={ADMIN_CONTROL_CLASS}
            />
          </label>
          <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
            <span>{__("Priority")}</span>
            <input
              type="number"
              min={-1000}
              max={1000}
              value={editor.priority}
              onChange={e => setEditor(prev => ({ ...prev, priority: Number(e.target.value) || 0 }))}
              data-testid="flash-sale-priority-input"
              className={ADMIN_CONTROL_CLASS}
            />
          </label>
        </div>

        <div className="border-t border-zinc-200 pt-4 space-y-3">
          <div className="flex flex-wrap items-end gap-2">
            <label className="flex flex-1 flex-col gap-1 text-xs font-medium text-zinc-700 sm:max-w-sm">
              <span>{__("Find product variants to add")}</span>
              <input
                type="search"
                value={searchQuery}
                onChange={e => setSearchQuery(e.target.value)}
                placeholder={__("Search product title or SKU…")}
                className={ADMIN_CONTROL_CLASS}
              />
            </label>
            <AdminButton variant="secondary" loading={searching} onClick={() => void handleSearchProducts()}>
              {__("Search products")}
            </AdminButton>
          </div>

          {products.length > 0 && (
            <div className="flex flex-wrap gap-2">
              {products.map(p => (
                <AdminButton
                  key={p.entry_id}
                  size="sm"
                  variant={selectedProduct?.entry_id === p.entry_id ? 'primary' : 'secondary'}
                  onClick={() => void handleSelectProduct(p)}
                >
                  {p.title}
                </AdminButton>
              ))}
            </div>
          )}

          {selectedProduct && variants.length > 0 && (
            <div className="flex flex-wrap items-center gap-2 border-t border-zinc-100 pt-2">
              <span className="text-xs font-medium text-zinc-600">{__("Variants:")}</span>
              {variants.map(v => {
                const added = editor.items.some(i => i.variant_id === v.id);
                return (
                  <AdminButton
                    key={v.id}
                    size="sm"
                    variant="secondary"
                    disabled={added}
                    onClick={() => handleAddVariant(v)}
                  >
                    {v.title} ({formatCommerceMoney(v.price_minor, currency)})
                  </AdminButton>
                );
              })}
            </div>
          )}

          {editor.items.length > 0 && (
            <div className="overflow-x-auto rounded-lg border border-zinc-200 bg-white">
              <table className="w-full text-left text-sm">
                <thead className="border-b border-zinc-200 bg-zinc-50 text-xs uppercase text-zinc-500">
                  <tr>
                    <th className="px-3 py-2">{__("Product / Variant")}</th>
                    <th className="px-3 py-2">{__("Regular price")}</th>
                    <th className="px-3 py-2">{__("Flash sale price")}</th>
                    <th className="px-3 py-2">{__("Quota")}</th>
                    <th className="px-3 py-2">{__("Per customer")}</th>
                    <th className="px-3 py-2 text-right">{__("Actions")}</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-zinc-100">
                  {editor.items.map(item => (
                    <tr key={item.variant_id}>
                      <td className="px-3 py-2">
                        <div className="font-medium text-zinc-900">{item.product_title}</div>
                        <div className="text-xs text-zinc-500">
                          {item.variant_title}{item.sku ? ` · ${item.sku}` : ''}
                        </div>
                      </td>
                      <td className="px-3 py-2 tabular-nums text-zinc-600">
                        {formatCommerceMoney(item.regular_price_minor, currency)}
                      </td>
                      <td className="px-3 py-2">
                        <input
                          type="number"
                          min={decimals > 0 ? '0.01' : '1'}
                          step={decimals > 0 ? '0.01' : '1'}
                          required
                          value={item.sale_price_input}
                          onChange={e => setEditor(prev => ({
                            ...prev,
                            items: prev.items.map(x =>
                              x.variant_id === item.variant_id ? { ...x, sale_price_input: e.target.value } : x,
                            ),
                          }))}
                          className={`${ADMIN_CONTROL_CLASS} w-28`}
                        />
                      </td>
                      <td className="px-3 py-2">
                        <input
                          type="number"
                          min={Math.max(1, item.quota_sold)}
                          max={1000000}
                          required
                          value={item.quota_total}
                          onChange={e => setEditor(prev => ({
                            ...prev,
                            items: prev.items.map(x =>
                              x.variant_id === item.variant_id
                                ? { ...x, quota_total: Number(e.target.value) || 1 }
                                : x,
                            ),
                          }))}
                          className={`${ADMIN_CONTROL_CLASS} w-24`}
                        />
                        {item.quota_sold > 0 && (
                          <div className="mt-0.5 text-[11px] text-zinc-500">
                            {__("Sold:")} {item.quota_sold}
                          </div>
                        )}
                      </td>
                      <td className="px-3 py-2">
                        <input
                          type="number"
                          min={1}
                          max={item.quota_total}
                          value={item.per_customer_limit}
                          placeholder={__("None")}
                          onChange={e => setEditor(prev => ({
                            ...prev,
                            items: prev.items.map(x =>
                              x.variant_id === item.variant_id ? { ...x, per_customer_limit: e.target.value } : x,
                            ),
                          }))}
                          className={`${ADMIN_CONTROL_CLASS} w-20`}
                        />
                      </td>
                      <td className="px-3 py-2 text-right">
                        <AdminButton
                          size="sm"
                          variant="danger"
                          onClick={() => setEditor(prev => ({
                            ...prev,
                            items: prev.items.filter(x => x.variant_id !== item.variant_id),
                          }))}
                        >
                          {__("Remove")}
                        </AdminButton>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </div>

        <div className="flex items-center gap-2">
          <AdminButton
            variant="primary"
            type="submit"
            loading={saving}
            disabled={!csrfToken || editor.items.length === 0}
            data-testid="flash-sale-save-btn"
          >
            {editor.id !== null ? __("Update flash sale") : __("Create flash sale")}
          </AdminButton>
          {editor.id !== null && (
            <AdminButton variant="secondary" onClick={onCancel}>
              {__("Cancel edit")}
            </AdminButton>
          )}
        </div>
      </form>
    </AdminSubPanel>
  );
};
