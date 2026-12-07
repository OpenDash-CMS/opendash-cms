import type { SitemapIndexStatus } from '../../api/seoAuthoring.ts';

export interface SitemapPollingState {
  active: boolean;
  visible: boolean;
  status: SitemapIndexStatus | null;
  rebuilding: boolean;
}

/** Poll sitemap index status only while visible, active, and busy or dirty. */
export function shouldPollSitemapStatus(params: SitemapPollingState): boolean {
  if (!params.active || !params.visible) return false;
  if (params.rebuilding || params.status === null) return true;
  return params.status.phase !== 'ready' || params.status.dirty_count > 0;
}
