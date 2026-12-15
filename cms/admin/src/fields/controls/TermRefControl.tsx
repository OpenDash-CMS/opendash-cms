import { CoreIconSvg } from '../../components/CoreIcon.tsx';
import { metadataLabel } from '../../i18n/metadata.ts';
import React, { useEffect, useId, useLayoutEffect, useMemo, useRef, useState } from 'react';
import {
  getTaxonomyDefinition,
  listAllTaxonomyTerms,
  type TaxonomyTerm,
} from '../../api/taxonomy.ts';
import { getEffectiveBcp47, useI18n } from '../../i18n/index.tsx';
import {
  FIELD_CONTROL_GRID_CLASS,
  fieldMicroButtonClass,
  fieldInputClass,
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

  const data = result?.key === key ? result : undefined;
  const bcp47 = getEffectiveBcp47();
  const index = useMemo(() => indexTerms(data?.terms ?? [], !!data?.hierarchical, bcp47), [data, bcp47]);
  const style = field.picker_style ?? 'auto';
  const select = !multiple && style === 'select';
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
  const summary = selectedIds.length > 1 ? __('Selected ({{count}})', { count: selectedIds.length })
    : selectedIds.length ? chosen(selectedIds[0]) : '';
  const canClear = !multiple && !field.required && selectedIds.length > 0 && !select;
  const choices = [...missing.map(tid => ({ id: tid, label: chosen(tid), path: chosen(tid), depth: 0 })), ...options];

  return (
    <div className={FIELD_CONTROL_GRID_CLASS} data-testid={`field-term-ref-${field.key}`}>
      <FieldLabelHeader htmlFor={id} label={label} required={field.required} />
      <div className="col-span-full min-w-0">
        {(!data || data.failed || !dynamicTaxKey) && summary && <p className="truncate text-xs" title={summary}>{summary}</p>}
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
          ) : (
            <TermDropdown key={key} id={id} label={label} summary={summary} disabled={disabled} tags={tags}
              choices={choices} selected={selected} multiple={multiple} maxItems={maxItems}
              clear={canClear ? () => onChange(null) : undefined} choose={choose} />
          )}
      </div>
    </div>
  );
};

