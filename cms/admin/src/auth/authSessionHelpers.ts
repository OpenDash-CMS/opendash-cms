import type { LoginMfaChallengeResponse, LoginOutcome } from '../types.ts';
import type { AdminView, ParsedRoute } from '../shell/router.ts';

function draftParam(hash: string): string | null {
  const q = hash.split('?')[1];
  return q ? new URLSearchParams(q).get('draft') : null;
}

export function normalizeEditorHash(hash: string): string {
  const normalized = hash.startsWith('#') ? hash : '#' + hash;
  if (!/^#\/(posts|pages|cpt\/[a-zA-Z0-9_-]+)\/new(?:\?|$)/.test(normalized)) return normalized;
  if (draftParam(normalized)) return normalized;
  const [path, search] = normalized.split('?');
  const params = new URLSearchParams(search ?? '');
  params.set('draft', `${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 12)}`);
  return `${path}?${params.toString()}`;
}

export function editorIdentity(route: ParsedRoute, hash: string): string | null {
  if (!['posts', 'pages', 'cpt'].includes(route.view) || !['edit', 'new'].includes(route.sub)) return null;
  const typeKey = route.view === 'posts' ? 'post' : route.view === 'pages' ? 'page' : route.typeKey;
  if (!typeKey) return null;
  if (route.sub === 'edit' && route.entryId != null) return `${typeKey}:${route.entryId}`;
  const uuid = draftParam(hash);
  return uuid ? `${typeKey}:new:${uuid}` : null;
}

export function studioIdentity(route: ParsedRoute): string | null {
  if (route.view === 'studio') return 'studio-mode1';
  if (route.view === 'studio-entry') return `studio-entry:${route.typeKey ?? ''}:${route.entryId ?? ''}`;
  return null;
}

export function isMfaChallengeOutcome(outcome: LoginOutcome): outcome is LoginMfaChallengeResponse {
  return Boolean('mfa_required' in outcome && outcome.mfa_required && 'challenge_token' in outcome);
}

export function isGuestAllowedHash(target: string, view: AdminView): boolean {
  return view === 'dashboard' || view === 'forgot-password' || view === 'reset-password' || target === '#/dashboard';
}

export function scrubResetTokenFromUrl(): void {
  if (typeof window === 'undefined') return;
  if (window.location.hash.startsWith('#/reset-password') && window.location.hash.includes('?')) {
    window.history.replaceState(
      window.history.state,
      '',
      window.location.pathname + window.location.search + '#/reset-password',
    );
  }
}

export function mandatoryTwoFactorTargetHash(
  route: ParsedRoute,
  totpSetupRequired: boolean,
): string | null {
  if (!totpSetupRequired) return null;
  if (route.view === 'profile' && (route.tab === 'security' || route.tab === 'sessions')) {
    return null;
  }
  return '#/users/profile?tab=security';
}

