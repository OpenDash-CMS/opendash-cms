import { useEffect, useState } from 'react';
import { useI18n } from '../../i18n/index.tsx';
import { getHealth, type HealthResponse } from '../../api/client.ts';
import {
  clearSystemCache,
  getSystemDiagnostics, getRecoveryStatus, type RecoveryStatus,
  type SystemDiagnostics, type FullPageCacheStats, type PageCacheBypass,
} from '../../api/operations.ts';
import { AdminAlert, AdminBadge, AdminButton } from '../../components/AdminPrimitives.tsx';

interface SystemStatusProps {
  csrfToken?: string | null;
}

export function SystemStatus({ csrfToken = null }: SystemStatusProps) {
  const { __ } = useI18n();
  const [health, setHealth] = useState<HealthResponse | null>(null);
  const [diagnostics, setDiagnostics] = useState<SystemDiagnostics | null>(null);
  const [recovery, setRecovery] = useState<RecoveryStatus | null>(null);
  const [revision, setRevision] = useState(0);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [cacheNotice, setCacheNotice] = useState<string | null>(null);
  const [clearing, setClearing] = useState(false);

  useEffect(() => {
    const controller = new AbortController();
    setLoading(true);
    setError(null);
    Promise.all([
      getHealth(controller.signal),
      getSystemDiagnostics(controller.signal),
      getRecoveryStatus(controller.signal),
    ])
      .then(([result, diag, recoveryStatus]) => {
        if (controller.signal.aborted) return;
        setRecovery(recoveryStatus);
        setHealth(result);
        setDiagnostics(diag);
        setError(null);
      })
      .catch((reason: unknown) => {
        if (!controller.signal.aborted) {
          setError(reason instanceof Error ? reason.message : String(reason));
        }
      }).finally(() => { if (!controller.signal.aborted) setLoading(false); });
    return () => controller.abort();
  }, [revision]);

  const handleClearCache = async () => {
    if (!csrfToken || clearing) return;
    setClearing(true);
    setCacheNotice(null);
    try {
      const res = await clearSystemCache(csrfToken);
      setDiagnostics(prev => (prev ? { ...prev, cache_epoch: res.cache_epoch, full_page_cache: res.full_page_cache } : prev));
      setCacheNotice(__("Cleared caches (epoch {{epoch}}).", { epoch: res.cache_epoch }));
    } catch (reason: unknown) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setClearing(false);
    }
  };

  return (
    <section className="min-w-0 space-y-5" aria-labelledby="system-status-heading">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 id="system-status-heading" className="m-0 text-2xl font-bold leading-tight tracking-tight text-zinc-950">
            {__("System status")}
          </h2>
        </div>
        <AdminButton
          variant="secondary"
          size="sm"
          loading={loading}
          onClick={() => setRevision(value => value + 1)}
          data-testid="system-status-retry"
        >
          {__("Refresh")}
        </AdminButton>
      </div>
      {error && <AdminAlert tone="error">{__("Unable to connect: {{error}}", { error })}</AdminAlert>}
      {(recovery || health) ? (
        <div className="space-y-2.5 border-t border-zinc-200 pt-4 text-sm">
          {recovery && (
            <div className="flex flex-wrap items-center gap-2.5" data-testid="system-app-version">
              <span className="font-medium text-zinc-900">
                {__("Application version: {{version}}", { version: recovery.app_version })}
              </span>
              <AdminBadge tone={recovery.safe_mode ? 'warning' : 'success'}>
                {recovery.safe_mode ? __("Safe mode") : __("Normal operation")}
              </AdminBadge>
            </div>
          )}
          {health ? (
            <div className="flex flex-wrap items-center gap-2.5">
              <AdminBadge tone="success">{__("Operational")}</AdminBadge>
              <span className="text-zinc-700">
                {__("HTTP: {{status}} / SQLite: {{database}}", { status: health.status, database: health.database })}
              </span>
            </div>
          ) : loading ? (
            <p role="status" className="text-sm text-zinc-500">{__("Checking /api/health…")}</p>
          ) : null}
        </div>
      ) : loading ? (
        <p role="status" className="text-sm text-zinc-500">{__("Checking /api/health…")}</p>
      ) : null}

      {diagnostics && (
        <div className="min-w-0 space-y-3 border-t border-zinc-200 pt-4 text-sm" data-testid="system-diagnostics">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex flex-wrap items-center gap-2">
              <AdminBadge tone={diagnostics.dev_mode ? 'warning' : 'neutral'}>
                {diagnostics.dev_mode ? __("Dev mode") : __("Production mode")}
              </AdminBadge>
              {diagnostics.safe_mode && <AdminBadge tone="danger">{__("Safe mode")}</AdminBadge>}
              <span className="font-mono text-xs text-zinc-500">
                {__("Cache epoch: {{epoch}}", { epoch: diagnostics.cache_epoch })}
              </span>
            </div>
            <AdminButton
              variant="secondary"
              size="sm"
              loading={clearing}
              disabled={!csrfToken}
              onClick={() => void handleClearCache()}
              data-testid="system-cache-clear"
            >
              {clearing ? __("Clearing…") : __("Clear caches")}
            </AdminButton>
          </div>
          {diagnostics.full_page_cache && <PageCacheStatus stats={diagnostics.full_page_cache} />}
          {cacheNotice && <AdminAlert tone="success">{cacheNotice}</AdminAlert>}
          <div className="grid gap-3 text-xs text-zinc-700 sm:grid-cols-2">
            <div className="min-w-0 break-words">
              <strong>{__("Dev theme:")}</strong>{' '}
              <span className="break-all font-mono">{diagnostics.dev_theme ?? __("None")}</span>
            </div>
            <div className="min-w-0 break-words">
              <strong>{__("Dev plugins:")}</strong>{' '}
              <span className="break-all font-mono">
                {diagnostics.dev_plugins.length > 0 ? diagnostics.dev_plugins.join(', ') : __("None")}
              </span>
            </div>
            <div className="min-w-0 break-words">
              <strong>{__("Active theme assets:")}</strong>{' '}
              <span>
                {__("{{styles}} style(s), {{scripts}} script(s), Tailwind: {{tailwind}}", {
                  styles: diagnostics.active_theme_assets.styles.length,
                  scripts: diagnostics.active_theme_assets.scripts.length,
                  tailwind: diagnostics.active_theme_assets.core_tailwind ? 'on' : 'off',
                })}
              </span>
            </div>
            <div className="min-w-0 break-words">
              <strong>{__("Hook subscriptions:")}</strong>{' '}
              <span>{diagnostics.hook_subscriptions.length}</span>
            </div>
          </div>
        </div>
      )}
    </section>
  );
}

