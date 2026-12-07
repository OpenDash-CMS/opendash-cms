import React from 'react';
import { ApiClientError } from '../../api/client.ts';
import {
  createManualRedirect,
  deleteManualRedirect,
  exportRedirectsCsvBlob,
  listManualRedirects,
  updateManualRedirect,
  type ConflictPolicy,
  type CsvImportResponse,
  type ManualRedirectItem,
  type RedirectListPage,
} from '../../api/redirects.ts';
import { useAdminConfirm } from '../../components/AdminConfirmProvider.tsx';
import {
  ADMIN_CHECKBOX_CLASS,
  ADMIN_TOOLBAR_INPUT_CLASS,
  ADMIN_TOOLBAR_SELECT_CLASS,
  AdminAlert,
  AdminBadge,
  AdminButton,
  AdminEmptyState,
} from '../../components/AdminPrimitives.tsx';
import { useI18n } from '../../i18n/index.tsx';
import type { AuthUser } from '../../types.ts';
import { formatMediaDate } from '../media/library/format.ts';
import { CsvImportModal } from './CsvImportModal.tsx';
import { RedirectFormModal } from './RedirectFormModal.tsx';
import {
  createManualRedirectDraft,
  csvImportRedirectDraft,
  editManualRedirectDraft,
  executeRedirectBulkAction,
  reconcileSelectedRedirectIds,
  type RedirectBulkKind,
} from './redirectBulkActions.ts';
import {
  discardRedirectsDraft,
  getRedirectsDraft,
  setRedirectsDraft,
  type RedirectsDraftRecord,
} from './redirectsDraftStore.ts';
import { useOperationsLoader } from './useOperationsLoader.ts';
import { useOperationsSearch } from './useOperationsSearch.ts';

export interface ManualRedirectsPanelProps {
  user: AuthUser | null;
  siteInstanceId: string;
  csrfToken: string | null;
  refreshRevision: number;
  initialTab: 'redirects' | 'not-found';
  onResolved404: () => void;
  onDirtyChange: (dirty: boolean) => void;
  onApiError: (err: unknown) => void;
}

