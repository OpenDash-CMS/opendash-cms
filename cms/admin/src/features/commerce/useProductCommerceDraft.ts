import { useCallback, useEffect, useState } from 'react';
import {
  getAdminProductCommerce,
  getCommerceSettings,
  type CurrencyConfig,
  type ProductCommerceDetail,
  type ProductCommerceInput,
} from '../../api/commerce.ts';

const defaultProductInput = (): ProductCommerceInput => ({
  product_kind: 'simple',
  gallery_media_ids: [],
  taxable: true,
  requires_shipping: true,
  weight_grams: 0,
  options: [],
  variants: [
    {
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
    },
  ],
});

const toInputFromDetail = (detail: ProductCommerceDetail): ProductCommerceInput => ({
  ...detail.assignments,
  expected_commerce_version: detail.meta.version,
  product_kind: detail.meta.product_kind,
  gallery_media_ids: detail.meta.gallery_media_ids,
  taxable: detail.meta.taxable,
  requires_shipping: detail.meta.requires_shipping,
  weight_grams: detail.meta.weight_grams,
  options: detail.options.map(o => ({ name: o.name, values: o.values })),
  variants: detail.variants.map(v => ({
    id: v.id,
    sku: v.sku,
    title: v.title,
    option1: v.option1,
    option2: v.option2,
    option3: v.option3,
    price_minor: v.price_minor,
    compare_at_minor: v.compare_at_minor,
    cost_minor: v.cost_minor,
    track_inventory: v.track_inventory,
    stock_qty: v.stock_qty,
    weight_grams: v.weight_grams,
    image_media_id: v.image_media_id,
    is_default: v.is_default,
  })),
});

// RAM draft map survives 401/412/409 save failures without losing unsaved pricing or variant edits.
const commerceDraftMap = new Map<string, { value: ProductCommerceInput; dirty: boolean }>();

export function useProductCommerceDraft(
  typeKey: string,
  mode: 'list' | 'new' | 'edit',
  entryId: number | null,
  draftKey: string,
  userId: number | null,
) {
  const active = typeKey === 'product' && mode !== 'list' && userId !== null;
  const [value, setValueState] = useState<ProductCommerceInput>(() =>
    commerceDraftMap.get(draftKey)?.value ?? defaultProductInput(),
  );
  const [dirty, setDirty] = useState<boolean>(() => commerceDraftMap.get(draftKey)?.dirty ?? false);
  const [currency, setCurrency] = useState<CurrencyConfig | undefined>(undefined);

  useEffect(() => {
    if (!active) return;
    let alive = true;
    const cached = commerceDraftMap.get(draftKey);
    if (cached) {
      setValueState(cached.value);
      setDirty(cached.dirty);
    }
    void getCommerceSettings()
      .then(snap => { if (alive && snap.settings?.currency) setCurrency(snap.settings.currency); })
      .catch(() => {});

    if (mode === 'edit' && entryId !== null && !cached?.dirty) {
      void getAdminProductCommerce(entryId)
        .then(detail => {
          if (!alive) return;
          const next = toInputFromDetail(detail);
          commerceDraftMap.set(draftKey, { value: next, dirty: false });
          setValueState(next);
          setDirty(false);
        })
        .catch(() => {
          if (!alive || commerceDraftMap.get(draftKey)?.dirty) return;
          const def = defaultProductInput();
          commerceDraftMap.set(draftKey, { value: def, dirty: false });
          setValueState(def);
          setDirty(false);
        });
    } else if (mode === 'new' && !cached) {
      const def = defaultProductInput();
      commerceDraftMap.set(draftKey, { value: def, dirty: false });
      setValueState(def);
      setDirty(false);
    }
    return () => { alive = false; };
  }, [active, mode, entryId, draftKey]);

  const setCommerceDraft = useCallback((next: ProductCommerceInput) => {
    commerceDraftMap.set(draftKey, { value: next, dirty: true });
    setValueState(next);
    setDirty(true);
  }, [draftKey]);

  const markCommerceSaved = useCallback((saved: ProductCommerceDetail | null | undefined) => {
    if (!saved) return;
    const next = toInputFromDetail(saved);
    commerceDraftMap.set(draftKey, { value: next, dirty: false });
    setValueState(next);
    setDirty(false);
  }, [draftKey]);

  const clearCommerceDraft = useCallback(() => {
    commerceDraftMap.delete(draftKey);
    setDirty(false);
  }, [draftKey]);

  return {
    active,
    value,
    currency,
    dirty: active ? dirty : false,
    setCommerceDraft,
    markCommerceSaved,
    clearCommerceDraft,
  };
}
