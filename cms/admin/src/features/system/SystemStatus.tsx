import { useEffect, useRef, useState } from 'react';
import { useI18n } from '../../i18n/index.tsx';
import { ApiClientError, getHealth } from '../../api/client.ts';
import { getSystemDiagnostics, getRecoveryStatus } from '../../api/operations.ts';
import { getUpdatesSummary, hasInventory, updateCount } from '../../api/updates.ts';
import { AdminAlert, AdminButton, AdminPageHeader } from '../../components/AdminPrimitives.tsx';
import { CacheBadge } from './PerformancePage.tsx';

type Handle = (e: unknown, msg: string) => void;
function useSource<T>(get: (s: AbortSignal) => Promise<T>, onError: Handle) {
  const [result, set] = useState<{ value?: T; failed?: boolean; db?: boolean; at?: string }>({});
  const controller = useRef<AbortController | null>(null);
  function load() {
    controller.current?.abort();
    const c = new AbortController();
    controller.current = c;
    set({});
    const timer = window.setTimeout(() => {
      c.abort();
      set({ failed: true });
    }, 5000);
    get(c.signal)
      .then((value) => {
        if (!c.signal.aborted) set({ value, at: new Date().toLocaleTimeString() });
      })
      .catch((e) => {
        if (!c.signal.aborted) {
          set({ failed: true, db: e instanceof ApiClientError && e.errorCode === 'database.unavailable' });
          if (e instanceof ApiClientError && e.status === 401) onError(e, e.message);
        }
      })
      .finally(() => window.clearTimeout(timer));
    c.signal.addEventListener('abort', () => window.clearTimeout(timer), { once: true });
  }
  useEffect(() => {
    load();
    return () => controller.current?.abort();
  }, []);
  return { ...result, load };
}
export function SystemStatus({ onApiError }: { onApiError: Handle }) {
  const { __ } = useI18n();
  const health = useSource(getHealth, onApiError),
    recovery = useSource(getRecoveryStatus, onApiError),
    diag = useSource(getSystemDiagnostics, onApiError),
    updates = useSource(getUpdatesSummary, onApiError);
  useEffect(() => {
    const refresh = () => updates.load();
    window.addEventListener('od:inventory', refresh);
    window.addEventListener('focus', refresh);
    return () => {
      window.removeEventListener('od:inventory', refresh);
      window.removeEventListener('focus', refresh);
    };
  }, []);
  const [fallback, setFallback] = useState(''),
    [copied, setCopied] = useState(false);
  const h = health.value,
    d = diag.value,
    r = recovery.value,
    u = updates.value;
  const ok = h?.status === 'ok' && h.database === 'ready';
  const safe = !!(h?.safe_mode || d?.safe_mode || r?.safe_mode || u?.safe_mode);
  const dev = !!(h?.dev_mode || d?.dev_mode);
  const unknown = __('Unknown');
  const loading = __('Loading…');
  const complete =
    ok &&
    d &&
    r &&
    typeof r.safe_mode === 'boolean' &&
    typeof d.safe_mode === 'boolean' &&
    typeof d.dev_mode === 'boolean' &&
    (h.dev_mode === undefined || h.dev_mode === d.dev_mode);
  const attention =
    dev || !!r?.ready_marker?.recovery_safe_mode || d?.page_cache_runtime?.reasons.includes('recovery');
  const title = health.db
    ? __('Database unavailable')
    : safe
      ? __('Safe Mode')
      : !complete
        ? __('Service status unknown')
        : attention
          ? __('Review system status')
          : __('All essential services are operational');
  const count = u && hasInventory(u) && u.feed_status === 'fresh' ? updateCount(u) : undefined;
  const version = r?.app_version && /^\d+\.\d+\.\d+$/.test(r.app_version) ? r.app_version : '—';
  const mode = safe ? __('Safe Mode') : dev ? __('Dev mode') : complete ? __('Production mode') : unknown;
  const http = health.db ? 'HTTP 503' : ok ? 'HTTP 200' : unknown;
  const db = health.db ? __('Unavailable') : ok ? __('SQLite ready') : unknown;
  const sources = [
    { label: __('Application'), source: health },
    { label: __('Recovery'), source: recovery },
    { label: __('Diagnostics'), source: diag },
    { label: __('Updates'), source: updates },
  ];
  function refresh() {
    setCopied(false);
    setFallback('');
    sources.forEach((s) => s.source.load());
  }
  async function copy() {
    const cache = d?.page_cache_runtime?.state;
    const text = [
      'OpenDash CMS ' + version,
      http,
      db,
      mode,
      __('Active plugins') + ' ' + (Number.isSafeInteger(d?.enabled_plugin_count) ? d?.enabled_plugin_count : '—'),
      __('Full Page Cache') +
        ' ' +
        (cache && ['inactive', 'active', 'limited', 'warming_up', 'disabled'].includes(cache) ? cache : unknown),
      __('Updates') + ' ' + (Number.isSafeInteger(count) ? count : unknown),
      new Date().toISOString(),
    ].join(' · ');
    try {
      await navigator.clipboard.writeText(text);
      setFallback('');
      setCopied(true);
    } catch {
      setCopied(false);
      setFallback(text);
    }
  }
  return (
    <section className="space-y-5 text-sm" data-testid="system-overview">
      <AdminPageHeader
        title={__('System overview')}
        actions={
          <AdminButton variant="secondary" onClick={refresh}>
            {__('Refresh')}
          </AdminButton>
        }
      />
      <div className="flex items-center gap-3" aria-live="polite">
        <span
          aria-hidden
          className={
            'rounded-full p-3 ' +
            (health.db
              ? 'bg-red-50 text-red-700'
              : !complete || safe || attention
                ? 'bg-amber-50 text-amber-700'
                : 'bg-emerald-50 text-emerald-700')
          }
        >
          <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2">
            <circle cx="12" cy="12" r="10" />
            <path d={health.db || !complete || safe || attention ? 'M12 6v8m0 2v2' : 'm7 12 3 3 7-7'} />
          </svg>
        </span>
        <div>
          <h2 className="m-0 text-base font-semibold">{title}</h2>
          <span className="text-zinc-600">
            OpenDash CMS <span data-testid="system-app-version">{version}</span> · {mode}
          </span>
        </div>
      </div>
      {safe && (
        <AdminAlert tone="warning">
          <a href="#/tools/backup">{__('Safe Mode is active. Review recovery options.')}</a>
        </AdminAlert>
      )}
      <dl className="grid gap-4 border-y border-zinc-200 py-5 sm:grid-cols-3">
        {[
          [__('Application'), http],
          [__('Database'), db],
          [
            __('Updates'),
            count == null
              ? unknown
              : count === 0
                ? __('Up to date')
                : __('Available updates: {{count}}', { count }),
          ],
        ].map(([label, v], i) => (
          <div key={label}>
            <dt className="text-zinc-600">{label}</dt>
            <dd className="mx-0 mt-1 text-base font-semibold">
              {i === 2 ? <a href="#/system/updates">{v} →</a> : v}
            </dd>
          </div>
        ))}
      </dl>
      <h2 className="text-base font-semibold">{__('Site information')}</h2>
      <dl className="divide-y divide-zinc-100">
        {[
          [__('Active theme'), d?.active_theme_name ?? '—'],
          [__('Active plugins'), d?.enabled_plugin_count ?? '—'],
          [
            __('Full Page Cache'),
            <span key="cache" className="flex flex-wrap gap-2">
              <CacheBadge state={d?.page_cache_runtime?.state} />
              <a href="#/settings/performance">{__('Performance')} →</a>
            </span>,
          ],
        ].map(([label, v]) => (
          <div key={String(label)} className="flex flex-wrap justify-between gap-2 py-3">
            <dt>{label}</dt>
            <dd className="m-0 break-all">{v}</dd>
          </div>
        ))}
      </dl>
      <details className="border-t border-zinc-200 pt-4">
        <summary className="cursor-pointer font-semibold">{__('Technical diagnostics')}</summary>
        <p>
          {__('Cache epoch: {{epoch}}', { epoch: d?.cache_epoch ?? '—' })} · {mode}
        </p>
        <p>
          {__('Styles')} {d?.active_theme_assets?.styles.length ?? '—'} · {__('Scripts')}{' '}
          {d?.active_theme_assets?.scripts.length ?? '—'} · Tailwind{' '}
          {d?.active_theme_assets ? (d.active_theme_assets.core_tailwind ? __('On') : __('Off')) : unknown}
        </p>
      </details>
      <details>
        <summary className="cursor-pointer font-semibold">{__('Developer information')}</summary>
        <p>
          {__('Dev theme')} {d?.dev_theme ?? '—'} · {__('Dev plugins')} {d?.dev_plugins?.join(', ') || '—'} ·{' '}
          {__('Hook subscriptions')} {d?.hook_subscriptions?.length ?? '—'}
        </p>
      </details>
      <div className="flex flex-wrap items-center justify-between gap-3 border-t border-zinc-200 pt-4">
        <div className="grid gap-1 text-xs text-zinc-600">
          {sources.map(({ label, source }) => (
            <div key={label} role={source.failed?'alert':undefined}>
              {label} ·{' '}
              {source.failed ? (
                <AdminButton data-testid="system-status-retry" size="sm" variant="ghost" onClick={source.load}>
                  {__('Retry')}
                </AdminButton>
              ) : (
                (source.at ?? loading)
              )}
            </div>
          ))}
        </div>
        <AdminButton variant="secondary" onClick={() => void copy()}>
          {copied ? __('Copied') : __('Copy system report')}
        </AdminButton>
      </div>
      {fallback && (
        <textarea
          aria-label={__('System report')}
          readOnly
          className="w-full"
          value={fallback}
          onFocus={(e) => e.currentTarget.select()}
        />
      )}
    </section>
  );
}
