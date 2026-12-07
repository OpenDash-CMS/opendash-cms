import React, { useCallback, useEffect, useRef, useState } from 'react';
import {
  adminResetUser2fa,
  createUser,
  listUsers,
  removeUser,
  resetUserPassword,
  updateUser,
  type UserRole,
  type UserSummary,
} from '../../api/auth.ts';
import { ApiClientError } from '../../api/client.ts';
import { useAdminConfirm } from '../../components/AdminConfirmProvider.tsx';
import {
  ADMIN_CONTROL_CLASS,
  ADMIN_TOOLBAR_INPUT_CLASS,
  ADMIN_TOOLBAR_SELECT_CLASS,
  AdminAlert,
  AdminBadge,
  AdminButton,
  AdminEmptyState,
  AdminPageHeader,
} from '../../components/AdminPrimitives.tsx';
import { useI18n } from '../../i18n/index.tsx';
import { Reset2faModal, UserAccountModals } from './UserAccountModals.tsx';
import { UserPasswordFields } from './UserPasswordFields.tsx';
import { UserRowActionsMenu } from './UserRowActionsMenu.tsx';
import {
  fetchAllMatchingUsers,
  filterAndSortUsers,
  loadUserForReview,
  userCreatedAt,
  type TwoFaFilter,
  type UserSortBy,
} from './userAccountHelpers.ts';
import { UserSessionsModal } from './UserSessionsModal.tsx';

interface UsersPanelProps {
  mode?: 'list' | 'new';
  onDirtyChange?: (dirty: boolean) => void;
  csrfToken: string | null;
  currentUserId: number | null;
  onApiError: (error: unknown, fallback: string) => void;
  onOwnAccountChanged: () => void;
}

const PAGE_SIZE = 20;

