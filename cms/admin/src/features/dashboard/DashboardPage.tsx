import React, { useEffect, useState } from 'react';
import { ApiClientError } from '../../api/client.ts';
import { getDashboard, type DashboardCounts } from '../../api/dashboard.ts';
import { AdminAlert, AdminButton, AdminPageHeader } from '../../components/AdminPrimitives.tsx';
import { formatNumber } from '../../i18n/format.ts';
import { useI18n } from '../../i18n/index.tsx';
import { metadataLabel } from '../../i18n/metadata.ts';
import { useShellCptTypes } from '../../shell/AdminShellContext.tsx';
import { DashboardUpdateBanner } from '../updates/UpdatesNoticeBanners.tsx';
import { DashboardQuickDraftCard } from './DashboardQuickDraftCard.tsx';
import { DashboardRecentEntriesCard } from './DashboardRecentEntriesCard.tsx';
import { DashboardWidgets } from './DashboardWidgets.tsx';
import { DashboardWidgetsSection } from './DashboardWidgetsSection.tsx';

interface DashboardPageProps {
  csrfToken?: string | null;
  onApiError: (error: unknown, fallback: string) => void;
  isAdmin?: boolean;
}

export const DashboardPage: React.FC<DashboardPageProps> = ({ csrfToken, onApiError, isAdmin = false }) => {
  const { __, _x } = useI18n();
  const { cptTypes } = useShellCptTypes();
  const metrics = [
    { kind: 'post', status: 'published', label: __('Published posts') },
    { kind: 'post', status: 'draft', label: __('Draft posts') },
    { kind: 'page', status: 'published', label: __('Published pages') },
    { kind: 'page', status: 'draft', label: __('Draft pages') },
  ] as const;
  const [counts, setCounts] = useState<DashboardCounts | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState('');
  const [retryVersion, setRetryVersion] = useState(0);

  useEffect(() => {
    const controller = new AbortController();
    setLoading(true);
    setError('');
    void getDashboard(controller.signal)
      .then((data) => {
        if (!controller.signal.aborted) setCounts(data);
      })
      .catch((cause) => {
        if (controller.signal.aborted) return;
        setError(cause instanceof Error ? cause.message : __('Could not load statistics.'));
        if (cause instanceof ApiClientError && cause.status === 401) {
          onApiError(cause, __('The session is invalid.'));
        }
      })
      .finally(() => {
        if (!controller.signal.aborted) setLoading(false);
      });
    return () => controller.abort();
  }, [retryVersion, onApiError]);

  const refreshAll = () => setRetryVersion((value) => value + 1);

  return (
    <section className="space-y-5" aria-labelledby="dashboard-stats-heading">
      <DashboardUpdateBanner isAdmin={isAdmin} />
      <AdminPageHeader
        eyebrow={__('Overview')}
        title={_x('Dashboard', 'shell.dashboard')}
        description={__('Overview of site content, recent edits, and site activity.')}
        actions={
          <AdminButton variant="secondary" size="sm" loading={loading} onClick={refreshAll} disabled={loading}>
            {loading ? __('Loading...') : __('Refresh statistics')}
          </AdminButton>
        }
      />

      {error && (
        <AdminAlert tone="error" className="space-y-2.5">
          <p>{__('Could not load statistics:')}{' '}{error}</p>
          <AdminButton variant="secondary" size="sm" onClick={refreshAll}>
            {_x('Retry', 'feature.dashboard')}
          </AdminButton>
        </AdminAlert>
      )}

      <div id="dashboard-stats-heading" className="grid min-w-0 grid-cols-1 gap-3 sm:grid-cols-2 xl:grid-cols-4" aria-busy={loading}>
        {metrics.map((metric) => (
          <a
            href={`#/${metric.kind === 'post' ? 'posts' : 'pages'}?status=${metric.status}`}
            key={metric.kind + '-' + metric.status}
            className="min-w-0 rounded-xl border border-zinc-200 bg-white p-4 transition-colors hover:border-zinc-300 hover:bg-zinc-50/60 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent"
            data-dashboard-metric={metric.kind + '-' + metric.status}
          >
            <p className="text-xs font-medium text-zinc-500">{metadataLabel(metric, 'label', metric.label)}</p>
            <p className="mt-2 text-2xl font-semibold tracking-tight tabular-nums text-zinc-950">
              {!counts && loading ? (
                <span role="status" className="text-sm font-medium text-zinc-400">{__('Loading…')}</span>
              ) : counts ? (
                formatNumber(counts[metric.kind][metric.status])
              ) : (
                <span aria-label={__('No data available')}>—</span>
              )}
            </p>
          </a>
        ))}
      </div>

      {isAdmin && counts && (counts.recent_contact_count != null || counts.recent_404_count != null) && (
        <div className="grid min-w-0 grid-cols-1 gap-3 sm:grid-cols-2" aria-busy={loading}>
          {counts.recent_contact_count != null && (
            <a
              href="#/contact/inbox"
              data-testid="dashboard-kpi-unread-contact"
              className="flex items-center justify-between gap-3 rounded-xl border border-zinc-200 bg-white px-4 py-3 text-sm transition-colors hover:border-zinc-300 hover:bg-zinc-50/60 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent"
            >
              <span className="font-medium text-zinc-700">{__('Unread contact messages')}</span>
              <span className="text-lg font-semibold tabular-nums text-zinc-950">{formatNumber(counts.recent_contact_count)}</span>
            </a>
          )}
          {counts.recent_404_count != null && (
            <a
              href="#/redirects/404-log"
              data-testid="dashboard-kpi-recent-404"
              className="flex items-center justify-between gap-3 rounded-xl border border-zinc-200 bg-white px-4 py-3 text-sm transition-colors hover:border-zinc-300 hover:bg-zinc-50/60 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent"
            >
              <span className="font-medium text-zinc-700">{__('404 pages (7 days)')}</span>
              <span className="text-lg font-semibold tabular-nums text-zinc-950">{formatNumber(counts.recent_404_count)}</span>
            </a>
          )}
        </div>
      )}

      {counts && (
        <>
          <div className="grid min-w-0 grid-cols-1 gap-4 lg:grid-cols-2" aria-busy={loading}>
            <DashboardQuickDraftCard
              csrfToken={csrfToken}
              cptTypes={cptTypes}
              onCreated={refreshAll}
              onApiError={onApiError}
            />
            <DashboardRecentEntriesCard entries={counts.recent_entries ?? []} cptTypes={cptTypes} />
          </div>
          <DashboardWidgets
            counts={counts}
            isAdmin={isAdmin}
            retryVersion={retryVersion}
            cptTypes={cptTypes}
            busy={loading}
            onApiError={onApiError}
          />
        </>
      )}
      <DashboardWidgetsSection retryVersion={retryVersion} csrfToken={csrfToken} />
    </section>
  );
};
