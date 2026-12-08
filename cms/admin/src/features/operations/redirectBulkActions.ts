import { ApiClientError } from '../../api/client.ts';
import {
  deleteManualRedirect,
  updateManualRedirect,
  type ManualRedirectItem,
} from '../../api/redirects.ts';
import type { RedirectsDraftRecord } from './redirectsDraftStore.ts';

export type RedirectBulkKind = 'enable' | 'disable' | 'delete';

export interface RedirectBulkOutcome {
  succeeded: number;
  failed: number;
  conflicts: number;
  skipped: number;
  firstError: string | null;
}

/** Drop selected IDs that are no longer present in the loaded table page. */
export function reconcileSelectedRedirectIds(
  items: ReadonlyArray<{ id: number }>,
  selectedIds: ReadonlyArray<number>,
): number[] {
  const validIds = new Set(items.map((item) => item.id));
  return selectedIds.filter((id) => validIds.has(id));
}

export function createManualRedirectDraft(): RedirectsDraftRecord {
  return {
    modalMode: 'create', editingId: null, baselineVersion: null,
    sourcePath: '', targetUrl: '', statusCode: 301, enabled: true, note: '',
    resolveNotFound: true, csvText: '', conflictPolicy: 'skip', staleConflict: false, dirty: false,
  };
}

export function editManualRedirectDraft(item: ManualRedirectItem): RedirectsDraftRecord {
  return {
    modalMode: 'edit', editingId: item.id, baselineVersion: item.version,
    sourcePath: item.source_path, targetUrl: item.target_url, statusCode: item.status_code,
    enabled: item.enabled, note: item.note, resolveNotFound: false, csvText: '',
    conflictPolicy: 'skip', staleConflict: false, dirty: false,
  };
}

export function csvImportRedirectDraft(): RedirectsDraftRecord {
  return {
    modalMode: 'csv_import', editingId: null, baselineVersion: null,
    sourcePath: '', targetUrl: '', statusCode: 301, enabled: true, note: '',
    resolveNotFound: false, csvText: '', conflictPolicy: 'skip', staleConflict: false, dirty: false,
  };
}

/** Execute enable, disable, or delete sequentially over existing per-rule endpoints. */
export async function executeRedirectBulkAction(
  kind: RedirectBulkKind,
  selectedIds: ReadonlyArray<number>,
  items: ReadonlyArray<ManualRedirectItem>,
  csrfToken: string,
): Promise<RedirectBulkOutcome> {
  const byId = new Map(items.map((item) => [item.id, item]));
  const outcome: RedirectBulkOutcome = {
    succeeded: 0, failed: 0, conflicts: 0, skipped: 0, firstError: null,
  };

  for (const id of selectedIds) {
    const item = byId.get(id);
    if (!item || (kind !== 'delete' && item.enabled === (kind === 'enable'))) {
      outcome.skipped += 1;
      continue;
    }
    try {
      if (kind === 'delete') {
        await deleteManualRedirect(item.id, csrfToken);
      } else {
        await updateManualRedirect(
          item.id,
          item.version,
          {
            source_path: item.source_path, target_url: item.target_url,
            status_code: item.status_code, enabled: kind === 'enable', note: item.note,
          },
          csrfToken,
        );
      }
      outcome.succeeded += 1;
    } catch (err) {
      outcome.failed += 1;
      if (err instanceof ApiClientError && err.status === 412) outcome.conflicts += 1;
      if (!outcome.firstError) outcome.firstError = err instanceof Error ? err.message : String(err);
    }
  }
  return outcome;
}
