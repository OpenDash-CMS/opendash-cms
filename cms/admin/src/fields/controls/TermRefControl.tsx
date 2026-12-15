import { metadataLabel } from '../../i18n/metadata.ts';
import React, { useEffect, useId, useMemo, useRef, useState } from 'react';
import {
  getTaxonomyDefinition,
  listAllTaxonomyTerms,
  type TaxonomyTerm,
} from '../../api/taxonomy.ts';
import { getEffectiveBcp47, useI18n } from '../../i18n/index.tsx';
import {
  FIELD_CONTROL_GRID_CLASS,
  fieldCheckboxClass,
  fieldInputClass,
  fieldRadioClass,
  useFieldVariant,
} from '../fieldControlTheme.ts';
import type { FieldSpec } from '../types.ts';
import { FieldLabelHeader } from './BasicControls.tsx';

function indexTerms(terms: TaxonomyTerm[], hierarchical: boolean, locale: string) {
  const children = new Map<number | null, TaxonomyTerm[]>();
  const ids = new Set(terms.map(t => t.id));
  const counts = new Map<string, number>();
  for (const term of terms) {
    const key = term.name.toLocaleLowerCase(locale);
    counts.set(key, (counts.get(key) ?? 0) + 1);
    const parent = hierarchical && term.parent_id && ids.has(term.parent_id) ? term.parent_id : null;
    const list = children.get(parent) ?? [];
    list.push(term);
    children.set(parent, list);
  }
  const ordered = new Map<number, { id: number; label: string; path: string; depth: number }>();
  function visit(term: TaxonomyTerm, parent: string, depth: number) {
    if (ordered.has(term.id)) return;
    const path = parent ? parent + ' › ' + term.name : term.name;
    const duplicate = (counts.get(term.name.toLocaleLowerCase(locale)) ?? 0) > 1;
    const label = duplicate ? path + ' · #' + term.id : term.name;
    ordered.set(term.id, { id: term.id, label, path, depth });
    for (const child of children.get(term.id) ?? []) visit(child, path, Math.min(4, depth + 1));
  }
  for (const term of children.get(null) ?? []) visit(term, '', 0);
  return ordered;
}

