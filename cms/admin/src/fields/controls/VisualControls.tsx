import { metadataLabel } from '../../i18n/metadata.ts';
import React, { useEffect, useId, useMemo, useState } from 'react';
import { type BuilderIconItem, getBuilderIcons } from '../../api/builder.ts';
import { ColorSwatchControl } from '../../builder/StudioFieldControls.tsx';
import { AdminButton } from '../../components/AdminPrimitives.tsx';
import { useI18n } from '../../i18n/index.tsx';
import { FIELD_CONTROL_GRID_CLASS, fieldInputClass, useFieldVariant } from '../fieldControlTheme.ts';
import { CORE_ICON_MAP } from '../icons.ts';
import type { FieldSpec } from '../types.ts';
import { FieldLabelHeader } from './BasicControls.tsx';
function splitHexAlpha(raw: string): { rgbHex: string; alpha: number } | null {
  if (/^#[0-9a-fA-F]{6}$/.test(raw)) {
    return { rgbHex: raw.toLowerCase(), alpha: 255 };
  }
  if (/^#[0-9a-fA-F]{8}$/.test(raw)) {
    return {
      rgbHex: raw.slice(0, 7).toLowerCase(),
      alpha: Number.parseInt(raw.slice(7, 9), 16),
    };
  }
  if (/^#[0-9a-fA-F]{3}$/.test(raw)) {
    const r = raw[1];
    const g = raw[2];
    const b = raw[3];
    return { rgbHex: `#${r}${r}${g}${g}${b}${b}`.toLowerCase(), alpha: 255 };
  }
  return null;
}

export const ColorControl: React.FC<{
  field: FieldSpec;
  value: unknown;
  disabled?: boolean;
  onChange: (next: string) => void;
}> = ({ field, value, disabled = false, onChange }) => {
  const { __ } = useI18n();
  const id = useId();
  const variant = useFieldVariant();
  const strVal = typeof value === 'string' ? value : '';
  const parsedAlpha = field.allow_alpha ? splitHexAlpha(strVal) : null;

  return (
    <ColorSwatchControl
      id={id}
      label={metadataLabel(field, 'label', field.label)}
      allowAlpha={field.allow_alpha}
      value={strVal}
      disabled={disabled}
      variant={variant}
      testId={`field-color-${field.key}`}
      onChange={onChange}
      footer={
        field.allow_alpha && parsedAlpha ? (
          <div className="flex items-center gap-2 rounded border border-zinc-200 bg-zinc-50 px-2 py-1 text-[11px] text-zinc-600">
            <span>{__("Opacity")}</span>
            <input
              type="range"
              min={0}
              max={255}
              step={1}
              disabled={disabled}
              value={parsedAlpha.alpha}
              aria-label={__("Opacity for {{label}}", { label: field.label })}
              onChange={e => {
                const a = Number(e.target.value);
                const hexA = a.toString(16).padStart(2, '0');
                onChange(a === 255 ? parsedAlpha.rgbHex : `${parsedAlpha.rgbHex}${hexA}`);
              }}
              className="h-1.5 flex-1 cursor-pointer accent-od-accent"
            />
            <span className="w-9 text-right font-mono tabular-nums">
              {Math.round((parsedAlpha.alpha / 255) * 100)}%
            </span>
          </div>
        ) : undefined
      }
    />
  );
};

function normalizeIcon(text: string) {
  return text.toLowerCase().normalize('NFD').replace(/\p{M}/gu, '').replace(/đ/g, 'd').replace(/[-_]+/g, ' ').trim();
}

