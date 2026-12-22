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
