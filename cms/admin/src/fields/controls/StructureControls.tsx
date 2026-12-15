import { metadataLabel } from '../../i18n/metadata.ts';
import { rowIds, newRowId, identifyRows } from '../rowIdentity.ts';
import React, { useState, useLayoutEffect, useRef } from 'react';
import { CoreIconSvg } from '../../components/CoreIcon.tsx';
import { AdminButton } from '../../components/AdminPrimitives.tsx';
import { useI18n } from '../../i18n/index.tsx';
import { fieldMicroButtonClass, useFieldVariant } from '../fieldControlTheme.ts';
import { initialValuesFromFields } from '../helpers.ts';
import type { FieldSpec } from '../types.ts';
import { FieldLabelHeader } from './BasicControls.tsx';

export type NestedFieldsRenderer = (props: {
  fields: readonly FieldSpec[];
  scopeValues: Record<string, unknown>;
  onScopeChange: (next: Record<string, unknown>) => void;
  disabled?: boolean;
  fieldPathPrefix: string;
  rowId?: string;
}) => React.ReactNode;

export const GroupControl: React.FC<{
  field: FieldSpec;
  value: unknown;
  disabled?: boolean;
  fieldPathPrefix: string;
  renderNestedFields: NestedFieldsRenderer;
  onChange: (next: Record<string, unknown>) => void;
}> = ({
  field,
  value,
  disabled = false,
  fieldPathPrefix,
  renderNestedFields,
  onChange,
}) => {
  const obj =
    value && typeof value === 'object' && !Array.isArray(value)
      ? (value as Record<string, unknown>)
      : {};

  return (
    <fieldset
      className="m-0 min-w-0 space-y-3 border-0 border-t border-zinc-200 p-0 pt-2"
      data-testid={`field-group-${field.key}`}
    >
      <legend className="max-w-full pr-2 text-xs font-semibold text-zinc-900">
        {metadataLabel(field, 'label', field.label)}
        {field.required && <span className="ml-0.5 text-rose-600">*</span>}
      </legend>
      {field.instructions && (
        <p className="text-[11px] text-zinc-500">{metadataLabel(field, 'instructions', field.instructions)}</p>
      )}
      {renderNestedFields({
        fields: field.fields ?? [],
        scopeValues: obj,
        onScopeChange: onChange,
        disabled,
        fieldPathPrefix: fieldPathPrefix || field.key,
      })}
    </fieldset>
  );
};

function resolveRowSummary(
  row: Record<string, unknown>,
  field: FieldSpec,
  index: number,
): string {
  // JSON object order can change after a save. Prefer the configured label, then schema order.
  const candidates = (field.fields ?? []).filter(child => !child.conditions?.length &&
    ['text', 'textarea', 'number', 'date', 'time', 'select'].includes(child.type));
  const preferred = candidates.find(child => child.key === field.item_label_field);
  for (const child of preferred ? [preferred, ...candidates] : candidates) {
    const raw = row[child.key];
    if (typeof raw === 'number' && Number.isFinite(raw)) return `#${index + 1} · ${raw}`;
    if (typeof raw === 'string' && raw.trim() && !/^[0-9a-f]{64}$/i.test(raw.trim())) {
      return `#${index + 1} · ${raw.trim()}`;
    }
  }
  return `#${index + 1}`;
}