export const UsersPanel: React.FC<UsersPanelProps> = ({
  mode = 'list',
  csrfToken,
  currentUserId,
  onDirtyChange,
  onApiError,
  onOwnAccountChanged,
}) => {
  const confirmActionMessage = useAdminConfirm();
  const { __, _x, _n } = useI18n();
  const [users, setUsers] = useState<UserSummary[]>([]);
  const [total, setTotal] = useState(0);
  const [page, setPage] = useState(0);
  const [search, setSearch] = useState('');
  const [role, setRole] = useState<UserRole | ''>('');
  const [twoFaFilter, setTwoFaFilter] = useState<TwoFaFilter>('');
  const [sortBy, setSortBy] = useState<UserSortBy>('id_asc');
  const [filters, setFilters] = useState<{ q: string; role: UserRole | ''; twoFaFilter: TwoFaFilter; sortBy: UserSortBy }>({
    q: '',
    role: '',
    twoFaFilter: '',
    sortBy: 'id_asc',
  });
  const pendingFilters =
    search.trim() !== filters.q || role !== filters.role || twoFaFilter !== filters.twoFaFilter || sortBy !== filters.sortBy;

  useEffect(() => {
    const timer = window.setTimeout(() => {
      setFilters({ q: search.trim(), role, twoFaFilter, sortBy });
      setPage(0);
    }, 300);
    return () => window.clearTimeout(timer);
  }, [search, role, twoFaFilter, sortBy]);

  const [loading, setLoading] = useState(false);
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState('');
  const [error, setError] = useState('');
  const [newUsername, setNewUsername] = useState('');
  const [newEmail, setNewEmail] = useState('');
  const [newPassword, setNewPassword] = useState('');
  const [newConfirmation, setNewConfirmation] = useState('');
  const [newRole, setNewRole] = useState<UserRole>('editor');
  const [editing, setEditing] = useState<UserSummary | null>(null);
  const [editUsername, setEditUsername] = useState('');
  const [editEmail, setEditEmail] = useState('');
  const [editRole, setEditRole] = useState<UserRole>('editor');
  const [resetting, setResetting] = useState<UserSummary | null>(null);
  const [resetPassword, setResetPassword] = useState('');
  const [resetConfirmation, setResetConfirmation] = useState('');
  const [sessionsTarget, setSessionsTarget] = useState<UserSummary | null>(null);
  const [reset2faTarget, setReset2faTarget] = useState<UserSummary | null>(null);
  const [reset2faPassword, setReset2faPassword] = useState('');
  const [conflict, setConflict] = useState(false);
  const refreshSeq = useRef(0);

  const newFormDirty = Boolean(newUsername || newEmail || newPassword || newConfirmation || newRole !== 'editor');
  const formDirty = Boolean(
    newFormDirty ||
      (editing && (editUsername !== editing.username || editEmail.trim() !== (editing.email ?? '') || editRole !== editing.role)) ||
      resetPassword ||
      resetConfirmation ||
      reset2faPassword,
  );
  useEffect(() => { onDirtyChange?.(formDirty); }, [formDirty, onDirtyChange]);
  useEffect(() => () => onDirtyChange?.(false), [onDirtyChange]);

  const refresh = useCallback(async (signal?: AbortSignal) => {
    if (!csrfToken || currentUserId === null) return;
    const sequence = ++refreshSeq.current;
    setLoading(true);
    try {
      const clientFilterOrSort = filters.twoFaFilter !== '' || filters.sortBy !== 'id_asc';
      if (!clientFilterOrSort) {
        const result = await listUsers(PAGE_SIZE, page * PAGE_SIZE, { q: filters.q, role: filters.role, signal });
        if (sequence !== refreshSeq.current) return;
        setUsers(result.items);
        setTotal(result.total);
        if (page > 0 && page * PAGE_SIZE >= result.total) {
          setPage(Math.max(0, Math.ceil(result.total / PAGE_SIZE) - 1));
        }
      } else {
        const all = await fetchAllMatchingUsers({ q: filters.q, role: filters.role, signal });
        if (sequence !== refreshSeq.current) return;
        const filtered = filterAndSortUsers(all, { twoFaFilter: filters.twoFaFilter, sortBy: filters.sortBy });
        const maxPage = Math.max(0, Math.ceil(filtered.length / PAGE_SIZE) - 1);
        const safePage = Math.min(page, maxPage);
        if (safePage !== page) setPage(safePage);
        setTotal(filtered.length);
        setUsers(filtered.slice(safePage * PAGE_SIZE, (safePage + 1) * PAGE_SIZE));
      }
      setError('');
    } catch (err) {
      if (sequence !== refreshSeq.current) return;
      setError(err instanceof Error ? err.message : _x('Could not load users.', 'feature.users'));
      if (err instanceof ApiClientError && err.status === 401) {
        onApiError(err, __('Your session has expired.'));
      }
    } finally {
      if (sequence === refreshSeq.current) setLoading(false);
    }
  }, [csrfToken, currentUserId, page, filters, onApiError, __, _x]);

  useEffect(() => {
    if (mode !== 'list') return;
    const controller = new AbortController();
    void refresh(controller.signal);
    return () => { controller.abort(); refreshSeq.current += 1; };
  }, [mode, refresh]);

  const runMutation = async (action: () => Promise<void>, fallback: string) => {
    if (busy || !csrfToken) return;
    setBusy(true);
    refreshSeq.current += 1;
    setLoading(false);
    setError('');
    setNotice('');
    try {
      await action();
    } catch (err) {
      if (err instanceof ApiClientError && err.status === 412) setConflict(true);
      setError(err instanceof Error ? err.message : fallback);
      if (err instanceof ApiClientError && err.status === 401) onApiError(err, fallback);
    } finally {
      setBusy(false);
    }
  };

  const openEdit = (user: UserSummary) => {
    setConflict(false);
    setNotice('');
    setEditing(user);
    setEditUsername(user.username);
    setEditEmail(user.email ?? '');
    setEditRole(user.role);
    setResetting(null);
    setReset2faTarget(null);
    setError('');
  };

  const handleCreate = (event: React.FormEvent) => {
    event.preventDefault();
    if (!csrfToken) return;
    if (newPassword !== newConfirmation) { setError(__('Passwords do not match.')); return; }
    void runMutation(async () => {
      const user = await createUser(newUsername, newPassword, newRole, csrfToken, newEmail);
      setNewUsername('');
      setNewEmail('');
      setNewPassword('');
      setNewConfirmation('');
      setNewRole('editor');
      onDirtyChange?.(false);
      setNotice(__('Created account {{username}}.', { username: user.username }));
      if (mode === 'new') {
        window.location.hash = '#/users';
        return;
      }
      if (page === 0) await refresh();
      else setPage(0);
    }, __('Could not create the account.'));
  };

  const handleCancelNew = async () => {
    if (newFormDirty && !(await confirmActionMessage(__('Discard unsaved account details?')))) return;
    setNewUsername('');
    setNewEmail('');
    setNewPassword('');
    setNewConfirmation('');
    setNewRole('editor');
    setError('');
    onDirtyChange?.(false);
    window.location.hash = '#/users';
  };

  const handleSave = (event: React.FormEvent) => {
    event.preventDefault();
    if (!csrfToken || !editing || conflict) return;
    const target = editing;
    void runMutation(async () => {
      const trimmedEmail = editEmail.trim();
      const emailChanged = trimmedEmail.toLowerCase() !== (target.email ?? '').toLowerCase();
      const changes = {
        ...(editUsername !== target.username ? { username: editUsername } : {}),
        ...(emailChanged ? { email: trimmedEmail ? trimmedEmail : null } : {}),
        ...(editRole !== target.role ? { role: editRole } : {}),
      };
      const changed = await updateUser(target.id, target.version, changes, csrfToken);
      setEditing(null);
      if (target.id === currentUserId && changed.version !== target.version) {
        onOwnAccountChanged();
        return;
      }
      setNotice(__('Saved account {{username}}.', { username: changed.username }));
      await refresh();
    }, __('Could not update the account.'));
  };

  const handleReset = async (event: React.FormEvent) => {
    event.preventDefault();
    if (!csrfToken || !resetting || busy || conflict) return;
    if (resetPassword !== resetConfirmation) { setError(__('Passwords do not match.')); return; }
    const target = resetting;
    if (!(await confirmActionMessage(__('Reset the password and revoke all sessions for {{username}}?', { username: target.username })))) return;
    void runMutation(async () => {
      await resetUserPassword(target.id, target.version, resetPassword, csrfToken);
      setResetting(null);
      setResetPassword('');
      setResetConfirmation('');
      if (target.id === currentUserId) {
        onOwnAccountChanged();
        return;
      }
      setNotice(__('Changed the password and revoked sessions for {{username}}.', { username: target.username }));
      await refresh();
    }, __('Could not reset the password.'));
  };

  const handleDelete = async (user: UserSummary) => {
    if (!csrfToken || !(await confirmActionMessage(__('Permanently delete account {{username}}?', { username: user.username })))) return;
    void runMutation(async () => {
      await removeUser(user.id, user.version, csrfToken);
      setEditing(null);
      setResetting(null);
      if (user.id === currentUserId) {
        onOwnAccountChanged();
        return;
      }
      setNotice(__('Deleted account {{username}}.', { username: user.username }));
      if (users.length === 1 && page > 0) setPage(page - 1);
      else await refresh();
    }, __('Could not delete the account.'));
  };

  const handleReset2fa = (event: React.FormEvent) => {
    event.preventDefault();
    if (!csrfToken || !reset2faTarget || busy || conflict || !reset2faPassword) return;
    const target = reset2faTarget;
    void runMutation(async () => {
      await adminResetUser2fa(target.id, target.version, reset2faPassword, csrfToken);
      setReset2faTarget(null);
      setReset2faPassword('');
      setNotice(__('Disabled 2FA and revoked sessions for {{username}}.', { username: target.username }));
      await refresh();
    }, __('Could not reset two-factor authentication.'));
  };

  const reviewAccount = () => {
    const target = editing ?? resetting ?? reset2faTarget;
    if (!target) return;
    void runMutation(async () => {
      const latest = await loadUserForReview(target.id);
      if (editing) {
        if (editUsername === target.username) setEditUsername(latest.username);
        if (editEmail === (target.email ?? '')) setEditEmail(latest.email ?? '');
        if (editRole === target.role) setEditRole(latest.role);
        setEditing(latest);
      } else if (reset2faTarget) {
        setReset2faTarget(latest);
      } else {
        setResetting(latest);
      }
      setConflict(false);
      setNotice(__('Latest account loaded. Your changes are retained; review before saving.'));
    }, __('Could not load the latest account.'));
  };

  const hasActiveFilters = Boolean(search || role || twoFaFilter || sortBy !== 'id_asc');
  const resetFilters = () => {
    refreshSeq.current++;
    setSearch('');
    setRole('');
    setTwoFaFilter('');
    setSortBy('id_asc');
    setPage(0);
  };

  return (
    <div className="w-full min-w-0 space-y-5">
      {error && !editing && !resetting && !reset2faTarget && (
        <AdminAlert tone="error" className="flex flex-wrap items-center gap-2">
          <span>{error}</span>
          <AdminButton variant="ghost" size="sm" onClick={() => void refresh()}>{__('Reload')}</AdminButton>
        </AdminAlert>
      )}
      {notice && <AdminAlert tone="success">{notice}</AdminAlert>}

      {mode === 'list' && (
        <>
          <AdminPageHeader
            eyebrow={__('System')}
            title={__('Accounts')}
            description={__('Changing a username, role or password will revoke active sessions for that account.')}
            actions={
              <>
                <span className="text-xs font-medium text-zinc-500">
                  {loading ? __('Loading...') : _n('{{count}} account', '{{count}} accounts', total)}
                </span>
                <AdminButton variant="secondary" size="sm" loading={loading} disabled={busy || pendingFilters} onClick={() => void refresh()}>
                  {__('Refresh')}
                </AdminButton>
                <a
                  href="#/users/new"
                  className="inline-flex h-8 items-center justify-center rounded-md bg-od-accent px-2.5 text-xs font-medium text-white no-underline shadow-2xs transition-colors hover:bg-od-accent-hover focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent"
                >
                  {__('Add user')}
                </a>
              </>
            }
          />

          <div className="flex flex-wrap items-end gap-3">
            <label className="flex min-w-0 flex-1 flex-col gap-1 text-xs font-medium text-zinc-700 sm:max-w-xs">
              <span>{__('Search accounts')}</span>
              <input
                type="search"
                className={ADMIN_TOOLBAR_INPUT_CLASS}
                maxLength={100}
                placeholder={__('Username or email')}
                value={search}
                disabled={busy}
                onChange={event => { refreshSeq.current++; setSearch(event.target.value); }}
              />
            </label>
            <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
              <span>{__('Role')}</span>
              <select
                className={ADMIN_TOOLBAR_SELECT_CLASS}
                value={role}
                disabled={busy}
                onChange={event => { refreshSeq.current++; setRole(event.target.value as UserRole | ''); }}
              >
                <option value="">{__('All roles')}</option>
                <option value="admin">{__('Administrator')}</option>
                <option value="editor">{__('Editor')}</option>
              </select>
            </label>
            <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
              <span>{__('2FA status')}</span>
              <select
                className={ADMIN_TOOLBAR_SELECT_CLASS}
                data-testid="users-twofa-filter"
                value={twoFaFilter}
                disabled={busy}
                onChange={event => { refreshSeq.current++; setTwoFaFilter(event.target.value as TwoFaFilter); }}
              >
                <option value="">{__('All 2FA statuses')}</option>
                <option value="enabled">{__('2FA On')}</option>
                <option value="disabled">{__('2FA Off')}</option>
              </select>
            </label>
            <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
              <span>{__('Sort')}</span>
              <select
                className={ADMIN_TOOLBAR_SELECT_CLASS}
                data-testid="users-sort-select"
                value={sortBy}
                disabled={busy}
                onChange={event => { refreshSeq.current++; setSortBy(event.target.value as UserSortBy); }}
              >
                <option value="id_asc">{__('Default order')}</option>
                <option value="username_asc">{__('Username (A–Z)')}</option>
                <option value="created_desc">{__('Newest first')}</option>
                <option value="created_asc">{__('Oldest first')}</option>
              </select>
            </label>
            {hasActiveFilters && (
              <AdminButton variant="ghost" size="sm" onClick={resetFilters} data-testid="users-reset-filters-btn">
                {__('Reset filters')}
              </AdminButton>
            )}
          </div>

          {!loading && users.length === 0 ? (
            <AdminEmptyState
              action={hasActiveFilters ? <AdminButton variant="secondary" size="sm" onClick={resetFilters}>{__('Reset filters')}</AdminButton> : undefined}
            >
              {hasActiveFilters ? __('No accounts match the active filters.') : __('No accounts on this page.')}
            </AdminEmptyState>
          ) : (
            <div aria-busy={loading || pendingFilters} className="od-users-table block w-full min-w-0 overflow-x-auto rounded-xl border border-zinc-200 bg-white">
              <table className="w-full min-w-[640px] border-collapse text-left text-sm">
                <thead className="border-b border-zinc-200 bg-zinc-50 text-xs font-semibold uppercase tracking-wider text-zinc-600">
                  <tr>
                    <th className="whitespace-nowrap px-3 py-2.5">{__('Account')}</th>
                    <th className="whitespace-nowrap px-3 py-2.5">{__('Email')}</th>
                    <th className="whitespace-nowrap px-3 py-2.5">{__('Role')}</th>
                    <th className="whitespace-nowrap px-3 py-2.5">{__('2FA')}</th>
                    <th className="whitespace-nowrap px-3 py-2.5">{__('Created')}</th>
                    <th className="whitespace-nowrap px-3 py-2.5">{__('Actions')}</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-zinc-100">
                  {users.map(person => (
                    <tr key={person.id} className="hover:bg-zinc-50/70">
                      <th scope="row" className="px-3 py-2.5 font-medium text-zinc-950">
                        {person.username}
                        {person.id === currentUserId && <AdminBadge tone="neutral" className="ml-2">{__('You')}</AdminBadge>}
                      </th>
                      <td className="px-3 py-2.5 text-xs text-zinc-600">{person.email || '—'}</td>
                      <td className="px-3 py-2.5">
                        <AdminBadge tone={person.role === 'admin' ? 'success' : 'neutral'}>
                          {person.role === 'admin' ? __('Administrator') : __('Editor')}
                        </AdminBadge>
                      </td>
                      <td className="px-3 py-2.5">
                        <AdminBadge tone={person.totp_enabled ? 'success' : 'neutral'}>
                          {person.totp_enabled ? __('2FA On') : __('2FA Off')}
                        </AdminBadge>
                      </td>
                      <td className="whitespace-nowrap px-3 py-2.5 text-xs tabular-nums text-zinc-500">
                        {userCreatedAt(person.created_at)}
                      </td>
                      <td className="px-3 py-2.5">
                        <div className="flex items-center gap-1.5">
                          <AdminButton
                            variant="secondary"
                            size="sm"
                            disabled={busy || loading || pendingFilters || !csrfToken}
                            aria-label={__('Edit account {{username}}', { username: person.username })}
                            onClick={() => openEdit(person)}
                          >
                            {_x('Edit', 'multilingual.edit')}
                          </AdminButton>
                          <UserRowActionsMenu
                            person={person}
                            isCurrentUser={person.id === currentUserId}
                            disabled={busy || loading || pendingFilters}
                            canMutate={Boolean(csrfToken)}
                            onChangePassword={() => {
                              setResetting(person); setResetPassword(''); setResetConfirmation('');
                              setConflict(false); setEditing(null); setReset2faTarget(null); setError(''); setNotice('');
                            }}
                            onSessions={() => setSessionsTarget(person)}
                            onReset2fa={() => {
                              setReset2faTarget(person); setReset2faPassword('');
                              setConflict(false); setEditing(null); setResetting(null); setError(''); setNotice('');
                            }}
                            onDelete={() => void handleDelete(person)}
                          />
                        </div>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}

          <div className="flex flex-wrap items-center justify-between gap-3 text-xs text-zinc-600">
            <span className="tabular-nums">{__('Page')}{' '}{page + 1} / {Math.max(1, Math.ceil(total / PAGE_SIZE))}</span>
            <div className="flex gap-2">
              <AdminButton variant="secondary" size="sm" disabled={page === 0 || loading || busy || pendingFilters} onClick={() => setPage(p => p - 1)}>
                {__('Previous')}
              </AdminButton>
              <AdminButton variant="secondary" size="sm" disabled={(page + 1) * PAGE_SIZE >= total || loading || busy || pendingFilters} onClick={() => setPage(p => p + 1)}>
                {__('Next')}
              </AdminButton>
            </div>
          </div>

          <UserAccountModals
            editing={editing} resetting={resetting} busy={busy} csrfToken={csrfToken}
            error={error} notice={notice} conflict={conflict}
            editUsername={editUsername} editEmail={editEmail} editRole={editRole}
            resetPassword={resetPassword} resetConfirmation={resetConfirmation}
            onUsername={setEditUsername} onEmail={setEditEmail} onRole={setEditRole}
            onPassword={setResetPassword} onConfirmation={setResetConfirmation}
            onSave={handleSave} onReset={handleReset} onReview={reviewAccount}
            onClose={() => { setEditing(null); setResetting(null); setResetPassword(''); setResetConfirmation(''); setError(''); setConflict(false); }}
          />
          <Reset2faModal
            target={reset2faTarget} busy={busy} csrfToken={csrfToken} error={error} notice={notice}
            conflict={conflict} adminPassword={reset2faPassword} onAdminPassword={setReset2faPassword}
            onSubmit={handleReset2fa} onReview={reviewAccount}
            onClose={() => { setReset2faTarget(null); setReset2faPassword(''); setError(''); setConflict(false); }}
          />
          <UserSessionsModal
            target={sessionsTarget} currentUserId={currentUserId} csrfToken={csrfToken}
            onClose={() => setSessionsTarget(null)} onOwnSessionsRevoked={onOwnAccountChanged} onApiError={onApiError}
          />
        </>
      )}

      {mode === 'new' && (
        <div className="space-y-5">
          <AdminPageHeader
            eyebrow={__('System')}
            title={__('Add account')}
            description={__('Changing a username, role or password will revoke active sessions for that account.')}
            actions={
              <a
                href="#/users"
                className="inline-flex h-8 items-center justify-center rounded-md border border-zinc-300 bg-white px-2.5 text-xs font-medium text-zinc-800 no-underline transition-colors hover:border-zinc-400 hover:bg-zinc-50 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent"
              >
                {__('All users')}
              </a>
            }
          />
          <form className="max-w-2xl space-y-4 rounded-xl border border-zinc-200 bg-zinc-50/50 p-5" onSubmit={handleCreate}>
            <div className="grid grid-cols-1 gap-3.5 sm:grid-cols-3">
              <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
                <span>{__('Username')}</span>
                <input className={ADMIN_CONTROL_CLASS} required minLength={3} maxLength={32} autoComplete="off" value={newUsername} disabled={busy} onChange={e => setNewUsername(e.target.value)} />
              </label>
              <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
                <span>{__('Email (optional)')}</span>
                <input type="email" className={ADMIN_CONTROL_CLASS} placeholder={__('name@example.com')} autoComplete="off" value={newEmail} disabled={busy} onChange={e => setNewEmail(e.target.value)} />
              </label>
              <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
                <span>{__('Role')}</span>
                <select className={ADMIN_CONTROL_CLASS} value={newRole} disabled={busy} onChange={e => setNewRole(e.target.value as UserRole)}>
                  <option value="editor">{__('Editor')}</option>
                  <option value="admin">{__('Administrator')}</option>
                </select>
              </label>
            </div>
            <UserPasswordFields
              password={newPassword} confirmation={newConfirmation} passwordLabel={__('Password')}
              onPassword={setNewPassword} onConfirmation={setNewConfirmation} disabled={busy}
            />
            <div className="flex flex-wrap items-center gap-2">
              <AdminButton type="submit" variant="primary" loading={busy} disabled={!csrfToken}>{__('Create account')}</AdminButton>
              <AdminButton type="button" variant="secondary" disabled={busy} onClick={() => void handleCancelNew()} data-testid="users-new-cancel-btn">
                {__('Cancel')}
              </AdminButton>
            </div>
          </form>
        </div>
      )}
    </div>
  );
};
