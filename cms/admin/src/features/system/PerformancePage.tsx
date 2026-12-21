import { useEffect, useRef, useState } from 'react';
import { useI18n } from '../../i18n/index.tsx';
import { ApiClientError } from '../../api/client.ts';
import {
  getPerformance,
  savePerformance,
  type PerformanceSettings,
  type CacheRuntime,
  type Limits,
} from '../../api/performance.ts';
import {
  clearSystemCache,
  getSystemDiagnostics,
  type FullPageCacheStats,
  type PageCacheBypass,
} from '../../api/operations.ts';
import {
  AdminAlert,
  AdminBadge,
  AdminButton,
  AdminPageHeader,
  ADMIN_CONTROL_CLASS,
} from '../../components/AdminPrimitives.tsx';

type Draft = { ttl_seconds: string; max_mib: string; revision: number };
const drafts = new Map<string, Draft>();
export function clearPerformanceDrafts() {
  drafts.clear();
}
export function CacheBadge({ state }: { state?: CacheRuntime['state'] }) {
  const { __ } = useI18n();
  const labels = {
    active: __('Active'),
    disabled: __('Disabled'),
    inactive: __('Inactive'),
    limited: __('Limited'),
    warming_up: __('Warming up'),
  };
  return (
    <AdminBadge
      tone={state === 'active' ? 'success' : state === 'inactive' || state === 'limited' ? 'warning' : 'neutral'}
    >
      {(state && labels[state]) || __('Unknown')}
    </AdminBadge>
  );
}
function Reasons({ data }: { data: PerformanceSettings }) {
  const { __ } = useI18n();
  const labels: Record<string, string> = {
    safe_mode: __('Safe Mode is active.'),
    maintenance: __('Maintenance is in progress.'),
    recovery: __('Recovery is in progress.'),
    pending_commit: __('A change is being saved.'),
    config_unavailable: __('Cache settings are unavailable.'),
    poisoned: __('Restart the server to recover the cache.'),
    dev: __('Development mode bypasses the cache.'),
    origin_missing: __('Configure the public site URL.'),
    origin_mismatch: __('Check the public URL and the trusted origin.'),
    commerce: __('Commerce requires dynamic pages.'),
    extension: __('An enabled plugin requires dynamic pages.'),
    unsupported_theme: __('This version supports the original OpenDash Starter theme only.'),
    check_failed: __('Could not verify cache eligibility.'),
    content: __('Dynamic content cannot be shared.'),
    capacity: __('Some requests exceeded cache limits.'),
  };
  const reasons = Array.from(new Set([...data.blocked_by, ...data.runtime.reasons]));
  return reasons.length ? (
    <AdminAlert tone="warning">
      {reasons.map((k) => labels[k] ?? __('Unknown')).join(' ')}{' '}
      {reasons.some((k) => k.startsWith('origin')) && <a href="#/settings/general">{__('General')}</a>}{' '}
      {reasons.includes('unsupported_theme') && <a href="#/themes">{__('Themes')}</a>}
    </AdminAlert>
  ) : null;
}
export function PerformancePage({
  scope,
  csrf,
  dirty,
  onError,
}: {
  scope: string;
  csrf: string | null;
  dirty: (d: boolean) => void;
  onError: (e: unknown, msg: string) => void;
}) {
  const { __ } = useI18n();
  const [data, setData] = useState<PerformanceSettings>();
  const [legacy, setLegacy] = useState<FullPageCacheStats>();
  const [draft, setDraft] = useState<Draft | undefined>(() => drafts.get(scope));
  const [busy, setBusy] = useState(true);
  const [notice, setNotice] = useState('');
  const [error, setError] = useState('');
  const active = useRef<AbortController | null>(null);
  const last = useRef(onError);
  last.current = onError;
  const conflict = !!draft && draft.revision !== data?.revision;
  function updateDraft(d?: Draft) {
    setDraft(d);
    dirty(!!d);
    if (d) drafts.set(scope, d);
    else drafts.delete(scope);
  }
  useEffect(() => {
    dirty(!!draft);
    if (!draft) return;
    const guard = (e: BeforeUnloadEvent) => {
      e.preventDefault();
      e.returnValue = true;
    };
    window.addEventListener('beforeunload', guard);
    return () => window.removeEventListener('beforeunload', guard);
  }, [draft, dirty]);
  async function run(action?: Limits | { enabled: boolean } | 'clear') {
    if (active.current) return;
    const c = new AbortController();
    active.current = c;
    setBusy(true);
    setError('');
    setNotice('');
    try {
      if (action === 'clear') await clearSystemCache(csrf!);
      const next =
        action && action !== 'clear'
          ? await savePerformance(action, data!.revision, csrf!)
          : await getPerformance(c.signal);
      if (c.signal.aborted) return;
      setData(next);
      setLegacy(undefined);
      if (action && action !== 'clear') {
        updateDraft();
        setNotice(__('Settings saved.'));
      }
      if (action === 'clear') setNotice(__('Caches cleared. Activity counters were retained.'));
    } catch (e) {
      if (c.signal.aborted) return;
      if (e instanceof ApiClientError && e.status === 401) last.current(e, __('Your session has expired.'));
      else if (e instanceof ApiClientError && e.status === 412) {
        setError(__('Settings changed in another session. Review the current limits before saving again.'));
        try {
          const current = await getPerformance(c.signal);
          if (!c.signal.aborted) setData(current);
        } catch {
          if (!c.signal.aborted) setData(undefined);
        }
      } else if (e instanceof ApiClientError && e.status === 404 && !action) {
        setData(undefined);
        setError(__('Upgrade the server to manage cache settings.'));
        try {
          const diag = await getSystemDiagnostics(c.signal);
          if (!c.signal.aborted) setLegacy(diag.full_page_cache);
        } catch {
          /* Read-only compatibility. */
        }
      } else {
        if (!action || (e instanceof ApiClientError && e.status === 503)) setData(undefined);
        setError(
          e instanceof ApiClientError && e.status === 503
            ? __('Cache settings are unavailable.')
            : __('Could not complete the cache request.'),
        );
      }
    } finally {
      if (!c.signal.aborted) {
        active.current = null;
        setBusy(false);
      }
    }
  }
  useEffect(() => {
    void run();
    return () => {
      active.current?.abort();
      active.current = null;
    };
  }, []);
  const locked = busy || !csrf || !data?.can_edit;
  const stats = data?.stats ?? legacy;
  const values = draft ?? {
    ttl_seconds: String(data?.settings.ttl_seconds),
    max_mib: String(data?.settings.max_mib),
    revision: data?.revision ?? 0,
  };
  const field = (name: keyof Limits, label: string, max: number, unit: string) => (
    <label className="flex flex-wrap items-center justify-between gap-3 border-t border-zinc-100 py-3">
      <span>{label}</span>
      <span className="flex items-center gap-2">
        <input
          className={ADMIN_CONTROL_CLASS + ' w-24'}
          name={name}
          type="number"
          min={1}
          max={max}
          step={1}
          required
          disabled={locked}
          value={values[name]}
          onChange={(e) => {
            const next = { ...values, [name]: e.target.value };
            updateDraft(
              !conflict &&
                next.ttl_seconds === String(data?.settings.ttl_seconds) &&
                next.max_mib === String(data?.settings.max_mib)
                ? undefined
                : next,
            );
          }}
        />
        <span className="w-16 text-xs text-zinc-500">{unit}</span>
      </span>
    </label>
  );
  return (
    <section className="space-y-5 text-sm" data-testid="performance">
      <AdminPageHeader
        title={__('Performance')}
        actions={
          <AdminButton variant="secondary" disabled={busy} onClick={() => void run()}>
            {__('Refresh')}
          </AdminButton>
        }
      />
      <div aria-live="polite">
        {notice && <AdminAlert tone="success">{notice}</AdminAlert>}
        {error && <AdminAlert tone="error">{error}</AdminAlert>}
        {busy && !data && __('Loading…')}
      </div>
      {data && (
        <>
          <div className="flex items-center justify-between gap-4">
            <div>
              <h2 className="m-0 flex flex-wrap items-center gap-2 text-base font-semibold">
                {__('Full Page Cache')} <CacheBadge state={data.runtime.state} />
              </h2>
              <p className="mt-1 text-zinc-600">{__('Reuse public HTML for eligible anonymous requests.')}</p>
              {data.enabled_source === 'environment' && <small>{__('Enabled by the server environment.')}</small>}
            </div>
            <AdminButton
              role="switch"
              aria-label={__('Full Page Cache')}
              aria-checked={data.settings.enabled}
              variant={data.settings.enabled ? 'primary' : 'secondary'}
              disabled={locked || !!draft}
              onClick={() => void run({ enabled: !data.settings.enabled })}
            >
              {data.settings.enabled ? __('On') : __('Off')}
            </AdminButton>
          </div>
          <Reasons data={data} />
        </>
      )}
      {stats && <CacheMetrics stats={stats} limit={data?.settings.max_mib} />}
      {data && (
        <form
          className="space-y-3 border-t border-zinc-200 pt-5"
          onSubmit={(e) => {
            e.preventDefault();
            if (!locked && draft && !conflict)
              void run({ ttl_seconds: Number(draft.ttl_seconds), max_mib: Number(draft.max_mib) });
          }}
        >
          <h2 className="text-base font-semibold">{__('Cache settings')}</h2>
          {field('ttl_seconds', __('Lifetime'), 60, __('seconds'))}
          {field('max_mib', __('Memory limit'), 32, __('MiB'))}
          {conflict && (
            <AdminAlert tone="warning">
              {__('Current settings: {{seconds}} seconds, {{memory}} MiB.', {
                seconds: data.settings.ttl_seconds,
                memory: data.settings.max_mib,
              })}
            </AdminAlert>
          )}
          <div className="flex flex-wrap gap-2">
            <AdminButton type="submit" disabled={locked || !draft || conflict}>
              {__('Save settings')}
            </AdminButton>
            <AdminButton
              type="button"
              variant="secondary"
              disabled={busy || !draft}
              onClick={() => {
                updateDraft();
                setError('');
              }}
            >
              {__('Discard')}
            </AdminButton>
            {conflict && (
              <AdminButton
                type="button"
                variant="secondary"
                disabled={locked}
                onClick={() => {
                  updateDraft({ ...values, revision: data.revision });
                  setError('');
                }}
              >
                {__('Keep my changes')}
              </AdminButton>
            )}
          </div>
        </form>
      )}
      {stats && <CacheActivity stats={stats} />}
      {data && (
        <div className="flex flex-wrap items-center justify-between gap-3 border-t border-zinc-200 pt-4">
          <p className="max-w-lg text-zinc-600">
            {__('Clear cached HTML, templates, compositions and rendered content for this site.')}
          </p>
          <AdminButton
            variant="secondary"
            data-testid="system-cache-clear"
            disabled={busy || !csrf || !data.can_clear}
            onClick={() => void run('clear')}
          >
            {__('Clear caches')}
          </AdminButton>
        </div>
      )}
    </section>
  );
}
function CacheMetrics({ stats: s, limit }: { stats: FullPageCacheStats; limit?: number }) {
  const { __ } = useI18n();
  const n = s.hits + s.misses,
    mib = s.payload_bytes / 1048576;
  return (
    <dl className="grid gap-4 border-t border-zinc-200 pt-4 sm:grid-cols-3" data-testid="full-page-cache">
      {[
        {
          title: __('Eligible hit rate'),
          value: n ? ((100 * s.hits) / n).toFixed(1) + '%' : '—',
          ratio: n ? s.hits / n : 0,
        },
        { title: __('Cached pages'), value: s.entries, ratio: s.entries / 256 },
        {
          title: __('HTML in memory'),
          value: mib.toFixed(2) + ' / ' + (limit ?? '—') + ' MiB',
          ratio: limit ? mib / limit : 0,
        },
      ].map((m) => (
        <div key={m.title}>
          <dt className="text-zinc-600">{m.title}</dt>
          <dd className="mx-0 my-1 text-xl font-semibold tabular-nums">{m.value}</dd>
          <progress aria-label={m.title} className="h-1 w-full" max={1} value={m.ratio} />
        </div>
      ))}
    </dl>
  );
}

