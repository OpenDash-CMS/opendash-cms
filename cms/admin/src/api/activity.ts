import { __ } from '../i18n/index.tsx';
import { requestJson } from './client.ts';

export type ActivityActorType = 'user' | 'agent' | 'anonymous' | 'system';
export type ActivityChannel = 'admin_ui' | 'api_v1' | 'mcp' | 'system';
export type ActivityCategory = 'auth' | 'content' | 'studio' | 'media' | 'settings' | 'plugins' | 'system';
export type ActivityOutcome = 'ok' | 'denied' | 'error';

export interface ActivityLogItem {
  id: number;
  created_at: string;
  actor_type: ActivityActorType;
  actor_user_id: number | null;
  actor_label: string;
  token_id: string | null;
  token_prefix: string | null;
  channel: ActivityChannel;
  category: ActivityCategory;
  action: string;
  target_type: string | null;
  target_id: string | null;
  target_title: string | null;
  locale: string | null;
  outcome: ActivityOutcome;
  http_status: number;
  ip_address: string | null;
  meta_json: string | null;
}

export interface ActivityListResponse {
  items: ActivityLogItem[];
  total: number;
  limit: number;
  offset: number;
}

export interface ActivityListParams {
  limit?: number;
  offset?: number;
  actor_type?: string;
  category?: string;
  q?: string;
  from?: string;
  to?: string;
}

export function listActivityLogs(
  params: ActivityListParams = {},
  signal?: AbortSignal,
): Promise<ActivityListResponse> {
  const qs = new URLSearchParams();
  if (params.limit != null) qs.set('limit', String(params.limit));
  if (params.offset != null) qs.set('offset', String(params.offset));
  if (params.actor_type) qs.set('actor_type', params.actor_type);
  if (params.category) qs.set('category', params.category);
  if (params.q) qs.set('q', params.q);
  if (params.from) qs.set('from', params.from);
  if (params.to) qs.set('to', params.to);
  const query = qs.toString();
  const url = query ? `/api/admin/activity?${query}` : '/api/admin/activity';
  return requestJson<ActivityListResponse>(url, {
    signal,
    defaultErrorMessage: __('Could not load activity history.'),
  });
}