export const IconPickerControl: React.FC<{
  field: FieldSpec;
  value: unknown;
  disabled?: boolean;
  onChange: (next: string) => void;
}> = ({ field, value, disabled = false, onChange }) => {
  const { __, uiLocale: locale } = useI18n();
  const variant = useFieldVariant();
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState('');
  const [source, setSource] = useState('');
  const [category, setCategory] = useState('');
  const [page, setPage] = useState(0);
  const [retry, setRetry] = useState(0);
  const [partial, setPartial] = useState(false);
  const [items, setItems] = useState<BuilderIconItem[]>([]);
  const [status, setCatalogPhase] = useState<'loading'|'ready'|'error'>('loading');
  const current = typeof value === 'string' ? value : '';
  const trigger = React.useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open && !current) return;
    let controller: AbortController | undefined;
    function refresh() {
      controller?.abort();
      controller = new AbortController();
      const { signal } = controller;
      setItems([]);
      setPartial(false);
      setCatalogPhase('loading');
      void getBuilderIcons(signal).then(res => {
        if (!signal.aborted) {
          setItems(res.icons);
          setPartial(res.plugin_icons_partial === true);
          setCatalogPhase('ready');
        }
      }).catch(() => {
        if (!signal.aborted) setCatalogPhase('error');
      });
    }
    refresh();
    window.addEventListener('focus', refresh);
    return () => {
      controller?.abort();
      window.removeEventListener('focus', refresh);
    };
  }, [open, current, retry]);
  useEffect(() => {
    if (disabled) setOpen(false);
  }, [disabled]);
  const chosen = status === 'ready' ? items.find(icon => icon.name === current) : undefined;
  const currentThemeSvg = chosen?.source === 'theme' || chosen?.source === 'plugin' ? chosen.svg : undefined;
  const currentPaths = chosen?.source === 'core' ? CORE_ICON_MAP.get(current) : undefined;
  const catalog = useMemo(() => items.map(item => {
    const labels = item.metadata?.label ?? {};
    const label = labels[locale] || labels[locale.split('-')[0]] || labels.en || labels.vi || item.name;
    const group = item.metadata?.category || 'other';
    const search = normalizeIcon([item.name, item.local_name, item.owner_id, group, ...Object.values(labels), ...(item.metadata?.keywords ?? [])].join(' '));
    return { ...item, label, group, search, paths: item.source === 'core' ? CORE_ICON_MAP.get(item.name) : undefined };
  }), [items, locale]);
  const categoryLabels: Record<string, string> = {
    navigation: __("Navigation"), commerce: __("Commerce"), delivery: __("Delivery"),
    payments: __("Payments"), account: __("Account"), contact: __("Contact"),
    editorial: __("Content"), services: __("Services"), status: __("Status"),
    controls: __("Controls"), other: __("Other"),
  };
  const groups = Array.from(new Set(catalog.map(item => item.group))).sort();
  const terms = normalizeIcon(query).split(/\s+/);
  const filtered = catalog.filter(item =>
    (!source || source === item.source) && (!category || item.group === category) &&
    terms.every(term => item.search.includes(term)));
  const size = 48;
  const pages = Math.ceil(filtered.length / size);
  const index = Math.max(0, Math.min(page, pages - 1));
  const grid = React.useRef<HTMLDivElement>(null);
  React.useLayoutEffect(() => {
    if (grid.current) grid.current.scrollTop = 0;
  }, [query, category, source, index]);
  function close() {
    setOpen(false);
    setPage(0);
    setQuery('');
    setCategory('');
    setSource('');
    trigger.current?.querySelector('button')?.focus();
  }

  return (
    <div className={FIELD_CONTROL_GRID_CLASS} ref={trigger} onKeyDown={e => {
      if (open && e.key === 'Escape' && !e.nativeEvent.isComposing) { e.preventDefault(); e.stopPropagation(); close(); }
    }} data-testid={`field-icon-${field.key}`}>
      <FieldLabelHeader label={metadataLabel(field, 'label', field.label)} required={field.required} />
      <div className="col-span-full space-y-1.5">
        <div className="grid grid-cols-[auto_minmax(0,1fr)] items-center gap-2 rounded-md border border-zinc-300 bg-white px-2.5 py-1.5">
          <div className="flex h-6 w-6 shrink-0 items-center justify-center rounded border border-zinc-200 bg-zinc-50 text-zinc-700">
            {currentPaths ? (
              <svg
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                strokeWidth={2}
                strokeLinecap="round"
                strokeLinejoin="round"
                className="h-4 w-4"
                aria-hidden="true"
                dangerouslySetInnerHTML={{ __html: currentPaths }}
              />
            ) : currentThemeSvg ? (
              <span
                className="inline-flex h-4 w-4 items-center justify-center [&>svg]:h-4 [&>svg]:w-4"
                aria-hidden="true"
                dangerouslySetInnerHTML={{ __html: currentThemeSvg }}
              />
            ) : (
              <span className="text-[10px] text-zinc-400">—</span>
            )}
          </div>
          <div className="min-w-0 text-xs">
            <span className="block truncate font-medium text-zinc-800" title={current}>{current || __('No icon selected')}</span>
            {chosen && <span className="block break-words text-zinc-500">
              {chosen.source === 'core' ? __('Core') : chosen.source === 'theme' ? __('Theme') : __('Plugin')}
              {chosen.owner_id && ' · ' + chosen.owner_id}
            </span>}
            {current && status === 'ready' && !chosen && <span role="status">{__('No matching icon found.')}</span>}
          </div>
          <div className="col-span-full flex flex-wrap items-center gap-1">
            <AdminButton type="button" size="sm" variant="secondary" disabled={disabled}
              aria-expanded={open} onClick={() => open ? close() : setOpen(true)}>
              {open ? __('Close') : __('Choose icon')}
            </AdminButton>
            {current && <AdminButton type="button" size="sm" variant="ghost" disabled={disabled}
              onClick={() => { onChange(''); close(); }}>{__('Clear')}</AdminButton>}
          </div>
        </div>

        {open && !disabled && (
          <div className="space-y-2 rounded-lg border border-zinc-200 bg-zinc-50/80 p-2.5">
            <input
              autoFocus
              aria-label={__("Search core, theme and plugin icons…")}
              type="search"
              value={query}
              disabled={disabled}
              placeholder={__("Search core, theme and plugin icons…")}
              onChange={e => { setPage(0); setQuery(e.target.value); }}
              className={fieldInputClass(variant)}
            />
            <div className="grid grid-cols-2 gap-2">
              <select aria-label={__("Source")} value={source} onChange={e => { setPage(0); setSource(e.target.value); }} className={fieldInputClass(variant)}>
                <option value="">{__("All")}</option>
                <option value="core">{__("Core")}</option>
                <option value="theme">{__("Theme")}</option>
                <option value="plugin">{__("Plugin")}</option>
              </select>
              <select aria-label={__("Category")} value={category} onChange={e => { setPage(0); setCategory(e.target.value); }} className={fieldInputClass(variant)}>
                <option value="">{__("All")}</option>
                {groups.map(group => <option key={group} value={group}>{categoryLabels[group] ?? group}</option>)}
              </select>
            </div>
            {partial && <p role="status">{__("Some plugin icons are unavailable.")}</p>}
            {(partial || status === 'error') && <AdminButton type="button" size="sm" variant="secondary"
              onClick={() => setRetry(n => n + 1)}>{__('Retry')}</AdminButton>}
            {status !== 'ready' ? <p role="status" className="text-xs">{status === 'error' ? __("Could not load builder icons.") : __("Loading…")}</p> : filtered.length === 0 ? (
              <p className="text-xs text-zinc-500">{__("No matching icon found.")}</p>
            ) : (
              <div ref={grid} className="grid max-h-56 grid-cols-[repeat(auto-fill,minmax(32px,1fr))] gap-1 overflow-y-auto p-1">
                {filtered.slice(index * size, (index + 1) * size).map(icon => {
                  const selected = icon.name === current;
                  const title = [icon.label, icon.name, icon.source === 'plugin' ? [__("Plugin"), icon.owner_id].join(' · ') : icon.source === 'theme' ? __("Theme") : __("Core"), icon.override ? '↪ ' + __("Core") : ''].filter(Boolean).join(' · ');
                  return (
                    <button
                      key={icon.name}
                      type="button"
                      disabled={disabled}
                      title={title}
                      aria-label={title}
                      aria-pressed={selected}
                      onClick={() => {
                        onChange(icon.name);
                        close();
                      }}
                      className={
                        'flex h-8 w-full items-center justify-center rounded-md border transition-colors focus-visible:outline-2 focus-visible:outline-od-accent ' +
                        (selected
                          ? 'border-od-accent bg-od-accent text-white'
                          : 'border-zinc-200 bg-white text-zinc-700 hover:border-zinc-300 hover:bg-zinc-100')
                      }
                    >
                      {icon.paths ? (
                        <svg
                          viewBox="0 0 24 24"
                          fill="none"
                          stroke="currentColor"
                          strokeWidth={2}
                          strokeLinecap="round"
                          strokeLinejoin="round"
                          className="h-4 w-4"
                          aria-hidden="true"
                          dangerouslySetInnerHTML={{ __html: icon.paths }}
                        />
                      ) : (
                        <span
                          className="inline-flex h-4 w-4 items-center justify-center [&>svg]:h-4 [&>svg]:w-4"
                          aria-hidden="true"
                          dangerouslySetInnerHTML={{ __html: icon.svg ?? '' }}
                        />
                      )}
                    </button>
                  );
                })}
              </div>
            )}
            {pages > 1 && <div className="flex flex-wrap items-center justify-between gap-1 text-xs">
              <AdminButton type="button" size="sm" variant="secondary" disabled={!index}
                onClick={() => setPage(index - 1)}>{__('Previous')}</AdminButton>
              <span role="status">{index + 1} / {pages}</span>
              <AdminButton type="button" size="sm" variant="secondary" disabled={index + 1 >= pages}
                onClick={() => setPage(index + 1)}>{__('Next')}</AdminButton>
            </div>}
          </div>
        )}
      </div>
    </div>
  );
};
