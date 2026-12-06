import React, { useCallback, useEffect, useState } from 'react';
import {
  listUserSessions,
  revokeAllUserSessions,
  revokeUserSession,
  type UserSummary,
} from '../../api/auth.ts';
import type { SessionSummary } from '../../api/users.ts';
import { useAdminConfirm } from '../../components/AdminConfirmProvider.tsx';
import { AdminAlert, AdminButton } from '../../components/AdminPrimitives.tsx';
import { ModalDialog } from '../../components/ModalDialog.tsx';
import { useI18n } from '../../i18n/index.tsx';
import { SessionListTable } from './ProfileSessionsTab.tsx';

export const UserSessionsModal: React.FC<{
  target: UserSummary | null;
  currentUserId: number | null;
  csrfToken: string | null;
  onClose: () => void;
  onOwnSessionsRevoked: () => void;
  onApiError: (error: unknown, fallback: string) => void;
}> = ({ target, currentUserId, csrfToken, onClose, onOwnSessionsRevoked, onApiError }) => {
  const { __ } = useI18n();
  const confirmAction = useAdminConfirm();
  const [items, setItems] = useState<SessionSummary[]>([]);
  const [loading, setLoading] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const [notice, setNotice] = useState('');

  const load = useCallback(async () => {
    if (!target) return;
    setLoading(true);
    setError('');
    try {
      const data = await listUserSessions(target.id);
      setItems(data.items);
    } catch (err) {
      const msg = err instanceof Error ? err.message : __("Could not load user sessions.");
      setError(msg);
      onApiError(err, msg);
    } finally {
      setLoading(false);
    }
  }, [target, onApiError, __]);

  useEffect(() => {
    if (target) {
      setNotice('');
      void load();
    }
  }, [target, load]);

  if (!target) return null;

  const handleRevoke = async (session: SessionSummary) => {
    if (!csrfToken || busy) return;
    if (!(await confirmAction(__("Revoke this session for {{username}}?", { username: target.username })))) return;
    setBusy(true);
    setError('');
    setNotice('');
    try {
      await revokeUserSession(target.id, session.session_id, csrfToken);
      setNotice(__("Session revoked."));
      await load();
    } catch (err) {
      const msg = err instanceof Error ? err.message : __("Could not revoke user session.");
      setError(msg);
      onApiError(err, msg);
    } finally {
      setBusy(false);
    }
  };

  const handleRevokeAll = async () => {
    if (!csrfToken || busy) return;
    if (!(await confirmAction(__("Revoke all sessions and API tokens for {{username}}?", { username: target.username })))) return;
    setBusy(true);
    setError('');
    setNotice('');
    try {
      const res = await revokeAllUserSessions(target.id, csrfToken);
      if (target.id === currentUserId) {
        onClose();
        onOwnSessionsRevoked();
        return;
      }
      setNotice(__("Revoked {{count}} active session(s).", { count: res.revoked_count }));
      await load();
    } catch (err) {
      const msg = err instanceof Error ? err.message : __("Could not revoke user sessions.");
      setError(msg);
      onApiError(err, msg);
    } finally {
      setBusy(false);
    }
  };

  return (
    <ModalDialog
      testId="user-sessions-dialog"
      title={__("Active sessions for {{username}}", { username: target.username })}
      busy={busy}
      onClose={onClose}
    >
      <div className="space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <h3 className="text-base font-semibold text-zinc-950">
            {__("Sessions: {{username}}", { username: target.username })}
          </h3>
          <div className="flex flex-wrap gap-2">
            <AdminButton
              type="button"
              size="sm"
              variant="danger"
              data-testid="admin-revoke-all-sessions"
              disabled={busy || loading || items.length === 0 || !csrfToken}
              onClick={() => void handleRevokeAll()}
            >
              {__("Revoke all sessions")}
            </AdminButton>
            <AdminButton type="button" size="sm" variant="ghost" disabled={busy} onClick={onClose}>
              {__("Close")}
            </AdminButton>
          </div>
        </div>
        {notice && <AdminAlert tone="success">{notice}</AdminAlert>}
        {error && <AdminAlert tone="error">{error}</AdminAlert>}
        {loading ? (
          <p className="text-sm text-zinc-500">{__("Loading active sessions...")}</p>
        ) : (
          <SessionListTable items={items} busy={busy} canMutate={Boolean(csrfToken)} onRevoke={handleRevoke} />
        )}
      </div>
    </ModalDialog>
  );
};
