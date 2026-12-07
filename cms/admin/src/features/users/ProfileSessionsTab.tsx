import React, { useCallback, useEffect, useState } from 'react';
import {
  listOwnSessions,
  revokeOtherOwnSessions,
  revokeOwnSession,
  type SessionSummary,
} from '../../api/users.ts';
import { useAdminConfirm } from '../../components/AdminConfirmProvider.tsx';
import { AdminAlert, AdminBadge, AdminButton, AdminEmptyState } from '../../components/AdminPrimitives.tsx';
import { formatSiteDateTime } from '../../i18n/format.ts';
import { useI18n } from '../../i18n/index.tsx';

export function SessionListTable({
  items,
  busy,
  canMutate,
  onRevoke,
}: {
  items: SessionSummary[];
  busy: boolean;
  canMutate: boolean;
  onRevoke: (session: SessionSummary) => void;
}) {
  const { __ } = useI18n();
  if (items.length === 0) {
    return <AdminEmptyState>{__("No active sessions found.")}</AdminEmptyState>;
  }
  return (
    <div className="overflow-x-auto rounded-xl border border-zinc-200 bg-white">
      <table className="w-full min-w-[540px] text-left text-sm">
        <thead className="border-b border-zinc-200 bg-zinc-50 text-xs font-semibold uppercase tracking-wider text-zinc-600">
          <tr>
            <th className="px-3 py-2">{__("Device / Session")}</th>
            <th className="px-3 py-2">{__("IP address")}</th>
            <th className="px-3 py-2">{__("Last active")}</th>
            <th className="px-3 py-2">{__("Expires")}</th>
            <th className="px-3 py-2">{__("Action")}</th>
          </tr>
        </thead>
        <tbody className="divide-y divide-zinc-100">
          {items.map(session => {
            const agent = session.user_agent?.trim() || __("Browser session");
            const ip = session.ip_address?.trim() || __("Unknown");
            return (
              <tr key={session.session_id} className="hover:bg-zinc-50/60">
                <td className="px-3 py-2.5">
                  <div className="flex flex-wrap items-center gap-1.5 font-medium text-zinc-900">
                    <span className="max-w-[220px] truncate" title={agent}>{agent}</span>
                    {session.is_current && <AdminBadge tone="success">{__("Current session")}</AdminBadge>}
                    {session.mfa_setup_only && <AdminBadge tone="warning">{__("2FA setup only")}</AdminBadge>}
                  </div>
                  <div className="mt-0.5 font-mono text-[11px] text-zinc-500">{session.session_id.slice(0, 12)}</div>
                </td>
                <td className="px-3 py-2.5 text-xs tabular-nums text-zinc-700">{ip}</td>
                <td className="px-3 py-2.5 text-xs tabular-nums text-zinc-600">{formatSiteDateTime(session.last_seen_at)}</td>
                <td className="px-3 py-2.5 text-xs tabular-nums text-zinc-600">{formatSiteDateTime(session.expires_at)}</td>
                <td className="px-3 py-2.5">
                  {session.is_current ? (
                    <span className="text-xs text-zinc-400">{__("Active")}</span>
                  ) : (
                    <AdminButton
                      type="button"
                      size="sm"
                      variant="danger"
                      data-testid="session-revoke-button"
                      data-session-id={session.session_id}
                      disabled={busy || !canMutate}
                      onClick={() => onRevoke(session)}
                    >
                      {__("Revoke")}
                    </AdminButton>
                  )}
                </td>
              </tr>
            );
          })}
        </tbody>
      </table>
    </div>
  );
}

export const ProfileSessionsTab: React.FC<{
  csrfToken: string | null;
  onApiError: (error: unknown, fallback: string) => void;
}> = ({ csrfToken, onApiError }) => {
  const { __ } = useI18n();
  const confirmAction = useAdminConfirm();
  const [items, setItems] = useState<SessionSummary[]>([]);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState('');
  const [error, setError] = useState('');

  const load = useCallback(async () => {
    setLoading(true);
    setError('');
    try {
      const data = await listOwnSessions();
      setItems(data.items);
    } catch (err) {
      const msg = err instanceof Error ? err.message : __("Could not load active sessions.");
      setError(msg);
      onApiError(err, msg);
    } finally {
      setLoading(false);
    }
  }, [onApiError, __]);

  useEffect(() => {
    void load();
  }, [load]);

  const handleRevoke = async (session: SessionSummary) => {
    if (!csrfToken || busy) return;
    if (!(await confirmAction(__("Sign out and revoke this session immediately?")))) return;
    setBusy(true);
    setError('');
    setNotice('');
    try {
      await revokeOwnSession(session.session_id, csrfToken);
      setNotice(__("Session revoked."));
      await load();
    } catch (err) {
      const msg = err instanceof Error ? err.message : __("Could not revoke session.");
      setError(msg);
      onApiError(err, msg);
    } finally {
      setBusy(false);
    }
  };

  const handleRevokeOthers = async () => {
    if (!csrfToken || busy) return;
    if (!(await confirmAction(__("Sign out all other devices and revoke personal API tokens?")))) return;
    setBusy(true);
    setError('');
    setNotice('');
    try {
      const res = await revokeOtherOwnSessions(csrfToken);
      setNotice(__("Signed out {{count}} other session(s).", { count: res.revoked_count }));
      await load();
    } catch (err) {
      const msg = err instanceof Error ? err.message : __("Could not sign out other devices.");
      setError(msg);
      onApiError(err, msg);
    } finally {
      setBusy(false);
    }
  };

  const otherCount = items.filter(s => !s.is_current).length;

  return (
    <div className="space-y-4" data-testid="profile-sessions-section">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <h3 className="text-sm font-semibold text-zinc-900">{__("Active sign-in sessions")}</h3>
          <p className="mt-0.5 text-xs text-zinc-500">
            {__("Review browsers and devices currently signed in to your account.")}
          </p>
        </div>
        <div className="flex flex-wrap gap-2">
          <AdminButton type="button" size="sm" variant="secondary" loading={loading} disabled={busy} onClick={() => void load()}>
            {__("Refresh")}
          </AdminButton>
          <AdminButton
            type="button"
            size="sm"
            variant="danger"
            data-testid="revoke-other-sessions"
            disabled={busy || loading || otherCount === 0 || !csrfToken}
            onClick={() => void handleRevokeOthers()}
          >
            {__("Sign out all other devices")}
          </AdminButton>
        </div>
      </div>
      {notice && <AdminAlert tone="success">{notice}</AdminAlert>}
      {error && <AdminAlert tone="error">{error}</AdminAlert>}
      {loading && items.length === 0 ? (
        <p className="text-sm text-zinc-500">{__("Loading active sessions...")}</p>
      ) : (
        <SessionListTable items={items} busy={busy} canMutate={Boolean(csrfToken)} onRevoke={handleRevoke} />
      )}
    </div>
  );
};
