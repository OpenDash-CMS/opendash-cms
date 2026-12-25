import { useEffect, useState } from 'react';
import { contentEntryPreviewPath } from '../../api/content.ts';
import { mediaThumbnailUrl } from '../../api/media.ts';
import type { TaxonomyTermLabel } from '../../api/taxonomy.ts';
import { ADMIN_CHECKBOX_CLASS, AdminBadge, AdminButton } from '../../components/AdminPrimitives.tsx';
import { __, _x } from '../../i18n/index.tsx';
import { metadataLabel } from '../../i18n/metadata.ts';
import { safePublicPath, type HierarchicalDisplayRow } from './EntryListColumns.tsx';
import { EntrySiteDate } from './EntrySiteDate.tsx';
import { EntryRowActionsCell, type AdminRowActionView } from './EntryRowActionsCell.tsx';
import type { EntryTableRow } from './types.ts';

export interface EntryListMobileCardsProps {
  typeKey: string; base: string; editSuffix: string;
  rows: HierarchicalDisplayRow[]; isTrashView: boolean; hasMultipleLocales: boolean;
  csrfToken: string | null; userRole: string; selected: Set<number>;
  bulkBusy: boolean; providerBusy?: boolean; quickEditRowId: number | null;
  termsEnabled: boolean; termLabels: Map<number, TaxonomyTermLabel> | null;
  rowActionsMap?: Record<string, AdminRowActionView[]>;
  onToggleRow: (id: number, checked: boolean) => void;
  onNavigateHash: (hash: string) => void;
  onQuickEdit: (rowId: number) => void;
  onTrashRow: (row: EntryTableRow) => void;
  onRestoreRow: (row: EntryTableRow) => void;
  onPurgeRow: (row: EntryTableRow) => void;
  onRunRowAction?: (action: AdminRowActionView, row: EntryTableRow) => void;
}

export function useIsMobileEntryList(): boolean {
  const [mobile, setMobile] = useState(() => (typeof window !== 'undefined' && typeof window.matchMedia === 'function' ? window.matchMedia('(max-width: 639px)').matches : false));
  useEffect(() => {
    if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') return;
    const mq = window.matchMedia('(max-width: 639px)');
    const sync = () => setMobile(mq.matches);
    sync();
    mq.addEventListener('change', sync);
    return () => mq.removeEventListener('change', sync);
  }, []);
  return mobile;
}

