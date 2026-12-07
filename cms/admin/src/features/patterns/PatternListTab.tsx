import { useMemo, useState } from 'react';
import type { PatternRecord } from '../../api/patterns.ts';
import {
  ADMIN_TOOLBAR_INPUT_CLASS, ADMIN_TOOLBAR_SELECT_CLASS, AdminBadge, AdminButton, AdminEmptyState,
} from '../../components/AdminPrimitives.tsx';
import { formatSiteDate, formatSiteDateTime } from '../../i18n/format.ts';
import { __ } from '../../i18n/index.tsx';
import { metadataLabel } from '../../i18n/metadata.ts';
import { isPlainLeftClick } from '../../shell/router.ts';

type UsageFilter = 'all' | 'in_use' | 'unused';
type SortOrder = 'updated_desc' | 'newest' | 'title_asc' | 'most_used';

interface PatternListTabProps {
  items: PatternRecord[];
  loading: boolean;
  canWrite: boolean;
  busyKey: string | null;
  onNavigateHash: (hash: string) => void;
  onDuplicate: (item: PatternRecord) => void;
  onExportCloudZip: (item: PatternRecord) => void;
  onDelete: (item: PatternRecord) => void;
}

export function PatternListTab({
  items, loading, canWrite, busyKey, onNavigateHash, onDuplicate, onExportCloudZip, onDelete,
}: PatternListTabProps) {
  const [search, setSearch] = useState('');
  const [usageFilter, setUsageFilter] = useState<UsageFilter>('all');
  const [sortBy, setSortBy] = useState<SortOrder>('updated_desc');

  const filtered = useMemo(() => {
    const q = search.trim().toLocaleLowerCase();
    const list = items.filter(item => {
      if (usageFilter === 'in_use' && item.referencing_count <= 0) return false;
      if (usageFilter === 'unused' && item.referencing_count > 0) return false;
      if (!q) return true;
      const titleText = metadataLabel(item, 'title', item.title).toLocaleLowerCase();
      return titleText.includes(q) || item.slug.toLocaleLowerCase().includes(q) || `#${item.id}` === q || String(item.id) === q;
    });
    list.sort((a, b) => {
      if (sortBy === 'newest') return b.id - a.id;
      if (sortBy === 'title_asc') {
        return metadataLabel(a, 'title', a.title).localeCompare(metadataLabel(b, 'title', b.title));
      }
      if (sortBy === 'most_used') return (b.referencing_count - a.referencing_count) || (b.id - a.id);
      return b.updated_at.localeCompare(a.updated_at) || (b.id - a.id);
    });
    return list;
  }, [items, search, usageFilter, sortBy]);

  const hasActiveFilters = Boolean(search.trim()) || usageFilter !== 'all';

  return (
    <div className="space-y-4" data-testid="pattern-list-tab">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex flex-wrap items-center gap-2">
          <input
            type="search"
            aria-label={__("Search patterns")}
            data-testid="pattern-list-search"
            className={ADMIN_TOOLBAR_INPUT_CLASS}
            placeholder={__("Search title, slug, or #id…")}
            value={search}
            onChange={event => setSearch(event.target.value)}
          />
          <select
            aria-label={__("Filter by usage")}
            data-testid="pattern-list-usage-filter"
            className={ADMIN_TOOLBAR_SELECT_CLASS}
            value={usageFilter}
            onChange={event => setUsageFilter(event.target.value as UsageFilter)}
          >
            <option value="all">{__("All usage")}</option>
            <option value="in_use">{__("In use")}</option>
            <option value="unused">{__("Unused")}</option>
          </select>
        </div>
        <select
          aria-label={__("Sort patterns")}
          data-testid="pattern-list-sort"
          className={ADMIN_TOOLBAR_SELECT_CLASS}
          value={sortBy}
          onChange={event => setSortBy(event.target.value as SortOrder)}
        >
          <option value="updated_desc">{__("Recently updated")}</option>
          <option value="newest">{__("Newest first")}</option>
          <option value="title_asc">{__("Title A–Z")}</option>
          <option value="most_used">{__("Most referenced")}</option>
        </select>
      </div>

      {filtered.length > 0 && (
        <div className="overflow-x-auto rounded-xl border border-zinc-200 bg-white">
          <table className="w-full min-w-[640px] table-auto text-left text-xs">
            <thead className="border-b border-zinc-200 bg-zinc-50 text-[11px] font-semibold uppercase tracking-wider text-zinc-600">
              <tr>
                <th scope="col" className="whitespace-nowrap px-3 py-2.5">{__("Title")}</th>
                <th scope="col" className="whitespace-nowrap px-3 py-2.5">{__("Slug")}</th>
                <th scope="col" className="whitespace-nowrap px-3 py-2.5">{__("In use")}</th>
                <th scope="col" className="whitespace-nowrap px-3 py-2.5">{__("Updated")}</th>
                <th scope="col" className="whitespace-nowrap px-3 py-2.5 text-right">{__("Actions")}</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-zinc-100">
              {filtered.map(item => {
                const editHref = `#/patterns/${item.id}/edit`;
                const dupBusy = busyKey === `dup:${item.id}`;
                const expBusy = busyKey === `export:${item.id}`;
                const delBusy = busyKey === `delete:${item.id}`;
                const rowBusy = Boolean(busyKey);
                return (
                  <tr key={item.id} className="hover:bg-zinc-50/60" data-testid={`pattern-row-${item.id}`}>
                    <td className="px-3 py-2.5">
                      <a
                        href={editHref}
                        onClick={e => {
                          if (isPlainLeftClick(e)) {
                            e.preventDefault();
                            onNavigateHash(editHref);
                          }
                        }}
                        className="font-medium text-od-accent hover:underline"
                      >
                        {metadataLabel(item, 'title', item.title)}
                      </a>
                      <span className="ml-1.5 font-mono text-[11px] text-zinc-500">#{item.id}</span>
                    </td>
                    <td className="px-3 py-2.5 font-mono text-zinc-600">{item.slug}</td>
                    <td className="whitespace-nowrap px-3 py-2.5">
                      <AdminBadge tone={item.referencing_count > 0 ? 'success' : 'neutral'}>
                        {__("{{count}} entries", { count: item.referencing_count })}
                      </AdminBadge>
                    </td>
                    <td className="whitespace-nowrap px-3 py-2.5 text-zinc-600">
                      <span title={formatSiteDateTime(item.updated_at)}>{formatSiteDate(item.updated_at)}</span>
                    </td>
                    <td className="px-3 py-2.5 text-right">
                      <div className="inline-flex flex-wrap items-center justify-end gap-1.5">
                        <AdminButton variant="secondary" size="sm" onClick={() => onNavigateHash(editHref)}>
                          {__("Edit")}
                        </AdminButton>
                        <AdminButton
                          variant="secondary"
                          size="sm"
                          onClick={() => onNavigateHash(`#/studio/entry/pattern/${item.id}`)}
                        >
                          {__("Visual Studio")}
                        </AdminButton>
                        {canWrite && (
                          <>
                            <AdminButton
                              variant="secondary"
                              size="sm"
                              loading={dupBusy}
                              disabled={rowBusy}
                              data-testid={`pattern-dup-${item.id}`}
                              onClick={() => onDuplicate(item)}
                            >
                              {dupBusy ? __("Duplicating…") : __("Duplicate")}
                            </AdminButton>
                            <AdminButton
                              variant="secondary"
                              size="sm"
                              loading={expBusy}
                              disabled={rowBusy}
                              onClick={() => onExportCloudZip(item)}
                            >
                              {expBusy ? __("Exporting…") : __("Export Cloud ZIP")}
                            </AdminButton>
                            <AdminButton
                              variant="danger"
                              size="sm"
                              loading={delBusy}
                              disabled={rowBusy}
                              data-testid={`pattern-del-${item.id}`}
                              onClick={() => onDelete(item)}
                            >
                              {__("Delete")}
                            </AdminButton>
                          </>
                        )}
                      </div>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      )}

      {!loading && items.length === 0 && (
        <AdminEmptyState
          action={canWrite ? (
            <AdminButton variant="primary" size="md" onClick={() => onNavigateHash('#/patterns/new')}>
              {__("Add pattern")}
            </AdminButton>
          ) : undefined}
        >
          {__("No patterns yet. Create a pattern to reuse in the builder.")}
        </AdminEmptyState>
      )}

      {!loading && items.length > 0 && filtered.length === 0 && hasActiveFilters && (
        <AdminEmptyState
          action={
            <AdminButton
              variant="secondary"
              size="sm"
              onClick={() => { setSearch(''); setUsageFilter('all'); }}
            >
              {__("Reset filters")}
            </AdminButton>
          }
        >
          {__("No patterns match your current search or filter.")}
        </AdminEmptyState>
      )}
    </div>
  );
}