function CacheActivity({ stats }: { stats: FullPageCacheStats }) {
  const { __ } = useI18n();
  const eligible = stats.hits + stats.misses;
  const rate = (total: number) => (total ? ((100 * stats.hits) / total).toFixed(1) + '%' : '—');
  const reasons: Record<PageCacheBypass, string> = {
    disabled: __('Cache disabled'),
    mode: __('Site mode'),
    request: __('Request headers or query'),
    origin: __('Origin mismatch'),
    route: __('Excluded route'),
    commerce: __('Commerce enabled'),
    extension: __('Theme or plugin'),
    dynamic: __('Dynamic or changed content'),
    error: __('Cache error'),
    capacity: __('Cache limits'),
    timeout: __('Wait timed out'),
  };
  const metrics = [
    [__('Hits across all requests'), rate(eligible + stats.bypasses)],
    [__('Cache hits'), stats.hits],
    [__('Cache misses'), stats.misses],
    [__('Bypassed requests'), stats.bypasses],
    [__('Evicted pages'), stats.evictions],
  ] as const;
  return (
    <section className="space-y-3 border-t border-zinc-200 pt-4">
      <h2 className="text-base font-semibold">{__('Cache activity')}</h2>
      <dl className="grid grid-cols-2 gap-3 sm:grid-cols-4">
        {metrics.map(([label, value]) => (
          <div key={label}>
            <dt className="text-xs text-zinc-600">{label}</dt>
            <dd className="m-0 font-semibold tabular-nums text-zinc-900">{value}</dd>
          </div>
        ))}
      </dl>
      <p className="text-xs text-zinc-600">
        {__('Counters reset when the server restarts. Clearing pages keeps the counters.')}
      </p>
      {stats.bypasses > 0 && (
        <details className="text-xs text-zinc-700">
          <summary className="cursor-pointer font-medium">{__('Why requests skipped the cache')}</summary>
          <dl className="mt-2 space-y-1">
            {(Object.keys(reasons) as PageCacheBypass[])
              .filter((key) => stats.bypass_by_reason[key] > 0)
              .map((key) => (
                <div className="flex justify-between gap-3" key={key}>
                  <dt>{reasons[key]}</dt>
                  <dd className="m-0 tabular-nums">{stats.bypass_by_reason[key]}</dd>
                </div>
              ))}
          </dl>
        </details>
      )}
    </section>
  );
}