function TermDropdown({ id, label, summary, disabled, tags, choices, selected, multiple, maxItems, clear, choose }: {
  id: string; label: string; summary: string; disabled: boolean; tags: boolean;
  choices: { id: number; label: string; path: string; depth: number }[];
  selected: Set<number>; multiple: boolean; maxItems: number;
  clear?: () => void; choose: (id: number) => void;
}) {
  const { __ } = useI18n();
  const variant = useFieldVariant();
  const root = useRef<HTMLDivElement>(null);
  const input = useRef<HTMLInputElement>(null);
  const menu = useRef<HTMLDivElement>(null);
  const [open, setOpen] = useState(false);
  const [search, setSearch] = useState('');
  const [active, setActive] = useState<number | null>(null);
  const locale = getEffectiveBcp47();
  const filter = search.trim().toLocaleLowerCase(locale);
  const rows = choices.filter(row => row.path.toLocaleLowerCase(locale).includes(filter));
  const locked = (tid: number) => multiple && !selected.has(tid) && selected.size >= maxItems;
  const available = rows.filter(row => !locked(row.id));
  const highlight = available.find(row => row.id === active) ?? available[0];

  function close() {
    setOpen(false);
    setSearch('');
    setActive(null);
  }
  function pick(tid: number) {
    if (disabled || locked(tid)) return;
    choose(tid);
    if (!multiple) close();
    input.current?.focus({ preventScroll: true });
  }
  useLayoutEffect(() => {
    if (!open) return;
    if (disabled) { close(); return; }
    const outside = (event: Event) => {
      if (!root.current?.contains(event.target as Node)) close();
    };
    const popup = menu.current;
    if (popup) {
      const scroller = popup.parentElement?.closest('[data-studio-field-scroll], .overflow-y-auto, .overflow-auto');
      const bottom = Math.min(window.innerHeight, scroller?.getBoundingClientRect().bottom ?? window.innerHeight);
      const extra = popup.getBoundingClientRect().bottom + 8 - bottom;
      if (extra > 0 && scroller) scroller.scrollTop += extra;
      else if (extra > 0) popup.scrollIntoView({ block: 'nearest' });
    }
    document.addEventListener('pointerdown', outside);
    document.addEventListener('focusin', outside);
    return () => {
      document.removeEventListener('pointerdown', outside);
      document.removeEventListener('focusin', outside);
    };
  }, [open, disabled]);
  useLayoutEffect(() => {
    if (open && highlight) document.getElementById(id + '-' + highlight.id)?.scrollIntoView({ block: 'nearest' });
  }, [open, id, highlight?.id]);

  return (
    <div className="relative flex min-w-0 items-center gap-1" ref={root}>
      <div className="relative min-w-0 flex-1">
        <input ref={input} id={id} role="combobox" aria-autocomplete="list" autoComplete="off"
          aria-expanded={open} aria-controls={open ? id + '-terms' : undefined}
          aria-activedescendant={open && highlight ? id + '-' + highlight.id : undefined}
          disabled={disabled} placeholder={open ? __('Filter terms…') : __('— Select —')}
          className={fieldInputClass(variant) + ' truncate !pr-7 ' + (open ? '' : 'cursor-pointer')}
          value={open ? search : summary} title={summary}
          onFocus={e => e.currentTarget.select()}
          onClick={() => { if (!open) { setActive(selected.values().next().value ?? null); setOpen(true); } }}
          onChange={e => { setSearch(e.target.value); setActive(null); setOpen(true); }}
          onKeyDown={e => {
            if (e.nativeEvent.isComposing) return;
            if (e.key === 'Tab') { close(); return; }
            if (!['ArrowDown', 'ArrowUp', 'Enter', 'Escape'].includes(e.key)) return;
            if (e.key === 'Escape' && !open) return;
            e.preventDefault();
            e.stopPropagation();
            if (e.key === 'Escape') { close(); e.currentTarget.select(); return; }
            if (!open) { setOpen(true); return; }
            if (e.key === 'Enter') { if (highlight) pick(highlight.id); return; }
            const idx = available.findIndex(row => row.id === highlight?.id);
            const step = e.key === 'ArrowDown' ? 1 : -1;
            if (available.length) setActive(available[(idx + step + available.length) % available.length].id);
          }} />
        <CoreIconSvg name="chevron-down" size={15}
          className={'pointer-events-none absolute right-2 top-1/2 -translate-y-1/2 text-zinc-500 ' + (open ? 'rotate-180' : '')} />
      </div>
      {clear && <button type="button" aria-label={__('Clear')} title={__('Clear')} disabled={disabled}
        className={fieldMicroButtonClass(variant)} onClick={() => { clear(); close(); input.current?.focus(); }}>
        <CoreIconSvg name="x" size={14} />
      </button>}
      {open && !disabled && (
        <div ref={menu} id={id + '-terms'} role="listbox" aria-label={label} aria-multiselectable={multiple}
          className={'od-entry-menu absolute inset-x-0 top-full z-20 mt-1 max-h-48 overflow-y-auto rounded-lg border border-zinc-300 bg-white p-1 text-xs shadow-lg ' +
            (tags ? 'flex flex-wrap gap-1' : '')}>
          {!rows.length && <p role="status" className="px-2 py-1.5 text-zinc-500">{__('No terms found.')}</p>}
          {rows.map(row => {
            const checked = selected.has(row.id);
            return (
              <div key={row.id} id={id + '-' + row.id} role="option" aria-selected={checked}
                aria-disabled={locked(row.id)} onMouseDown={e => e.preventDefault()}
                onClick={() => pick(row.id)} style={{paddingLeft: 8 + row.depth * 10}}
                className={'flex min-h-8 cursor-pointer items-center gap-2 rounded-md py-1 pr-2 hover:bg-zinc-100 aria-disabled:cursor-default aria-disabled:opacity-50 ' +
                  (tags ? 'border border-zinc-200 ' : '') +
                  (highlight?.id === row.id ? 'bg-zinc-100 ' : '') + (checked ? 'font-medium text-od-accent' : '')}>
                <span aria-hidden="true" className={'grid size-4 shrink-0 place-items-center ' +
                  (multiple ? 'rounded border ' + (checked ? 'border-od-accent bg-od-accent text-white' : 'border-zinc-300') : '')}>
                  {checked && <CoreIconSvg name="check" size={13} />}
                </span>
                <span className="min-w-0 break-words">{row.label}</span>
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
}
