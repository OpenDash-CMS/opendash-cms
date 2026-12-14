import { requestJson } from './client.ts';
import { __ } from '../i18n/index.tsx';
import type { AuditReport } from '../features/themes/auditPages.ts';
import type { ThemeRevisionSummary } from './themes.ts';

export function auditTheme(
  theme: ThemeRevisionSummary,
  csrfToken: string,
  cursor: string | null,
  signal: AbortSignal,
) {
  return requestJson<AuditReport>(`/api/v1/themes/${encodeURIComponent(theme.theme_id)}/audit`, {
    method: 'POST',
    csrfToken,
    signal,
    contentType: 'application/json',
    body: JSON.stringify({ revision_id: theme.revision_id, inventory_page: cursor ? { cursor } : {} }),
    defaultErrorMessage: __('Could not check this theme.'),
  });
}

export const starterLimit = 24 * 1024 * 1024;
export interface StarterPlan {
  creates: string[];
  conflicts: string[];
  applied: boolean;
  preview_token?: string;
  expires_in_seconds?: number;
}
export function starter(
  theme: ThemeRevisionSummary,
  version: number,
  blueprint: unknown,
  csrfToken: string,
  preview?: string,
) {
  const expected_selection = { revision_id: theme.revision_id, digest: theme.revision_digest, version };
  const body = JSON.stringify({
    expected_selection,
    blueprint,
    apply: preview !== undefined,
    preview_token: preview,
  });
  if (new TextEncoder().encode(body).length > starterLimit)
    throw Error(__('The starter request exceeds 24 MiB.'));
  return requestJson<StarterPlan>(`/api/v1/themes/${encodeURIComponent(theme.theme_id)}/starter`, {
    method: 'POST',
    contentType: 'application/json',
    body,
    csrfToken,
    defaultErrorMessage: __('Could not import starter content.'),
  });
}
