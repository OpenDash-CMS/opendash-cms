import React, { useEffect, useState } from 'react';
import {
  getUpdatesStatus,
  getUpdatesSummary,
  type OfficialPackageKind,
  type UpdatesStatusResponse,
  type UpdatesSummaryResponse,
} from '../../api/updates.ts';
import { AdminAlert, AdminBadge } from '../../components/AdminPrimitives.tsx';
import { useI18n } from '../../i18n/index.tsx';

let cachedSummary: UpdatesSummaryResponse | null = null;
let cachedAtMs = 0;
let inflightSummary: Promise<UpdatesSummaryResponse> | null = null;
let cachedStatus: UpdatesStatusResponse | null = null;
let cachedStatusAtMs = 0;
let inflightStatus: Promise<UpdatesStatusResponse> | null = null;
const SUMMARY_TTL_MS = 15_000;

export function invalidateUpdatesSummaryCache() {
  cachedSummary = null;
  cachedAtMs = 0;
  inflightSummary = null;
  cachedStatus = null;
  cachedStatusAtMs = 0;
  inflightStatus = null;
}

async function fetchSharedSummary(signal?: AbortSignal): Promise<UpdatesSummaryResponse> {
  if (cachedSummary && Date.now() - cachedAtMs < SUMMARY_TTL_MS) {
    return cachedSummary;
  }
  if (!inflightSummary) {
    inflightSummary = getUpdatesSummary(signal)
      .then((res) => {
        cachedSummary = res;
        cachedAtMs = Date.now();
        return res;
      })
      .finally(() => {
        inflightSummary = null;
      });
  }
  return inflightSummary;
}

async function fetchSharedStatus(signal?: AbortSignal): Promise<UpdatesStatusResponse> {
  if (cachedStatus && Date.now() - cachedStatusAtMs < SUMMARY_TTL_MS) {
    return cachedStatus;
  }
  if (!inflightStatus) {
    inflightStatus = getUpdatesStatus(false, signal)
      .then((res) => {
        cachedStatus = res;
        cachedStatusAtMs = Date.now();
        return res;
      })
      .finally(() => {
        inflightStatus = null;
      });
  }
  return inflightStatus;
}

export const DashboardUpdateBanner: React.FC<{ isAdmin: boolean }> = ({ isAdmin }) => {
  const { __ } = useI18n();
  const [summary, setSummary] = useState<UpdatesSummaryResponse | null>(null);

  useEffect(() => {
    if (!isAdmin) return;
    const controller = new AbortController();
    void fetchSharedSummary(controller.signal)
      .then((res) => {
        if (!controller.signal.aborted) setSummary(res);
      })
      .catch(() => {
        // Silent degraded behavior on dashboard overview.
      });
    return () => controller.abort();
  }, [isAdmin]);

  if (!isAdmin || !summary) return null;
  if (!summary.core_update_available && summary.package_updates_count === 0) return null;

  const headline = summary.core_update_available && summary.core_latest_version
    ? __('OpenDash v{{ver}} is available.', { ver: summary.core_latest_version })
    : __('Official package updates are available.');
  const pkgSummary = summary.package_updates_count > 0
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
        href="#/tools/updates"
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

  useEffect(() => {
    const controller = new AbortController();
    void fetchSharedSummary(controller.signal)
      .then(async (summary) => {
        if (controller.signal.aborted || summary.package_updates_count === 0) {
          setNextVersion(null);
          return;
        }
        const status = await fetchSharedStatus(controller.signal);
        if (controller.signal.aborted) return;
        const match = status.packages.find(
          (p) => p.kind === kind && p.package_id === packageId && p.update_available && !p.managed_by_core,
        );
        setNextVersion(match?.latest_version ?? null);
      })
      .catch(() => {
        if (!controller.signal.aborted) setNextVersion(null);
      });
    return () => controller.abort();
  }, [kind, packageId]);

  if (!nextVersion) return null;
  const pillLabel = __('Official update v{{ver}}', { ver: nextVersion });
  return (
    <a
      href="#/tools/updates"
      className="inline-flex items-center no-underline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent"
      data-testid={`official-update-hint-${kind}-${packageId}`}
    >
      <AdminBadge tone="warning">{pillLabel}</AdminBadge>
    </a>
  );
};
