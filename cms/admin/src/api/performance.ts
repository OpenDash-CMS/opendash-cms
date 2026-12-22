import { ApiClientError, requestJson } from './client.ts';
import type { FullPageCacheStats } from './operations.ts';
import { __ } from '../i18n/index.tsx';

export interface CacheRuntime {
  state: 'disabled' | 'inactive' | 'limited' | 'warming_up' | 'active';
  reasons: string[];
  observed_since: string;
  eligible_hits: number;
  eligible_misses: number;
  content_rejections: number;
  capacity_rejections: number;
}
export interface Limits {
  ttl_seconds: number;
  max_mib: number;
}
export type CacheChange =
  Limits | { enabled: boolean } | { cache: Limits & { enabled?: boolean; reset_enabled?: true } };
export interface WarmOptions {
  warm: boolean;
  scope: 'home' | 'home_updated';
}
export interface PerformanceSettings {
  options?: WarmOptions;
  option_revision?: number;
  defaults?: Limits & { enabled: boolean; enabled_source: string };
  settings: Limits & { enabled: boolean };
  enabled_source: 'default' | 'environment' | 'site';
  revision: number;
  runtime: CacheRuntime;
  stats: FullPageCacheStats;
  can_edit: boolean;
  can_clear: boolean;
  blocked_by: string[];
}
const url = '/api/admin/settings/performance';
export async function getPerformance(signal?: AbortSignal) {
  const args = { signal, defaultErrorMessage: __('Could not load cache settings.') };
  try {
    return await requestJson<PerformanceSettings>(url + '/v11/cache', args);
  } catch (e) {
    if (!(e instanceof ApiClientError && e.status === 404)) throw e;
  }
  return requestJson<PerformanceSettings>(url, args);
}
export function savePerformance(
  value: CacheChange,
  data: PerformanceSettings,
  csrfToken: string,
  options = data.options,
) {
  return requestJson<PerformanceSettings>(options ? url + '/v11/cache' : url, {
    method: 'PUT',
    csrfToken,
    contentType: 'application/json',
    ifMatch: options
      ? '"p11-cache-' + data.revision + '-' + data.option_revision + '"'
      : '"performance-' + data.revision + '"',
    body: JSON.stringify(options ? { change: value, options } : value),
    defaultErrorMessage: __('Could not save cache settings.'),
  });
}

export type MediaTab = 'images' | 'videos';
export type MediaOptions = Record<string, boolean | string | string[]> & { exclude: string[] };
export type MediaSnapshot = {
  option_revision?: number;
  options?: Record<string, boolean>;
  option_defaults?: Record<string, boolean>;
  settings: MediaOptions;
  defaults: MediaOptions;
  revision: number;
  can_edit: boolean;
  blocked_by: string[];
};
export async function mediaPerformance(
  tab: MediaTab,
  signal: AbortSignal,
  update?: { settings: MediaOptions; revision: number; option_revision?: number; csrfToken: string },
) {
  const args = { signal, defaultErrorMessage: __('Media settings are unavailable.') };
  if (!update || update.option_revision !== undefined) {
    const key = tab === 'images' ? 'smart' : 'poster';
    const change = { ...update?.settings };
    const options = { [key]: change[key] };
    delete change[key];
    try {
      const r = await requestJson<MediaSnapshot>(url + '/v11/' + tab, {
        ...args,
        ...(update && {
          method: 'PUT' as const,
          csrfToken: update.csrfToken,
          contentType: 'application/json',
          ifMatch: '"p11-' + tab + '-' + update.revision + '-' + update.option_revision + '"',
          body: JSON.stringify({ change, options }),
        }),
      });
      return {
        ...r,
        settings: { ...r.settings, ...r.options },
        defaults: { ...r.defaults, ...r.option_defaults },
      };
    } catch (e) {
      if (update || !(e instanceof ApiClientError && e.status === 404)) throw e;
    }
  }
  return requestJson<MediaSnapshot>(url + '/media/' + tab, {
    ...args,
    ...(update && {
      method: 'PUT' as const,
      csrfToken: update.csrfToken,
      contentType: 'application/json',
      ifMatch: '"media-' + tab + '-' + update.revision + '"',
      body: JSON.stringify(update.settings),
    }),
  });
}
