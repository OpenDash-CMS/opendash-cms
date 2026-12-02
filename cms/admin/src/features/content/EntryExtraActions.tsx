import { useState } from 'react';
import { requestJson } from '../../api/client.ts';
import { useAdminConfirm } from '../../components/AdminConfirmProvider.tsx';
import { AdminButton } from '../../components/AdminPrimitives.tsx';
import { useI18n } from '../../i18n/index.tsx';

interface EntryExtraActionsProps {
  typeKey: string;
  csrfToken: string | null;
  isAdmin: boolean;
  trash: boolean;
  locale?: string;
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
  selectedIds,
  disabled = false,
  onChanged,
  onError,
}: EntryExtraActionsProps) {
  const { __ } = useI18n();
  const confirm = useAdminConfirm();
  const [busy, setBusy] = useState(false);

  if (trash && !isAdmin) return null;

  const run = async () => {
    if (!csrfToken || busy || (!trash && selectedIds.length === 0)) return;
    const message = trash
      ? __('Permanently empty this trash? Protected items will be retained.')
      : selectedIds.length > 1
        ? __('Duplicate {{count}} selected entries? Immediate content will be publicly visible.', { count: selectedIds.length })
        : __('Duplicate this entry? Immediate content will be publicly visible.');
    if (!(await confirm(message))) return;
    setBusy(true);
    try {
      const path = `/api/admin/content-types/${encodeURIComponent(typeKey)}`;
      if (trash) {
        await requestJson<{ purged_count: number; skipped: unknown[] }>(`${path}/trash/empty`, {
          method: 'POST',
          csrfToken,
          confirmPurge: true,
          contentType: 'application/json',
          body: JSON.stringify({ locale }),
          defaultErrorMessage: __('Could not empty trash.'),
        });
      } else {
        for (const id of selectedIds) {
          await requestJson(`${path}/entries/${id}/duplicate`, {
            method: 'POST',
            csrfToken,
            contentType: 'application/json',
            body: JSON.stringify({ confirm_immediate_duplicate: true }),
            defaultErrorMessage: __('Could not duplicate entry.'),
          });
        }
      }
      onChanged();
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
          onClick={() => void run()}
        >
          {busy ? __('Emptying…') : __('Empty Trash')}
        </AdminButton>
      </div>
    );
  }

  return (
    <AdminButton
      variant="secondary"
      size="sm"
      data-testid="bulk-duplicate-btn"
      disabled={disabled || busy || !csrfToken || selectedIds.length === 0}
      onClick={() => void run()}
    >
      {busy ? __('Duplicating…') : __('Duplicate')}
    </AdminButton>
  );
}
