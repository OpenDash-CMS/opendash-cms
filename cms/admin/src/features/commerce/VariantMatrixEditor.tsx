import React from 'react';
import { __ } from '../../i18n/index.tsx';
import { ADMIN_CHECKBOX_CLASS, AdminButton } from '../../components/AdminPrimitives.tsx';
import type { ProductOptionInput, VariantInput } from '../../api/commerce.ts';
import { mediaThumbnailUrl } from '../../api/media.ts';
import { CommerceMoneyInput } from './CommerceMoneyInput.tsx';

interface VariantMatrixEditorProps {
  options: ProductOptionInput[];
  variants: VariantInput[];
  currencyCode: string;
  currencyDecimals?: number;
  disabled: boolean;
  onChange: (nextOptions: ProductOptionInput[], nextVariants: VariantInput[]) => void;
  onPickVariantImage: (variantIdx: number) => void;
}

function buildCombinations(axes: ProductOptionInput[], existing: VariantInput[]): VariantInput[] {
  const cleanAxes = axes
    .map(a => ({
      name: a.name.trim(),
      values: Array.from(new Set(a.values.map(v => v.trim()).filter(Boolean))),
    }))
    .filter(a => a.name && a.values.length > 0)
    .slice(0, 3);
  if (cleanAxes.length === 0) return existing;

  let combos: Array<[string | null, string | null, string | null]> = [];
  const a0 = cleanAxes[0]?.values ?? [];
  const a1 = cleanAxes[1]?.values ?? [null as string | null];
  const a2 = cleanAxes[2]?.values ?? [null as string | null];
  for (const v0 of a0) {
    for (const v1 of a1) {
      for (const v2 of a2) {
        if (combos.length < 100) combos.push([v0, v1, v2]);
      }
    }
  }

  return combos.map(([o1, o2, o3], idx) => {
    const match = existing.find(
      v => (v.option1 ?? null) === o1 && (v.option2 ?? null) === o2 && (v.option3 ?? null) === o3,
    );
    const title = [o1, o2, o3].filter(Boolean).join(' / ');
    if (match) {
      return { ...match, title, is_default: idx === 0 };
    }
    const basePrice = existing[0]?.price_minor ?? 0;
    return {
      sku: null,
      title,
      option1: o1,
      option2: o2,
      option3: o3,
      price_minor: basePrice,
      compare_at_minor: null,
      cost_minor: null,
      track_inventory: true,
      stock_qty: 0,
      weight_grams: existing[0]?.weight_grams ?? 0,
      image_media_id: null,
      is_default: idx === 0,
    };
  });
}

interface AxisRowProps {
  idx: number;
  opt: ProductOptionInput;
  disabled: boolean;
  onAxisName: (idx: number, name: string) => void;
  onAxisValues: (idx: number, raw: string) => void;
  onRemoveAxis: (idx: number) => void;
}

const AxisRow: React.FC<AxisRowProps> = ({
  idx,
  opt,
  disabled,
  onAxisName,
  onAxisValues,
  onRemoveAxis,
}) => {
  const [text, setText] = React.useState(() => opt.values.join(', '));
  const joined = opt.values.join(', ');
  React.useEffect(() => {
    setText(joined);
  }, [joined]);
  return (
    <div className="grid grid-cols-1 gap-2 rounded-lg border border-zinc-200 bg-zinc-50 p-3 sm:grid-cols-12">
      <input
        type="text"
        disabled={disabled}
        value={opt.name}
        onChange={e => onAxisName(idx, e.target.value)}
        placeholder={__("Option name (e.g. Size)")}
        data-testid={`commerce-option-name-${idx}`}
        className="h-8 rounded border border-zinc-300 bg-white px-2.5 text-sm sm:col-span-4"
      />
      <input
        type="text"
        disabled={disabled}
        value={text}
        onChange={e => setText(e.target.value)}
        onBlur={e => onAxisValues(idx, e.target.value)}
        placeholder={__("Values comma-separated (e.g. S, M, L)")}
        data-testid={`commerce-option-values-${idx}`}
        className="h-8 rounded border border-zinc-300 bg-white px-2.5 text-sm sm:col-span-7"
      />
      <AdminButton
        variant="ghost"
        size="sm"
        disabled={disabled}
        onClick={() => onRemoveAxis(idx)}
        className="text-rose-700 hover:bg-rose-50 sm:col-span-1"
      >
        {__("Del")}
      </AdminButton>
    </div>
  );
};

