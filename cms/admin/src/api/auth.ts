import { __, _x } from '../i18n/index.tsx';
import { AdminI18nBootstrap, AuthResponse, LoginOutcome, TwoFactorPolicy } from '../types.ts';
import { requestJson, requestText } from './client.ts';
import type { SessionSummary } from './users.ts';

export type UserRole = 'admin' | 'editor';
export interface UserSummary {
  id: number;
  username: string;
  role: UserRole;
  email?: string | null;
  totp_enabled?: boolean;
  version: number;
  created_at: string;
}
export interface UserPage {
  items: UserSummary[];
  total: number;
}
export interface AuthSecurityPolicyResponse {
  two_factor_policy: TwoFactorPolicy;
  version: number;
}

export async function getAuthMe(signal?: AbortSignal): Promise<AuthResponse> {
  return requestJson<AuthResponse>('/auth/me', {
    signal,
    method: 'GET',
    defaultErrorMessage: __("You are not signed in."),
  });
}

export async function setupAdmin(username: string, password: string, email?: string | null): Promise<void> {
  await requestText('/auth/setup', {
    method: 'POST',
    contentType: 'application/json',
    body: JSON.stringify({
      username,
      password,
      ...(email?.trim() ? { email: email.trim() } : {}),
    }),
    defaultErrorMessage: __("Could not set up the administrator."),
  });
}

export async function login(username: string, password: string): Promise<LoginOutcome> {
  return requestJson<LoginOutcome>('/auth/login', {
    method: 'POST',
    contentType: 'application/json',
    body: JSON.stringify({ username, password }),
    defaultErrorMessage: __("Could not sign in."),
  });
}

export async function verifyLogin2fa(challengeToken: string, code: string): Promise<AuthResponse> {
  return requestJson<AuthResponse>('/auth/login/2fa', {
    method: 'POST',
    contentType: 'application/json',
    body: JSON.stringify({ challenge_token: challengeToken, code }),
    defaultErrorMessage: __("Could not verify two-factor code."),
  });
}

export async function requestPasswordReset(identifier: string): Promise<{ message: string }> {
  return requestJson<{ message: string }>('/auth/password-reset/request', {
    method: 'POST',
    contentType: 'application/json',
    body: JSON.stringify({ identifier }),
    defaultErrorMessage: __("Could not request password reset."),
  });
}

export async function confirmPasswordReset(token: string, newPassword: string): Promise<{ message: string }> {
  return requestJson<{ message: string }>('/auth/password-reset/confirm', {
    method: 'POST',
    contentType: 'application/json',
    body: JSON.stringify({ token, new_password: newPassword }),
    defaultErrorMessage: __("Could not reset password."),
  });
}

export async function logout(csrfToken: string | null): Promise<void> {
  await requestText('/auth/logout', {
    method: 'POST',
    csrfToken,
    defaultErrorMessage: __("Could not sign out."),
  });
}

export function listUsers(limit: number, offset: number, filters: { q?: string; role?: UserRole | ''; signal?: AbortSignal } = {}): Promise<UserPage> {
  const query = new URLSearchParams({ limit: String(limit), offset: String(offset) });
  if (filters.q?.trim()) query.set('q', filters.q.trim());
  if (filters.role) query.set('role', filters.role);
  return requestJson<UserPage>(`/api/admin/users?${query}`, {
    signal: filters.signal,
    defaultErrorMessage: _x("Could not load users.", "api.auth"),
  });
}

export function createUser(username: string, password: string, role: UserRole, csrfToken: string, email?: string | null): Promise<UserSummary> {
  return requestJson<UserSummary>('/api/admin/users', {
    method: 'POST', contentType: 'application/json', csrfToken,
    body: JSON.stringify({
      username,
      password,
      role,
      ...(email?.trim() ? { email: email.trim() } : {}),
    }),
    defaultErrorMessage: __("Could not create the user."),
  });
}

export function updateUser(id: number, version: number, changes: { username?: string; role?: UserRole; email?: string | null }, csrfToken: string): Promise<UserSummary> {
  return requestJson<UserSummary>('/api/admin/users/' + id, {
    method: 'PATCH', contentType: 'application/json', csrfToken, ifMatchVersion: version,
    body: JSON.stringify(changes),
    defaultErrorMessage: __("Could not update the user."),
  });
}

