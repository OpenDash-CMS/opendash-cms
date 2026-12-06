import { __ } from '../i18n/index.tsx';
import { requestJson, requestText } from './client.ts';
import type { Role, TwoFactorPolicy } from '../types.ts';

export interface UserProfile {
  id: number;
  username: string;
  role: Role;
  email?: string | null;
  totp_enabled?: boolean;
  version: number;
  created_at?: string;
}

export interface UpdateProfileInput {
  username?: string;
  email?: string | null;
  current_password?: string;
  new_password?: string;
}

export interface SessionSummary {
  session_id: string;
  ip_address: string | null;
  user_agent: string | null;
  created_at: string;
  last_seen_at: string;
  expires_at: string;
  is_current: boolean;
  mfa_setup_only: boolean;
}

export interface ProfileSessionsResponse {
  current_session_id: string;
  items: SessionSummary[];
}

export interface TwoFactorStatusResponse {
  enabled: boolean;
  confirmed_at: string | null;
  recovery_codes_remaining: number;
  policy: TwoFactorPolicy;
  setup_required: boolean;
}

export interface TwoFactorSetupResponse {
  secret_base32: string;
  otpauth_uri: string;
  qr_svg: string;
}

export interface TwoFactorConfirmResponse {
  enabled: boolean;
  recovery_codes: string[];
}

export function getProfile(): Promise<UserProfile> {
  return requestJson('/api/admin/profile', {
    defaultErrorMessage: __("Could not load your profile."),
  });
}

export function updateProfile(
  version: number,
  input: UpdateProfileInput,
  csrfToken: string,
): Promise<UserProfile> {
  return requestJson('/api/admin/profile', {
    method: 'PUT',
    csrfToken,
    ifMatchVersion: version,
    contentType: 'application/json',
    body: JSON.stringify(input),
    defaultErrorMessage: __("Could not update your profile."),
  });
}

export function listOwnSessions(): Promise<ProfileSessionsResponse> {
  return requestJson('/api/admin/profile/sessions', {
    defaultErrorMessage: __("Could not load active sessions."),
  });
}

export async function revokeOwnSession(sessionId: string, csrfToken: string): Promise<void> {
  await requestText(`/api/admin/profile/sessions/${encodeURIComponent(sessionId)}`, {
    method: 'DELETE',
    csrfToken,
    defaultErrorMessage: __("Could not revoke session."),
  });
}

export function revokeOtherOwnSessions(csrfToken: string): Promise<{ revoked_count: number }> {
  return requestJson('/api/admin/profile/sessions/revoke-others', {
    method: 'POST',
    csrfToken,
    defaultErrorMessage: __("Could not sign out other devices."),
  });
}

export function getOwn2faStatus(): Promise<TwoFactorStatusResponse> {
  return requestJson('/api/admin/profile/2fa', {
    defaultErrorMessage: __("Could not load two-factor authentication status."),
  });
}

export function startOwn2faSetup(currentPassword: string, csrfToken: string): Promise<TwoFactorSetupResponse> {
  return requestJson('/api/admin/profile/2fa/setup', {
    method: 'POST',
    csrfToken,
    contentType: 'application/json',
    body: JSON.stringify({ current_password: currentPassword }),
    defaultErrorMessage: __("Could not start two-factor setup."),
  });
}

export function confirmOwn2faSetup(code: string, csrfToken: string): Promise<TwoFactorConfirmResponse> {
  return requestJson('/api/admin/profile/2fa/confirm', {
    method: 'POST',
    csrfToken,
    contentType: 'application/json',
    body: JSON.stringify({ code }),
    defaultErrorMessage: __("Could not confirm two-factor code."),
  });
}

export function disableOwn2fa(currentPassword: string, code: string, csrfToken: string): Promise<{ enabled: boolean }> {
  return requestJson('/api/admin/profile/2fa/disable', {
    method: 'POST',
    csrfToken,
    contentType: 'application/json',
    body: JSON.stringify({ current_password: currentPassword, code }),
    defaultErrorMessage: __("Could not disable two-factor authentication."),
  });
}

export function regenerateOwnRecoveryCodes(currentPassword: string, code: string, csrfToken: string): Promise<{ recovery_codes: string[] }> {
  return requestJson('/api/admin/profile/2fa/recovery-codes/regenerate', {
    method: 'POST',
    csrfToken,
    contentType: 'application/json',
    body: JSON.stringify({ current_password: currentPassword, code }),
    defaultErrorMessage: __("Could not regenerate recovery codes."),
  });
}
