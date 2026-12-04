import type { OperationJob } from '../../api/operations.ts';
import { useI18n } from '../../i18n/index.tsx';
import { AdminAlert, AdminBadge } from '../../components/AdminPrimitives.tsx';
import { formatMediaDate } from '../media/library/format.ts';

export function RestoreJobResult({ job }: { job: OperationJob }) {
  const { __ } = useI18n();
  const labels: Record<OperationJob['state'], string> = {
    queued: __("Queued"), running: __("Restoring backup…"), succeeded: __("Restore completed"), failed: __("Restore failed."),
    cancelled: __("Cancelled"), interrupted: __("Interrupted"),
  };
  let summary: { target_root?: unknown; file_count?: unknown; schema_version?: unknown } | null = null;
  try { summary = job.summary_json ? JSON.parse(job.summary_json) : null; } catch { /* Older receipts may not contain a summary. */ }
  return <div className="space-y-2 rounded-xl border border-zinc-200 bg-zinc-50 p-4 text-sm" data-testid="restore-job-result" aria-live="polite">
    <AdminBadge tone={job.state === 'succeeded' ? 'success' : job.state === 'failed' ? 'danger' : 'neutral'}>{labels[job.state]}</AdminBadge>
    <p className="break-all text-xs text-zinc-500">{__("Job: {{id}}", { id: job.id })}</p>
    {(job.state === 'queued' || job.state === 'running') && <p role="status">{__("The server is decrypting and rebuilding the site. Keep the backup until the restore finishes.")}</p>}
    {job.state === 'succeeded' && <>
      {summary && typeof summary.target_root === 'string' && <p className="break-all">{__("Restored site directory: {{path}}", { path: summary.target_root })}</p>}
      {summary && typeof summary.file_count === 'number' && <p>{__("Restored files: {{count}}", { count: summary.file_count })}</p>}
      <AdminAlert tone="warning">{__("Start OpenDash using the restored site directory, then sign in there and unlock safe mode. The current site has not been replaced.")}</AdminAlert>
    </>}
    {job.finished_at && <p className="text-xs text-zinc-500">{__("Finished at: {{time}}", { time: formatMediaDate(job.finished_at) })}</p>}
    {job.error_message && <AdminAlert tone="error">{job.error_message_display ?? job.error_message}</AdminAlert>}
  </div>;
}