export function resetUserPassword(id: number, version: number, password: string, csrfToken: string): Promise<UserSummary> {
  return requestJson<UserSummary>('/api/admin/users/' + id + '/password', {
    method: 'POST', contentType: 'application/json', csrfToken, ifMatchVersion: version,
    body: JSON.stringify({ password }),
    defaultErrorMessage: __("Could not reset the password."),
  });
}

export async function removeUser(id: number, version: number, csrfToken: string): Promise<void> {
  await requestText('/api/admin/users/' + id, {
    method: 'DELETE', csrfToken, ifMatchVersion: version,
    defaultErrorMessage: __("Could not delete the account."),
  });
}

export function listUserSessions(userId: number): Promise<{ items: SessionSummary[] }> {
  return requestJson<{ items: SessionSummary[] }>(`/api/admin/users/${userId}/sessions`, {
    defaultErrorMessage: __("Could not load user sessions."),
  });
}

export async function revokeUserSession(userId: number, sessionId: string, csrfToken: string): Promise<void> {
  await requestText(`/api/admin/users/${userId}/sessions/${encodeURIComponent(sessionId)}`, {
    method: 'DELETE',
    csrfToken,
    defaultErrorMessage: __("Could not revoke user session."),
  });
}

export function revokeAllUserSessions(userId: number, csrfToken: string): Promise<{ revoked_count: number }> {
  return requestJson<{ revoked_count: number }>(`/api/admin/users/${userId}/sessions/revoke-all`, {
    method: 'POST',
    csrfToken,
    defaultErrorMessage: __("Could not revoke user sessions."),
  });
}

export function adminResetUser2fa(userId: number, version: number, adminCurrentPassword: string, csrfToken: string): Promise<UserSummary> {
  return requestJson<UserSummary>(`/api/admin/users/${userId}/2fa/reset`, {
    method: 'POST',
    csrfToken,
    ifMatchVersion: version,
    contentType: 'application/json',
    body: JSON.stringify({ admin_current_password: adminCurrentPassword }),
    defaultErrorMessage: __("Could not reset two-factor authentication."),
  });
}

export function getAuthSecurityPolicy(signal?: AbortSignal): Promise<AuthSecurityPolicyResponse> {
  return requestJson<AuthSecurityPolicyResponse>('/api/admin/settings/auth-security', {
    signal,
    defaultErrorMessage: __("Could not load authentication security policy."),
  });
}

export function saveAuthSecurityPolicy(policy: TwoFactorPolicy, version: number, csrfToken: string): Promise<AuthSecurityPolicyResponse> {
  return requestJson<AuthSecurityPolicyResponse>('/api/admin/settings/auth-security', {
    method: 'PUT',
    csrfToken,
    ifMatchVersion: version,
    contentType: 'application/json',
    body: JSON.stringify({ two_factor_policy: policy }),
    defaultErrorMessage: __("Could not save authentication security policy."),
  });
}

export interface AdminApiTokenSummary {
  id: string;
  user_id: number;
  username: string;
  name: string;
  token_prefix: string;
  scopes: string[];
  last_used_at: string | null;
  expires_at: string | null;
  revoked_at: string | null;
  created_at: string;
}

export interface CreatedApiTokenResponse extends AdminApiTokenSummary {
  token: string;
}

export function listApiTokens(): Promise<{ items: AdminApiTokenSummary[] }> {
  return requestJson<{ items: AdminApiTokenSummary[] }>('/api/admin/tokens', {
    defaultErrorMessage: __('Could not load API tokens.'),
  });
}

export interface ApiAuditEntry {
  timestamp: string;
  token_id: string;
  token_prefix: string;
  method: string;
  target: string;
  status: number;
  outcome: string;
}

export function listApiAuditLogs(limit = 50): Promise<{ items: ApiAuditEntry[] }> {
  return requestJson<{ items: ApiAuditEntry[] }>(`/api/admin/tokens/audit-logs?limit=${limit}`, {
    defaultErrorMessage: __('Could not load API audit logs.'),
  });
}

export function createApiToken(
  name: string,
  expiresDays: number | null,
  csrfToken: string,
  options?: { preset?: string; scopes?: string[] },
): Promise<CreatedApiTokenResponse> {
  return requestJson<CreatedApiTokenResponse>('/api/admin/tokens', {
    method: 'POST',
    contentType: 'application/json',
    csrfToken,
    body: JSON.stringify({
      name,
      expires_days: expiresDays,
      ...(options?.preset ? { preset: options.preset } : {}),
      ...(options?.scopes ? { scopes: options.scopes } : {}),
    }),
    defaultErrorMessage: __('Could not create API token.'),
  });
}

