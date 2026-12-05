import { enumLabel } from '../../i18n/enumLabels.ts';
import { formatMediaDate } from '../media/library/format.ts';
import React, { useEffect, useState } from 'react';
import { useI18n } from '../../i18n/index.tsx';
import { ApiClientError } from '../../api/client.ts';
import {
  getSearchIndexStatus,
  reindexSearchIndex,
  type SearchIndexStatus,
  type SearchReindexResult,
} from '../../api/operations.ts';
import { AdminAlert, AdminBadge, AdminButton } from '../../components/AdminPrimitives.tsx';

interface SearchIndexToolsPanelProps {
  csrfToken: string | null;
  onApiError: (error: unknown) => void;
}

export const SearchIndexToolsPanel: React.FC<SearchIndexToolsPanelProps> = ({
  csrfToken,
  onApiError,
}) => {
  const { __ } = useI18n();
  const [status, setStatus] = useState<SearchIndexStatus | null>(null);
  const [loading, setLoading] = useState(false);
  const [reindexing, setReindexing] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [errorBanner, setErrorBanner] = useState<string | null>(null);
  const [lastResult, setLastResult] = useState<SearchReindexResult | null>(null);

  const loadStatus = async () => {
    setLoading(true);
    try {
      const next = await getSearchIndexStatus();
      setStatus(next);
      setErrorBanner(null);
    } catch (err) {
      if (err instanceof ApiClientError && err.status === 403) {
        setErrorBanner(__("Admin permission is required for search index tools."));
      } else {
        setErrorBanner(err instanceof Error ? err.message : __("Could not load search index status."));
        onApiError(err);
      }
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    void loadStatus();
  }, []);

  const handleReindex = async () => {
    if (!csrfToken || reindexing) return;
    setReindexing(true);
    setNotice(null);
    setErrorBanner(null);
    try {
      const res = await reindexSearchIndex(csrfToken);
      setLastResult(res);
      setNotice(
        __("Search index rebuilt: {{count}} indexed entries in {{ms}} ms.", {
          count: res.indexed_documents,
          ms: res.duration_ms,
        }),
      );
      await loadStatus();
    } catch (err) {
      if (err instanceof ApiClientError) {
        if (err.status === 409) {
          setErrorBanner(__("Another maintenance or backup task is currently active. Try again after it completes."));
          return;
        }
        if (err.status === 503) {
          setErrorBanner(__("Server is busy processing active writes (503). Please retry shortly."));
          return;
        }
        if (err.status === 403) {
          setErrorBanner(__("Admin permission is required for search index tools."));
          return;
        }
      }
      onApiError(err);
    } finally {
      setReindexing(false);
    }
  };

  return (
    <section className="min-w-0 space-y-5" data-testid="search-index-tools-panel">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <p className="text-xs font-semibold uppercase tracking-widest text-od-accent">{__("Utilities")}</p>
          <h2 className="mt-1 text-2xl font-bold tracking-tight text-zinc-950">{__("Search index")}</h2>
          <p className="mt-1 text-sm text-zinc-600">
            {__("Inspect SQLite FTS5 coverage across published public entries and rebuild the index on demand.")}
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <AdminButton
            variant="secondary"
            size="sm"
            loading={loading}
            disabled={reindexing}
            onClick={() => { void loadStatus(); }}
            data-testid="search-index-refresh-btn"
          >
            {__("Refresh")}
          </AdminButton>
          <AdminButton
            variant="primary"
            size="sm"
            loading={reindexing}
            disabled={loading || !status || !csrfToken || Boolean(status?.maintenance_active)}
            onClick={() => { void handleReindex(); }}
            data-testid="search-index-rebuild-btn"
          >
            {reindexing ? __("Rebuilding search index...") : __("Rebuild search index")}
          </AdminButton>
        </div>
      </div>

      {loading && <p role="status" className="text-sm text-zinc-500">{__("Loading search index status…")}</p>}
      {notice && (
        <AdminAlert tone="success" data-testid="search-index-notice">
          {notice}
        </AdminAlert>
      )}
      {errorBanner && (
        <AdminAlert tone="error" data-testid="search-index-error">
          {errorBanner}
        </AdminAlert>
      )}
      {status?.maintenance_active && (
        <AdminAlert tone="warning" data-testid="search-index-maintenance-warning">
          {__("Maintenance mode is active on this site. Reindex will stay disabled until it finishes.")}
        </AdminAlert>
      )}

      {status && (
        <dl className="grid grid-cols-1 gap-3 sm:grid-cols-3">
          <div className="flex flex-col justify-between rounded-xl border border-zinc-200 bg-zinc-50 p-3.5">
            <dt className="text-xs font-medium text-zinc-600">{__("Indexed documents")}</dt>
            <dd className="ml-0 mt-1 text-2xl font-semibold tabular-nums text-zinc-950" data-testid="search-indexed-count">
              {status.indexed_documents}
            </dd>
          </div>
          <div className="flex flex-col justify-between rounded-xl border border-zinc-200 bg-zinc-50 p-3.5">
            <dt className="text-xs font-medium text-zinc-600">{__("Eligible published entries")}</dt>
            <dd className="ml-0 mt-1 text-2xl font-semibold tabular-nums text-zinc-950" data-testid="search-eligible-count">
              {status.eligible_published_entries}
            </dd>
          </div>
          <div className="flex flex-col justify-between rounded-xl border border-zinc-200 bg-zinc-50 p-3.5">
            <dt className="text-xs font-medium text-zinc-600">{__("Status")}</dt>
            <dd className="ml-0 mt-2" data-testid="search-sync-badge">
              <AdminBadge tone={status.in_sync ? 'success' : 'warning'}>
                {status.in_sync ? __("In sync") : __("Out of sync")}
              </AdminBadge>
            </dd>
          </div>
        </dl>
      )}

      <div className="space-y-2 rounded-xl border border-zinc-200 bg-zinc-50/50 p-4">
        <h3 className="text-sm font-semibold text-zinc-950">{__("Last reindex job")}</h3>
        {status?.last_job ? (
          <div className="space-y-1.5 text-sm text-zinc-700" data-testid="search-last-job">
            <div className="flex flex-wrap items-center gap-2">
              <code className="break-all rounded border border-zinc-200 bg-white px-1.5 py-0.5 font-mono text-xs text-zinc-800">{status.last_job.id}</code>
              <AdminBadge tone={status.last_job.state === 'succeeded' ? 'success' : status.last_job.state === 'failed' ? 'danger' : 'neutral'}>
                {enumLabel(status.last_job.state)}
              </AdminBadge>
              {lastResult && lastResult.job.id === status.last_job.id && (
                <span className="text-xs text-zinc-500">({lastResult.duration_ms} ms)</span>
              )}
            </div>
            {status.last_job.finished_at && (
              <p className="text-xs text-zinc-500">
                {__("Finished at: {{time}}", { time: formatMediaDate(status.last_job.finished_at) })}
              </p>
            )}
            {status.last_job.error_message && (
              <p className="text-xs text-rose-700">{status.last_job.error_message_display ?? status.last_job.error_message}</p>
            )}
          </div>
        ) : (
          <p className="text-sm text-zinc-500">{__("No reindex jobs recorded yet.")}</p>
        )}
      </div>
    </section>
  );
};
