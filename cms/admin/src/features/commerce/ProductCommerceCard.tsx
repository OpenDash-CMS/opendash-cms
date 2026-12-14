import React, { useEffect, useState } from 'react';
import { __ } from '../../i18n/index.tsx';
import {
  ADMIN_CHECKBOX_CLASS,
  ADMIN_CONTROL_CLASS,
  ADMIN_TOOLBAR_SELECT_CLASS,
  AdminTabPanel,
  AdminTabs,
} from '../../components/AdminPrimitives.tsx';
import type { CurrencyConfig, ProductCommerceInput, ProductKind } from '../../api/commerce.ts';
import { listAttributes, type CommerceAttribute } from '../../api/commerceAttributes.ts';
import { listProductDigitalFiles } from '../../api/commercePhase2.ts';
import { MediaPicker } from '../media/MediaPicker.tsx';
import { ProductAttributes } from './CommerceAttributes.tsx';
import { CommerceMoneyInput } from './CommerceMoneyInput.tsx';
import { ProductDigitalDownloadsSection } from './ProductDigitalDownloadsSection.tsx';
import { VariantMatrixEditor } from './VariantMatrixEditor.tsx';

type ProductDataTabId = 'pricing' | 'inventory' | 'variants' | 'fulfillment' | 'attributes';