export function EntryListMobileCards({
  typeKey, base, editSuffix, rows, isTrashView, hasMultipleLocales, csrfToken, userRole,
  selected, bulkBusy, providerBusy = false, quickEditRowId, termsEnabled, termLabels,
  rowActionsMap, onToggleRow, onNavigateHash, onQuickEdit, onTrashRow, onRestoreRow, onPurgeRow,
  onRunRowAction,
}: EntryListMobileCardsProps) {
  return (
    <div className="space-y-3" data-testid="entry-mobile-cards">
      {rows.map(({ row, depth }) => {
        const title = metadataLabel(row, 'title', row.title);
        const path = !isTrashView && row.publication_status === 'published' ? safePublicPath(row.public_url) : null;
        const thumbId = !isTrashView && typeof row.fields?.featured_image === 'string' ? row.fields.featured_image.trim() : '';
        const readingBlocked = row.blocked_reasons?.trash === 'reading_page_assigned';
        const restoreLocaleBlocked = row.blocked_reasons?.restore === 'locale_disabled';
        const termNames = !isTrashView && termsEnabled && termLabels
          ? row.term_ids.map(id => termLabels.get(id)?.name).filter((n): n is string => Boolean(n))
          : [];
        return (
          <article key={row.id} data-entry-id={row.id} data-testid={`entry-mobile-card-${row.id}`} className="space-y-2.5 rounded-xl border border-zinc-200 bg-white p-3.5">
            <div className="flex items-start gap-2.5">
              <input
                type="checkbox"
                className={`${ADMIN_CHECKBOX_CLASS} mt-1 shrink-0`}
                aria-label={__("Select item #{{value1}}", { value1: row.id })}
                checked={selected.has(row.id)}
                disabled={bulkBusy}
                onChange={event => onToggleRow(row.id, event.target.checked)}
              />
              {!isTrashView && (thumbId ? (
                <img src={mediaThumbnailUrl(thumbId)} alt={title} loading="lazy" className="h-10 w-10 shrink-0 rounded-md border border-zinc-200 bg-zinc-50 object-cover" />
              ) : (
                <div aria-hidden="true" className="flex h-10 w-10 shrink-0 items-center justify-center rounded-md border border-dashed border-zinc-200 bg-zinc-50 text-[10px] text-zinc-400">—</div>
              ))}
              <div className="min-w-0 flex-1 space-y-1">
                <div className="flex flex-wrap items-center gap-1.5">
                  {depth > 0 && <span className="select-none font-mono text-xs text-zinc-400" aria-hidden="true">{'— '.repeat(depth)}</span>}
                  <span className="break-words text-sm font-semibold text-zinc-950">{title}</span>
                  <span className="rounded bg-zinc-100 px-1.5 py-0.5 font-mono text-[11px] font-medium text-zinc-500">#{row.id}</span>
                  <AdminBadge tone={row.publication_status === 'published' ? 'success' : 'neutral'}>
                    {row.publication_status === 'published' ? __("Published") : __("Draft")}
                  </AdminBadge>
                  {hasMultipleLocales && row.locale && <AdminBadge tone="neutral">{row.locale}</AdminBadge>}
                </div>
                <div className="flex flex-wrap items-center gap-x-3 gap-y-1 text-xs text-zinc-500">
                  {isTrashView && <span className="font-mono">/{row.slug}</span>}
                  <EntrySiteDate value={isTrashView ? row.trashed_at : row.updated_at} />
                  {termNames.length > 0 && <span className="truncate">{termNames.slice(0, 4).join(', ')}</span>}
                </div>
              </div>
            </div>
            <div className="flex flex-wrap items-center gap-2 border-t border-zinc-100 pt-2">
              {isTrashView ? (
                <>
                  {csrfToken && <AdminButton variant="secondary" size="sm" data-testid={`entry-restore-btn-${row.id}`} disabled={bulkBusy || row.capabilities?.restore === false} onClick={() => onRestoreRow(row)}>{__("Restore")}</AdminButton>}
                  {csrfToken && userRole === 'admin' && row.capabilities?.purge !== false && <AdminButton variant="danger" size="sm" data-testid={`entry-purge-btn-${row.id}`} disabled={bulkBusy} onClick={() => onPurgeRow(row)}>{__("Delete permanently")}</AdminButton>}
                </>
              ) : (
                <>
                  <AdminButton variant="secondary" size="sm" disabled={bulkBusy} aria-label={__("Edit {{value1}}, ID {{value2}}", { value1: row.title, value2: row.id })} onClick={() => onNavigateHash(`${base}/${row.id}/edit${editSuffix}`)}>{_x("Edit", "shell.edit")}</AdminButton>
                  {csrfToken && row.capabilities?.quick_edit !== false && <AdminButton variant="ghost" size="sm" data-testid={`entry-quick-edit-btn-${row.id}`} disabled={bulkBusy} aria-expanded={quickEditRowId === row.id} onClick={() => onQuickEdit(row.id)}>{__("Quick Edit")}</AdminButton>}
                  {path && (
                    <a href={path} target="_blank" rel="noopener noreferrer"
                      className="inline-flex min-h-8 items-center rounded-md border border-zinc-200 bg-white px-2.5 text-xs font-medium text-zinc-700 hover:bg-zinc-50"
                      aria-label={__("View public {{value1}}", { value1: row.title })}>
                      {__("View")}
                    </a>
                  )}
                  {row.publication_status === 'draft' && (
                    <a href={contentEntryPreviewPath(typeKey, row.id)} target="_blank" rel="noopener noreferrer"
                      className="inline-flex min-h-8 items-center rounded-md border border-zinc-200 bg-white px-2.5 text-xs font-medium text-zinc-700 hover:bg-zinc-50"
                      aria-label={__("Preview saved draft {{value1}}", { value1: row.title })}>
                      {__("Preview")}
                    </a>
                  )}
                  <EntryRowActionsCell
                    items={rowActionsMap?.[String(row.id)]}
                    busy={bulkBusy || providerBusy}
                    compact={false}
                    onNavigateHash={onNavigateHash}
                    onRunAction={act => onRunRowAction?.(act, row)}
                  />
                  {csrfToken && (
                    <AdminButton variant="danger" size="sm" data-testid={`entry-trash-btn-${row.id}`}
                      disabled={bulkBusy || row.capabilities?.trash === false}
                      title={readingBlocked ? __("Assigned in Reading Settings (Homepage or Posts page); reassign before moving to Trash.") : undefined}
                      aria-label={__("Delete {{value1}}, ID {{value2}}", { value1: row.title, value2: row.id })}
                      onClick={() => onTrashRow(row)}>
                      {__("Move to Trash")}
                    </AdminButton>
                  )}
                </>
              )}
            </div>
            {isTrashView && restoreLocaleBlocked && (
              <p className="text-[11px] text-amber-800">{__("Cannot restore while the entry's language is disabled.")}</p>
            )}
            {!isTrashView && readingBlocked && (
              <p className="text-[11px] text-amber-800">
                {__("Assigned in Reading Settings (Homepage or Posts page); reassign before moving to Trash.")}{' '}
                {userRole === 'admin' && (
                  <AdminButton variant="ghost" size="sm" onClick={() => onNavigateHash('#/studio/reading')}>
                    {__("Reading Settings")}
                  </AdminButton>
                )}
              </p>
            )}
          </article>
        );
      })}
    </div>
  );
}
