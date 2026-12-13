import { ProductAttributes } from './CommerceAttributes.tsx';
import React, { useState } from 'react';
import { __ } from '../../i18n/index.tsx';
import {
  ADMIN_CHECKBOX_CLASS,
  ADMIN_CONTROL_CLASS,
  ADMIN_TOOLBAR_SELECT_CLASS,
  AdminBadge,
  AdminButton,
} from '../../components/AdminPrimitives.tsx';
import type { CurrencyConfig, ProductCommerceInput, ProductKind } from '../../api/commerce.ts';
import { mediaThumbnailUrl } from '../../api/media.ts';
import { MediaPicker } from '../media/MediaPicker.tsx';
import { CommerceMoneyInput } from './CommerceMoneyInput.tsx';
import { ProductDigitalDownloadsSection } from './ProductDigitalDownloadsSection.tsx';
import { VariantMatrixEditor } from './VariantMatrixEditor.tsx';

interface ProductCommerceCardProps {
  entryId?: number | null;
  value: ProductCommerceInput;
  currency?: CurrencyConfig;
  featuredImageMediaId?: string | null;
  preferredLocale?: string;
  csrfToken: string | null;
  disabled?: boolean;
  onChange: (next: ProductCommerceInput) => void;
  onApiError: (error: unknown, fallback: string) => void;
}