export const TermRefControl: React.FC<{
  field: FieldSpec;
  value: unknown;
  scopeValues: Record<string, unknown>;
  rootValues: Record<string, unknown>;
  scopeSpecs: readonly FieldSpec[];
  rootSpecs: readonly FieldSpec[];
  locale?: string | null;
  disabled?: boolean;
  onChange: (next: number | number[] | null) => void;
  onApiError: (error: unknown, fallback: string) => void;
}> = ({
  field,
  value,
  scopeValues,
  rootValues,
  scopeSpecs,
  rootSpecs,
  locale,
  disabled = false,
  onChange,
  onApiError,
}) => {
  const { __ } = useI18n();
  const id = useId();
  const variant = useFieldVariant();
  const multiple = Boolean(field.multiple);
  const maxItems = Math.max(1, Math.min(50, field.max_items ?? 50));

  const dynamicTaxKey = useMemo(() => {
    if (!field.taxonomy_from_field) return field.taxonomy ?? '';
    const refKey = field.taxonomy_from_field;
    const spec = scopeSpecs.find(s => s.key === refKey) ?? rootSpecs.find(s => s.key === refKey);
    const raw = Object.prototype.hasOwnProperty.call(scopeValues, refKey)
      ? scopeValues[refKey]
      : Object.prototype.hasOwnProperty.call(rootValues, refKey)
        ? rootValues[refKey]
        : spec?.default;
    return typeof raw === 'string' ? raw.trim() : '';
  }, [field.taxonomy, field.taxonomy_from_field, scopeValues, rootValues, scopeSpecs, rootSpecs]);

  const selectedIds = useMemo(() => {
    if (multiple) {
      return Array.isArray(value)
        ? value.filter((n): n is number => typeof n === 'number' && Number.isSafeInteger(n) && n > 0)
        : [];
    }
    return typeof value === 'number' && Number.isSafeInteger(value) && value > 0 ? [value] : [];
  }, [multiple, value]);


  const [attempt, setAttempt] = useState(0);
  const [result, setResult] = useState<{
    key: string; terms: TaxonomyTerm[]; hierarchical: boolean; failed: boolean;
  }>();
  const [search, setSearch] = useState('');
  const error = useRef(onApiError);
  error.current = onApiError;
  const key = JSON.stringify([dynamicTaxKey, locale, attempt]);
  useEffect(() => {
    if (!dynamicTaxKey) return;
    const controller = new AbortController();
    const { signal } = controller;
    Promise.all([
      listAllTaxonomyTerms(dynamicTaxKey, signal, locale),
      getTaxonomyDefinition(dynamicTaxKey, signal),
    ]).then(([terms, def]) => {
      if (!signal.aborted) setResult({ key, terms, hierarchical: def.hierarchical, failed: false });
    }).catch(err => {
      if (signal.aborted) return;
      setResult({ key, terms: [], hierarchical: false, failed: true });
      error.current(err, __('Could not load taxonomy terms.'));
    });
    return () => controller.abort();
  }, [key, dynamicTaxKey, locale]);
  useEffect(() => setSearch(''), [dynamicTaxKey, locale]);

  const data = result?.key === key ? result : undefined;
  const bcp47 = getEffectiveBcp47();
  const index = useMemo(() => indexTerms(data?.terms ?? [], !!data?.hierarchical, bcp47), [data, bcp47]);
  const query = search.trim().toLocaleLowerCase(bcp47);
  const rows = [...index.values()].filter(item => item.path.toLocaleLowerCase(bcp47).includes(query));
  const style = field.picker_style ?? 'auto';
  const select = !multiple && (style === 'select' || (style === 'auto' && !data?.hierarchical));
  const tags = multiple && style === 'tags';
  const selected = new Set(selectedIds);
  const label = metadataLabel(field, 'label', field.label);
  const chosen = (tid: number) => index.get(tid)?.label ?? '#' + tid;
  const remove = (tid: number) => onChange(multiple ? selectedIds.filter(v => v !== tid) : null);
  const choose = (tid: number) => {
    if (!multiple) onChange(tid);
    else if (selected.has(tid)) remove(tid);
    else if (selectedIds.length < maxItems) onChange([...selectedIds, tid]);
  };
  const options = [...index.values()];
  const missing = selectedIds.filter(tid => !index.has(tid));
  const summary = tags || !data || data.failed ? selectedIds : missing;
  const canClear = !multiple && !field.required && selectedIds.length > 0 && !missing.length && !select;

  return (
    <div className={FIELD_CONTROL_GRID_CLASS} data-testid={`field-term-ref-${field.key}`}>
      <div className="col-span-full flex min-w-0 flex-wrap items-center justify-between gap-1.5">
        <FieldLabelHeader htmlFor={id} label={label} required={field.required} />
        {canClear && <button type="button" disabled={disabled} onClick={() => onChange(null)}
          className="rounded border border-zinc-200 bg-white px-2 text-xs text-zinc-700 hover:bg-zinc-50">{__('Clear')}</button>}
      </div>
      <div className="col-span-full min-w-0 space-y-1.5">
        {summary.length > 0 && (!select || !data || data.failed) && (
          <div className="flex flex-wrap gap-1">
            {summary.map(tid => (
              <button type="button" key={tid} disabled={disabled || !dynamicTaxKey || !data || data.failed}
                className="max-w-full rounded border border-zinc-200 bg-zinc-50 px-2 py-1 text-left text-xs break-words"
                aria-label={__('Remove {{value1}}', {value1: chosen(tid)})}
                onClick={() => remove(tid)}>
                {chosen(tid)} {data && !data.failed && '×'}
              </button>
            ))}
          </div>
        )}
        {!dynamicTaxKey ? <p className="text-xs text-zinc-600">{__('Select a taxonomy in the controlling field first.')}</p>
          : !data ? <p role="status" className="text-xs">{__('Loading…')}</p>
          : data.failed ? <div className="text-xs text-rose-700" role="alert">
            {__('Could not load taxonomy terms.')} <button type="button" className="underline"
              onClick={() => setAttempt(v => v + 1)}>{__('Retry')}</button>
          </div>
          : select ? (
            <select id={id} disabled={disabled} value={selectedIds[0] ?? ''}
              onChange={e => onChange(e.target.value ? Number(e.target.value) : null)}
              className={fieldInputClass(variant)}>
              <option value="">{__('— Select —')}</option>
              {missing.map(tid => <option key={tid} value={tid}>{chosen(tid)}</option>)}
              {options.map(row => <option key={row.id} value={row.id}>{'— '.repeat(row.depth)}{row.label}</option>)}
            </select>
          ) : <>
            <input id={id} type="search" value={search} disabled={disabled}
              placeholder={__('Filter terms…')} onChange={e => setSearch(e.target.value)}
              onKeyDown={e => {
                if (e.key === 'Escape' && search && !e.nativeEvent.isComposing) {
                  e.preventDefault(); e.stopPropagation(); setSearch('');
                }
              }} className={fieldInputClass(variant)} />
            <div role={multiple ? 'group' : 'radiogroup'} aria-label={label}
              className={'max-h-48 overflow-y-auto rounded-md border border-zinc-200 bg-white p-1.5 ' +
                (tags ? 'flex flex-wrap gap-1' : 'space-y-0.5')}>
              {!rows.length && <p role="status" className="text-xs text-zinc-500">{__('No terms found.')}</p>}
              {rows.map(row => {
                const active = selected.has(row.id);
                const locked = disabled || (multiple && !active && selectedIds.length >= maxItems);
                if (tags) return <button key={row.id} type="button" disabled={locked} aria-pressed={active}
                  className="max-w-full rounded-md border border-zinc-200 px-2 py-1 text-left text-xs break-words aria-pressed:bg-od-accent-soft disabled:opacity-50"
                  onClick={() => choose(row.id)}>{row.label}</button>;
                return <label key={row.id} style={{ paddingLeft: row.depth * 10 + 4 }}
                  className={'flex min-h-8 items-center gap-2 rounded pr-1 hover:bg-zinc-50 ' +
                    (locked ? 'opacity-60 ' : 'cursor-pointer ') + (variant === 'admin' ? 'text-sm' : 'text-xs')}>
                  <input type={multiple ? 'checkbox' : 'radio'} name={multiple ? undefined : id}
                    checked={active} disabled={locked} onChange={() => choose(row.id)}
                    className={multiple ? fieldCheckboxClass(variant) : fieldRadioClass(variant)} />
                  <span className="min-w-0 break-words">{row.label}</span>
                </label>;
              })}
            </div>
          </>}
      </div>
    </div>
  );
};
