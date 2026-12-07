import type React from 'react';
import { useEffect, useState } from 'react';
import { ApiClientError } from '../../api/client.ts';
import { purgeContentEntry, queryRetainedTrashTable } from '../../api/content.ts';
import { __, _x } from '../../i18n/index.tsx';
import type { EntryTableResult, EntryTableRow } from './types.ts';

interface UseContentTypeRetainedTrashArgs {
  activeKey: string;
  enabled: boolean;
  csrfToken: string | null;
  confirmActionMessage: (msg: string) => Promise<boolean>;
  onApiError: (error: unknown, fallback: string) => void;
  onTriggerReload: () => void;
  onContentTypesChanged: () => void;
  mountedRef: React.RefObject<boolean>;
}

export function useContentTypeRetainedTrash({
  activeKey,
  enabled,
  csrfToken,
  confirmActionMessage,
  onApiError,
  onTriggerReload,
  onContentTypesChanged,
  mountedRef,
}: UseContentTypeRetainedTrashArgs) {
  const [retainedTrash, setRetainedTrash] = useState<{ key: string; data: EntryTableResult } | null>(null);
  const [retainedTrashOffset, setRetainedTrashOffset] = useState(0);
  const [retainedTrashLoading, setRetainedTrashLoading] = useState(false);
  const [retainedTrashError, setRetainedTrashError] = useState('');
  const [retainedTrashProviderActive, setRetainedTrashProviderActive] = useState(false);
  const [retainedTrashBusyId, setRetainedTrashBusyId] = useState<number | null>(null);
  const [retainedTrashReloadTick, setRetainedTrashReloadTick] = useState(0);

  useEffect(() => {
    setRetainedTrashOffset(0);
    setRetainedTrashProviderActive(false);
    setRetainedTrashError('');
  }, [activeKey]);

  useEffect(() => {
    if (!enabled || !activeKey) {
      setRetainedTrash(null);
      setRetainedTrashLoading(false);
      setRetainedTrashError('');
      setRetainedTrashProviderActive(false);
      return;
    }
    let alive = true;
    const controller = new AbortController();
    setRetainedTrashLoading(true);
    setRetainedTrashError('');
    setRetainedTrashProviderActive(false);
    void queryRetainedTrashTable(activeKey, { limit: 20, offset: retainedTrashOffset }, controller.signal)
      .then(data => { if (alive && !controller.signal.aborted) setRetainedTrash({ key: activeKey, data }); })
      .catch(cause => {
        if (!alive || controller.signal.aborted) return;
        if (cause instanceof ApiClientError && cause.status === 401) {
          onApiError(cause, __("Could not load retained Trash entries."));
        }
        if (cause instanceof ApiClientError && cause.status === 409
          && (cause.errorCode === 'entry.provider_active' || cause.message.includes('provider_active'))) {
          setRetainedTrashProviderActive(true);
          onTriggerReload();
          onContentTypesChanged();
        }
        setRetainedTrashError(cause instanceof Error ? cause.message : __("Could not load retained Trash entries."));
      })
      .finally(() => { if (alive) setRetainedTrashLoading(false); });
    return () => { alive = false; controller.abort(); };
  }, [enabled, activeKey, retainedTrashOffset, retainedTrashReloadTick]);

  const handlePurgeRetainedRow = async (row: EntryTableRow) => {
    if (!csrfToken || !activeKey || retainedTrashBusyId !== null) return;
    if (!(await confirmActionMessage(_x("Permanently delete \"{{value1}}\" (#{{value2}})? This cannot be undone.", "entry_lifecycle.confirm_purge_row", { value1: row.title, value2: row.id })))) return;
    setRetainedTrashBusyId(row.id);
    setRetainedTrashError('');
    try {
      await purgeContentEntry(activeKey, row.id, row.version, csrfToken, { retainedTrash: true });
      if (mountedRef.current) setRetainedTrashReloadTick(n => n + 1);
    } catch (cause) {
      if (!mountedRef.current) return;
      if (cause instanceof ApiClientError && cause.status === 401) onApiError(cause, __("Could not permanently delete the entry."));
      if (cause instanceof ApiClientError && cause.status === 409
        && (cause.errorCode === 'entry.provider_active' || cause.message.includes('provider_active'))) {
        setRetainedTrashProviderActive(true);
        onTriggerReload();
        onContentTypesChanged();
      }
      setRetainedTrashError(cause instanceof Error ? cause.message : __("Could not permanently delete the entry."));
    } finally {
      if (mountedRef.current) setRetainedTrashBusyId(null);
    }
  };

  return {
    retainedTrash,
    retainedTrashOffset,
    setRetainedTrashOffset,
    retainedTrashLoading,
    retainedTrashError,
    retainedTrashProviderActive,
    retainedTrashBusyId,
    reloadRetainedTrash: () => setRetainedTrashReloadTick(n => n + 1),
    handlePurgeRetainedRow,
  };
}