function PageCacheStatus({ stats }: { stats: FullPageCacheStats }) {
  const { __ } = useI18n();
  const eligible = stats.hits + stats.misses;
  const rate = (total: number) => total ? ((100 * stats.hits / total).toFixed(1) + '%') : '—';
  const reasons: Record<PageCacheBypass, string> = {
    disabled: __("Cache disabled"), mode: __("Site mode"), request: __("Request headers or query"),
    origin: __("Origin mismatch"), route: __("Excluded route"), commerce: __("Commerce enabled"),
    extension: __("Theme or plugin"), dynamic: __("Dynamic or changed content"),
    error: __("Cache error"), capacity: __("Cache limits"), timeout: __("Wait timed out"),
  };
  const metrics = [
    [__("Eligible hit rate"), rate(eligible)],
    [__("Hits across all requests"), rate(eligible + stats.bypasses)],
    [__("Cached pages"), stats.entries],
    [__("HTML in memory"), __("{{size}} MiB", { size: (stats.payload_bytes / 1048576).toFixed(2) })],
    [__("Cache hits"), stats.hits], [__("Cache misses"), stats.misses],
    [__("Bypassed requests"), stats.bypasses], [__("Evicted pages"), stats.evictions],
  ] as const;
  return (
    <section className="space-y-3 rounded-lg border border-zinc-200 p-4" data-testid="full-page-cache">
      <div className="flex flex-wrap items-center gap-2">
        <h3 className="m-0 text-sm font-semibold text-zinc-900">{__("Full page cache")}</h3>
        <AdminBadge tone={stats.enabled ? 'success' : 'neutral'}>{stats.enabled ? __("Enabled") : __("Disabled")}</AdminBadge>
      </div>
      <dl className="grid grid-cols-2 gap-3 sm:grid-cols-4">
        {metrics.map(([label, value]) => (
          <div key={label}>
            <dt className="text-xs text-zinc-600">{label}</dt>
            <dd className="m-0 font-semibold tabular-nums text-zinc-900">{value}</dd>
          </div>
        ))}
      </dl>
      <p className="text-xs text-zinc-600">{__("Counters reset when the server restarts. Clearing pages keeps the counters.")}</p>
      {stats.bypasses > 0 && (
        <details className="text-xs text-zinc-700">
          <summary className="cursor-pointer font-medium">{__("Why requests skipped the cache")}</summary>
          <dl className="mt-2 space-y-1">
            {(Object.keys(reasons) as PageCacheBypass[]).filter(key => stats.bypass_by_reason[key] > 0).map(key => (
              <div className="flex justify-between gap-3" key={key}>
                <dt>{reasons[key]}</dt><dd className="m-0 tabular-nums">{stats.bypass_by_reason[key]}</dd>
              </div>
            ))}
          </dl>
        </details>
      )}
    </section>
  );
}