interface ProductCommerceCardProps {
  entryId?: number | null;
  value: ProductCommerceInput;
  currency?: CurrencyConfig;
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
  preferredLocale,
  csrfToken,
  disabled = false,
  onChange,
  onApiError,
}) => {
  const [variantImgIdx, setVariantImgIdx] = useState<number | null>(null);
  const [attributeItems, setAttributeItems] = useState<CommerceAttribute[]>([]);
  const [attachDigital, setAttachDigital] = useState(!value.requires_shipping);
  const [tab, setTab] = useState<ProductDataTabId>(
    value.product_kind === 'variable' ? 'variants' : 'pricing',
  );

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

  useEffect(() => {
    let active = true;
    void listAttributes()
      .then((res) => {
        if (active) setAttributeItems(res.items);
      })
      .catch((error) => {
        if (active) onApiError(error, __('Could not load commerce settings.'));
      });
    return () => {
      active = false;
    };
  }, [onApiError]);

  useEffect(() => {
    if (!entryId) return;
    let active = true;
    void listProductDigitalFiles(entryId)
      .then((res) => {
        if (active && res.items.length > 0) setAttachDigital(true);
      })
      .catch(() => {});
    return () => {
      active = false;
    };
  }, [entryId]);

  const hasAttributes = attributeItems.length > 0;

  useEffect(() => {
    if (value.product_kind === 'variable' && (tab === 'pricing' || tab === 'inventory')) {
      setTab('variants');
    } else if (value.product_kind === 'simple' && tab === 'variants') {
      setTab('pricing');
    } else if (tab === 'attributes' && !hasAttributes) {
      setTab(value.product_kind === 'variable' ? 'variants' : 'pricing');
    }
  }, [value.product_kind, hasAttributes, tab]);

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

  const tabs: Array<{ id: ProductDataTabId; label: string }> = value.product_kind === 'variable'
    ? [
        { id: 'variants', label: __('Variants') },
        { id: 'fulfillment', label: __('Shipping & Digital') },
        ...(hasAttributes ? [{ id: 'attributes' as const, label: __('Attributes') }] : []),
      ]
    : [
        { id: 'pricing', label: __('Pricing') },
        { id: 'inventory', label: __('Inventory') },
        { id: 'fulfillment', label: __('Shipping & Digital') },
        ...(hasAttributes ? [{ id: 'attributes' as const, label: __('Attributes') }] : []),
      ];

  const showDigitalDownloads = !value.requires_shipping || attachDigital;

  return (
    <section className="rounded-xl border border-zinc-200 bg-white p-5 space-y-4" data-testid="product-commerce-card">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <h3 className="m-0 text-sm font-semibold text-zinc-950">{__('Product data')}</h3>
        <label className="flex items-center gap-2 text-xs font-medium text-zinc-700">
          <span>{__('Product Type')}</span>
          <select
            className={ADMIN_TOOLBAR_SELECT_CLASS}
            disabled={disabled}
            value={value.product_kind}
            onChange={e => handleKindChange(e.target.value as ProductKind)}
            data-testid="commerce-product-kind"
          >
            <option value="simple">{__('Simple product')}</option>
            <option value="variable">{__('Variable product')}</option>
          </select>
        </label>
      </div>

      <AdminTabs<ProductDataTabId>
        tabs={tabs}
        activeId={tab}
        onChange={setTab}
        ariaLabel={__('Product data sections')}
        testId="product-data-tabs"
        idPrefix="product-data"
        wrap
      />

      {value.product_kind === 'simple' && (
        <>
          <AdminTabPanel active={tab === 'pricing'} id="product-data-panel-pricing" labelledBy="product-data-tab-pricing" className="space-y-4">
            <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
              <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
                <span>{__('Price ({{currency}})', { currency: currencyCode })}</span>
                <CommerceMoneyInput
                  minorValue={primary.price_minor}
                  decimals={currencyDecimals}
                  disabled={disabled}
                  testId="commerce-simple-price"
                  onChangeMinor={val => patchSimple({ price_minor: val ?? 0 })}
                />
              </label>
              <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
                <span>{__('Compare-at price')}</span>
                <CommerceMoneyInput
                  minorValue={primary.compare_at_minor}
                  decimals={currencyDecimals}
                  allowEmpty
                  disabled={disabled}
                  testId="commerce-simple-compare"
                  onChangeMinor={val => patchSimple({ compare_at_minor: val })}
                />
              </label>
            </div>
            <label className="flex items-center gap-2 text-sm text-zinc-800">
              <input
                type="checkbox"
                className={ADMIN_CHECKBOX_CLASS}
                disabled={disabled}
                checked={value.taxable}
                onChange={e => onChange({ ...value, taxable: e.target.checked })}
              />
              <span>{__('Taxable')}</span>
            </label>
          </AdminTabPanel>

          <AdminTabPanel active={tab === 'inventory'} id="product-data-panel-inventory" labelledBy="product-data-tab-inventory" className="space-y-4">
            <label className="flex items-center gap-2 text-sm text-zinc-800">
              <input
                type="checkbox"
                className={ADMIN_CHECKBOX_CLASS}
                disabled={disabled}
                checked={primary.track_inventory}
                onChange={e => patchSimple({ track_inventory: e.target.checked })}
              />
              <span>{__('Track inventory')}</span>
            </label>
            <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
              <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
                <span>{__('SKU')}</span>
                <input
                  type="text"
                  disabled={disabled}
                  value={primary.sku ?? ''}
                  onChange={e => patchSimple({ sku: e.target.value || null })}
                  data-testid="commerce-simple-sku"
                  className={ADMIN_CONTROL_CLASS}
                />
              </label>
              {primary.track_inventory && (
                <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
                  <span>{__('Stock quantity')}</span>
                  <input
                    type="number"
                    min={0}
                    disabled={disabled}
                    value={primary.stock_qty}
                    onChange={e => patchSimple({ stock_qty: Number(e.target.value) || 0 })}
                    data-testid="commerce-simple-stock"
                    className={ADMIN_CONTROL_CLASS}
                  />
                </label>
              )}
            </div>
          </AdminTabPanel>
        </>
      )}

      {value.product_kind === 'variable' && (
        <AdminTabPanel active={tab === 'variants'} id="product-data-panel-variants" labelledBy="product-data-tab-variants" className="space-y-4">
          <VariantMatrixEditor
            options={value.options}
            variants={value.variants}
            currencyCode={currencyCode}
            currencyDecimals={currencyDecimals}
            disabled={disabled}
            onChange={(nextOptions, nextVariants) => onChange({ ...value, options: nextOptions, variants: nextVariants })}
            onPickVariantImage={idx => setVariantImgIdx(idx)}
          />
          <label className="flex items-center gap-2 border-t border-zinc-200 pt-3 text-sm text-zinc-800">
            <input
              type="checkbox"
              className={ADMIN_CHECKBOX_CLASS}
              disabled={disabled}
              checked={value.taxable}
              onChange={e => onChange({ ...value, taxable: e.target.checked })}
            />
            <span>{__('Taxable')}</span>
          </label>
        </AdminTabPanel>
      )}

      <AdminTabPanel active={tab === 'fulfillment'} id="product-data-panel-fulfillment" labelledBy="product-data-tab-fulfillment" className="space-y-4">
        <div className="space-y-3">
          <label className="flex items-center gap-2 text-sm text-zinc-800">
            <input
              type="checkbox"
              className={ADMIN_CHECKBOX_CLASS}
              disabled={disabled}
              checked={value.requires_shipping}
              onChange={e => onChange({ ...value, requires_shipping: e.target.checked })}
            />
            <span>{__('Requires shipping')}</span>
          </label>
          {value.requires_shipping && (
            <label className="flex max-w-xs flex-col gap-1 text-xs font-medium text-zinc-700">
              <span>{__('Weight (grams)')}</span>
              <input
                type="number"
                min={0}
                disabled={disabled}
                value={value.weight_grams}
                onChange={e => onChange({ ...value, weight_grams: Number(e.target.value) || 0 })}
                className={ADMIN_CONTROL_CLASS}
              />
            </label>
          )}
        </div>

        {value.requires_shipping && (
          <div className="border-t border-zinc-200 pt-3">
            <label className="flex items-center gap-2 text-sm text-zinc-800">
              <input
                type="checkbox"
                className={ADMIN_CHECKBOX_CLASS}
                disabled={disabled}
                checked={attachDigital}
                onChange={e => setAttachDigital(e.target.checked)}
                data-testid="attach-digital-downloads-toggle"
              />
              <span>{__('Attach digital download files')}</span>
            </label>
          </div>
        )}

        {showDigitalDownloads && (
          <ProductDigitalDownloadsSection
            entryId={entryId}
            csrfToken={csrfToken}
            disabled={disabled}
            requiresShipping={value.requires_shipping}
            onApiError={onApiError}
          />
        )}
      </AdminTabPanel>

      {hasAttributes && (
        <AdminTabPanel active={tab === 'attributes'} id="product-data-panel-attributes" labelledBy="product-data-tab-attributes">
          <ProductAttributes
            items={attributeItems}
            value={value}
            disabled={disabled}
            preferredLocale={preferredLocale}
            onApiError={onApiError}
            onChange={onChange}
          />
        </AdminTabPanel>
      )}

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
