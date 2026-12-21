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
export interface Limits { ttl_seconds: number; max_mib: number }
export interface PerformanceSettings {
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
  return requestJson<PerformanceSettings>(url, { signal, defaultErrorMessage: __('Could not load cache settings.') });
}
export function savePerformance(value: Limits | { enabled: boolean }, revision: number, csrfToken: string) {
  return requestJson<PerformanceSettings>(url, {
    method: 'PUT', csrfToken, contentType: 'application/json', ifMatch: '"performance-' + revision + '"',
    body: JSON.stringify(value), defaultErrorMessage: __('Could not save cache settings.'),
  });
}

