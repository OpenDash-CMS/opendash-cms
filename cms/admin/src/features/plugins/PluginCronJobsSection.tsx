import React, { useEffect, useState } from 'react';
import {
  getPluginCronRuns,
  getPluginJobs,
  type PluginCronRunRecord,
  type PluginJobRecord,
} from '../../api/plugins.ts';
import {
  ADMIN_TOOLBAR_SELECT_CLASS,
  AdminAlert,
  AdminBadge,
  AdminEmptyState,
  AdminSubPanel,
  type AdminBadgeTone,
} from '../../components/AdminPrimitives.tsx';
import { enumLabel } from '../../i18n/enumLabels.ts';
import { formatSiteDateTime } from '../../i18n/format.ts';
import { useI18n } from '../../i18n/index.tsx';

export interface PluginCronJobsSectionProps {
  pluginId: string;
  hasCronPermission: boolean;
  reloadTick: number;
}

export function pluginJobStatusTone(status: string): AdminBadgeTone {
  switch (status) {
    case 'succeeded':
      return 'success';
    case 'failed':
      return 'danger';
    case 'running':
      return 'warning';
    default:
      return 'neutral';
  }
}

export const PluginCronJobsSection: React.FC<PluginCronJobsSectionProps> = ({
  pluginId,
  hasCronPermission,
  reloadTick,
}) => {
  const { __ } = useI18n();
  const [cronItems, setCronItems] = useState<PluginCronRunRecord[]>([]);
  const [jobs, setJobs] = useState<PluginJobRecord[]>([]);
  const [jobStatus, setJobStatus] = useState<string>('');
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState('');

  useEffect(() => {
    if (!pluginId) {
      setCronItems([]);
      setJobs([]);
      setError('');
      return;
    }
    const controller = new AbortController();
    setLoading(true);
    setError('');
    const cronPromise = hasCronPermission
      ? getPluginCronRuns(pluginId, controller.signal).then(res => res.items)
      : Promise.resolve<PluginCronRunRecord[]>([]);
    const jobsPromise = getPluginJobs(pluginId, jobStatus || undefined, controller.signal).then(
      res => res.items,
    );
    Promise.all([cronPromise, jobsPromise])
      .then(([nextCron, nextJobs]) => {
        if (controller.signal.aborted) return;
        setCronItems(nextCron);
        setJobs(nextJobs);
      })
      .catch(cause => {
        if (!controller.signal.aborted) {
          setError(cause instanceof Error ? cause.message : __('Could not load plugin jobs and cron status.'));
        }
      })
      .finally(() => {
        if (!controller.signal.aborted) setLoading(false);
      });
    return () => controller.abort();
  }, [pluginId, hasCronPermission, jobStatus, reloadTick, __]);

  return (
    <AdminSubPanel as="section" className="space-y-4" data-testid="plugin-cron-jobs-section">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <h4 className="text-sm font-semibold text-zinc-950">{__('Scheduled cron & background jobs')}</h4>
          <p className="mt-0.5 text-xs text-zinc-600">
            {__('Read-only view of declared cron schedules and queued background jobs.')}
          </p>
        </div>
        <select
          aria-label={__('Filter jobs by status')}
          data-testid="plugin-jobs-status-filter"
          className={ADMIN_TOOLBAR_SELECT_CLASS}
          value={jobStatus}
          onChange={e => setJobStatus(e.target.value)}
        >
          <option value="">{__('All statuses')}</option>
          <option value="pending">{enumLabel('pending')}</option>
          <option value="running">{enumLabel('running')}</option>
          <option value="succeeded">{enumLabel('succeeded')}</option>
          <option value="failed">{enumLabel('failed')}</option>
        </select>
      </div>

      {loading && <p role="status" className="text-xs text-zinc-500">{__('Loading cron and job status…')}</p>}
      {error && <AdminAlert tone="error">{error}</AdminAlert>}

      {hasCronPermission && (
        <div className="space-y-2" data-testid="plugin-cron-table-wrap">
          <h5 className="text-xs font-semibold uppercase tracking-wider text-zinc-600">{__('Scheduled cron')}</h5>
          {cronItems.length === 0 ? (
            <AdminEmptyState className="py-6">{__('No scheduled cron jobs declared for this plugin.')}</AdminEmptyState>
          ) : (
            <div className="overflow-x-auto rounded-lg border border-zinc-200">
              <table className="w-full min-w-[560px] border-collapse text-left text-xs">
                <thead className="border-b border-zinc-200 bg-zinc-50 text-[11px] font-semibold uppercase tracking-wider text-zinc-600">
                  <tr>
                    <th scope="col" className="whitespace-nowrap px-3 py-2">{__('Job ID')}</th>
                    <th scope="col" className="whitespace-nowrap px-3 py-2">{__('Schedule')}</th>
                    <th scope="col" className="whitespace-nowrap px-3 py-2">{__('Status')}</th>
                    <th scope="col" className="whitespace-nowrap px-3 py-2">{__('Last run')}</th>
                    <th scope="col" className="whitespace-nowrap px-3 py-2">{__('Next run')}</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-zinc-200/70">
                  {cronItems.map(item => (
                    <tr key={item.job_id}>
                      <td className="px-3 py-2 font-mono text-zinc-900">
                        <div>{item.job_id}</div>
                        {item.description && <div className="font-sans text-[11px] text-zinc-500">{item.description}</div>}
                        {item.last_error && <div className="font-sans text-[11px] text-rose-700">{item.last_error}</div>}
                      </td>
                      <td className="whitespace-nowrap px-3 py-2 font-mono text-zinc-700">{item.schedule}</td>
                      <td className="whitespace-nowrap px-3 py-2">
                        <AdminBadge tone={pluginJobStatusTone(item.last_status)}>{enumLabel(item.last_status)}</AdminBadge>
                      </td>
                      <td className="whitespace-nowrap px-3 py-2 text-zinc-600">
                        {item.last_run_at ? formatSiteDateTime(item.last_run_at) : '—'}
                      </td>
                      <td className="whitespace-nowrap px-3 py-2 text-zinc-600">
                        {item.next_run_at ? formatSiteDateTime(item.next_run_at) : '—'}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </div>
      )}

      <div className="space-y-2" data-testid="plugin-jobs-table-wrap">
        <h5 className="text-xs font-semibold uppercase tracking-wider text-zinc-600">{__('Background jobs')}</h5>
        {jobs.length === 0 ? (
          <AdminEmptyState className="py-6">{__('No background jobs recorded for this plugin.')}</AdminEmptyState>
        ) : (
          <div className="overflow-x-auto rounded-lg border border-zinc-200">
            <table className="w-full min-w-[560px] border-collapse text-left text-xs">
              <thead className="border-b border-zinc-200 bg-zinc-50 text-[11px] font-semibold uppercase tracking-wider text-zinc-600">
                <tr>
                  <th scope="col" className="whitespace-nowrap px-3 py-2">{__('Job')}</th>
                  <th scope="col" className="whitespace-nowrap px-3 py-2">{__('Status')}</th>
                  <th scope="col" className="whitespace-nowrap px-3 py-2">{__('Attempts')}</th>
                  <th scope="col" className="whitespace-nowrap px-3 py-2">{__('Available')}</th>
                  <th scope="col" className="whitespace-nowrap px-3 py-2">{__('Error')}</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-zinc-200/70">
                {jobs.map(job => (
                  <tr key={job.id}>
                    <td className="px-3 py-2 font-mono text-zinc-900">{job.job_name}</td>
                    <td className="whitespace-nowrap px-3 py-2">
                      <AdminBadge tone={pluginJobStatusTone(job.status)}>{enumLabel(job.status)}</AdminBadge>
                    </td>
                    <td className="whitespace-nowrap px-3 py-2 tabular-nums text-zinc-700">
                      {job.attempts} / {job.max_attempts}
                    </td>
                    <td className="whitespace-nowrap px-3 py-2 text-zinc-600">{formatSiteDateTime(job.available_at)}</td>
                    <td className="max-w-xs break-words px-3 py-2 text-rose-700">{job.last_error || '—'}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </div>
    </AdminSubPanel>
  );
};
