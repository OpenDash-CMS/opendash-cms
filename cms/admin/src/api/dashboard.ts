import { __ } from '../i18n/index.tsx';
import { requestJson } from './client.ts';

export interface PublicationCounts {
  draft: number;
  published: number;
}

export interface DashboardCounts {
  post: PublicationCounts;
  page: PublicationCounts;
  cpt_counts: Record<string, PublicationCounts>;
  recent_entries: { id: number; content_type_key: string; title: string; publication_status: string; locale: string; updated_at: string }[];
  recent_contact_count: number | null;
  recent_404_count: number | null;
}

export function getDashboard(signal?: AbortSignal): Promise<DashboardCounts> {
  return requestJson<DashboardCounts>('/api/admin/dashboard', {
    signal,
    defaultErrorMessage: __("Could not load post and page statistics."),
  });
}

export interface EffectiveDashboardWidget {
  owner_id: string;
  local_key: string;
  title: string;
  description?: string | null;
  kind: 'stat' | 'list' | 'status' | 'action';
  order: number;
  required_role: string;
  route_path?: string | null;
  action_id?: string | null;
}

export function getDashboardWidgets(
  signal?: AbortSignal,
): Promise<{ items: EffectiveDashboardWidget[] }> {
  return requestJson<{ items: EffectiveDashboardWidget[] }>('/api/admin/dashboard/widgets', {
    signal,
    defaultErrorMessage: __('Could not load plugin widgets.'),
  });
}

export interface SiteContextSnapshot {
  site_title: string;
  timezone: string;
  date_format: string;
  time_format: string;
  cms_version?: string | null;
}

export function formatCmsVersionTag(version?: string | null): string | null {
  const trimmed = version?.trim();
  if (!trimmed) return null;
  const normalized = trimmed.replace(/^[vV]/, '');
  const parts = normalized.split('.');
  if (parts.length === 3 && parts[2] === '0' && /^\d+$/.test(parts[0]) && /^\d+$/.test(parts[1])) {
    return `v${parts[0]}.${parts[1]}`;
  }
  return `v${normalized}`;
}

export function getSiteContext(
  signal?: AbortSignal,
): Promise<SiteContextSnapshot> {
  return requestJson('/api/admin/site-context', { signal, defaultErrorMessage: __('Could not load site context.') });
}

let siteContextSnapshot: SiteContextSnapshot | null = null;
let siteContextPromise: Promise<SiteContextSnapshot> | null = null;
let siteContextEpoch = 0;
const siteContextListeners = new Set<(snapshot: SiteContextSnapshot | null) => void>();

export function getSiteContextSnapshot(): SiteContextSnapshot | null {
  return siteContextSnapshot;
}

export function subscribeSiteContext(
  listener: (snapshot: SiteContextSnapshot | null) => void,
): () => void {
  siteContextListeners.add(listener);
  return () => {
    siteContextListeners.delete(listener);
  };
}

export function publishSiteContextSnapshot(patch: Partial<SiteContextSnapshot>): void {
  siteContextEpoch += 1;
  siteContextPromise = null;
  const next: SiteContextSnapshot = {
    site_title: patch.site_title ?? siteContextSnapshot?.site_title ?? 'OpenDash',
    timezone: patch.timezone ?? siteContextSnapshot?.timezone ?? 'UTC',
    date_format: patch.date_format ?? siteContextSnapshot?.date_format ?? 'dmy_slash',
    time_format: patch.time_format ?? siteContextSnapshot?.time_format ?? 'h24',
    cms_version: patch.cms_version ?? siteContextSnapshot?.cms_version ?? null,
  };
  siteContextSnapshot = next;
  for (const listener of siteContextListeners) listener(next);
}

export function clearSiteContextCache(): void {
  siteContextEpoch += 1;
  siteContextSnapshot = null;
  siteContextPromise = null;
  for (const listener of siteContextListeners) listener(null);
}

export function getCachedSiteContext(): Promise<SiteContextSnapshot> {
  if (siteContextSnapshot) return Promise.resolve(siteContextSnapshot);
  if (!siteContextPromise) {
    const epoch = siteContextEpoch;
    const promise = getSiteContext()
      .then((ctx) => {
        if (epoch === siteContextEpoch) {
          siteContextSnapshot = ctx;
          for (const listener of siteContextListeners) listener(ctx);
        }
        return ctx;
      })
      .finally(() => {
        if (siteContextPromise === promise) siteContextPromise = null;
      });
    siteContextPromise = promise;
  }
  return siteContextPromise;
}