export function ManualRedirectsPanel({
  user, siteInstanceId, csrfToken, refreshRevision, initialTab,
  onResolved404, onDirtyChange, onApiError,
}: ManualRedirectsPanelProps) {
  const confirmActionMessage = useAdminConfirm();
  const { __, _x } = useI18n();
  const [data, setData] = React.useState<RedirectListPage | null>(null);
  const [page, setPage] = React.useState(1);
  const [q, setQ] = React.useState('');
  const query = useOperationsSearch(q);
  const [loading, loadRequest] = useOperationsLoader<RedirectListPage>(onApiError);
  const [statusFilter, setStatusFilter] = React.useState<'301' | '302' | ''>('');
  const [stateFilter, setStateFilter] = React.useState<'' | 'enabled' | 'disabled' | 'shadowed'>('');
  const [selectedIds, setSelectedIds] = React.useState<number[]>([]);
  const [notice, setNotice] = React.useState<string | null>(null);
  const [bulkError, setBulkError] = React.useState<string | null>(null);
  const [formError, setFormError] = React.useState<string | null>(null);
  const [busy, setBusy] = React.useState(false);

  const restored = user ? getRedirectsDraft(siteInstanceId, user.id) : undefined;
  const restoredForManual = restored && restored.modalMode !== 'from_404' ? restored : undefined;
  const [draft, setDraft] = React.useState<RedirectsDraftRecord | null>(restoredForManual ?? null);

  React.useEffect(() => {
    if (!user) return;
    const saved = getRedirectsDraft(siteInstanceId, user.id);
    if (saved && saved.modalMode !== 'from_404') setDraft(saved);
    else if (!saved) setDraft(null);
  }, [initialTab, siteInstanceId, user]);

  React.useEffect(() => { onDirtyChange(Boolean(draft?.dirty)); }, [draft?.dirty, onDirtyChange]);

  const persistDraft = React.useCallback((next: RedirectsDraftRecord | null) => {
    setDraft(next);
    if (!user) return;
    if (next && next.dirty) setRedirectsDraft(siteInstanceId, user.id, next);
    else discardRedirectsDraft(siteInstanceId, user.id, 'redirects');
  }, [siteInstanceId, user]);

  const loadList = React.useCallback(() => loadRequest(
    () => listManualRedirects({
      page, per_page: 50, q: query, status: statusFilter,
      enabled: stateFilter === 'enabled' ? 'true' : stateFilter === 'disabled' ? 'false' : '',
      shadowed: stateFilter === 'shadowed' ? 'true' : '',
    }),
    (res) => { setData(res); setSelectedIds([]); },
  ), [page, query, stateFilter, statusFilter, loadRequest]);

  React.useEffect(() => {
    if (initialTab === 'redirects') void loadList();
  }, [initialTab, loadList, refreshRevision]);

  const visibleSelectedIds = React.useMemo(
    () => (data ? reconcileSelectedRedirectIds(data.items, selectedIds) : []),
    [data, selectedIds],
  );
  const allOnPageSelected = Boolean(data && data.items.length > 0) && visibleSelectedIds.length === data!.items.length;

  const openCreate = () => { setFormError(null); persistDraft(createManualRedirectDraft()); };
  const openEdit = (item: ManualRedirectItem) => { setFormError(null); persistDraft(editManualRedirectDraft(item)); };
  const openCsvModal = () => { setFormError(null); persistDraft(csvImportRedirectDraft()); };

  const handleSaveRule = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!csrfToken || !draft || draft.staleConflict) return;
    setBusy(true); setFormError(null); setBulkError(null);
    try {
      if (draft.modalMode === 'edit' && draft.editingId !== null && draft.baselineVersion !== null) {
        const saved = await updateManualRedirect(
          draft.editingId, draft.baselineVersion,
          { source_path: draft.sourcePath, target_url: draft.targetUrl, status_code: draft.statusCode, enabled: draft.enabled, note: draft.note },
          csrfToken,
        );
        persistDraft(null);
        setNotice(__("Redirect '{{source}}' updated.", { source: saved.source_path }));
      } else {
        const created = await createManualRedirect(
          { source_path: draft.sourcePath, target_url: draft.targetUrl, status_code: draft.statusCode, enabled: draft.enabled, note: draft.note, resolve_not_found: draft.resolveNotFound },
          csrfToken,
        );
        persistDraft(null);
        setNotice(__("Redirect '{{source}}' created.", { source: created.source_path }));
        if (draft.resolveNotFound) onResolved404();
      }
      await loadList();
    } catch (err) {
      if (err instanceof ApiClientError && err.status === 412 && draft) persistDraft({ ...draft, staleConflict: true, dirty: true });
      setFormError(err instanceof Error ? err.message : __('Could not save manual redirect.'));
      onApiError(err);
    } finally {
      setBusy(false);
    }
  };

  const handleToggleEnabled = async (item: ManualRedirectItem) => {
    if (!csrfToken) return;
    setBusy(true); setBulkError(null);
    try {
      const updated = await updateManualRedirect(
        item.id, item.version,
        { source_path: item.source_path, target_url: item.target_url, status_code: item.status_code, enabled: !item.enabled, note: item.note },
        csrfToken,
      );
      setNotice(__("Redirect '{{source}}' updated.", { source: updated.source_path }));
      await loadList();
    } catch (err) {
      onApiError(err);
    } finally {
      setBusy(false);
    }
  };

  const handleDelete = async (item: ManualRedirectItem) => {
    if (!csrfToken) return;
    if (!(await confirmActionMessage(__("Delete manual redirect '{{source}}'?", { source: item.source_path })))) return;
    setBusy(true); setBulkError(null);
    try {
      await deleteManualRedirect(item.id, csrfToken);
      setNotice(__('Redirect deleted.'));
      await loadList();
    } catch (err) {
      onApiError(err);
    } finally {
      setBusy(false);
    }
  };

  const handleBulkAction = async (kind: RedirectBulkKind) => {
    if (!csrfToken || !data || visibleSelectedIds.length === 0 || busy) return;
    if (
      kind === 'delete' &&
      !(await confirmActionMessage(__('Delete {{count}} selected manual redirect(s)?', { count: visibleSelectedIds.length })))
    ) return;
    setBusy(true); setBulkError(null);
    try {
      const outcome = await executeRedirectBulkAction(kind, visibleSelectedIds, data.items, csrfToken);
      if (outcome.succeeded > 0) {
        setNotice(
          kind === 'delete' ? __('Deleted {{count}} redirect rule(s).', { count: outcome.succeeded })
            : kind === 'enable' ? __('Enabled {{count}} redirect rule(s).', { count: outcome.succeeded })
              : __('Disabled {{count}} redirect rule(s).', { count: outcome.succeeded }),
        );
      }
      if (outcome.failed > 0) {
        setBulkError(
          outcome.conflicts > 0
            ? __('{{failed}} rule(s) failed ({{conflicts}} version conflict); list reloaded.', { failed: outcome.failed, conflicts: outcome.conflicts })
            : (outcome.firstError ?? __('Some selected redirect rules could not be updated.')),
        );
      }
    } finally {
      await loadList();
      setBusy(false);
    }
  };

  const handleExport = async () => {
    try {
      const blob = await exportRedirectsCsvBlob();
      const url = URL.createObjectURL(blob);
      const anchor = document.createElement('a');
      anchor.href = url; anchor.download = 'opendash-redirects.csv';
      document.body.appendChild(anchor); anchor.click(); anchor.remove();
      window.setTimeout(() => URL.revokeObjectURL(url), 1000);
      setNotice(__('CSV exported.'));
    } catch (err) {
      onApiError(err);
    }
  };

  const hasFilters = Boolean(q.trim() || statusFilter || stateFilter);
  const resetFilters = () => { setPage(1); setQ(''); setStatusFilter(''); setStateFilter(''); setSelectedIds([]); };
  const totalPages = data ? Math.max(1, Math.ceil(data.total / data.per_page)) : 1;

  return (
    <div className="space-y-4 pt-4" data-testid="manual-redirects-panel">
      {notice && <AdminAlert tone="success">{notice}</AdminAlert>}
      {bulkError && <AdminAlert tone="error">{bulkError}</AdminAlert>}
      {data && data.shadowed_count > 0 && (
        <AdminAlert tone="warning" data-testid="redirects-shadowed-banner">
          {__('{{count}} active redirect(s) are currently shadowed by live published routes. Live content always takes priority.', { count: data.shadowed_count })}
        </AdminAlert>
      )}

      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex w-full flex-wrap items-center gap-2 sm:w-auto">
          <input
            type="search"
            aria-label={__('Search manual redirects')}
            className={ADMIN_TOOLBAR_INPUT_CLASS}
            value={q}
            placeholder={__('Search source path, target URL, or note…')}
            data-testid="redirects-search-input"
            onChange={(e) => { setPage(1); setQ(e.target.value); setSelectedIds([]); }}
          />
          <select
            aria-label={__('Filter by status code')}
            className={`${ADMIN_TOOLBAR_SELECT_CLASS} w-full sm:w-40`}
            value={statusFilter}
            data-testid="redirects-status-filter"
            onChange={(e) => { setPage(1); setStatusFilter(e.target.value as '301' | '302' | ''); setSelectedIds([]); }}
          >
            <option value="">{__('All status codes')}</option>
            <option value="301">301</option>
            <option value="302">302</option>
          </select>
          <select
            aria-label={__('Filter by rule state')}
            className={`${ADMIN_TOOLBAR_SELECT_CLASS} w-full sm:w-48`}
            value={stateFilter}
            data-testid="redirects-state-filter"
            onChange={(e) => { setPage(1); setStateFilter(e.target.value as '' | 'enabled' | 'disabled' | 'shadowed'); setSelectedIds([]); }}
          >
            <option value="">{__('All states')}</option>
            <option value="enabled">{__('Enabled')}</option>
            <option value="disabled">{_x('Disabled', 'redirects')}</option>
            <option value="shadowed">{__('Shadowed by live page')}</option>
          </select>
          {hasFilters && (
            <AdminButton variant="ghost" size="sm" onClick={resetFilters} data-testid="redirects-reset-filters">
              {__('Reset filters')}
            </AdminButton>
          )}
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <AdminButton variant="secondary" size="sm" onClick={handleExport} data-testid="redirect-export-btn">{__('Export CSV')}</AdminButton>
          <AdminButton variant="secondary" size="sm" onClick={openCsvModal} data-testid="redirect-import-btn">{__('Import CSV')}</AdminButton>
          <AdminButton variant="primary" size="sm" onClick={openCreate} data-testid="redirect-add-btn">{__('+ Add Redirect')}</AdminButton>
        </div>
      </div>

      {visibleSelectedIds.length > 0 && (
        <div className="flex flex-wrap items-center gap-2 rounded-lg border border-zinc-200 bg-zinc-50 px-3 py-2" data-testid="redirect-bulk-actions">
          <span className="text-xs font-medium text-zinc-700">{__('{{count}} selected', { count: visibleSelectedIds.length })}</span>
          <AdminButton variant="secondary" size="sm" disabled={busy || !csrfToken} data-testid="redirect-bulk-enable-btn" onClick={() => { void handleBulkAction('enable'); }}>
            {__('Enable selected')}
          </AdminButton>
          <AdminButton variant="secondary" size="sm" disabled={busy || !csrfToken} data-testid="redirect-bulk-disable-btn" onClick={() => { void handleBulkAction('disable'); }}>
            {__('Disable selected')}
          </AdminButton>
          <AdminButton variant="danger" size="sm" disabled={busy || !csrfToken} data-testid="redirect-bulk-delete-btn" onClick={() => { void handleBulkAction('delete'); }}>
            {__('Delete selected')}
          </AdminButton>
        </div>
      )}

      {loading && <p role="status" className="text-sm text-zinc-500">{__('Loading…')}</p>}
      {!loading && (!data || data.items.length === 0) ? (
        <AdminEmptyState
          data-testid="redirects-empty-state"
          action={
            hasFilters
              ? <AdminButton variant="secondary" size="sm" onClick={resetFilters}>{__('Reset filters')}</AdminButton>
              : <AdminButton variant="primary" size="sm" onClick={openCreate}>{__('+ Add Redirect')}</AdminButton>
          }
        >
          {hasFilters ? __('No manual redirects match these filters.') : __('No manual redirects found.')}
        </AdminEmptyState>
      ) : data && data.items.length > 0 ? (
        <div className="overflow-x-auto rounded-xl border border-zinc-200 bg-white">
          <table className="w-full min-w-[780px] border-collapse text-left text-sm">
            <thead className="border-b border-zinc-200 bg-zinc-50 text-xs font-medium text-zinc-600">
              <tr>
                <th className="w-8 px-3 py-2.5">
                  <input
                    type="checkbox"
                    className={ADMIN_CHECKBOX_CLASS}
                    checked={allOnPageSelected}
                    aria-label={__('Select all manual redirects on this page')}
                    onChange={(e) => { if (data) setSelectedIds(e.target.checked ? data.items.map((i) => i.id) : []); }}
                  />
                </th>
                <th className="whitespace-nowrap px-3 py-2.5">{__('Source Path')}</th>
                <th className="whitespace-nowrap px-3 py-2.5">{__('Target URL')}</th>
                <th className="whitespace-nowrap px-3 py-2.5">{__('Code')}</th>
                <th className="whitespace-nowrap px-3 py-2.5">{__('Status')}</th>
                <th className="whitespace-nowrap px-3 py-2.5">{__('Hits')}</th>
                <th className="whitespace-nowrap px-3 py-2.5">{__('Last Hit')}</th>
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
                      aria-label={__('Select redirect {{path}}', { path: item.source_path })}
                      onChange={(e) => {
                        setSelectedIds((prev) => e.target.checked ? [...prev, item.id] : prev.filter((id) => id !== item.id));
                      }}
                    />
                  </td>
                  <td className="px-3 py-2.5 font-mono text-xs text-zinc-900">
                    <div>{item.source_path}</div>
                    {item.shadowed_by_live_route && <AdminBadge tone="warning" className="mt-1">{__('Shadowed by live route')}</AdminBadge>}
                    {item.note && <div className="mt-0.5 font-sans text-zinc-500">{item.note}</div>}
                  </td>
                  <td className="max-w-xs truncate px-3 py-2.5 font-mono text-xs text-zinc-700" title={item.target_url}>{item.target_url}</td>
                  <td className="px-3 py-2.5"><AdminBadge tone={item.status_code === 301 ? 'neutral' : 'warning'}>{item.status_code}</AdminBadge></td>
                  <td className="px-3 py-2.5">
                    <AdminBadge tone={item.enabled ? 'success' : 'neutral'}>{item.enabled ? _x('Active', 'redirects') : _x('Disabled', 'redirects')}</AdminBadge>
                  </td>
                  <td className="px-3 py-2.5 text-xs text-zinc-700">{item.hit_count}</td>
                  <td className="px-3 py-2.5 text-xs text-zinc-500">{item.last_hit_at ? formatMediaDate(item.last_hit_at) : '—'}</td>
                  <td className="px-3 py-2.5 text-right">
                    <div className="inline-flex items-center gap-1.5">
                      <AdminButton variant="ghost" size="sm" disabled={busy} onClick={() => { void handleToggleEnabled(item); }}>
                        {item.enabled ? __('Disable') : _x('Enable', 'redirects')}
                      </AdminButton>
                      <AdminButton variant="secondary" size="sm" onClick={() => openEdit(item)}>{_x('Edit', 'redirects')}</AdminButton>
                      <AdminButton variant="danger" size="sm" disabled={busy} onClick={() => { void handleDelete(item); }}>{__('Delete')}</AdminButton>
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
          <span>{__('Page {{page}} / {{pages}} ({{total}} items)', { page: data.page, pages: totalPages, total: data.total })}</span>
          <div className="flex gap-1.5">
            <AdminButton variant="secondary" size="sm" disabled={page <= 1} onClick={() => { setPage((p) => Math.max(1, p - 1)); setSelectedIds([]); }}>
              {_x('Previous', 'redirects')}
            </AdminButton>
            <AdminButton variant="secondary" size="sm" disabled={page >= totalPages} onClick={() => { setPage((p) => Math.min(totalPages, p + 1)); setSelectedIds([]); }}>
              {_x('Next', 'redirects')}
            </AdminButton>
          </div>
        </div>
      )}

      {draft && draft.modalMode === 'csv_import' && (
        <CsvImportModal
          csrfToken={csrfToken}
          csvText={draft.csvText}
          conflictPolicy={draft.conflictPolicy}
          dirty={draft.dirty}
          onChange={(patch: { csvText?: string; conflictPolicy?: ConflictPolicy }) => {
            persistDraft({
              ...draft,
              csvText: patch.csvText ?? draft.csvText,
              conflictPolicy: patch.conflictPolicy ?? draft.conflictPolicy,
              dirty: Boolean((patch.csvText ?? draft.csvText).trim()),
            });
          }}
          onCommitted={(res: CsvImportResponse) => {
            persistDraft(null);
            setNotice(__('CSV import complete: {{create}} created, {{update}} updated, {{skip}} skipped.', { create: res.create_count, update: res.update_count, skip: res.skip_count }));
            onResolved404();
            void loadList();
          }}
          onApiError={onApiError}
          onClose={() => persistDraft(null)}
        />
      )}

      {draft && (draft.modalMode === 'create' || draft.modalMode === 'edit') && (
        <RedirectFormModal
          mode={draft.modalMode}
          editingId={draft.editingId}
          sourcePath={draft.sourcePath}
          targetUrl={draft.targetUrl}
          statusCode={draft.statusCode}
          enabled={draft.enabled}
          note={draft.note}
          resolveNotFound={draft.resolveNotFound}
          dirty={draft.dirty}
          staleConflict={draft.staleConflict}
          busy={busy}
          formError={formError}
          onChange={(patch) => {
            persistDraft({
              ...draft,
              sourcePath: patch.sourcePath ?? draft.sourcePath, targetUrl: patch.targetUrl ?? draft.targetUrl,
              statusCode: patch.statusCode ?? draft.statusCode, enabled: patch.enabled ?? draft.enabled,
              note: patch.note ?? draft.note, resolveNotFound: patch.resolveNotFound ?? draft.resolveNotFound, dirty: true,
            });
          }}
          onRebaseLatest={(latest) => {
            setFormError(null);
            persistDraft({
              ...draft,
              editingId: latest.id, baselineVersion: latest.version,
              sourcePath: latest.source_path, targetUrl: latest.target_url,
              statusCode: latest.status_code, enabled: latest.enabled, note: latest.note,
              staleConflict: false, dirty: false,
            });
          }}
          onKeepDraft={() => { persistDraft({ ...draft, staleConflict: false, dirty: true }); }}
          onError={(err) => { setFormError(err instanceof Error ? err.message : __('Could not load the latest redirect rule.')); onApiError(err); }}
          onSubmit={handleSaveRule}
          onClose={() => { setFormError(null); persistDraft(null); }}
        />
      )}
    </div>
  );
}
