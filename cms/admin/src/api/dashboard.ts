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

export function getSiteContext(
  signal?: AbortSignal,
): Promise<{ site_title: string; timezone: string; date_format: string; time_format: string }> {
  return requestJson('/api/admin/site-context', { signal, defaultErrorMessage: __('Could not load site context.') });
}
