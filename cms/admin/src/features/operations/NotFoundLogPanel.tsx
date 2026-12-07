import { NotFoundExportButton } from './NotFoundExportButton.tsx';
import { useOperationsSearch } from './useOperationsSearch.ts';
import { useOperationsLoader } from './useOperationsLoader.ts';
import { formatMediaDate } from '../media/library/format.ts';
import { useAdminConfirm } from '../../components/AdminConfirmProvider.tsx';
import React from 'react';
import type { AuthUser } from '../../types.ts';
import { useI18n } from '../../i18n/index.tsx';
import {
  ADMIN_CHECKBOX_CLASS,
  ADMIN_TOOLBAR_INPUT_CLASS,
  ADMIN_TOOLBAR_SELECT_CLASS,
  AdminAlert,
  AdminButton,
  AdminEmptyState,
} from '../../components/AdminPrimitives.tsx';
import {
  bulkDeleteNotFoundLogs,
  clearNotFoundLogs,
  createManualRedirect,
  deleteNotFoundLog,
  listNotFoundLogs,
  type NotFoundLogItem,
  type NotFoundLogPage,
  type NotFoundSort,
} from '../../api/redirects.ts';
import { RedirectFormModal } from './RedirectFormModal.tsx';
import {
  discardRedirectsDraft,
  getRedirectsDraft,
  setRedirectsDraft,
  type RedirectsDraftRecord,
} from './redirectsDraftStore.ts';

export interface NotFoundLogPanelProps {
  user: AuthUser | null;
  siteInstanceId: string;
  csrfToken: string | null;
  refreshRevision: number;
  initialTab: 'redirects' | 'not-found';
  onCreatedRedirect: () => void;
  onNavigateHash: (hash: string) => void;
  onDirtyChange: (dirty: boolean) => void;
  onApiError: (err: unknown) => void;
}

