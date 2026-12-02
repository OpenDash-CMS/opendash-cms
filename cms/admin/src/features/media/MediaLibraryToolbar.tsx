import { useEffect, useRef } from 'react';
import { useI18n } from '../../i18n/index.tsx';
import type { MediaKind } from '../../api/media.ts';

interface Props {
  kind: 'all' | MediaKind;
  search: string;
  sort: string;
  total: number;
  busy: boolean;
  loading: boolean;
  isAdmin: boolean;
  canSelect: boolean;
  allChecked: boolean;
  checkedCount: number;
  onKind: (kind: 'all' | MediaKind) => void;
  onSearch: (query: string) => void;
  onSort: (sort: string) => void;
  onSelectAll: () => void;
  onClear: () => void;
  onDelete: () => void;
}

export function MediaLibraryToolbar(p: Props) {
  const { __, _n } = useI18n();
  return <>
    <section className="od-media-toolbar" aria-label={__('Search and classify media')}>
      <div className="od-media-filter" role="group" aria-label={__('Filter by media type')}>
        {(['all', 'image', 'video'] as const).map(kind => <button key={kind} type="button"
          className={p.kind === kind ? 'od-media-primary' : 'od-media-secondary'} aria-pressed={p.kind === kind}
          disabled={p.busy || p.loading} onClick={() => p.onKind(kind)}>
          {kind === 'all' ? __('All') : kind === 'image' ? __('Images') : __('Video')}
        </button>)}
      </div>
      <input type="search" aria-label={__('Search media')} placeholder={__('Search media…')}
        className="od-media-search" value={p.search} disabled={p.busy} onChange={e => p.onSearch(e.target.value)} />
      <select aria-label={__('Sort media')} className="od-media-sort" value={p.sort}
        disabled={p.busy || p.loading} onChange={e => p.onSort(e.target.value)}>
        {[['newest', __('Newest')], ['oldest', __('Oldest')], ['largest', __('Largest')], ['name', __('Name')]]
          .map(([value, label]) => <option key={value} value={value}>{label}</option>)}
      </select>
    </section>
    <div className="od-media-selection-bar" aria-label={__('Media selection')}>
      <span>{_n('{{count}} file', '{{count}} files', p.total)}</span>
      {p.isAdmin && <>
        <button type="button" className="od-media-secondary" data-testid="media-select-all"
          disabled={!p.canSelect || p.allChecked} onClick={p.onSelectAll}>{__('Select all')}</button>
        {p.checkedCount > 0 && <>
          <span role="status">{__('{{count}} selected on this page', { count: p.checkedCount })}</span>
          <button type="button" className="od-media-secondary" disabled={p.busy || p.loading} onClick={p.onClear}>{__('Deselect all')}</button>
          <button type="button" className="od-media-danger" disabled={!p.canSelect} onClick={p.onDelete}>{__('Delete selected')}</button>
        </>}
      </>}
    </div>
  </>;
}

export function MediaLibraryMoreActions({ isAdmin, busy, onReload }: { isAdmin: boolean; busy: boolean; onReload: () => void }) {
  const { __ } = useI18n();
  const ref = useRef<HTMLDetailsElement>(null);
  useEffect(() => {
    const dismiss = (event: PointerEvent) => { if (!ref.current?.contains(event.target as Node)) ref.current?.removeAttribute('open'); };
    document.addEventListener('pointerdown', dismiss);
    return () => document.removeEventListener('pointerdown', dismiss);
  }, []);
  return <details className="od-media-more" ref={ref} onKeyDown={event => {
    if (event.key === 'Escape') { ref.current?.removeAttribute('open'); ref.current?.querySelector('summary')?.focus(); }
  }}>
    <summary className="od-media-secondary">{__('More actions')}</summary>
    <div className="od-media-more-items">
      <button type="button" className="od-media-secondary" disabled={busy} onClick={() => { onReload(); ref.current?.removeAttribute('open'); }}>{__('Reload')}</button>
      {isAdmin && <a href="#/tools/media-reconcile" data-testid="media-reconcile-link"
        className="od-media-secondary" aria-disabled={busy} onClick={event => { if (busy) event.preventDefault(); }}>{__('Media reconciliation')}</a>}
    </div>
  </details>;
}
