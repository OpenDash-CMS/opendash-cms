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

// Limit sharing to requests in flight. Invalidations immediately detach old consumers.
let summaryRequest: Promise<UpdatesSummaryResponse> | undefined;
let statusRequest: Promise<UpdatesStatusResponse> | undefined;
function summary() {
  if (!summaryRequest) {
    const current = getUpdatesSummary().finally(() => {
      if (current === summaryRequest) summaryRequest = undefined;
    });
    summaryRequest = current;
  }
  return summaryRequest;
}
function status() {
  if (!statusRequest) {
    const current = getUpdatesStatus().finally(() => {
      if (current === statusRequest) statusRequest = undefined;
    });
    statusRequest = current;
  }
  return statusRequest;
}
export function invalidateUpdatesSummaryCache() {
  summaryRequest = undefined;
  statusRequest = undefined;
  window.dispatchEvent(new Event('od:updates-summary'));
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
      void summary()
        .then((result) => {
          if (token === id) set({ scope, result });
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
    if (info?.feed_status === 'fresh' && info.package_updates_count > 0) {
      void status()
        .then((data) => {
          if (!alive || data.feed_status !== 'fresh') return;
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
