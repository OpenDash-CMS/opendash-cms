import type { CacheRuntime } from '../../api/performance.ts';
import { cacheReasons } from './cacheReasons.ts';
import type { FullPageCacheStats, PageCacheBypass } from '../../api/operations.ts';
import { useI18n } from '../../i18n/index.tsx';

export function CacheMetrics({ stats: s, limit, runtime }: { runtime?: CacheRuntime; stats: FullPageCacheStats; limit?: number }) {
  const { __ } = useI18n();
  const hits = runtime?.eligible_hits ?? s.hits, n = hits + (runtime?.eligible_misses ?? s.misses),
    mib = s.payload_bytes / 1048576;
  return (
    <dl className="grid gap-4 border-t border-zinc-200 pt-4 sm:grid-cols-3" data-testid="full-page-cache">
      {[
        {
          title: __('Eligible hit rate'),
          value: n ? ((100 * hits) / n).toFixed(1) + '%' : '—',
          ratio: n ? hits / n : 0,
        },
        { title: __('Cached pages'), value: s.entries + ' / 256', ratio: s.entries / 256 },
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

export function CacheActivity({ stats }: { stats: FullPageCacheStats }) {
  const { __ } = useI18n();
  const eligible = stats.hits + stats.misses;
  const rate = (total: number) => (total ? ((100 * stats.hits) / total).toFixed(1) + '%' : '—');
  const total = eligible + stats.bypasses;
  const reasons = cacheReasons(__);
  const metrics = [
    [__('Hits across all requests'), rate(eligible + stats.bypasses)],
    [__('Cache hits'), stats.hits],
    [__('Cache misses'), stats.misses],
    [__('Bypassed requests'), stats.bypasses],
    [__('Evicted pages'), stats.evictions],
  ] as const;
  return (
    <section className="space-y-3 rounded-lg border border-zinc-200 p-4">
      <h2 className="text-base font-semibold">{__('Cache activity')}</h2>
      <div aria-hidden="true" className="flex h-2 overflow-hidden rounded-full bg-zinc-100">
        <span className="bg-emerald-600" style={{ flexGrow: stats.hits }} />
        <span className="bg-amber-500" style={{ flexGrow: stats.misses }} />
        <span className="bg-zinc-400" style={{ flexGrow: total - eligible }} />
      </div>
      <dl className="space-y-2">
        {metrics.map(([label, value]) => (
          <div key={label} className="flex justify-between gap-3">
            <dt className="text-xs text-zinc-600">{label}</dt>
            <dd className="m-0 font-semibold tabular-nums text-zinc-900">{value}</dd>
          </div>
        ))}
      </dl>
      <p className="text-xs text-zinc-600">
        {__('Counters reset when the server restarts. Clearing pages keeps the counters.')}
      </p>
      {stats.bypasses > 0 && (
        <details open className="text-xs text-zinc-700">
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
