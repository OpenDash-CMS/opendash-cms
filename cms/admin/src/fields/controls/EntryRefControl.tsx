import { metadataLabel } from '../../i18n/metadata.ts';
import React, { useEffect, useId, useMemo, useState, useRef, useLayoutEffect } from 'react';
import { queryContentEntryTable } from '../../api/content.ts';
import type { EntryTableRow } from '../../features/content/types.ts';
import { enumLabel } from '../../i18n/enumLabels.ts';
import { useI18n } from '../../i18n/index.tsx';
import {
  FIELD_CONTROL_GRID_CLASS,
  fieldInputClass,
  fieldMicroButtonClass,
  useFieldVariant,
} from '../fieldControlTheme.ts';
import { fetchOptionsSource, resolveEntriesByIds } from '../optionsSource.ts';
import type { DynamicSelectOption, FieldSpec, ResolvedEntrySummary } from '../types.ts';
import { FieldLabelHeader } from './BasicControls.tsx';
export const EntryRefControl: React.FC<{
  field: FieldSpec;
  value: unknown;
  locale?: string | null;
  disabled?: boolean;
  onChange: (next: number | number[] | null) => void;
  onApiError: (error: unknown, fallback: string) => void;
}> = ({ field, value, locale, disabled = false, onChange, onApiError }) => {
  const { __, _x } = useI18n();
  const id = useId();
  const variant = useFieldVariant();
  const microBtnClass = fieldMicroButtonClass(variant);
  const isWildcard = field.target_types?.length === 1 && field.target_types[0] === '*';
  const multiple = Boolean(field.multiple);
  const maxItems = Math.max(1, Math.min(50, field.max_items ?? 50));

  const selectedIds = useMemo(() => {
    if (multiple) {
      return Array.isArray(value)
        ? value.filter((n): n is number => typeof n === 'number' && Number.isSafeInteger(n) && n > 0)
        : [];
    }
    return typeof value === 'number' && Number.isSafeInteger(value) && value > 0 ? [value] : [];
  }, [multiple, value]);

  const [dynamicCpts, setDynamicCpts] = useState<DynamicSelectOption[]>([]);
  const [activeCpt, setActiveCpt] = useState<string>(() =>
    !isWildcard ? (field.target_types?.[0] ?? 'post') : '',
  );
  const trigger = useRef<HTMLButtonElement>(null);
  const root = useRef<HTMLDivElement>(null);
  const panel = useRef<HTMLDivElement>(null);
  const search = useRef<HTMLInputElement>(null);
  const [manage, setManage] = useState(false);
  const [failed, setFailed] = useState(false);
  const [retry, setRetry] = useState(0);
  const [searchOpen, setSearchOpen] = useState(false);
  const [query, setQuery] = useState('');
  const [searchRows, setSearchRows] = useState<EntryTableRow[]>([]);
  const [searching, setSearching] = useState(false);
  const [resolvedMap, setResolvedMap] = useState<Record<number, ResolvedEntrySummary>>({});

  useEffect(() => {
    if (!isWildcard) {
      setActiveCpt(prev =>
        field.target_types?.includes(prev) ? prev : (field.target_types?.[0] ?? 'post'),
      );
      return;
    }
    const controller = new AbortController();
    fetchOptionsSource('content_types', { signal: controller.signal })
      .then(list => {
        if (controller.signal.aborted) return;
        setDynamicCpts(list);
        setActiveCpt(prev =>
          prev && list.some(c => c.value === prev) ? prev : (list[0]?.value ?? ''),
        );
      })
      .catch(err => {
        if (!controller.signal.aborted) {
          onApiError(err, __("Could not load dynamic options source."));
        }
      });
    return () => controller.abort();
  }, [isWildcard, field.target_types, onApiError]);

  useEffect(() => {
    setResolvedMap({});
    setSearchRows([]);
    setQuery('');
    setSearchOpen(false);
  }, [locale, disabled]);
  const selectedIdsKey = [...selectedIds].sort((a, b) => a - b).join(',');
  useEffect(() => {
    if (!selectedIdsKey) {
      return;
    }

    const controller = new AbortController();
    const ids = selectedIdsKey.split(',').map(Number);
    resolveEntriesByIds(ids, controller.signal)
      .then(items => {
        if (controller.signal.aborted) return;
        setResolvedMap(Object.fromEntries(items.map(item => [item.id, item])));
      })
      .catch(() => {
        // Non-fatal; fallback badge renders `#id`
      });
    return () => controller.abort();
  }, [selectedIdsKey, locale, disabled]);

  const close = () => {
    setSearchOpen(false);
    trigger.current?.focus({preventScroll:true});
  };
  useLayoutEffect(() => {
    if (!searchOpen) return;
    if (disabled) { setSearchOpen(false); return; }
    const outside = (event: Event) => {
      if (!root.current?.contains(event.target as Node)) setSearchOpen(false);
    };
    const popup = panel.current;
    const button = trigger.current;
    if (popup && button) {
      const scroller = button.closest('.overflow-y-auto, .overflow-auto');
      const bottom = Math.min(window.innerHeight, scroller?.getBoundingClientRect().bottom ?? window.innerHeight);
      const available = bottom - button.getBoundingClientRect().bottom - 10;
      if (available < 252) {
        if (scroller) scroller.scrollTop += 252 - available;
        else button.scrollIntoView({ block: 'center' });
      }
      popup.style.maxHeight = Math.max(104, Math.min(280, bottom - button.getBoundingClientRect().bottom - 10)) + 'px';
    }
    if (!manage) search.current?.focus({preventScroll:true});
    document.addEventListener('pointerdown', outside);
    document.addEventListener('focusin', outside);
    return () => {
      document.removeEventListener('pointerdown', outside);
      document.removeEventListener('focusin', outside);
    };
  }, [searchOpen, manage, disabled]);

  useEffect(() => {
    if (!searchOpen || !activeCpt || disabled || manage) return;
    const controller = new AbortController();
    setSearching(true);
    setFailed(false);
    setSearchRows([]);
    const timeout = window.setTimeout(() => {
      void queryContentEntryTable(
        activeCpt,
        {
          q: query.trim() || undefined,
          locale: locale ?? undefined,
          limit: 20,
        },
        controller.signal,
      )
        .then(res => {
          if (!controller.signal.aborted) setSearchRows(res.items);
        })
        .catch(err => {
          if (!controller.signal.aborted) {
            setFailed(true);
            onApiError(err, __("Could not search entries."));
          }
        })
        .finally(() => {
          if (!controller.signal.aborted) setSearching(false);
        });
    }, query.trim() ? 180 : 0);
    return () => {
      window.clearTimeout(timeout);
      controller.abort();
    };
  }, [searchOpen, activeCpt, query, locale, onApiError, disabled, manage, retry]);

  const cptOptions: DynamicSelectOption[] = isWildcard
    ? dynamicCpts
    : (field.target_types ?? []).map(tk => ({ value: tk, label: tk }));

  const addEntry = (row: EntryTableRow) => {
    setResolvedMap(prev => ({
      ...prev,
      [row.id]: {
        id: row.id,
        content_type_key: row.type_key,
        title: row.title,
        slug: row.slug,
        publication_status: row.publication_status,
        locale: row.locale ?? locale ?? '',
      },
    }));
    if (multiple) {
      if (selectedIds.includes(row.id) || selectedIds.length >= maxItems) return;
      onChange([...selectedIds, row.id]);
    } else {
      onChange(row.id);
      close();
    }
  };

  const focusAfterRemoval = useRef<number | null>(null);
  useLayoutEffect(() => {
    const index = focusAfterRemoval.current;
    focusAfterRemoval.current = null;
    if (index === null || !searchOpen || !manage) return;
    const buttons = panel.current?.querySelectorAll<HTMLButtonElement>('[data-remove-entry]');
    const next = buttons?.[Math.min(index, buttons.length - 1)];
    (next ?? panel.current?.querySelector<HTMLButtonElement>('[data-manage-entries]'))?.focus();
  }, [selectedIdsKey, searchOpen, manage]);

  const removeEntry = (entryId: number) => {
    if (multiple) {
      onChange(selectedIds.filter(idItem => idItem !== entryId));
    } else {
      onChange(null);
    }
  };

  const moveEntry = (idx: number, delta: -1 | 1) => {
    if (!multiple) return;
    const nextIdx = idx + delta;
    if (nextIdx < 0 || nextIdx >= selectedIds.length) return;
    const copy = [...selectedIds];
    [copy[idx], copy[nextIdx]] = [copy[nextIdx], copy[idx]];
    onChange(copy);
  };

  const count = selectedIds.length;
  const name = (eid: number) => resolvedMap[eid]?.title || '#' + eid;
  const describe = (eid: number) => {
    const item = resolvedMap[eid];
    return item ? [name(eid), '#' + eid, item.content_type_key, item.locale,
      enumLabel(item.publication_status)].filter(Boolean).join(' · ') : '#' + eid;
  };
  const summary = count === 0 ? _x("Choose entry", "fields.entry_ref")
    : count === 1 ? name(selectedIds[0]) : __('Selected ({{count}})', { count });
  return (
    <div className={FIELD_CONTROL_GRID_CLASS} data-testid={`field-entry-ref-${field.key}`}>
      <FieldLabelHeader htmlFor={id} label={metadataLabel(field, 'label', field.label)} required={field.required} />
      <div className="relative col-span-full min-w-0" ref={root}
        onKeyDown={event => {
          if (!searchOpen || event.nativeEvent.isComposing) return;
          if (event.key === 'Escape') {
            event.preventDefault();
            event.stopPropagation();
            close();
            return;
          }
          if (manage || event.target instanceof HTMLSelectElement) return;
          const results = [...(panel.current?.querySelectorAll<HTMLButtonElement>('[data-result]:enabled') ?? [])];
          const index = results.indexOf(event.target as HTMLButtonElement);
          if (event.key === 'Enter' && event.target === search.current) {
            event.preventDefault();
            results[0]?.click();
          } else if (['ArrowUp', 'ArrowDown'].includes(event.key)) {
            event.preventDefault();
            event.stopPropagation();
            (results[index + (event.key === 'ArrowUp' ? -1 : 1)] ?? search.current)?.focus();
          }
        }}>
        <div className="flex items-center gap-1">
          <button id={id} ref={trigger} type="button" disabled={disabled} aria-expanded={searchOpen}
            aria-controls={searchOpen ? id + '-choices' : undefined}
            className={fieldInputClass(variant) + ' flex flex-1 items-center justify-between gap-2 text-left'}
            title={count === 1 ? describe(selectedIds[0]) : summary}
            onClick={() => {
              if (searchOpen) return close();
              setManage(false);
              setQuery('');
              setSearchOpen(true);
            }}>
            <span className="truncate">{summary}</span><span aria-hidden="true">⌄</span>
          </button>
          {count === 1 && <button type="button" className={microBtnClass} disabled={disabled}
            aria-label={__('Remove')} onClick={() => { removeEntry(selectedIds[0]); close(); }}>×</button>}
        </div>
        {searchOpen && !disabled && (
          <div ref={panel} id={id + '-choices'} className="od-entry-menu absolute inset-x-0 top-full z-20 mt-1 flex max-h-72 flex-col gap-1 overflow-y-auto rounded-lg border border-zinc-300 bg-white p-2 text-xs shadow-lg">
            {!manage && <>
              {cptOptions.length > 1 && <select className={fieldInputClass(variant) + ' shrink-0'}
                aria-label={__('Content type')} value={activeCpt} onChange={e => setActiveCpt(e.target.value)}>
                {cptOptions.map(opt => <option key={opt.value} value={opt.value}>{metadataLabel(opt,'label',opt.label)}</option>)}
              </select>}
              <input type="search" ref={search} className={fieldInputClass(variant) + ' shrink-0'} value={query}
                aria-label={__('Search by title…')} placeholder={__('Search by title…')} onChange={e => setQuery(e.target.value)} />
            </>}
            {multiple && <button type="button" className="shrink-0 rounded px-1 text-left font-medium text-od-accent hover:bg-od-accent-soft"
              data-manage-entries="" aria-pressed={manage} onClick={() => setManage(!manage)}>
              {manage ? __('Back to results') : __('Selected ({{count}})', { count })}
            </button>}
            <div className="min-h-10 overflow-y-auto overscroll-contain">
              {manage ? (count === 0 ? <p>{__('No entry selected.')}</p> : selectedIds.map((eid, i) =>
                <div key={eid} className="flex items-center gap-1 py-1">
                  <span className="min-w-0 flex-1 truncate" title={describe(eid)}>{name(eid)}</span>
                  <button type="button" disabled={!i} className={microBtnClass} aria-label={_x('Move up','fields.common') + ' ' + name(eid)}
                    onClick={() => moveEntry(i, -1)}>↑</button>
                  <button type="button" disabled={i === count-1} className={microBtnClass} aria-label={_x('Move down','fields.common') + ' ' + name(eid)}
                    onClick={() => moveEntry(i, 1)}>↓</button>
                  <button type="button" className={microBtnClass} aria-label={__('Remove') + ' ' + name(eid)}
                    data-remove-entry="" onClick={() => { focusAfterRemoval.current = i; removeEntry(eid); }}>×</button>
                </div>))
                : searching ? <p role="status">{__('Loading…')}</p>
                : failed ? <button type="button" onClick={() => setRetry(retry + 1)}>{__('Retry')}</button>
                : searchRows.length === 0 ? <p role="status">{__('No matching entries found.')}</p>
                : searchRows.map(row => {
                  const picked = selectedIds.includes(row.id);
                  return <button key={row.id} type="button" data-result="" aria-pressed={picked}
                    title={row.title + ' · #' + row.id + ' · ' + enumLabel(row.publication_status)}
                    disabled={multiple && count >= maxItems && !picked}
                    className="flex w-full items-center gap-1 rounded px-1.5 py-2 text-left hover:bg-zinc-100 aria-pressed:bg-od-accent-soft disabled:opacity-50"
                    onClick={() => {
                      if (multiple && picked) removeEntry(row.id);
                      else addEntry(row);
                      if (multiple) search.current?.focus({preventScroll:true});
                    }}>
                    {picked && <span aria-hidden="true">✓</span>}
                    <span className="flex-1 truncate">{metadataLabel(row,'title',row.title)}</span>
                    <span className="text-zinc-500">#{row.id}</span>
                  </button>;
                })}
            </div>
            {multiple && count >= maxItems && <p role="status">{__('Selection limit reached.')}</p>}
          </div>
        )}
      </div>
    </div>
  );
};
