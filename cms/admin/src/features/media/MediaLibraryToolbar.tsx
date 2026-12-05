import React, { useEffect, useRef } from 'react';
import { useI18n } from '../../i18n/index.tsx';
import { AdminButton, AdminTabs } from '../../components/AdminPrimitives.tsx';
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
  actions?: React.ReactNode;
  onKind: (kind: 'all' | MediaKind) => void;
  onSearch: (query: string) => void;
  onSort: (sort: string) => void;
  onSelectAll: () => void;
  onClear: () => void;
  onDelete: () => void;
}

const CONTROL_CLASS =
  'h-9 min-w-0 rounded-md border border-zinc-300 bg-white px-3 text-sm text-zinc-900 ' +
  'placeholder:text-zinc-400 focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-od-accent disabled:opacity-50';

export function MediaLibraryToolbar(p: Props) {
  const { __, _n } = useI18n();
  const kindTabs = [
    { id: 'all' as const, label: __('All'), disabled: p.busy || p.loading },
    { id: 'image' as const, label: __('Images'), disabled: p.busy || p.loading },
    { id: 'video' as const, label: __('Video'), disabled: p.busy || p.loading },
  ];
  return (
    <div className="space-y-3">
      <div className="flex flex-wrap items-end justify-between gap-2.5 border-b border-zinc-200">
        <AdminTabs
          tabs={kindTabs}
          activeId={p.kind}
          onChange={p.onKind}
          ariaLabel={__('Filter by media type')}
          className="border-b-0"
        />
        {p.actions && <div className="flex flex-wrap items-center gap-2 pb-1.5">{p.actions}</div>}
      </div>

      <div className="space-y-2.5 rounded-xl border border-zinc-200 bg-white p-3.5">
        <section className="flex flex-wrap items-center gap-2.5 sm:flex-nowrap" aria-label={__('Search and classify media')}>
          <input
            type="search"
            aria-label={__('Search media')}
            placeholder={__('Search media…')}
            className={`${CONTROL_CLASS} min-w-[160px] flex-1`}
            value={p.search}
            disabled={p.busy}
            onChange={e => p.onSearch(e.target.value)}
          />
          <select
            aria-label={__('Sort media')}
            className={`${CONTROL_CLASS} w-auto min-w-[120px] shrink-0 px-2.5`}
            value={p.sort}
            disabled={p.busy || p.loading}
            onChange={e => p.onSort(e.target.value)}
          >
            {[['newest', __('Newest')], ['oldest', __('Oldest')], ['largest', __('Largest')], ['name', __('Name')]]
              .map(([value, label]) => <option key={value} value={value}>{label}</option>)}
          </select>
        </section>

        {(p.total > 0 || p.checkedCount > 0) && (
          <div className="flex flex-wrap items-center justify-between gap-2 border-t border-zinc-100 pt-2.5 text-xs text-zinc-600" aria-label={__('Media selection')}>
            <div className="flex flex-wrap items-center gap-2">
              <span className="font-medium text-zinc-700">{_n('{{count}} file', '{{count}} files', p.total)}</span>
              {p.isAdmin && p.checkedCount > 0 && (
                <span role="status" className="text-zinc-500">· {__('{{count}} selected on this page', { count: p.checkedCount })}</span>
              )}
            </div>
            {p.isAdmin && (
              <div className="flex flex-wrap items-center gap-2">
                <AdminButton variant="secondary" size="sm" data-testid="media-select-all"
                  disabled={!p.canSelect || p.allChecked} onClick={p.onSelectAll}>{__('Select all')}</AdminButton>
                {p.checkedCount > 0 && (
                  <>
                    <AdminButton variant="secondary" size="sm" disabled={p.busy || p.loading} onClick={p.onClear}>{__('Deselect all')}</AdminButton>
                    <AdminButton variant="danger" size="sm" disabled={!p.canSelect} onClick={p.onDelete}>{__('Delete selected')}</AdminButton>
                  </>
                )}
              </div>
            )}
          </div>
        )}
      </div>
    </div>
  );
}

const MENU_ITEM_CLASS =
  'flex w-full items-center rounded-md px-2.5 py-2 text-left text-xs font-medium text-zinc-700 ' +
  'no-underline transition-colors hover:bg-zinc-100 hover:text-zinc-950 ' +
  'focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent ' +
  'disabled:pointer-events-none disabled:opacity-50 aria-disabled:pointer-events-none aria-disabled:opacity-50';

export function MediaLibraryMoreActions({ isAdmin, busy, onReload }: { isAdmin: boolean; busy: boolean; onReload: () => void }) {
  const { __ } = useI18n();
  const ref = useRef<HTMLDetailsElement>(null);
  useEffect(() => {
    const dismiss = (event: PointerEvent) => { if (!ref.current?.contains(event.target as Node)) ref.current?.removeAttribute('open'); };
    document.addEventListener('pointerdown', dismiss);
    return () => document.removeEventListener('pointerdown', dismiss);
  }, []);
  return (
    <details className="od-media-more" ref={ref} onKeyDown={event => {
      if (event.key === 'Escape') { ref.current?.removeAttribute('open'); ref.current?.querySelector('summary')?.focus(); }
    }}>
      <summary className="inline-flex h-9 items-center gap-1.5 rounded-md border border-zinc-300 bg-white px-3 text-sm font-medium text-zinc-800 transition-colors hover:border-zinc-400 hover:bg-zinc-50">
        <span>{__('More actions')}</span>
        <span aria-hidden="true" className="text-xs text-zinc-500">▾</span>
      </summary>
      <div className="od-media-more-items">
        <button type="button" className={MENU_ITEM_CLASS} disabled={busy} onClick={() => { onReload(); ref.current?.removeAttribute('open'); }}>
          {__('Reload')}
        </button>
        {isAdmin && (
          <a href="#/tools/media-reconcile" data-testid="media-reconcile-link"
            className={MENU_ITEM_CLASS} aria-disabled={busy} onClick={event => { if (busy) event.preventDefault(); }}>
            {__('Media reconciliation')}
          </a>
        )}
      </div>
    </details>
  );
}
