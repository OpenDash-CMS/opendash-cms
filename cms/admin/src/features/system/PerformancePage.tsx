import { CacheMetrics, CacheActivity } from './CacheMetrics.tsx';
import { Warmup } from './Warmup.tsx';
import { PerformanceDiagnostics } from './PerformanceDiagnostics.tsx';
import { MediaPerformance, mediaDrafts, type PanelProps } from './MediaPerformance.tsx';
import { useAdminConfirm } from '../../components/AdminConfirmProvider.tsx';
import type { WarmOptions, CacheChange } from '../../api/performance.ts';
import { useEffect, useCallback, useRef, useState } from 'react';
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
} from '../../api/operations.ts';
import {
  AdminAlert,
  AdminBadge,
  AdminButton,
  AdminPageHeader,
  ADMIN_CONTROL_CLASS,
} from '../../components/AdminPrimitives.tsx';

type Draft = {
  options?: WarmOptions;
  option_revision?: number;
  reset?: boolean;
  enabled?: boolean;
  ttl_seconds: string;
  max_mib: string;
  revision: number;
};
const drafts = new Map<string, Draft>();
export function clearPerformanceDrafts() {
  drafts.clear();
  mediaDrafts.clear();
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
      tone={
        state === 'active' ? 'success' : state === 'inactive' || state === 'limited' ? 'warning' : 'neutral'
      }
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
    commerce: __('Leave caching off while the store is active.'),
    extension: __('Check extension compatibility before caching public pages.'),
    unsupported_theme: __('This version supports the original OpenDash Starter theme only.'),
    check_failed: __('Could not verify cache eligibility.'),
    content: __('Dynamic content cannot be shared.'),
    capacity: __('Some requests exceeded cache limits.'),
  };
  const reasons = Array.from(new Set([...data.blocked_by, ...data.runtime.reasons.filter(k => k === 'check_failed'), ...data.runtime.reasons]));
  if (data.runtime.state === 'warming_up') return <p role="status">{data.runtime.eligible_misses
    ? __('Waiting for the first cache hit.') : __('Waiting for the first eligible guest request.')}</p>;
  return reasons.length ? (
    <AdminAlert tone="warning">
      {reasons.map((k) => labels[k] ?? __('Unknown')).join(' ')}{' '}
      {reasons.some((k) => k.startsWith('origin')) && <a href="#/settings/general">{__('General')}</a>}{' '}
      {reasons.includes('unsupported_theme') && <a href="#/themes">{__('Themes')}</a>}
    </AdminAlert>
  ) : null;
}
export function PerformancePage({
  initialTab,
  navigate,
  ...props
}: PanelProps & { initialTab?: string; navigate: (hash: string) => void }) {
  const { __ } = useI18n();
  const tabs = {
    cache: __('Cache'),
    images: __('Images'),
    videos: __('Videos & embeds'),
    diagnostics: __('Diagnostics'),
  };
  const keys = Object.keys(tabs);
  const tab = initialTab && keys.includes(initialTab) ? initialTab : 'cache';
  const jump = (k: string) => navigate('#/settings/performance?tab=' + k);
  const has = (k: string) =>
    k === 'cache' ? drafts.has(props.scope) : mediaDrafts.has(props.scope + ':' + k);
  const [, refresh] = useState(0);
  const notify = useCallback(() => {
    props.dirty(keys.some(has));
    refresh((n) => n + 1);
  }, [props.scope, props.dirty]);
  useEffect(() => {
    props.dirty(keys.some(has));
  }, [tab, props.dirty]);
  return (
    <div className="space-y-5">
      <AdminPageHeader
        title={__('Performance')}
        description={__('Control how your site caches pages and loads media.')}
      />
      <div
        role="tablist"
        aria-label={__('Performance')}
        className="flex flex-wrap gap-x-3 border-b border-zinc-200 sm:gap-x-6"
      >
        {Object.entries(tabs).map(([k, label], i) => (
          <AdminButton
            key={k}
            role="tab"
            id={'perf-' + k}
            aria-controls="perf-panel"
            aria-selected={k === tab}
            tabIndex={k === tab ? 0 : -1}
            variant="ghost"
            className={
              '!h-11 !rounded-none !px-0 !text-xs sm:!text-sm ' +
              (k === tab ? '!border-b-2 !border-od-accent !text-od-accent' : '')
            }
            onClick={() => jump(k)}
            onKeyDown={(e) => {
              const index = (
                { ArrowLeft: (i + 3) % 4, ArrowRight: (i + 1) % 4, Home: 0, End: 3 } as Record<string, number>
              )[e.key];
              if (index !== undefined) {
                e.preventDefault();
                jump(keys[index]);
                document.getElementById('perf-' + keys[index])?.focus();
              }
            }}
          >
            {label}
            {has(k) && (
              <span
                className="h-1.5 w-1.5 rounded-full bg-amber-600"
                aria-label={__('Unsaved changes')}
                role="img"
              />
            )}
          </AdminButton>
        ))}
      </div>
      <div role="tabpanel" id="perf-panel" aria-labelledby={'perf-' + tab}>
        {tab === 'cache' ? (
          <CachePanel {...props} dirty={notify} checkPage={() => jump('diagnostics')} />
        ) : tab === 'diagnostics' ? (
          <PerformanceDiagnostics
            csrf={props.csrf}
            key={props.scope}
            onError={props.onError}
            dirty={keys.some(has)}
          />
        ) : (
          <MediaPerformance
            {...props}
            key={tab}
            tab={tab === 'images' ? 'images' : 'videos'}
            dirty={notify}
          />
        )}
      </div>
    </div>
  );
}
function CachePanel({
  checkPage,
  scope,
  csrf,
  dirty,
  onError,
}: {
  checkPage: () => void;
  scope: string;
  csrf: string | null;
  dirty: (d: boolean) => void;
  onError: (e: unknown, msg: string) => void;
}) {
  const { __ } = useI18n();
  const confirm = useAdminConfirm();
  const [data, setData] = useState<PerformanceSettings>();
  const [legacy, setLegacy] = useState<FullPageCacheStats>();
  const [draft, setDraft] = useState<Draft | undefined>(() => drafts.get(scope));
  const [busy, setBusy] = useState(true);
  const [notice, setNotice] = useState('');
  const [error, setError] = useState('');
  const active = useRef<AbortController | null>(null);
  const last = useRef(onError);
  last.current = onError;
  const conflict =
    !!draft && (draft.revision !== data?.revision || draft.option_revision !== data?.option_revision);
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
  async function run(action?: CacheChange | 'clear') {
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
          ? await savePerformance(action, data!, csrf!, draft?.options)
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
  const requested = useRef(false);
  useEffect(() => {
    if (requested.current || !data?.can_clear || busy || !csrf) return;
    const query = new URLSearchParams(location.hash.split('?')[1]);
    if (query.get('confirm') !== 'clear') return;
    requested.current = true;
    history.replaceState(history.state, '', '#/settings/performance?tab=cache');
    void confirm(__('Clear cached HTML, templates, compositions and rendered content for this site.')).then(
      (ok) => {
        if (ok) void run('clear');
      },
    );
  }, [busy, data, csrf]);
  const locked = busy || !csrf || !data?.can_edit;
  const stats = data?.stats ?? legacy;
  const values: Draft = draft ?? {
    options: data?.options,
    option_revision: data?.option_revision,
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
                JSON.stringify(next.options) === JSON.stringify(data?.options) &&
                !draft?.reset &&
                draft?.enabled === undefined &&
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
    <section className="grid gap-6 text-sm lg:grid-cols-[minmax(0,1.6fr)_minmax(0,1fr)]" data-testid="performance">
      <div className="min-w-0 space-y-4">
      {!data && error && <h2>{__('Full Page Cache')} · {__('Unavailable')}</h2>}
      <section className="space-y-4 rounded-lg border border-zinc-200 p-4">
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
              {data.enabled_source === 'environment' && (
                <small>{__('Enabled by the server environment.')}</small>
              )}
            </div>
            <AdminButton
              role="switch"
              aria-label={__('Full Page Cache')}
              aria-checked={draft?.enabled ?? data.settings.enabled}
              variant={(draft?.enabled ?? data.settings.enabled) ? 'primary' : 'secondary'}
              disabled={locked || (!!draft && !draft.reset && draft.enabled === undefined)}
              onClick={() =>
                draft
                  ? updateDraft({
                      ...draft,
                      reset: false,
                      enabled: !(draft.enabled ?? data.settings.enabled),
                    })
                  : void run({ enabled: !data.settings.enabled })
              }
            >
              {(draft?.enabled ?? data.settings.enabled) ? __('On') : __('Off')}
            </AdminButton>
          </div>
          <Reasons data={data} />
        </>
      )}
      {stats && <CacheMetrics runtime={data?.runtime} stats={stats} limit={data?.settings.max_mib} />}
      <div className="flex flex-wrap items-center justify-between gap-2">
        <small className="text-zinc-600">{data && __('Eligible requests since') + ' ' + new Date(data.runtime.observed_since).toLocaleString()}</small>
        <AdminButton variant="secondary" disabled={busy} onClick={() => void run()}>
          {__('Refresh')}
        </AdminButton>
      </div>
      </section>
      {data && (
        <form
          className="space-y-3 border-t border-zinc-200 pt-5"
          onSubmit={(e) => {
            e.preventDefault();
            if (!locked && draft && !conflict)
              void run(
                draft.reset || draft.enabled !== undefined
                  ? {
                      cache: {
                        ttl_seconds: Number(draft.ttl_seconds),
                        max_mib: Number(draft.max_mib),
                        ...(draft.reset ? { reset_enabled: true } : { enabled: draft.enabled }),
                      },
                    }
                  : { ttl_seconds: Number(draft.ttl_seconds), max_mib: Number(draft.max_mib) },
              );
          }}
        >
          {values.options && (
            <fieldset
              className="space-y-3 border-b border-zinc-200 pb-5"
              disabled={locked || !(values.enabled ?? data.settings.enabled)}
            >
              <legend className="mb-2 text-base font-semibold">{__('Cache warmup')}</legend>
              <label className="flex items-center gap-2">
                <input
                  type="checkbox"
                  className="accent-od-accent"
                  checked={values.options.warm}
                  onChange={(e) =>
                    updateDraft({ ...values, options: { ...values.options!, warm: e.target.checked } })
                  }
                />
                {__('Warm pages automatically')}
              </label>
              <label className="flex flex-wrap items-center justify-between gap-2">
                {__('Pages to warm')}
                <select
                  className={ADMIN_CONTROL_CLASS}
                  disabled={!values.options.warm}
                  value={values.options.scope}
                  onChange={(e) =>
                    updateDraft({
                      ...values,
                      options: { warm: true, scope: e.target.value === 'home' ? 'home' : 'home_updated' },
                    })
                  }
                >
                  <option value="home">{__('Homepage')}</option>
                  <option value="home_updated">{__('Home + updated page')}</option>
                </select>
              </label>
            </fieldset>
          )}
          {data.options && <Warmup csrf={csrf} enabled={data.settings.enabled && !locked && ['warming_up','active','limited'].includes(data.runtime.state)} refresh={data} />}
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
            {data.defaults && (
              <AdminButton
                type="button"
                variant="secondary"
                disabled={locked}
                onClick={async () => {
                  const d = data.defaults!;
                  if (
                    await confirm(
                      __('Restore defaults for this tab?') +
                        ' ' +
                        (d.enabled ? __('On') : __('Off')) +
                        ' · ' +
                        d.enabled_source +
                        ' · ' +
                        d.ttl_seconds +
                        ' s / ' +
                        d.max_mib +
                        ' MiB',
                    )
                  )
                    updateDraft({
                      reset: true,
                      option_revision: values.option_revision,
                      options: data.options ? { warm: false, scope: 'home' } : undefined,
                      enabled: d.enabled,
                      revision: values.revision,
                      ttl_seconds: String(d.ttl_seconds),
                      max_mib: String(d.max_mib),
                    });
                }}
              >
                {__('Restore defaults')}
              </AdminButton>
            )}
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
                  updateDraft({ ...values, option_revision: data.option_revision, revision: data.revision });
                  setError('');
                }}
              >
                {__('Keep my changes')}
              </AdminButton>
            )}
          </div>
        </form>
      )}
      </div>
      <aside className="min-w-0 space-y-5">
      {stats && <CacheActivity stats={stats} />}
      <section className="space-y-3 rounded-lg border border-zinc-200 p-4">
        <h2 className="text-base font-semibold">{__('Check page')}</h2>
        <p className="text-zinc-600">{__('Check whether a public URL is cached for guests.')}</p>
        <AdminButton variant="secondary" onClick={checkPage}>{__('Open Diagnostics')}</AdminButton>
      </section>
      {data && (
        <div className="space-y-3 rounded-lg border border-zinc-200 p-4">
          <h2 className="text-base font-semibold">{__('Clear caches')}</h2>
          <p className="max-w-lg text-zinc-600">
            {__('Clear cached HTML, templates, compositions and rendered content for this site.')}
          </p>
          <AdminButton
            variant="secondary"
            data-testid="system-cache-clear"
            disabled={busy || !csrf || !data.can_clear}
            onClick={async () => {
              if (await confirm(__('Clear caches') + '?')) void run('clear');
            }}
          >
            {__('Clear all caches')}
          </AdminButton>
        </div>
      )}
      </aside>
    </section>
  );
}
