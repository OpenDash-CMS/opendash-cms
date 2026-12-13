import React, { useEffect, useState } from 'react';
import { EMPTY_ADMIN_LOCALE_STATE, type AdminLocaleState } from '../../api/locales.ts';
import { __, useI18n } from '../../i18n/index.tsx';
import {
  ADMIN_CHECKBOX_CLASS,
  ADMIN_CONTROL_CLASS,
  AdminAlert,
  AdminButton,
} from '../../components/AdminPrimitives.tsx';
import { listAttributes, saveAttribute, type CommerceAttribute } from '../../api/commerceAttributes.ts';
import type { ProductCommerceInput } from '../../api/commerce.ts';

type Props = { onApiError: (error: unknown, fallback: string) => void };

export function resolveAttributeLabel(
  labels: Record<string, string>,
  preferredLocale: string | undefined,
  fallbackCode: string,
): string {
  const pref = preferredLocale?.trim();
  if (pref && labels[pref]?.trim()) return labels[pref].trim();
  if (labels.en?.trim()) return labels.en.trim();
  if (labels.vi?.trim()) return labels.vi.trim();
  const first = Object.values(labels).find((value) => value.trim());
  return first?.trim() || fallbackCode;
}

export function pruneEmptyLabels(labels: Record<string, string>): Record<string, string> {
  const cleaned: Record<string, string> = {};
  for (const [k, v] of Object.entries(labels)) {
    const key = k.trim();
    const val = v.trim();
    if (key && val) cleaned[key] = val;
  }
  return cleaned;
}

function useDictionary(onApiError: Props['onApiError'], skip = false) {
  const [items, setItems] = useState<CommerceAttribute[]>([]);
  const reload = () =>
    listAttributes()
      .then((result) => setItems(result.items))
      .catch((error) => onApiError(error, __('Could not load commerce settings.')));
  useEffect(() => {
    if (!skip) void reload();
  }, [skip]);
  return { items, reload };
}

const blank = (): CommerceAttribute => ({ code: '', labels: {}, kind: 'product', filterable: true, values: [], version: 0 });

