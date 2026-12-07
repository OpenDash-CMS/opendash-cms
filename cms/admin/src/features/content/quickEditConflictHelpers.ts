import { ApiClientError } from '../../api/client.ts';
import { __ } from '../../i18n/index.tsx';
import type { QuickEditOriginalMetadata } from '../editor/EditorDraftStore.ts';
import { formatUtcToSiteLocal } from './quickEditDates.ts';
import type { ContentEntryRecord, EntryTableRow, MetadataPatch } from './types.ts';

export function isQuickEditTrashedError(cause: unknown): boolean {
  return (
    cause instanceof ApiClientError &&
    cause.status === 409 &&
    (cause.errorCode === 'entry.trashed' || cause.message.includes('entry_trashed'))
  );
}

export function isQuickEditHookScopeError(cause: unknown): boolean {
  return (
    cause instanceof ApiClientError &&
    cause.status === 422 &&
    (cause.errorCode === 'entry.metadata_hook_scope_conflict' ||
      cause.message.includes('metadata_hook_scope_conflict'))
  );
}

export interface ConflictDiff {
  field: string;
  server: string;
  yours: string;
}

/** Exclude self and all transitive descendants so selecting a parent cannot create a cycle. */
export function filterQuickEditParentCandidates(
  entries: ContentEntryRecord[],
  selfId: number,
): ContentEntryRecord[] {
  const childrenByParent = new Map<number, number[]>();
  for (const item of entries) {
    if (item.parent_id != null) {
      childrenByParent.set(item.parent_id, [...(childrenByParent.get(item.parent_id) ?? []), item.id]);
    }
  }
  const excluded = new Set<number>([selfId]);
  const queue = [selfId];
  while (queue.length > 0) {
    const current = queue.shift()!;
    for (const childId of childrenByParent.get(current) ?? []) {
      if (!excluded.has(childId)) {
        excluded.add(childId);
        queue.push(childId);
      }
    }
  }
  return entries.filter(item => !excluded.has(item.id));
}

export function buildQuickEditRecoverableSummary(params: {
  title: string;
  slug: string;
  isHierarchical: boolean;
  parentId: number | null;
  supportsMenuOrder: boolean;
  menuOrder: number;
  taxonomyPatch: Pick<MetadataPatch, 'taxonomy' | 'taxonomies'>;
  supportsDraftPublish: boolean;
  status: 'draft' | 'published';
  publishedAtLocal: string;
  siteTimezone: string;
}): string {
  return JSON.stringify(
    {
      title: params.title,
      slug: params.slug,
      ...(params.isHierarchical ? { parent_id: params.parentId } : {}),
      ...(params.supportsMenuOrder ? { menu_order: params.menuOrder } : {}),
      ...(params.taxonomyPatch.taxonomy ? { taxonomy: params.taxonomyPatch.taxonomy } : {}),
      ...(params.taxonomyPatch.taxonomies ? { taxonomies: params.taxonomyPatch.taxonomies } : {}),
      publication_status: params.supportsDraftPublish ? params.status : undefined,
      published_at_local: params.publishedAtLocal || undefined,
      timezone: params.siteTimezone || undefined,
    },
    null,
    2,
  );
}

export function buildQuickEditConflictDiffs(params: {
  sr: EntryTableRow;
  originalMeta: QuickEditOriginalMetadata;
  title: string;
  slug: string;
  status: 'draft' | 'published';
  publishedAtLocal: string;
  siteTimezone: string;
  parentId: number | null;
  menuOrder: number;
  checkedTermsByKind: Record<string, number[]>;
  parentLabelById: Map<number, string>;
  termNameById: Map<number, string>;
}): ConflictDiff[] {
  const {
    sr,
    originalMeta,
    title,
    slug,
    status,
    publishedAtLocal,
    siteTimezone,
    parentId,
    menuOrder,
    checkedTermsByKind,
    parentLabelById,
    termNameById,
  } = params;
  const diffs: ConflictDiff[] = [];
  const fmtParent = (id: number | null | undefined) =>
    id ? (parentLabelById.get(id) ?? `#${id}`) : __('(No parent)');
  const fmtStatus = (s: 'draft' | 'published') => (s === 'published' ? __('Published') : __('Draft'));

  if ((sr.parent_id ?? null) !== (originalMeta.parent_id ?? null)) {
    diffs.push({ field: __('Parent'), server: fmtParent(sr.parent_id), yours: fmtParent(parentId) });
  }
  if ((sr.menu_order ?? 0) !== (originalMeta.menu_order ?? 0)) {
    diffs.push({ field: __('Menu order'), server: String(sr.menu_order ?? 0), yours: String(menuOrder) });
  }
  if (sr.title !== originalMeta.title) {
    diffs.push({ field: __('Title'), server: sr.title, yours: title });
  }
  if (sr.slug !== originalMeta.slug) {
    diffs.push({ field: __('Slug'), server: sr.slug, yours: slug });
  }
  if (sr.publication_status !== originalMeta.publication_status) {
    diffs.push({
      field: __('Publication status'),
      server: fmtStatus(sr.publication_status),
      yours: fmtStatus(status),
    });
  }
  const serverLocal = siteTimezone
    ? formatUtcToSiteLocal(sr.published_at, siteTimezone)
    : (sr.published_at ?? '');
  if ((sr.published_at ?? null) !== originalMeta.published_at) {
    diffs.push({
      field: __('Published date ({{value1}})', { value1: siteTimezone || 'UTC' }),
      server: serverLocal || '—',
      yours: publishedAtLocal || '—',
    });
  }
  const allCheckedIds = [...new Set(Object.values(checkedTermsByKind).flat())].sort((a, b) => a - b);
  const serverSorted = [...sr.term_ids].sort((a, b) => a - b);
  const origSorted = [...originalMeta.term_ids].sort((a, b) => a - b);
  if (JSON.stringify(serverSorted) !== JSON.stringify(origSorted)) {
    const fmtTerms = (ids: number[]) =>
      ids.length ? ids.map(id => termNameById.get(id) ?? `#${id}`).join(', ') : '—';
    diffs.push({ field: __('Taxonomies'), server: fmtTerms(sr.term_ids), yours: fmtTerms(allCheckedIds) });
  }
  return diffs;
}