export const RepeaterControl: React.FC<{
  field: FieldSpec;
  value: unknown;
  errors?: Record<string, string>;
  contextMaxItems: number;
  disabled?: boolean;
  fieldPathPrefix: string;
  renderNestedFields: NestedFieldsRenderer;
  onChange: (next: Record<string, unknown>[]) => void;
}> = ({
  field,
  value,
  errors,
  contextMaxItems,
  disabled = false,
  fieldPathPrefix,
  renderNestedFields,
  onChange,
}) => {
  const { __, _n } = useI18n();
  const source = Array.isArray(value) ? value : [];
  const rows: Record<string, unknown>[] = source.map(item =>
    item && typeof item === 'object' && !Array.isArray(item) ? item : {});
  const ids = rowIds(source);
  const subFields = field.fields ?? [];
  const max = Math.min(contextMaxItems, field.max_items ?? contextMaxItems);
  const min = field.min_items ?? 0;
  const layout = field.layout ?? 'accordion';
  const [collapsed, setCollapsed] = useState<Record<string, boolean>>({});
  // Keep a row open while the user fixes the highlighted input, even after the first keystroke.
  useLayoutEffect(() => {
    if (layout !== 'accordion' || !errors) return;
    const open = ids.filter((_, index) =>
      Object.keys(errors).some(key => key.startsWith(fieldPathPrefix + '[' + index + '].')));
    if (open.length) setCollapsed(prev => {
      if (open.every(id => prev[id] === false)) return prev;
      return { ...prev, ...Object.fromEntries(open.map(id => [id, false])) };
    });
  }, [errors, ids, layout, fieldPathPrefix]);
  const add = useRef<HTMLButtonElement>(null);
  const anchors = useRef(new Map<string, HTMLElement>());
  const focus = useRef<string | null>(null);
  useLayoutEffect(() => {
    if (!focus.current) return;
    const target = anchors.current.get(focus.current) ?? add.current;
    focus.current = null;
    target?.focus();
  });

  function insert(index: number, row: Record<string, unknown>) {
    if (disabled || rows.length >= max) return;
    const id = newRowId();
    focus.current = id;
    setCollapsed(prev => ({ ...prev, [id]: false }));
    onChange(identifyRows([...rows.slice(0, index), row, ...rows.slice(index)],
      [...ids.slice(0, index), id, ...ids.slice(index)]));
  }

  function remove(index: number) {
    if (disabled || rows.length <= min) return;
    focus.current = ids[index + 1] ?? ids[index - 1] ?? 'add';
    onChange(identifyRows(rows.filter((_, i) => i !== index), ids.filter((_, i) => i !== index)));
  }

  function move(index: number, delta: number) {
    const to = index + delta;
    if (disabled || !ids[to]) return;
    const next = [...rows];
    const keys = [...ids];
    [next[index], next[to]] = [next[to], next[index]];
    [keys[index], keys[to]] = [keys[to], keys[index]];
    focus.current = ids[index];
    onChange(identifyRows(next, keys));
  }

  return (
    <div className="min-w-0 space-y-2" data-testid={`field-repeater-${field.key}`} data-layout={layout}>
      <div className="flex flex-wrap items-center justify-between gap-2">
        <FieldLabelHeader label={metadataLabel(field, 'label', field.label)} required={field.required}
          badge={_n("{{count}} / {{max}} row", "{{count}} / {{max}} rows", rows.length, { max })} />
        <AdminButton ref={add} size="sm" variant="secondary" disabled={disabled || rows.length >= max}
          onClick={() => insert(rows.length, initialValuesFromFields(subFields, undefined))}>
          + {field.button_label || __("Add item")}
        </AdminButton>
      </div>
      {!rows.length && <p className="rounded-lg border border-dashed border-zinc-300 p-3 text-center text-xs text-zinc-500">
        {__("No items added yet.")}
      </p>}
      {rows.map((row, idx) => {
        const uid = ids[idx];
        const path = (fieldPathPrefix || field.key) + '[' + idx + ']';
        const hasError = Object.keys(errors ?? {}).some(key => key.startsWith(path + '.'));
        const accordion = layout === 'accordion';
        const closed = accordion && !hasError && (collapsed[uid] ?? rows.length > 1);
        const summary = resolveRowSummary(row, field, idx);
        const anchor = (el: HTMLElement | null) => {
          if (el) anchors.current.set(uid, el);
          else anchors.current.delete(uid);
        };
        const title = 'min-w-0 flex-1 text-left text-xs font-semibold text-zinc-800 rounded focus-visible:outline-od-accent';
        return (
          <div key={uid} data-testid={`field-repeater-row-${field.key}-${idx}`} data-row-id={uid}
            className="od-repeat-row min-w-0 rounded-lg border border-zinc-200 bg-white">
            <div className="od-repeat-head flex flex-wrap items-center gap-1 rounded-lg bg-zinc-50 px-2 py-1">
              {accordion ? (
                <button type="button" ref={anchor} aria-expanded={!closed}
                  className={title + ' flex min-h-8 items-center gap-1.5'}
                  aria-disabled={hasError} onClick={() => !hasError && setCollapsed(prev => ({ ...prev, [uid]: !closed }))}>
                  <span aria-hidden="true" className="text-zinc-500">{closed ? '▸' : '▾'}</span>
                  <span title={summary} className="line-clamp-2 break-all">{summary}</span>
                </button>
              ) : (
                <span ref={anchor} tabIndex={-1} title={summary} className={title + ' line-clamp-2 break-all'}>
                  {layout === 'table' ? '#' + (idx + 1) : summary}
                </span>
              )}
              <RowActions disabled={disabled} first={idx === 0} last={idx === rows.length - 1}
                canRemove={rows.length > min} canDuplicate={rows.length < max}
                move={delta => move(idx, delta)} remove={() => remove(idx)}
                duplicate={() => insert(idx + 1, structuredClone(row))} />
            </div>
            {!closed && (
              <div className="min-w-0 p-2">
                {renderNestedFields({
                  fields: subFields, scopeValues: row, disabled, fieldPathPrefix: path, rowId: uid,
                  onScopeChange: next => onChange(identifyRows(rows.map((item, i) => i === idx ? next : item), ids)),
                })}
              </div>
            )}
          </div>
        );
      })}
    </div>
  );
};

function RowActions({ disabled, first, last, canRemove, canDuplicate, move, duplicate, remove }: {
  disabled: boolean; first: boolean; last: boolean; canRemove: boolean; canDuplicate: boolean;
  move: (delta: number) => void; remove: () => void; duplicate: () => void;
}) {
  const { __, _x } = useI18n();
  const button = fieldMicroButtonClass(useFieldVariant());
  const [open, setOpen] = useState(false);
  const trigger = useRef<HTMLButtonElement>(null);
  const actions = [
    { caption: _x("Move up", "fields.common"), icon: 'arrow-up', blocked: first, run: () => move(-1) },
    { caption: _x("Move down", "fields.common"), icon: 'arrow-down', blocked: last, run: () => move(1) },
    { caption: __("Duplicate row"), icon: 'copy', blocked: !canDuplicate, run: duplicate },
    { caption: __("Remove"), icon: 'trash-2', blocked: !canRemove, run: remove },
  ];
  return (
    <div className="od-row-actions" data-open={open && !disabled}
      onBlur={e => { if (!e.currentTarget.contains(e.relatedTarget)) setOpen(false); }}
      onKeyDown={e => {
        if (e.key !== 'Escape' || !open) return;
        e.stopPropagation();
        setOpen(false);
        trigger.current?.focus();
      }}>
      <button type="button" ref={trigger} className={button + ' od-row-more'} aria-expanded={open}
        aria-label={__('More actions')} disabled={disabled} onClick={() => setOpen(!open)}>•••</button>
      <div className="od-row-buttons">
        {actions.map(action => (
          <button key={action.icon} type="button" disabled={disabled || action.blocked}
            className={button + (action.run === remove ? ' text-rose-700' : '')}
            aria-label={action.caption} title={action.caption} onClick={() => { setOpen(false); action.run(); }}>
            <CoreIconSvg name={action.icon} size={16} />
          </button>
        ))}
      </div>
    </div>
  );
}
