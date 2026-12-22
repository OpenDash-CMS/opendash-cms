import { requestJson } from './client.ts';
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
export interface PerformanceSettings {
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
export function getPerformance(signal?: AbortSignal) {
  return requestJson<PerformanceSettings>(url, {
    signal,
    defaultErrorMessage: __('Could not load cache settings.'),
  });
}
export function savePerformance(value: CacheChange, revision: number, csrfToken: string) {
  return requestJson<PerformanceSettings>(url, {
    method: 'PUT',
    csrfToken,
    contentType: 'application/json',
    ifMatch: '"performance-' + revision + '"',
    body: JSON.stringify(value),
    defaultErrorMessage: __('Could not save cache settings.'),
  });
}

export type MediaTab = 'images' | 'videos';
export type MediaOptions = Record<string, boolean | string | string[]> & { exclude: string[] };
export type MediaSnapshot = {
  settings: MediaOptions;
  defaults: MediaOptions;
  revision: number;
  can_edit: boolean;
  blocked_by: string[];
};
export function mediaPerformance(
  tab: MediaTab,
  signal: AbortSignal,
  update?: { settings: MediaOptions; revision: number; csrfToken: string },
) {
  return requestJson<MediaSnapshot>(url + '/media/' + tab, {
    signal,
    method: update ? 'PUT' : 'GET',
    ...(update && {
      csrfToken: update.csrfToken,
      contentType: 'application/json',
      ifMatch: '"media-' + tab + '-' + update.revision + '"',
      body: JSON.stringify(update.settings),
    }),
    defaultErrorMessage: __('Media settings are unavailable.'),
  });
}
