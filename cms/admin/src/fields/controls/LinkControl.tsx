import { metadataLabel } from '../../i18n/metadata.ts';
import React, { useId, useRef, useState } from 'react';
import { useStudioEntrySearch } from '../../studio/useStudioEntrySearch.ts';
import type { EntryTableRow } from '../../features/content/types.ts';
import { ToggleSwitchControl } from '../../builder/StudioFieldControls.tsx';
import { useI18n } from '../../i18n/index.tsx';
import { FIELD_CONTROL_GRID_CLASS, fieldInputClass, useFieldVariant } from '../fieldControlTheme.ts';
import type { FieldSpec, LinkValue } from '../types.ts';
import { AdminButton } from '../../components/AdminPrimitives.tsx';
import { FieldLabelHeader } from './BasicControls.tsx';
function normalizeLink(raw: unknown): LinkValue {
  if (raw && typeof raw === 'object' && !Array.isArray(raw)) {
    const obj = raw as Record<string, unknown>;
    return {
      url: typeof obj.url === 'string' ? obj.url : '',
      label: typeof obj.label === 'string' ? obj.label : '',
      new_tab: Boolean(obj.new_tab),
      nofollow: Boolean(obj.nofollow),
    };
  }
  return { url: '', label: '', new_tab: false, nofollow: false };
}

export const LinkControl: React.FC<{
  field: FieldSpec;
  value: unknown;
  locale?: string | null;
  disabled?: boolean;
  onChange: (next: LinkValue) => void;
}> = ({ field, value, locale, disabled = false, onChange }) => {
  const { __, _x } = useI18n();
  const variant = useFieldVariant();
  const labelId = useId();
  const urlId = useId();
  const link = normalizeLink(value);
  const [expanded, setExpanded] = useState(!link.url);
  const [open, setOpen] = useState(false);
  const [search, setSearch] = useState('');
  const trigger = useRef<HTMLButtonElement>(null);
  const toggle = useRef<HTMLButtonElement>(null);
  const { entries, loading, error, retry } = useStudioEntrySearch(open && !disabled, search, locale, true);
  const hidePicker = () => {
    setOpen(false);
    setSearch('');
    trigger.current?.focus();
  };
  const href = (row: EntryTableRow) => row.public_url ??
    (row.type_key === 'page' ? `/${row.slug}/` : `/${row.type_key}/${row.slug}/`);
  const label = metadataLabel(field, 'label', field.label);
  const action = 'rounded px-1 py-1 text-xs font-medium text-od-accent hover:underline focus-visible:outline-2 focus-visible:outline-od-accent disabled:opacity-50';

  return (
    <div className={FIELD_CONTROL_GRID_CLASS} data-testid={`field-link-${field.key}`} onKeyDown={e => {
      if (e.key !== 'Escape' || !expanded || e.nativeEvent.isComposing) return;
      e.preventDefault();
      e.stopPropagation();
      if (open) hidePicker();
      else { setExpanded(false); toggle.current?.focus(); }
    }}>
      <div className="col-span-full flex min-w-0 flex-wrap items-center justify-between gap-1.5">
        <FieldLabelHeader htmlFor={expanded ? urlId : undefined} label={label} required={field.required} />
        <AdminButton ref={toggle} type="button" size="sm" variant="secondary" aria-expanded={expanded}
          onClick={() => { setExpanded(!expanded); setOpen(false); setSearch(''); }}>
          {expanded ? __('Close') : disabled ? __('View') : __('Edit')}
        </AdminButton>
      </div>
      {!expanded ? (
        <button type="button" aria-expanded={false} onClick={() => setExpanded(true)}
          className="col-span-full min-w-0 rounded-md border border-zinc-300 bg-white px-2.5 py-2 text-left text-xs hover:bg-zinc-50">
          {link.label && <span className="block truncate font-medium" title={link.label}>{link.label}</span>}
          <span title={link.url} className="block truncate text-zinc-600">{link.url || __('— Select —')}</span>
        </button>
      ) : (
        <div className="col-span-full min-w-0 space-y-2 rounded-lg border border-zinc-200 bg-zinc-50/50 p-2.5">
          <div className="space-y-1">
            <label htmlFor={labelId} className="block text-xs font-medium text-zinc-600">
              {__("Link label")}
            </label>
            <input
              id={labelId}
              type="text"
              maxLength={160}
              value={link.label ?? ''}
              placeholder={__("Button or anchor text")}
              disabled={disabled}
              onChange={e => onChange({ ...link, label: e.target.value })}
              className={fieldInputClass(variant)}
            />
          </div>

          <div className="space-y-1">
            <label htmlFor={urlId} className="block text-xs font-medium text-zinc-600">
              {_x("URL", "builder.studio_field_controls")}
            </label>
            <input
              id={urlId}
              type="text"
              maxLength={2048}
              value={link.url}
              placeholder={field.placeholder ?? __("https://... or /path")}
              disabled={disabled}
              onChange={e => onChange({ ...link, url: e.target.value })}
              className={fieldInputClass(variant)}
            />
          </div>

          <button ref={trigger} type="button" className={action} disabled={disabled}
            aria-expanded={open} onClick={() => open ? hidePicker() : setOpen(true)}>
            {open ? __('Cancel') : __('Choose page/post…')}
          </button>
          {open && !disabled && (
            <div className="space-y-1.5">
              <input type="search" autoFocus value={search} aria-label={__('Search by title…')}
                placeholder={__('Search by title…')} className={fieldInputClass(variant)}
                onChange={e => setSearch(e.target.value)} />
              {error && <div role="alert" className="text-xs text-rose-700">
                {__('Could not search entries.')} <button type="button" className={action} onClick={retry}>{__('Retry')}</button>
              </div>}
              {loading ? <p role="status" className="text-xs">{__('Loading…')}</p> :
                entries.length === 0 ? !error && <p role="status" className="text-xs">{__('No matching entries found.')}</p> :
                <div role="group" aria-label={__('Choose a published page or post')}
                  className="max-h-44 overflow-y-auto rounded border border-zinc-200 bg-white p-1">
                  {entries.map(row => (
                    <button type="button" key={row.type_key + '-' + row.id} data-link-result=""
                      className="block w-full rounded p-1.5 text-left text-xs hover:bg-zinc-100 focus-visible:outline-2 focus-visible:outline-od-accent"
                      onClick={() => {
                        onChange({ ...link, url: href(row), label: link.label || Array.from(row.title).slice(0, 160).join('') });
                        hidePicker();
                      }}>
                      <span className="block truncate">{metadataLabel(row, 'title', row.title)}</span>
                      <span className="block truncate text-zinc-500" title={href(row)}>{href(row)}</span>
                    </button>
                  ))}
                </div>}
            </div>
          )}

          <details className="space-y-1 pt-0.5">
            <summary className="cursor-pointer text-xs font-medium text-zinc-700">{__('Advanced')}</summary>
            <ToggleSwitchControl
              label={__("Open in new tab")}
              checked={Boolean(link.new_tab)}
              disabled={disabled}
              variant={variant}
              onChange={new_tab => onChange({ ...link, new_tab })}
            />
            <ToggleSwitchControl
              label={__("rel=\"nofollow\" attribute")}
              checked={Boolean(link.nofollow)}
              disabled={disabled}
              variant={variant}
              onChange={nofollow => onChange({ ...link, nofollow })}
            />
          </details>
        </div>
      )}
    </div>
  );
};
