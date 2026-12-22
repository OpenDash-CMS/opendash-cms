import React, { useEffect, useState } from 'react';
import {
  getUpdatesStatus,
  updateCount,
  getUpdatesSummary,
  type OfficialPackageKind,
  type UpdatesStatusResponse,
  type UpdatesSummaryResponse,
} from '../../api/updates.ts';
import { AdminAlert, AdminBadge } from '../../components/AdminPrimitives.tsx';
import { useI18n } from '../../i18n/index.tsx';

// Each batch belongs to one admin session. An aborted batch stays paused during logout.
class NoticeRequests {
  readonly controller = new AbortController();
  summary?: Promise<UpdatesSummaryResponse>;
  status?: Promise<UpdatesStatusResponse>;
}

let requests: NoticeRequests | undefined;

// Layout setup precedes the passive effects of Dashboard and package hints.
export function startUpdateNotices() {
  requests = new NoticeRequests();
  return () => {
    requests?.controller.abort();
    requests = undefined;
  };
}

function refreshNotices() {
  requests = new NoticeRequests();
  window.dispatchEvent(new Event('od:updates-summary'));
}

export function pauseUpdateNotices() {
  const pending = requests;
  pending?.controller.abort();
  return () => {
    if (pending && pending === requests) refreshNotices();
  };
}

export function invalidateUpdatesSummaryCache() {
  if (!requests || requests.controller.signal.aborted) return;
  requests.controller.abort();
  refreshNotices();
}

export function useUpdateSummary(enabled: boolean, scope: string) {
  const [state, set] = useState<{ scope: string; result: UpdatesSummaryResponse }>();
  useEffect(() => {
    if (!enabled) {
      set(undefined);
      return;
    }
    let token = 0;
    function load() {
      const id = ++token;
      set(undefined);
      const batch = requests;
      if (!batch || batch.controller.signal.aborted) return;
      const { signal } = batch.controller;
      batch.summary ??= getUpdatesSummary(signal).finally(() => { batch.summary = undefined; });
      void batch.summary
        .then((result) => {
          if (!signal.aborted && token === id) set({ scope, result });
        })
        .catch(() => {});
    }
    load();
    window.addEventListener('od:updates-summary', load);
    return () => {
      token++;
      window.removeEventListener('od:updates-summary', load);
    };
  }, [enabled, scope]);
  return enabled && state?.scope === scope ? state.result : undefined;
}
export const DashboardUpdateBanner: React.FC<{ isAdmin: boolean }> = ({ isAdmin }) => {
  const { __ } = useI18n();
  const summary = useUpdateSummary(isAdmin, 'dashboard');
  if (!summary || updateCount(summary) === 0) return null;

  const headline =
    summary.core_update_available && summary.core_latest_version
      ? __('OpenDash v{{ver}} is available.', { ver: summary.core_latest_version })
      : __('Official package updates are available.');
  const pkgSummary =
    summary.package_updates_count > 0
      ? __('{{count}} official theme/plugin updates ready.', { count: summary.package_updates_count })
      : '';

  return (
    <AdminAlert
      tone={summary.core_security_advisory ? 'error' : 'warning'}
      className="flex flex-wrap items-center justify-between gap-3"
      data-testid="dashboard-updates-banner"
    >
      <div className="flex flex-wrap items-center gap-2 text-sm">
        <span className="font-semibold">{headline}</span>
        {pkgSummary && <span>{pkgSummary}</span>}
      </div>
      <a
        href="#/system/updates"
        className="inline-flex h-8 items-center rounded-md border border-current/25 bg-white/80 px-2.5 text-xs font-medium text-zinc-900 no-underline transition-colors hover:bg-white focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent"
      >
        {__('Open Updates Center')}
      </a>
    </AdminAlert>
  );
};

export const PackageUpdateNoticePill: React.FC<{
  kind: OfficialPackageKind;
  packageId: string;
}> = ({ kind, packageId }) => {
  const { __ } = useI18n();
  const [nextVersion, setNextVersion] = useState<string | null>(null);

  const info = useUpdateSummary(true, kind + ':' + packageId);
  useEffect(() => {
    let alive = true;
    setNextVersion(null);
    const batch = requests;
    if (!batch || batch.controller.signal.aborted) return;
    const { signal } = batch.controller;
    if (info?.feed_status === 'fresh' && info.package_updates_count > 0) {
      batch.status ??= getUpdatesStatus(false, signal).finally(() => { batch.status = undefined; });
      void batch.status
        .then((data) => {
          if (!alive || signal.aborted || data.feed_status !== 'fresh') return;
          const item = data.packages.find(
            (p) => p.kind === kind && p.package_id === packageId && p.update_available && !p.managed_by_core,
          );
          setNextVersion(item?.latest_version ?? null);
        })
        .catch(() => {});
    }
    return () => {
      alive = false;
    };
  }, [info, kind, packageId]);
  if (!info) return null;
  if (!nextVersion) return null;
  const pillLabel = __('Official update v{{ver}}', { ver: nextVersion });
  return (
    <a
      href="#/system/updates"
      className="inline-flex items-center no-underline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent"
      data-testid={`official-update-hint-${kind}-${packageId}`}
    >
      <AdminBadge tone="warning">{pillLabel}</AdminBadge>
    </a>
  );
};