export function CommerceAttributes({
  csrfToken,
  localeState = EMPTY_ADMIN_LOCALE_STATE,
  commerceEnabled = true,
  standalone = false,
  onApiError,
}: Props & {
  csrfToken: string | null;
  localeState?: AdminLocaleState;
  commerceEnabled?: boolean;
  standalone?: boolean;
}) {
  const { uiLocale } = useI18n();
  const defaultLocale = localeState.defaultLocale?.code || uiLocale || 'en';
  const { items, reload } = useDictionary(onApiError);
  const [draft, setDraft] = useState<CommerceAttribute>(blank);
  const [locale, setLocale] = useState(defaultLocale);
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);

  useEffect(() => {
    if (draft.version === 0 && !Object.keys(draft.labels).length) {
      setLocale(defaultLocale);
    }
  }, [defaultLocale, draft.version, draft.labels]);

  const savedValuesCount = draft.version > 0 ? (items.find((x) => x.code === draft.code)?.values.length ?? 0) : 0;
  const datalistLocales = Array.from(
    new Set([
      defaultLocale,
      ...localeState.allLocales.map((item) => item.code),
      'en',
      'vi',
      ...Object.keys(draft.labels),
    ]),
  ).filter(Boolean);

  const submit = async (event: React.FormEvent) => {
    event.preventDefault();
    if (!csrfToken || busy || !commerceEnabled || !draft.values.length) return;
    setBusy(true);
    setNotice(null);
    const cleanedDraft: CommerceAttribute = {
      ...draft,
      code: draft.code.trim(),
      unit: draft.unit?.trim() || null,
      labels: pruneEmptyLabels(draft.labels),
      values: draft.values.map((v) => ({
        ...v,
        code: v.code.trim(),
        labels: pruneEmptyLabels(v.labels),
        color: v.color?.trim() || null,
        image_id: v.image_id?.trim() || null,
      })),
    };
    try {
      await saveAttribute(cleanedDraft, csrfToken);
      await reload();
      setDraft(blank());
      setLocale(defaultLocale);
      setNotice(__('Product attribute saved.'));
    } catch (e) {
      onApiError(e, __('Could not save commerce settings.'));
    } finally {
      setBusy(false);
    }
  };

  const body = (
    <>
      {!commerceEnabled ? (
        <AdminAlert tone="info" className={standalone ? undefined : 'mt-3'}>
          {__('Enable Commerce above before adding or editing product attributes.')}
        </AdminAlert>
      ) : (
        <form className={standalone ? 'max-w-3xl space-y-4' : 'mt-3 space-y-3'} onSubmit={submit}>
          {notice && <AdminAlert tone="success">{notice}</AdminAlert>}
          <select
            aria-label={__('Product Attributes')}
            className={ADMIN_CONTROL_CLASS}
            value={draft.version ? draft.code : ''}
            onChange={(e) => {
              const next = items.find((x) => x.code === e.target.value) ?? blank();
              setDraft(next);
              setNotice(null);
              setLocale(next.labels[defaultLocale] ? defaultLocale : Object.keys(next.labels)[0] || defaultLocale);
            }}
          >
            <option value="">{__('Add new attribute')}</option>
            {items.map((x) => (
              <option key={x.code} value={x.code}>
                {resolveAttributeLabel(x.labels, locale, x.code)}
              </option>
            ))}
          </select>
          <div className="grid gap-3 sm:grid-cols-3">
            <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
              <span>{__('Locale')}</span>
              <input
                required
                list="commerce-locales"
                maxLength={32}
                pattern="[A-Za-z0-9_\-]+"
                className={ADMIN_CONTROL_CLASS}
                value={locale}
                onChange={(e) => setLocale(e.target.value)}
              />
            </label>
            <datalist id="commerce-locales">
              {datalistLocales.map((key) => (
                <option key={key} value={key} />
              ))}
            </datalist>
            <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
              <span>{__('Unit')}</span>
              <input
                maxLength={48}
                className={ADMIN_CONTROL_CLASS}
                value={draft.unit ?? ''}
                onChange={(e) => setDraft({ ...draft, unit: e.target.value || null })}
              />
            </label>
            <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
              <span>{__('Position')}</span>
              <input
                type="number"
                className={ADMIN_CONTROL_CLASS}
                value={draft.position ?? 0}
                onChange={(e) => setDraft({ ...draft, position: Number(e.target.value) })}
              />
            </label>
          </div>
          <div className="grid gap-3 sm:grid-cols-3">
            <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
              <span>{__('Code')}</span>
              <input
                required
                readOnly={draft.version > 0}
                className={ADMIN_CONTROL_CLASS}
                maxLength={64}
                pattern="[a-z0-9\-]+"
                value={draft.code}
                onChange={(e) => { setNotice(null); setDraft({ ...draft, code: e.target.value }); }}
              />
            </label>
            <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
              <span>{__('Label')}</span>
              <input
                required
                className={ADMIN_CONTROL_CLASS}
                value={draft.labels[locale] ?? ''}
                onChange={(e) => { setNotice(null); setDraft({ ...draft, labels: { ...draft.labels, [locale]: e.target.value } }); }}
              />
            </label>
            <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
              <span>{__('Type')}</span>
              <select
                className={ADMIN_CONTROL_CLASS}
                disabled={draft.version > 0}
                value={draft.kind}
                onChange={(e) => setDraft({ ...draft, kind: e.target.value as CommerceAttribute['kind'] })}
              >
                <option value="product">{__('Product')}</option>
                <option value="variant">{__('Product Variants')}</option>
              </select>
            </label>
          </div>
          <label className="flex items-center gap-2 text-sm text-zinc-800">
            <input
              type="checkbox"
              className={ADMIN_CHECKBOX_CLASS}
              checked={draft.filterable}
              onChange={(e) => setDraft({ ...draft, filterable: e.target.checked })}
            />
            <span>{__('Filter')}</span>
          </label>
          {draft.values.map((v, i) => {
            const update = (next: typeof v) => setDraft({ ...draft, values: draft.values.map((x, j) => (i === j ? next : x)) });
            const canRemove = i >= savedValuesCount;
            return (
              <div key={i} className="grid items-end gap-2 sm:grid-cols-12">
                <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700 sm:col-span-3">
                  <span>{__('Code')}</span>
                  <input
                    required
                    className={ADMIN_CONTROL_CLASS}
                    readOnly={!canRemove}
                    value={v.code}
                    onChange={(e) => update({ ...v, code: e.target.value })}
                  />
                </label>
                <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700 sm:col-span-3">
                  <span>{__('Label')}</span>
                  <input
                    required
                    className={ADMIN_CONTROL_CLASS}
                    value={v.labels[locale] ?? ''}
                    onChange={(e) => update({ ...v, labels: { ...v.labels, [locale]: e.target.value } })}
                  />
                </label>
                <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700 sm:col-span-3">
                  <span>{__('Media ID')}</span>
                  <input
                    className={ADMIN_CONTROL_CLASS}
                    value={v.image_id ?? ''}
                    onChange={(e) => update({ ...v, image_id: e.target.value || null })}
                  />
                </label>
                <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700 sm:col-span-2">
                  <span>{__('Color')}</span>
                  <input
                    className={ADMIN_CONTROL_CLASS}
                    placeholder="#336699"
                    value={v.color ?? ''}
                    onChange={(e) => update({ ...v, color: e.target.value || null })}
                  />
                </label>
                <div className="flex justify-end sm:col-span-1">
                  {canRemove && (
                    <AdminButton
                      type="button"
                      variant="ghost"
                      size="sm"
                      className="text-rose-700 hover:bg-rose-50"
                      onClick={() => setDraft({ ...draft, values: draft.values.filter((_, j) => j !== i) })}
                    >
                      {__('Remove')}
                    </AdminButton>
                  )}
                </div>
              </div>
            );
          })}
          {!draft.values.length && (
            <p className="text-xs text-zinc-500">{__('Add at least one value before saving.')}</p>
          )}
          <div className="flex flex-wrap gap-2">
            <AdminButton type="button" variant="secondary" onClick={() => setDraft({ ...draft, values: [...draft.values, { code: '', labels: {} }] })}>
              {__('Add value')}
            </AdminButton>
            <AdminButton type="submit" variant="primary" loading={busy} disabled={busy || !csrfToken || !draft.values.length}>
              {__('Save')}
            </AdminButton>
          </div>
        </form>
      )}
    </>
  );

  if (standalone) {
    return <div className="space-y-4">{body}</div>;
  }

  return (
    <details className="border-t border-zinc-200 py-4">
      <summary className="cursor-pointer text-base font-semibold text-zinc-950">{__('Product Attributes')}</summary>
      {body}
    </details>
  );
}

