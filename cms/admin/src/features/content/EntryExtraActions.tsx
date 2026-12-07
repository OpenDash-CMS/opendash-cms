import { useEffect, useRef, useState } from 'react';
import { requestJson } from '../../api/client.ts';
import type { ContentPublicationPolicy } from '../../api/content.ts';
import { useAdminConfirm } from '../../components/AdminConfirmProvider.tsx';
import { AdminAlert, AdminButton } from '../../components/AdminPrimitives.tsx';
import { formatNumber } from '../../i18n/format.ts';
import { useI18n } from '../../i18n/index.tsx';
import {
  buildBulkConfirmationPrompt,
  captureBulkRows,
  runSequentialBulk,
  type BulkResultItem,
} from './bulkEntryActions.ts';
import type { EntryTableRow } from './types.ts';

interface EntryExtraActionsProps {
  typeKey: string;
  csrfToken: string | null;
  isAdmin: boolean;
  trash: boolean;
  locale?: string;
  publicationPolicy?: ContentPublicationPolicy;
  selectedRows?: EntryTableRow[];
  selectedIds: number[];
  disabled?: boolean;
  onChanged: () => void;
  onError: (error: unknown, fallback: string) => void;
}

export function EntryExtraActions({
  typeKey,
  csrfToken,
  isAdmin,
  trash,
  locale,
  publicationPolicy = 'draft_publish',
  selectedRows,
  selectedIds,
  disabled = false,
  onChanged,
  onError,
}: EntryExtraActionsProps) {
  const { __ } = useI18n();
  const confirm = useAdminConfirm();
  const [busy, setBusy] = useState(false);
  const [duplicateSummary, setDuplicateSummary] = useState<BulkResultItem[] | null>(null);
  const mountedRef = useRef(true);
  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
    };
  }, []);

  if (trash && !isAdmin) return null;

  const runEmptyTrash = async () => {
    if (!csrfToken || busy) return;
    if (!(await confirm(__('Permanently empty this trash? Protected items will be retained.')))) return;
    setBusy(true);
    try {
      const path = `/api/admin/content-types/${encodeURIComponent(typeKey)}`;
      await requestJson<{ purged_count: number; skipped: unknown[] }>(`${path}/trash/empty`, {
        method: 'POST',
        csrfToken,
        confirmPurge: true,
        contentType: 'application/json',
        body: JSON.stringify({ locale }),
        defaultErrorMessage: __('Could not empty trash.'),
      });
      onChanged();
    } catch (cause) {
      onError(cause, __('Could not empty trash.'));
    } finally {
      setBusy(false);
    }
  };

  const runDuplicate = async () => {
    const targetRows: EntryTableRow[] =
      selectedRows && selectedRows.length > 0
        ? selectedRows
        : selectedIds.map(id => ({
            id,
            type_key: typeKey,
            title: `#${id}`,
            slug: '',
            publication_status: 'draft',
            version: 1,
            created_at: '',
            updated_at: '',
            term_ids: [],
            public_url: null,
            fields: {},
          }));
    if (!csrfToken || busy || targetRows.length === 0) return;

    const confirmImmediate = publicationPolicy === 'immediate';
    if (confirmImmediate) {
      const prompt = buildBulkConfirmationPrompt(
        { kind: 'duplicate', confirmImmediate: true },
        targetRows.length,
        targetRows[0]?.locale ?? '',
      );
      if (!(await confirm(prompt))) return;
    }

    setBusy(true);
    setDuplicateSummary(null);
    const scopeToken = `${typeKey}:${targetRows.map(r => r.id).join(',')}`;
    try {
      const outcome = await runSequentialBulk({
        typeKey,
        spec: { kind: 'duplicate', confirmImmediate },
        capturedRows: captureBulkRows(targetRows),
        csrfToken,
        startingScope: scopeToken,
        getCurrentScope: () => scopeToken,
        isAlive: () => mountedRef.current,
        isCancelled: () => false,
        setActiveAbort: () => {},
        formatError: cause => (cause instanceof Error ? cause.message : __('Could not duplicate entry.')),
        onUnauthorized: cause => onError(cause, __('Your session expired while duplicating entries.')),
      });
      setDuplicateSummary(outcome.reports);
      if (outcome.reports.some(item => item.status === 'succeeded')) {
        onChanged();
      }
    } catch (cause) {
      onError(cause, __('Could not complete action.'));
    } finally {
      setBusy(false);
    }
  };

  if (trash) {
    return (
      <div className="flex flex-wrap items-center gap-2">
        <AdminButton
          variant="danger"
          size="sm"
          disabled={disabled || busy || !csrfToken}
          onClick={() => void runEmptyTrash()}
        >
          {busy ? __('Emptying…') : __('Empty Trash')}
        </AdminButton>
      </div>
    );
  }

  const succeededCount = duplicateSummary?.filter(r => r.status === 'succeeded').length ?? 0;
  const failedCount = duplicateSummary ? duplicateSummary.length - succeededCount : 0;

  return (
    <div className="flex flex-wrap items-center gap-2">
      <AdminButton
        variant="secondary"
        size="sm"
        data-testid="bulk-duplicate-btn"
        loading={busy}
        disabled={disabled || !csrfToken || selectedIds.length === 0}
        onClick={() => void runDuplicate()}
      >
        {busy ? __('Duplicating…') : __('Duplicate')}
      </AdminButton>
      {duplicateSummary && (
        <AdminAlert
          tone={failedCount > 0 ? 'warning' : 'success'}
          data-testid="bulk-duplicate-result"
          className="px-2.5 py-1 text-xs"
        >
          {__('Duplicated {{succeeded}} · Failed {{failed}}', {
            succeeded: formatNumber(succeededCount),
            failed: formatNumber(failedCount),
          })}
        </AdminAlert>
      )}
    </div>
  );
}
