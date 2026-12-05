import { metadataLabel } from '../../i18n/metadata.ts';
import React, { useEffect, useState } from 'react';
import { queryContentEntryTable, type OwnedContentTypeWithSettings } from '../../api/content.ts';
import { listAllTaxonomyTerms, type TaxonomyDefinition } from '../../api/taxonomy.ts';
import { AdminButton } from '../../components/AdminPrimitives.tsx';
import { __, useI18n } from '../../i18n/index.tsx';
export interface LocationChoice { value: string; label: string }
export const LOCATION_CONTROL = 'h-8 w-full min-w-0 rounded-md border border-zinc-300 bg-white px-2.5 text-xs text-zinc-900 focus-visible:outline-2 focus-visible:outline-od-accent disabled:opacity-50';

/** Search never changes the saved target. Missing provider targets remain selectable. */
export const LocationChoicePicker: React.FC<{
  choices: readonly LocationChoice[];
  value: string;
  disabled?: boolean;
  onChange: (value: string) => void;
  searchable?: boolean;
}> = ({ choices, value, disabled, onChange, searchable = true }) => {
  useI18n();
  const [search, setSearch] = useState('');
  const visible = choices.filter(choice => `${choice.label} ${choice.value}`.toLocaleLowerCase().includes(search.toLocaleLowerCase()));
  const current = choices.find(choice => choice.value === value);
  return <div className={searchable ? 'grid grid-cols-1 gap-1.5 sm:grid-cols-2' : 'min-w-0'}>
    {searchable && <input type="search" aria-label={__("Search rule targets")} placeholder={__("Search rule targets")}
      className={LOCATION_CONTROL} value={search} disabled={disabled} onChange={e => setSearch(e.target.value)} />}
    <select aria-label={__("Rule value")} className={LOCATION_CONTROL} value={value} disabled={disabled}
      onChange={e => onChange(e.target.value)}>
      <option value="">{__("Choose a target")}</option>
      {value && !visible.some(choice => choice.value === value) && <option value={value}>{current?.label ?? value}</option>}
      {visible.map(choice => <option key={choice.value} value={choice.value}>{metadataLabel(choice, 'label', choice.label)}</option>)}
    </select>
  </div>;
};

export const LocationRecordPicker: React.FC<{
  kind: 'entry_id' | 'entry_taxonomy';
  value: string;
  contentTypes: readonly OwnedContentTypeWithSettings[];
  taxonomies: readonly TaxonomyDefinition[];
  disabled?: boolean;
  onChange: (value: string) => void;
  onApiError?: (cause: unknown, fallback: string) => void;
}> = ({ kind, value, contentTypes, taxonomies, disabled, onChange, onApiError }) => {
  useI18n();
  const [source, setSource] = useState(() => kind === 'entry_taxonomy' ? value.split(':')[0] || 'category' : contentTypes[0]?.descriptor.key ?? 'post');
  const [search, setSearch] = useState('');
  const [offset, setOffset] = useState(0);
  const [choices, setChoices] = useState<LocationChoice[]>([]);
  const [hasNext, setHasNext] = useState(false);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState('');
  const [retry, setRetry] = useState(0);
  useEffect(() => {
    if (kind === 'entry_taxonomy' && value.includes(':')) setSource(value.split(':')[0]);
  }, [kind, value]);
  useEffect(() => {
    const controller = new AbortController();
    setLoading(true);
    setError('');
    setChoices([]);
    const timer = window.setTimeout(() => {
      const task = kind === 'entry_id'
        ? queryContentEntryTable(source, { q: search, limit: 50, offset, sort: 'title', order: 'asc' }, controller.signal)
          .then(page => ({ items: page.items.map(entry => ({ value: String(entry.id), label: `${entry.title || entry.slug} (#${entry.id})` })), more: offset + page.items.length < page.total }))
        : listAllTaxonomyTerms(source, controller.signal).then(terms => ({
          items: terms.map(term => ({ value: `${source}:${term.id}`, label: `${term.name} (${source}:${term.id})` })), more: false,
        }));
      void task.then(result => {
        if (controller.signal.aborted) return;
        setChoices(result.items);
        setHasNext(result.more);
      }).catch(cause => {
        if (controller.signal.aborted) return;
        const fallback = __("Could not load rule targets.");
        setError(fallback);
        onApiError?.(cause, fallback);
      }).finally(() => { if (!controller.signal.aborted) setLoading(false); });
    }, 200);
    return () => { controller.abort(); window.clearTimeout(timer); };
  }, [kind, source, kind === 'entry_id' ? search : '', offset, retry]);
  const sources = kind === 'entry_id'
    ? contentTypes.map(type => ({ value: type.descriptor.key, label: type.descriptor.label }))
    : taxonomies.map(taxonomy => ({ value: taxonomy.key, label: taxonomy.label }));
  return <div className="space-y-1">
    <select className={LOCATION_CONTROL} aria-label={kind === 'entry_id' ? __("Content Type") : __("Taxonomy")}
      value={source} disabled={disabled} onChange={e => { setSource(e.target.value); setOffset(0); }}>
      {!sources.some(item => item.value === source) && <option value={source}>{source}</option>}
      {sources.map(item => <option key={item.value} value={item.value}>{metadataLabel(item, 'label', item.label)}</option>)}
    </select>
    {kind === 'entry_id' && <input type="search" className={LOCATION_CONTROL} aria-label={__("Search entries")}
      placeholder={__("Search entries")} value={search} disabled={disabled}
      onChange={e => { setSearch(e.target.value); setOffset(0); }} />}
    <LocationChoicePicker searchable={kind !== 'entry_id'} choices={choices} value={value} disabled={disabled || loading} onChange={onChange} />
    {loading && <p className="text-xs" role="status">{__("Loading…")}</p>}
    {error && <div className="flex flex-wrap items-center gap-2 text-xs text-rose-700" role="alert"><span>{error}</span><AdminButton variant="secondary" size="sm" disabled={disabled}
      onClick={() => setRetry(n => n + 1)}>{__("Retry")}</AdminButton></div>}
    {kind === 'entry_id' && <div className="flex gap-1.5">
      <AdminButton variant="secondary" size="sm" disabled={disabled || loading || offset === 0} onClick={() => setOffset(n => Math.max(0, n - 50))}>{__("Previous")}</AdminButton>
      <AdminButton variant="secondary" size="sm" disabled={disabled || loading || !hasNext} onClick={() => setOffset(n => n + 50)}>{__("Next")}</AdminButton>
    </div>}
  </div>;
};