export function ProductAttributes({
  items: providedItems,
  value,
  onChange,
  onApiError,
  disabled,
  preferredLocale,
}: Props & {
  items?: CommerceAttribute[];
  value: ProductCommerceInput;
  onChange: (v: ProductCommerceInput) => void;
  disabled: boolean;
  preferredLocale?: string;
}) {
  const { uiLocale } = useI18n();
  const activeLocale = preferredLocale?.trim() || uiLocale || 'en';
  const { items: fetchedItems } = useDictionary(onApiError, Boolean(providedItems));
  const items = providedItems ?? fetchedItems;
  if (!items.length) return null;
  const axes = value.axes ?? {};
  const mappings = value.variant_attributes ?? {};
  return (
    <fieldset className="m-0 min-w-0 space-y-3 border-0 p-0" disabled={disabled}>
      <legend className="text-xs font-semibold text-zinc-700">{__('Product Attributes')}</legend>
      {items.filter((x) => x.kind === 'product').map((x) => {
        const selectedCodes = value.attributes?.[x.code] ?? [];
        const toggleValue = (valCode: string) => {
          const next = selectedCodes.includes(valCode)
            ? selectedCodes.filter((c) => c !== valCode)
            : [...selectedCodes, valCode];
          const attributes = { ...value.attributes };
          if (next.length) attributes[x.code] = next;
          else delete attributes[x.code];
          onChange({ ...value, attributes });
        };
        return (
          <div className="flex flex-col gap-1.5 text-xs font-medium text-zinc-700" key={x.code}>
            <span>{resolveAttributeLabel(x.labels, activeLocale, x.code)}</span>
            <div className="flex flex-wrap gap-1.5">
              {x.values.map((v) => {
                const selected = selectedCodes.includes(v.code);
                return (
                  <AdminButton
                    key={v.code}
                    type="button"
                    size="sm"
                    variant={selected ? 'primary' : 'secondary'}
                    aria-pressed={selected}
                    disabled={disabled}
                    onClick={() => toggleValue(v.code)}
                  >
                    {resolveAttributeLabel(v.labels, activeLocale, v.code)}
                  </AdminButton>
                );
              })}
            </div>
          </div>
        );
      })}
      {value.options.map((opt, index) => {
        const axis = String(index + 1);
        const attr = items.find((x) => x.code === axes[axis]);
        return (
          <div key={axis} className="space-y-2">
            <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
              <span>{opt.name}</span>
              <select
                className={ADMIN_CONTROL_CLASS}
                value={axes[axis] ?? ''}
                onChange={(e) => {
                  const next = { ...axes };
                  if (e.target.value) next[axis] = e.target.value;
                  else delete next[axis];
                  const links: Record<string, Record<string, string>> = {};
                  if (Object.keys(next).length) {
                    for (const [sku, map] of Object.entries(mappings)) {
                      links[sku] = { ...map };
                      delete links[sku][axes[axis]];
                    }
                  }
                  onChange({ ...value, axes: next, variant_attributes: links });
                }}
              >
                <option value="">—</option>
                {items.filter((x) => x.kind === 'variant').map((x) => (
                  <option key={x.code} value={x.code}>{resolveAttributeLabel(x.labels, activeLocale, x.code)}</option>
                ))}
              </select>
            </label>
            {attr && opt.values.map((label) => {
              const group = value.variants.filter((v) => [v.option1, v.option2, v.option3][index] === label);
              return (
                <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700" key={label}>
                  <span>{label}</span>
                  <select
                    className={ADMIN_CONTROL_CLASS}
                    disabled={!group.length || group.some((v) => !v.sku)}
                    value={mappings[group[0]?.sku ?? '']?.[attr.code] ?? ''}
                    onChange={(e) => {
                      const next = { ...mappings };
                      for (const v of group) {
                        if (v.sku) next[v.sku] = { ...next[v.sku], [attr.code]: e.target.value };
                      }
                      onChange({ ...value, variant_attributes: next });
                    }}
                  >
                    <option value="">—</option>
                    {attr.values.map((v) => (
                      <option key={v.code} value={v.code}>{resolveAttributeLabel(v.labels, activeLocale, v.code)}</option>
                    ))}
                  </select>
                </label>
              );
            })}
          </div>
        );
      })}
    </fieldset>
  );
}