export function NotFoundLogPanel({
  user,
  siteInstanceId,
  csrfToken,
  refreshRevision,
  initialTab,
  onCreatedRedirect,
  onNavigateHash,
  onDirtyChange,
  onApiError,
}: NotFoundLogPanelProps) {
  const confirmActionMessage = useAdminConfirm();
  const { __, _x } = useI18n();
  const [data, setData] = React.useState<NotFoundLogPage | null>(null);
  const [page, setPage] = React.useState(1);
  const [q, setQ] = React.useState('');
  const query = useOperationsSearch(q);
  const [loading, loadRequest] = useOperationsLoader<NotFoundLogPage>(onApiError);
  const [sort, setSort] = React.useState<NotFoundSort>('hits_desc');
  const [selectedIds, setSelectedIds] = React.useState<number[]>([]);
  const [clearOpen, setClearOpen] = React.useState(false);
  const clearMenuRef = React.useRef<HTMLDivElement | null>(null);
  const [notice, setNotice] = React.useState<{ text: string; linkToRedirects?: boolean } | null>(null);
  const [formError, setFormError] = React.useState<string | null>(null);
  const [busy, setBusy] = React.useState(false);

  React.useEffect(() => {
    if (!clearOpen) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        event.preventDefault();
        setClearOpen(false);
      }
    };
    const onMouseDown = (event: MouseEvent) => {
      if (clearMenuRef.current && !clearMenuRef.current.contains(event.target as Node)) {
        setClearOpen(false);
      }
    };
    window.addEventListener('keydown', onKeyDown);
    window.addEventListener('mousedown', onMouseDown);
    return () => {
      window.removeEventListener('keydown', onKeyDown);
      window.removeEventListener('mousedown', onMouseDown);
    };
  }, [clearOpen]);

  const restored = user ? getRedirectsDraft(siteInstanceId, user.id, '404-log') : undefined;
  const restoredFor404 =
    restored && restored.modalMode === 'from_404' ? restored : undefined;
  const [draft, setDraft] = React.useState<RedirectsDraftRecord | null>(restoredFor404 ?? null);

  React.useEffect(() => {
    if (!user) return;
    const saved = getRedirectsDraft(siteInstanceId, user.id, '404-log');
    if (saved && saved.modalMode === 'from_404') {
      setDraft(saved);
    } else if (!saved) {
      setDraft(null);
    }
  }, [initialTab, siteInstanceId, user]);

  React.useEffect(() => {
    onDirtyChange(Boolean(draft?.dirty));
  }, [draft?.dirty, onDirtyChange]);

  const persistDraft = React.useCallback(
    (next: RedirectsDraftRecord | null) => {
      setDraft(next);
      if (!user) return;
      if (next && next.dirty) {
        setRedirectsDraft(siteInstanceId, user.id, next, '404-log');
      } else {
        discardRedirectsDraft(siteInstanceId, user.id, '404-log');
      }
    },
    [siteInstanceId, user],
  );

  const loadLogs = React.useCallback(() => loadRequest(
    () => listNotFoundLogs({ page, per_page: 50, q: query, sort }),
    res => { setData(res); setSelectedIds([]); },
  ), [page, query, sort, loadRequest]);

  React.useEffect(() => {
    if (initialTab === 'not-found') {
      void loadLogs();
    }
  }, [initialTab, loadLogs, refreshRevision]);

  const handleOpenCreateFrom404 = (item: NotFoundLogItem) => {
    setClearOpen(false);
    setFormError(null);
    persistDraft({
      modalMode: 'from_404',
      editingId: null,
      baselineVersion: null,
      sourcePath: item.path,
      targetUrl: '',
      statusCode: 301,
      enabled: true,
      note: '',
      resolveNotFound: true,
      csvText: '',
      conflictPolicy: 'skip',
      staleConflict: false,
      dirty: false,
    });
  };

  const handleSubmitFrom404 = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!csrfToken || !draft) return;
    setBusy(true);
    setFormError(null);
    try {
      const created = await createManualRedirect(
        {
          source_path: draft.sourcePath,
          target_url: draft.targetUrl,
          status_code: draft.statusCode,
          enabled: draft.enabled,
          note: draft.note,
          resolve_not_found: draft.resolveNotFound,
        },
        csrfToken,
      );
      persistDraft(null);
      setNotice({
        text: __("Redirect created from '{{source}}' and removed from 404 log.", { source: created.source_path }),
        linkToRedirects: true,
      });
      onCreatedRedirect();
      await loadLogs();
    } catch (err) {
      setFormError(err instanceof Error ? err.message : __('Could not save manual redirect.'));
      onApiError(err);
    } finally {
      setBusy(false);
    }
  };

  const handleDeleteOne = async (item: NotFoundLogItem) => {
    if (!csrfToken) return;
    if (!(await confirmActionMessage(__("Delete 404 log entry '{{path}}'?", { path: item.path })))) return;
    setBusy(true);
    try {
      await deleteNotFoundLog(item.id, csrfToken);
      setNotice({ text: __('404 log entry deleted.') });
      await loadLogs();
    } catch (err) {
      onApiError(err);
    } finally {
      setBusy(false);
    }
  };

  const handleBulkDelete = async () => {
    if (!csrfToken || selectedIds.length === 0) return;
    if (!(await confirmActionMessage(__('Delete {{count}} selected 404 log entry(s)?', { count: selectedIds.length })))) return;
    setBusy(true);
    try {
      const res = await bulkDeleteNotFoundLogs(selectedIds, csrfToken);
      setNotice({ text: __('Deleted {{count}} 404 log entry(s).', { count: res.deleted }) });
      await loadLogs();
    } catch (err) {
      onApiError(err);
    } finally {
      setBusy(false);
    }
  };

  const handleClear = async (olderThanDays: number | null) => {
    if (!csrfToken) return;
    setClearOpen(false);
    const confirmMsg =
      olderThanDays === null
        ? __('Delete all recorded 404 log entries?')
        : __('Flush pending telemetry and delete 404 logs older than 30 days?');
    if (!(await confirmActionMessage(confirmMsg))) return;
    setBusy(true);
    try {
      const res = await clearNotFoundLogs(olderThanDays, csrfToken);
      setNotice({ text: __('Cleared {{count}} 404 log entry(s).', { count: res.deleted }) });
      await loadLogs();
    } catch (err) {
      onApiError(err);
    } finally {
      setBusy(false);
    }
  };

  const allOnPageSelected =
    Boolean(data && data.items.length > 0) &&
    data!.items.every((item) => selectedIds.includes(item.id));
  const totalPages = data ? Math.max(1, Math.ceil(data.total / data.per_page)) : 1;

  const hasFilters = Boolean(q.trim());
  const referrerUaSummary = (item: NotFoundLogItem) =>
    [item.last_referrer, item.last_user_agent].filter(Boolean).join(' · ');

  return (
    <div className="space-y-4 pt-4" data-testid="not-found-log-panel">
      {notice && (
        <AdminAlert tone="success" className="flex flex-wrap items-center justify-between gap-2">
          <span>{notice.text}</span>
          {notice.linkToRedirects && (
            <AdminButton
              variant="secondary"
              size="sm"
              onClick={() => onNavigateHash('#/tools/redirects')}
            >
              {__('View Redirects')}
            </AdminButton>
          )}
        </AdminAlert>
      )}

      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex w-full flex-wrap items-center gap-2 sm:w-auto">
          <input
            type="search"
            aria-label={__('Search 404 logs')}
            className={ADMIN_TOOLBAR_INPUT_CLASS}
            value={q}
            placeholder={__('Search 404 path or referrer…')}
            data-testid="not-found-search-input"
            onChange={(e) => {
              setPage(1);
              setQ(e.target.value);
            }}
          />
          <select
            aria-label={__('Sort 404 logs')}
            className={`${ADMIN_TOOLBAR_SELECT_CLASS} w-full sm:w-44`}
            value={sort}
            data-testid="not-found-sort-select"
            onChange={(e) => {
              setPage(1);
              setSort(e.target.value as NotFoundSort);
            }}
          >
            <option value="hits_desc">{__('Most hits')}</option>
            <option value="recent_desc">{__('Most recent')}</option>
            <option value="oldest_asc">{__('Oldest first')}</option>
          </select>
          {hasFilters && (
            <AdminButton
              variant="ghost"
              size="sm"
              data-testid="not-found-reset-filters"
              onClick={() => {
                setPage(1);
                setQ('');
              }}
            >
              {__('Reset filters')}
            </AdminButton>
          )}
        </div>

        <div className="relative flex flex-wrap items-center gap-2">
          <NotFoundExportButton query={q} onApiError={onApiError} />
          <AdminButton
            variant="secondary"
            size="sm"
            onClick={() => {
              void loadLogs();
            }}
            data-testid="not-found-refresh-btn"
          >
            {__('Refresh')}
          </AdminButton>
          {selectedIds.length > 0 && (
            <AdminButton
              variant="danger"
              size="sm"
              disabled={busy}
              onClick={() => {
                void handleBulkDelete();
              }}
              data-testid="not-found-bulk-delete-btn"
            >
              {__('Delete selected ({{count}})', { count: selectedIds.length })}
            </AdminButton>
          )}
          <div className="relative" ref={clearMenuRef}>
            <AdminButton
              variant="secondary"
              size="sm"
              disabled={busy}
              aria-expanded={clearOpen}
              aria-haspopup="menu"
              onClick={() => setClearOpen((v) => !v)}
              data-testid="not-found-clear-btn"
            >
              {__('Clear log')}
            </AdminButton>
            {clearOpen && (
              <div role="menu" className="absolute right-0 z-20 mt-1 w-56 rounded-lg border border-zinc-200 bg-white p-1 shadow-xl">
                <button
                  type="button"
                  role="menuitem"
                  className="block w-full rounded px-3 py-1.5 text-left text-xs text-zinc-800 hover:bg-zinc-100"
                  onClick={() => {
                    void handleClear(30);
                  }}
                >
                  {__('Clear older than 30 days')}
                </button>
                <button
                  type="button"
                  role="menuitem"
                  className="block w-full rounded px-3 py-1.5 text-left text-xs text-rose-700 hover:bg-rose-50"
                  onClick={() => {
                    void handleClear(null);
                  }}
                >
                  {__('Clear all 404 logs')}
                </button>
              </div>
            )}
          </div>
        </div>
      </div>

      {loading && <p role="status" className="text-sm text-zinc-500">{__("Loading…")}</p>}
      {!loading && (!data || data.items.length === 0) ? (
        <AdminEmptyState
          data-testid="not-found-empty-state"
          action={
            hasFilters ? (
              <AdminButton
                variant="secondary"
                size="sm"
                onClick={() => {
                  setPage(1);
                  setQ('');
                }}
              >
                {__('Reset filters')}
              </AdminButton>
            ) : undefined
          }
        >
          {hasFilters ? __('No 404 logs match your search.') : __('No 404 logs recorded yet.')}
        </AdminEmptyState>
      ) : data && data.items.length > 0 ? (
        <div className="overflow-x-auto rounded-xl border border-zinc-200 bg-white">
          <table className="w-full min-w-[760px] border-collapse text-left text-sm">
            <thead className="border-b border-zinc-200 bg-zinc-50 text-xs font-medium text-zinc-600">
              <tr>
                <th className="w-8 px-3 py-2.5">
                  <input
                    type="checkbox"
                    className={ADMIN_CHECKBOX_CLASS}
                    checked={allOnPageSelected}
                    aria-label={__('Select all 404 logs on this page')}
                    onChange={(e) => {
                      if (!data) return;
                      setSelectedIds(e.target.checked ? data.items.map((i) => i.id) : []);
                    }}
                  />
                </th>
                <th className="whitespace-nowrap px-3 py-2.5">{__('Requested Path')}</th>
                <th className="whitespace-nowrap px-3 py-2.5">{__('Hits')}</th>
                <th className="whitespace-nowrap px-3 py-2.5">{__('Last Seen')}</th>
                <th className="whitespace-nowrap px-3 py-2.5">{__('First Seen')}</th>
                <th className="whitespace-nowrap px-3 py-2.5">{__('Referrer / User-Agent')}</th>
                <th className="whitespace-nowrap px-3 py-2.5 text-right">{__('Actions')}</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-zinc-100">
              {data.items.map((item) => (
                <tr key={item.id} className="hover:bg-zinc-50/70">
                  <td className="px-3 py-2.5">
                    <input
                      type="checkbox"
                      className={ADMIN_CHECKBOX_CLASS}
                      checked={selectedIds.includes(item.id)}
                      aria-label={__('Select 404 log {{path}}', { path: item.path })}
                      onChange={(e) => {
                        setSelectedIds((prev) =>
                          e.target.checked ? [...prev, item.id] : prev.filter((id) => id !== item.id),
                        );
                      }}
                    />
                  </td>
                  <td className="px-3 py-2.5 font-mono text-xs text-zinc-900">{item.path}</td>
                  <td className="px-3 py-2.5 text-xs font-medium text-zinc-800">{item.hit_count}</td>
                  <td className="px-3 py-2.5 text-xs text-zinc-600">{formatMediaDate(item.last_seen_at)}</td>
                  <td className="px-3 py-2.5 text-xs text-zinc-500">{formatMediaDate(item.first_seen_at)}</td>
                  <td className="max-w-xs truncate px-3 py-2.5 text-xs text-zinc-500" title={referrerUaSummary(item) || undefined}>
                    {referrerUaSummary(item) || '—'}
                  </td>
                  <td className="px-3 py-2.5 text-right">
                    <div className="inline-flex items-center gap-1.5">
                      <AdminButton
                        variant="primary"
                        size="sm"
                        onClick={() => handleOpenCreateFrom404(item)}
                        data-testid="not-found-create-redirect-btn"
                      >
                        {__('Create Redirect')}
                      </AdminButton>
                      <AdminButton
                        variant="danger"
                        size="sm"
                        disabled={busy}
                        onClick={() => {
                          void handleDeleteOne(item);
                        }}
                      >
                        {__('Delete')}
                      </AdminButton>
                    </div>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      ) : null}

      {data && data.total > 0 && (
        <div className="flex items-center justify-between text-xs text-zinc-600">
          <span>
            {__('Page {{page}} / {{pages}} ({{total}} items)', { page: data.page, pages: totalPages, total: data.total })}
          </span>
          <div className="flex gap-1.5">
            <AdminButton
              variant="secondary"
              size="sm"
              disabled={page <= 1}
              onClick={() => setPage((p) => Math.max(1, p - 1))}
            >
              {_x('Previous', 'redirects')}
            </AdminButton>
            <AdminButton
              variant="secondary"
              size="sm"
              disabled={page >= totalPages}
              onClick={() => setPage((p) => Math.min(totalPages, p + 1))}
            >
              {_x('Next', 'redirects')}
            </AdminButton>
          </div>
        </div>
      )}

      {draft && draft.modalMode === 'from_404' && (
        <RedirectFormModal
          mode="from_404"
          editingId={null}
          sourcePath={draft.sourcePath}
          targetUrl={draft.targetUrl}
          statusCode={draft.statusCode}
          enabled={draft.enabled}
          note={draft.note}
          resolveNotFound={draft.resolveNotFound}
          dirty={draft.dirty}
          staleConflict={false}
          busy={busy}
          formError={formError}
          onChange={(patch) => {
            persistDraft({
              ...draft,
              sourcePath: patch.sourcePath ?? draft.sourcePath,
              targetUrl: patch.targetUrl ?? draft.targetUrl,
              statusCode: patch.statusCode ?? draft.statusCode,
              enabled: patch.enabled ?? draft.enabled,
              note: patch.note ?? draft.note,
              resolveNotFound: patch.resolveNotFound ?? draft.resolveNotFound,
              dirty: true,
            });
          }}
          onRebaseLatest={() => {}}
          onKeepDraft={() => {}}
          onError={onApiError}
          onSubmit={handleSubmitFrom404}
          onClose={() => {
            setFormError(null);
            persistDraft(null);
          }}
        />
      )}
    </div>
  );
}
