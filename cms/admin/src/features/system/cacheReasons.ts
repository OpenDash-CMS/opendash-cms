import type { PageCacheBypass } from '../../api/operations.ts';
import type { useI18n } from '../../i18n/index.tsx';

export function cacheReasons(__: ReturnType<typeof useI18n>['__']) {
  const reasons: Record<PageCacheBypass, string> = {
    disabled: __('Cache disabled'),
    mode: __('Site mode'),
    request: __('Request headers or query'),
    origin: __('Origin mismatch'),
    route: __('Excluded route'),
    commerce: __('Commerce enabled'),
    extension: __('Theme or plugin'),
    dynamic: __('Dynamic or changed content'),
    error: __('Cache error'),
    capacity: __('Cache limits'),
    timeout: __('Wait timed out'),
  };
  return reasons;
}

export function detailLabel(__: ReturnType<typeof useI18n>['__'], detail?: string) {
  switch (detail) {
    case 'unsupported_theme': return __('This version supports the original OpenDash Starter theme only.');
    case 'extension': return __('Check extension compatibility before caching public pages.');
    case 'commerce': return __('Leave caching off while the store is active.');
    case 'generation_changed': return __('The site changed during warmup. Try again after publishing.');
    default: return '';
  }
}