export const VariantMatrixEditor: React.FC<VariantMatrixEditorProps> = ({
  options,
  variants,
  currencyCode,
  currencyDecimals = 0,
  disabled,
  onChange,
  onPickVariantImage,
}) => {
  const handleAddAxis = () => {
    if (options.length >= 3) return;
    onChange([...options, { name: options.length === 0 ? 'Size' : 'Color', values: ['Default'] }], variants);
  };

  const handleAxisName = (idx: number, name: string) => {
    const next = options.map((o, i) => (i === idx ? { ...o, name } : o));
    onChange(next, variants);
  };

  const handleAxisValues = (idx: number, raw: string) => {
    const values = raw.split(',').map(s => s.trim()).filter(Boolean).slice(0, 30);
    const next = options.map((o, i) => (i === idx ? { ...o, values } : o));
    onChange(next, variants);
  };

  const handleRemoveAxis = (idx: number) => {
    const next = options.filter((_, i) => i !== idx);
    onChange(next, buildCombinations(next, variants));
  };

  const updateVariant = (idx: number, patch: Partial<VariantInput>) => {
    onChange(options, variants.map((v, i) => (i === idx ? { ...v, ...patch } : v)));
  };

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <h4 className="text-xs font-semibold uppercase tracking-wide text-zinc-600">{__("Variant Option Axes (max 3)")}</h4>
        <div className="flex gap-2">
          {options.length < 3 && (
            <AdminButton
              variant="secondary"
              size="sm"
              disabled={disabled}
              onClick={handleAddAxis}
            >
              {__("+ Add option")}
            </AdminButton>
          )}
          <AdminButton
            variant="primary"
            size="sm"
            disabled={disabled || options.length === 0}
            data-testid="commerce-generate-variants"
            onClick={() => onChange(options, buildCombinations(options, variants))}
          >
            {__("Generate variants")}
          </AdminButton>
        </div>
      </div>

      <div className="space-y-2">
        {options.map((opt, idx) => (
          <AxisRow
            key={idx}
            idx={idx}
            opt={opt}
            disabled={disabled}
            onAxisName={handleAxisName}
            onAxisValues={handleAxisValues}
            onRemoveAxis={handleRemoveAxis}
          />
        ))}
      </div>

      {variants.length > 0 && (
        <div className="overflow-x-auto rounded-lg border border-zinc-200">
          <table className="w-full text-left text-xs">
            <thead className="border-b border-zinc-200 bg-zinc-50 text-zinc-600">
              <tr>
                <th className="px-2.5 py-2">{__("Variant")}</th>
                <th className="px-2.5 py-2">{__("SKU")}</th>
                <th className="px-2.5 py-2">{__("Price ({{currency}})", { currency: currencyCode })}</th>
                <th className="px-2.5 py-2">{__("Compare-at price")}</th>
                <th className="px-2.5 py-2">{__("Stock")}</th>
                <th className="px-2.5 py-2">{__("Track")}</th>
                <th className="px-2.5 py-2">{__("Image")}</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-zinc-100">
              {variants.map((v, idx) => {
                const vTitle = v.title ?? ([v.option1, v.option2, v.option3].filter(Boolean).join(' / ') || 'Variant');
                return (
                  <tr key={idx}>
                    <td className="px-2.5 py-2 font-medium text-zinc-900">{vTitle}</td>
                    <td className="px-2.5 py-2">
                      <input
                        type="text"
                        disabled={disabled}
                        value={v.sku ?? ''}
                        onChange={e => updateVariant(idx, { sku: e.target.value || null })}
                        placeholder={__("SKU")}
                        data-testid={`commerce-variant-sku-${idx}`}
                        className="h-7 w-24 rounded border border-zinc-300 px-2"
                      />
                    </td>
                    <td className="px-2.5 py-2">
                      <CommerceMoneyInput
                        minorValue={v.price_minor}
                        decimals={currencyDecimals}
                        disabled={disabled}
                        testId={`commerce-variant-price-${idx}`}
                        className="h-7 w-24 rounded border border-zinc-300 px-2"
                        onChangeMinor={val => updateVariant(idx, { price_minor: val ?? 0 })}
                      />
                    </td>
                    <td className="px-2.5 py-2">
                      <CommerceMoneyInput
                        minorValue={v.compare_at_minor}
                        decimals={currencyDecimals}
                        allowEmpty
                        disabled={disabled}
                        testId={`commerce-variant-compare-${idx}`}
                        className="h-7 w-24 rounded border border-zinc-300 px-2"
                        onChangeMinor={val => updateVariant(idx, { compare_at_minor: val })}
                      />
                    </td>
                    <td className="px-2.5 py-2">
                      <input
                        type="number"
                        min={0}
                        disabled={disabled || !v.track_inventory}
                        value={v.stock_qty}
                        onChange={e => updateVariant(idx, { stock_qty: Number(e.target.value) || 0 })}
                        data-testid={`commerce-variant-stock-${idx}`}
                        className="h-7 w-16 rounded border border-zinc-300 px-2 disabled:bg-zinc-100"
                      />
                    </td>
                    <td className="px-2.5 py-2">
                      <input
                        type="checkbox"
                        className={ADMIN_CHECKBOX_CLASS}
                        disabled={disabled}
                        checked={v.track_inventory}
                        onChange={e => updateVariant(idx, { track_inventory: e.target.checked })}
                      />
                    </td>
                    <td className="px-2.5 py-2">
                      <div className="flex items-center gap-1.5">
                        {v.image_media_id && (
                          <img src={mediaThumbnailUrl(v.image_media_id)} alt={vTitle} className="h-6 w-6 rounded object-cover" />
                        )}
                        <AdminButton
                          variant="secondary"
                          size="sm"
                          disabled={disabled}
                          onClick={() => onPickVariantImage(idx)}
                        >
                          {v.image_media_id ? __("Change") : __("Pick")}
                        </AdminButton>
                      </div>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      )}
    </div>
  );
};
