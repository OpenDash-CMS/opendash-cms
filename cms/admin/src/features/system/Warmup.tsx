import type { PageCacheBypass } from '../../api/operations.ts';
import { cacheReasons, detailLabel } from './cacheReasons.ts';
import { useEffect, useRef, useState } from 'react';
import { AdminButton } from '../../components/AdminPrimitives.tsx';
import { ApiClientError, requestJson } from '../../api/client.ts';
import { useI18n } from '../../i18n/index.tsx';

type Job = {
  id?: number;
  state: 'idle' | 'queued' | 'running' | 'done';
  total: number;
  done: number;
  results?: {
    target: string;
    outcome: 'cached' | 'created' | 'skipped' | 'failed';
    reason?: PageCacheBypass; detail?: string;
  }[];
};

export function Warmup({
  csrf,
  enabled,
  refresh,
}: {
  csrf?: string | null;
  enabled: boolean;
  refresh: object;
}) {
  const { __ } = useI18n();
  const [job, setJob] = useState<Job>();
  const [error, setError] = useState('');
  const [pending, setPending] = useState(false);
  const active = useRef<AbortController>();
  const timer = useRef<number>();
  const watching = useRef<number>();
  const started = useRef(0);
  const running = job?.state === 'queued' || job?.state === 'running';
  const reasons = cacheReasons(__);
  const names = {
    cached: __('Already cached'),
    created: __('Cached'),
    skipped: __('Skipped'),
    failed: __('Failed'),
  };
  async function watch(start = false) {
    window.clearTimeout(timer.current);
    active.current?.abort();
    const c = (active.current = new AbortController());
    setPending(true);
    setError('');
    try {
      const result = await requestJson<Job>('/api/admin/settings/performance/warm', {
        signal: c.signal,
        defaultErrorMessage: __('Warmup unavailable.'),
        ...(start && csrf
          ? { method: 'POST' as const, csrfToken: csrf, body: '{}', contentType: 'application/json' }
          : {}),
      });
      if (c.signal.aborted) return;
      if (start || !started.current) started.current = Date.now();
      if (start) watching.current = result.id;
      if (watching.current !== undefined && result.id !== watching.current) {
        setError(__('A newer job replaced this warmup.'));
        watching.current = undefined;
      }
      setJob(result);
      if (result.state === 'running' || result.state === 'queued') {
        if (Date.now() - started.current < 30000) timer.current = window.setTimeout(() => void watch(), 1000);
        else setError(__('Refresh to check progress.'));
      } else {
        watching.current = undefined;
        started.current = 0;
      }
    } catch (e) {
      if (!c.signal.aborted)
        setError(
          e instanceof ApiClientError && e.status === 429
            ? __('Wait ten seconds before trying again.')
            : __('Warmup unavailable.'),
        );
    } finally {
      if (!c.signal.aborted) setPending(false);
    }
  }
  useEffect(() => {
    void watch();
    return () => {
      window.clearTimeout(timer.current);
      active.current?.abort();
    };
  }, [refresh]);
  return (
    <section className="space-y-2 rounded-md bg-zinc-50 p-3 text-sm">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h3 className="font-medium">{__('Warm now')}</h3>
          <p className="text-xs text-zinc-600">{enabled ? __('Prepare the homepage using saved settings.') : __('Warmup requires an enabled, eligible site.')}</p>
        </div>
        <AdminButton
          type="button"
          variant="secondary"
          disabled={!enabled || pending || running}
          onClick={() => void watch(true)}
        >
          {__('Warm now')}
        </AdminButton>
      </div>
      <div role="status">
        {running && job && __('Preparing pages…') + ' ' + job.done + '/' + job.total}
        {job?.state === 'idle' && __('No recent warmup')}
        {job?.results?.map((r) => (
          <p key={r.target}>
            {r.target === 'home' ? __('Homepage') : __('Updated page')} · {names[r.outcome]}{' '}
            {detailLabel(__, r.detail) || (r.reason && reasons[r.reason])}
          </p>
        ))}
        {error && (
          <div>
            {error}{' '}
            <AdminButton
              type="button"
              variant="ghost"
              onClick={() => {
                started.current = 0;
                void watch();
              }}
            >
              {__('Refresh')}
            </AdminButton>
          </div>
        )}
      </div>
    </section>
  );
}