export const ProductCommerceCard: React.FC<ProductCommerceCardProps> = ({
  entryId = null,
  value,
  currency,
  featuredImageMediaId = null,
  preferredLocale,
  csrfToken,
  disabled = false,
  onChange,
  onApiError,
}) => {
  const [galleryOpen, setGalleryOpen] = useState(false);
  const [variantImgIdx, setVariantImgIdx] = useState<number | null>(null);
  const featuredId = featuredImageMediaId?.trim() || null;
  const extraGalleryIds = featuredId
    ? value.gallery_media_ids.filter(id => id !== featuredId)
    : value.gallery_media_ids;
  const currencyCode = currency?.code ?? 'VND';
  const currencyDecimals = currency?.decimal_digits ?? 0;
  const primary = value.variants[0] ?? {
    sku: null,
    title: 'Default',
    price_minor: 0,
    compare_at_minor: null,
    cost_minor: null,
    track_inventory: true,
    stock_qty: 0,
    weight_grams: 0,
    image_media_id: null,
    is_default: true,
  };

  const handleKindChange = (kind: ProductKind) => {
    if (kind === value.product_kind) return;
    if (kind === 'simple') {
      onChange({
        ...value,
        product_kind: 'simple',
        options: [],
        variants: [{ ...primary, option1: null, option2: null, option3: null, title: 'Default', is_default: true }],
      });
    } else {
      const nextOpts = value.options.length > 0 ? value.options : [{ name: 'Size', values: ['S', 'M'] }];
      const nextVars = nextOpts[0].values.map((val, idx) => ({
        ...primary,
        id: undefined,
        sku: null,
        title: val,
        option1: val,
        option2: null,
        option3: null,
        is_default: idx === 0,
      }));
      onChange({ ...value, product_kind: 'variable', options: nextOpts, variants: nextVars });
    }
  };

  const patchSimple = (patch: Partial<typeof primary>) => {
    onChange({
      ...value,
      variants: [{ ...primary, ...patch, is_default: true }],
    });
  };

  return (
    <section className="rounded-xl border border-zinc-200 bg-white p-5 space-y-5" data-testid="product-commerce-card">
      <div className="flex flex-wrap items-center justify-between gap-3 border-b border-zinc-200 pb-3">
        <div>
          <h3 className="text-sm font-semibold text-zinc-950">{__("Pricing, Variants & Inventory")}</h3>
          <p className="text-xs text-zinc-500">{__("Manage product pricing ({{currency}}), SKU, variants, stock, and gallery.", { currency: currencyCode })}</p>
        </div>
        <label className="flex items-center gap-2 text-xs font-medium text-zinc-700">
          <span>{__("Product Type")}</span>
          <select
            className={ADMIN_TOOLBAR_SELECT_CLASS}
            disabled={disabled}
            value={value.product_kind}
            onChange={e => handleKindChange(e.target.value as ProductKind)}
            data-testid="commerce-product-kind"
          >
            <option value="simple">{__("Simple product")}</option>
            <option value="variable">{__("Variable product")}</option>
          </select>
        </label>
      </div>

      {value.product_kind === 'simple' ? (
        <div className="grid grid-cols-1 gap-4 sm:grid-cols-3">
          <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
            <span>{__("Price ({{currency}})", { currency: currencyCode })}</span>
            <CommerceMoneyInput
              minorValue={primary.price_minor}
              decimals={currencyDecimals}
              disabled={disabled}
              testId="commerce-simple-price"
              onChangeMinor={val => patchSimple({ price_minor: val ?? 0 })}
            />
          </label>
          <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
            <span>{__("Compare-at price")}</span>
            <CommerceMoneyInput
              minorValue={primary.compare_at_minor}
              decimals={currencyDecimals}
              allowEmpty
              disabled={disabled}
              testId="commerce-simple-compare"
              onChangeMinor={val => patchSimple({ compare_at_minor: val })}
            />
          </label>
          <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
            <span>{__("SKU")}</span>
            <input
              type="text"
              disabled={disabled}
              value={primary.sku ?? ''}
              onChange={e => patchSimple({ sku: e.target.value || null })}
              data-testid="commerce-simple-sku"
              className={ADMIN_CONTROL_CLASS}
            />
          </label>
          <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
            <span>{__("Stock quantity")}</span>
            <input
              type="number"
              min={0}
              disabled={disabled || !primary.track_inventory}
              value={primary.stock_qty}
              onChange={e => patchSimple({ stock_qty: Number(e.target.value) || 0 })}
              data-testid="commerce-simple-stock"
              className={ADMIN_CONTROL_CLASS}
            />
          </label>
          <label className="flex items-center gap-2 pt-5 text-sm text-zinc-800">
            <input
              type="checkbox"
              className={ADMIN_CHECKBOX_CLASS}
              disabled={disabled}
              checked={primary.track_inventory}
              onChange={e => patchSimple({ track_inventory: e.target.checked })}
            />
            <span>{__("Track inventory")}</span>
          </label>
        </div>
      ) : (
        <VariantMatrixEditor
          options={value.options}
          variants={value.variants}
          currencyCode={currencyCode}
          currencyDecimals={currencyDecimals}
          disabled={disabled}
          onChange={(nextOptions, nextVariants) => onChange({ ...value, options: nextOptions, variants: nextVariants })}
          onPickVariantImage={idx => setVariantImgIdx(idx)}
        />
      )}

      <div className="grid grid-cols-1 gap-4 border-t border-zinc-200 pt-4 sm:grid-cols-3">
        <label className="flex items-center gap-2 text-sm text-zinc-800">
          <input
            type="checkbox"
            className={ADMIN_CHECKBOX_CLASS}
            disabled={disabled}
            checked={value.taxable}
            onChange={e => onChange({ ...value, taxable: e.target.checked })}
          />
          <span>{__("Taxable")}</span>
        </label>
        <label className="flex items-center gap-2 text-sm text-zinc-800">
          <input
            type="checkbox"
            className={ADMIN_CHECKBOX_CLASS}
            disabled={disabled}
            checked={value.requires_shipping}
            onChange={e => onChange({ ...value, requires_shipping: e.target.checked })}
          />
          <span>{__("Requires shipping")}</span>
        </label>
        <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
          <span>{__("Weight (grams)")}</span>
          <input
            type="number"
            min={0}
            disabled={disabled}
            value={value.weight_grams}
            onChange={e => onChange({ ...value, weight_grams: Number(e.target.value) || 0 })}
            className={ADMIN_CONTROL_CLASS}
          />
        </label>
      </div>

      <div className="border-t border-zinc-200 pt-4 space-y-2">
        <div className="flex items-center justify-between">
          <span className="text-xs font-semibold text-zinc-700">{__("Product Gallery ({{count}})", { count: value.gallery_media_ids.length })}</span>
          <AdminButton
            variant="secondary"
            size="sm"
            disabled={disabled || !csrfToken}
            onClick={() => setGalleryOpen(true)}
          >
            {__("Select Gallery Images")}
          </AdminButton>
        </div>
        {(featuredId || extraGalleryIds.length > 0) && (
          <div className="flex flex-wrap gap-2">
            {featuredId && (
              <div key={`featured:${featuredId}`} className="flex flex-col items-start gap-1">
                <img src={mediaThumbnailUrl(featuredId)} alt={__("Featured")} className="h-14 w-14 rounded border border-zinc-300 object-cover" />
                <AdminBadge tone="neutral">{__("Featured")}</AdminBadge>
              </div>
            )}
            {extraGalleryIds.map(id => (
              <div key={id} className="relative">
                <img src={mediaThumbnailUrl(id)} alt={__("Product media")} className="h-14 w-14 rounded border border-zinc-200 object-cover" />
              </div>
            ))}
          </div>
        )}
      </div>

      <ProductDigitalDownloadsSection
        entryId={entryId}
        csrfToken={csrfToken}
        disabled={disabled}
        requiresShipping={value.requires_shipping}
        onApiError={onApiError}
      />

      {galleryOpen && csrfToken && (
        <MediaPicker
          mode="gallery"
          selectedIds={value.gallery_media_ids}
          csrfToken={csrfToken}
          onApply={ids => { onChange({ ...value, gallery_media_ids: ids }); setGalleryOpen(false); }}
          onClose={() => setGalleryOpen(false)}
          onError={onApiError}
        />
      )}

      <ProductAttributes value={value} disabled={disabled} preferredLocale={preferredLocale} onApiError={onApiError} onChange={onChange} />

      {variantImgIdx !== null && csrfToken && (
        <MediaPicker
          mode="image"
          selectedIds={value.variants[variantImgIdx]?.image_media_id ? [value.variants[variantImgIdx].image_media_id!] : []}
          csrfToken={csrfToken}
          onApply={ids => {
            const next = value.variants.map((v, i) => (i === variantImgIdx ? { ...v, image_media_id: ids[0] ?? null } : v));
            onChange({ ...value, variants: next });
            setVariantImgIdx(null);
          }}
          onClose={() => setVariantImgIdx(null)}
          onError={onApiError}
        />
      )}
    </section>
  );
};
