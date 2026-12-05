import { useEffect, useState } from 'react';
import { useI18n } from '../../i18n/index.tsx';
import { getHealth, type HealthResponse } from '../../api/client.ts';
import {
  clearSystemCache,
  getSystemDiagnostics, getRecoveryStatus, type RecoveryStatus,
  type SystemDiagnostics,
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
      setDiagnostics(prev => (prev ? { ...prev, cache_epoch: res.cache_epoch } : prev));
      setCacheNotice(__("Cleared caches (epoch {{epoch}}).", { epoch: res.cache_epoch }));
    } catch (reason: unknown) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setClearing(false);
    }
  };

  return (
    <section className="min-w-0 space-y-5" aria-labelledby="system-status-heading">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <p className="text-xs font-semibold uppercase tracking-widest text-od-accent">{__("Utilities")}</p>
          <h2 id="system-status-heading" className="mt-1 text-2xl font-bold tracking-tight text-zinc-950">
            {__("System status")}
          </h2>
          <p className="mt-1 text-sm text-zinc-600">{__("Check the HTTP backend and SQLite database connection.")}</p>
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
        <div className="space-y-2.5 rounded-xl border border-zinc-200 bg-zinc-50 p-4 text-sm">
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
        <div className="min-w-0 space-y-3 rounded-xl border border-zinc-200 bg-zinc-50/50 p-4 text-sm" data-testid="system-diagnostics">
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