export async function revokeApiToken(id: string, csrfToken: string): Promise<void> {
  await requestText('/api/admin/tokens/' + encodeURIComponent(id), {
    method: 'DELETE',
    csrfToken,
    defaultErrorMessage: __('Could not revoke API token.'),
  });
}

export type { AdminI18nBootstrap, CmsLocaleOption } from '../types.ts';

export function getAdminI18nBootstrap(signal?: AbortSignal): Promise<AdminI18nBootstrap> {
  return requestJson<AdminI18nBootstrap>('/api/i18n/admin', {
    signal,
    defaultErrorMessage: __("Could not load the CMS language settings."),
  });
}

export type AdminLoginSlotMode = 'login' | 'setup' | 'forgot_password' | 'reset_password' | 'mfa';
export type AdminLoginSlotPosition = 'before_form' | 'after_form' | 'footer';
export type AdminSlotTone = 'info' | 'success' | 'warning' | 'error';
export type AdminLoginSlotButtonVariant = 'secondary' | 'ghost';

export interface AdminLoginCredential {
  label: string;
  username: string;
  password?: string | null;
  role_badge?: string | null;
  allow_copy: boolean;
  allow_quick_fill: boolean;
}

export interface AdminLoginFact {
  label: string;
  value: string;
  copyable: boolean;
}

export interface AdminSlotLink {
  label: string;
  href: string;
}

export type AdminLoginSlotItemView =
  | {
      kind: 'callout';
      owner_kind: 'plugin' | 'theme';
      owner_id: string;
      external_host?: string | null;
      position: AdminLoginSlotPosition;
      tone: AdminSlotTone;
      title?: string | null;
      message?: string | null;
      credentials: AdminLoginCredential[];
      facts: AdminLoginFact[];
      link?: AdminSlotLink | null;
    }
  | {
      kind: 'link_button';
      owner_kind: 'plugin' | 'theme';
      owner_id: string;
      external_host?: string | null;
      position: AdminLoginSlotPosition;
      label: string;
      href: string;
      variant: AdminLoginSlotButtonVariant;
    }
  | {
      kind: 'text';
      owner_kind: 'plugin' | 'theme';
      owner_id: string;
      external_host?: string | null;
      position: AdminLoginSlotPosition;
      text: string;
    };

export interface LoginSlotsResponse {
  items: AdminLoginSlotItemView[];
}

export interface AdminNoticeView {
  owner_kind: 'plugin' | 'theme';
  owner_id: string;
  id: string;
  tone: AdminSlotTone;
  title?: string | null;
  message: string;
  dismissible: boolean;
  link?: AdminSlotLink | null;
  action_id?: string | null;
  action_label?: string | null;
}

export type AdminShellSlotPosition = 'topbar_start' | 'topbar_end' | 'sidebar_footer';
export type AdminShellSlotTone = 'neutral' | 'success' | 'warning' | 'danger';

export interface AdminShellSlotView {
  owner_kind: 'plugin' | 'theme';
  owner_id: string;
  id: string;
  position: AdminShellSlotPosition;
  tone: AdminShellSlotTone;
  label: string;
  tooltip?: string | null;
  href?: string | null;
}

export interface AdminUiSlotsResponse {
  notices: AdminNoticeView[];
  shell_slots: AdminShellSlotView[];
}

export function getAuthLoginSlots(
  mode: AdminLoginSlotMode,
  signal?: AbortSignal,
): Promise<LoginSlotsResponse> {
  return requestJson<LoginSlotsResponse>(
    `/api/auth/login-slots?mode=${encodeURIComponent(mode)}`,
    {
      signal,
      defaultErrorMessage: __("Could not load sign-in helper slots."),
    },
  );
}

export function getAdminUiSlots(
  view: string,
  typeKey?: string | null,
  signal?: AbortSignal,
): Promise<AdminUiSlotsResponse> {
  const params = new URLSearchParams({ view });
  if (typeKey) params.set('type_key', typeKey);
  return requestJson<AdminUiSlotsResponse>(`/api/admin/ui-slots?${params.toString()}`, {
    signal,
    defaultErrorMessage: __("Could not load Admin extension slots."),
  });
}
