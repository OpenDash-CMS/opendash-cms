import { __ } from '../i18n/index.tsx';
import { requestJson, requestText } from './client.ts';

export interface OAuthAuthorizeContext {
  client_id: string;
  client_name: string;
  redirect_uri: string;
  redirect_origin: string;
  scopes: string[];
  state: string | null;
  code_challenge: string;
  resource: string | null;
  high_risk_theme_code: boolean;
  high_risk_plugin_code?: boolean;
}

export interface OAuthClientSummary {
  client_id: string;
  client_name: string;
  redirect_uris: string[];
  token_endpoint_auth_method: string;
  grant_types: string[];
  scopes: string[];
  created_at: string;
  revoked_at: string | null;
}

export function getOAuthAuthorizeContext(rawQuery: string): Promise<OAuthAuthorizeContext> {
  const clean = rawQuery.startsWith('?') ? rawQuery.slice(1) : rawQuery;
  return requestJson<OAuthAuthorizeContext>(`/api/admin/oauth/authorize/context?${clean}`, {
    method: 'GET',
    defaultErrorMessage: __('Could not load OAuth authorization request.'),
  });
}

export function submitOAuthAuthorizeDecision(
  payload: {
    client_id: string;
    redirect_uri: string;
    code_challenge: string;
    scopes: string[];
    state: string | null;
    resource: string | null;
    approve: boolean;
  },
  csrfToken: string,
): Promise<{ redirect_to: string }> {
  return requestJson<{ redirect_to: string }>('/api/admin/oauth/authorize/decision', {
    method: 'POST',
    contentType: 'application/json',
    csrfToken,
    body: JSON.stringify(payload),
    defaultErrorMessage: __('Could not complete OAuth authorization.'),
  });
}

export function listOAuthClients(): Promise<{ items: OAuthClientSummary[] }> {
  return requestJson<{ items: OAuthClientSummary[] }>('/api/admin/oauth/clients', {
    method: 'GET',
    defaultErrorMessage: __('Could not load connected OAuth apps.'),
  });
}

export async function revokeOAuthClient(clientId: string, csrfToken: string): Promise<void> {
  await requestText(`/api/admin/oauth/clients/${encodeURIComponent(clientId)}`, {
    method: 'DELETE',
    csrfToken,
    defaultErrorMessage: __('Could not revoke OAuth app.'),
  });
}
