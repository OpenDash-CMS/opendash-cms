import { useId, type FormEvent } from 'react';
import type { UserRole, UserSummary } from '../../api/auth.ts';
import { useAdminConfirm } from '../../components/AdminConfirmProvider.tsx';
import { ADMIN_CONTROL_CLASS, AdminAlert, AdminButton } from '../../components/AdminPrimitives.tsx';
import { ModalDialog, ModalDialogHeader } from '../../components/ModalDialog.tsx';
import { __ } from '../../i18n/index.tsx';
import { UserPasswordFields } from './UserPasswordFields.tsx';

interface UserAccountModalsProps {
  editing: UserSummary | null;
  resetting: UserSummary | null;
  busy: boolean;
  csrfToken: string | null;
  error: string;
  notice: string;
  conflict: boolean;
  editUsername: string;
  editEmail: string;
  editRole: UserRole;
  resetPassword: string;
  resetConfirmation: string;
  onUsername: (value: string) => void;
  onEmail: (value: string) => void;
  onRole: (value: UserRole) => void;
  onPassword: (value: string) => void;
  onConfirmation: (value: string) => void;
  onSave: (event: FormEvent) => void;
  onReset: (event: FormEvent) => void;
  onClose: () => void;
  onReview: () => void;
}

export function UserAccountModals(props: UserAccountModalsProps) {
  const { editing, resetting, busy, csrfToken, error, conflict, onClose } = props;
  const confirmAction = useAdminConfirm();
  const titleId = useId();
  const account = editing ?? resetting;
  if (!account) return null;

  const isDirty = editing
    ? props.editUsername !== editing.username
      || props.editEmail.trim() !== (editing.email ?? '')
      || props.editRole !== editing.role
    : Boolean(props.resetPassword || props.resetConfirmation);

  const handleCloseAttempt = async () => {
    if (busy) return;
    if (isDirty && !(await confirmAction(__('Discard unsaved changes to this account?')))) return;
    onClose();
  };

  const title = editing
    ? __('Edit account {{username}}', { username: account.username })
    : __('Change password for {{username}}', { username: account.username });

  return (
    <ModalDialog
      key={`${editing ? 'edit' : 'reset'}-${account.id}`}
      ariaLabelledBy={titleId}
      testId={editing ? 'user-edit-dialog' : 'user-reset-dialog'}
      busy={busy}
      onClose={() => void handleCloseAttempt()}
      maxWidthClass="w-[min(32rem,calc(100vw-2rem))]"
    >
      <ModalDialogHeader
        titleId={titleId}
        title={title}
        busy={busy}
        onClose={() => void handleCloseAttempt()}
      />
      <form onSubmit={editing ? props.onSave : props.onReset} className="space-y-4">
        <p className="text-xs text-zinc-500">
          {__('Changing a username, role or password will revoke active sessions for that account.')}
        </p>
        {error && <AdminAlert tone="error">{error}</AdminAlert>}
        {props.notice && <AdminAlert tone="success">{props.notice}</AdminAlert>}
        {conflict && (
          <AdminButton
            type="button"
            variant="secondary"
            size="sm"
            disabled={busy || !csrfToken}
            onClick={props.onReview}
          >
            {__('Review latest account and keep changes')}
          </AdminButton>
        )}
        {editing ? (
          <>
            <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
              <span>{__('Username')}</span>
              <input
                autoFocus
                className={ADMIN_CONTROL_CLASS}
                autoComplete="off"
                required
                minLength={3}
                maxLength={32}
                value={props.editUsername}
                disabled={busy}
                onChange={event => props.onUsername(event.target.value)}
              />
            </label>
            <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
              <span>{__('Recovery email (optional)')}</span>
              <input
                type="email"
                className={ADMIN_CONTROL_CLASS}
                autoComplete="off"
                placeholder={__('name@example.com')}
                value={props.editEmail}
                disabled={busy}
                onChange={event => props.onEmail(event.target.value)}
              />
            </label>
            <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
              <span>{__('Role')}</span>
              <select
                className={ADMIN_CONTROL_CLASS}
                value={props.editRole}
                disabled={busy}
                onChange={event => props.onRole(event.target.value as UserRole)}
              >
                <option value="admin">{__('Administrator')}</option>
                <option value="editor">{__('Editor')}</option>
              </select>
            </label>
          </>
        ) : (
          <UserPasswordFields
            autoFocus
            password={props.resetPassword}
            confirmation={props.resetConfirmation}
            onPassword={props.onPassword}
            onConfirmation={props.onConfirmation}
            disabled={busy}
          />
        )}
        <div className="flex flex-wrap justify-end gap-2">
          <AdminButton type="button" variant="secondary" disabled={busy} onClick={() => void handleCloseAttempt()}>
            {__('Cancel')}
          </AdminButton>
          <AdminButton type="submit" variant="primary" loading={busy} disabled={!csrfToken || conflict}>
            {editing ? __('Save changes') : __('Reset password')}
          </AdminButton>
        </div>
      </form>
    </ModalDialog>
  );
}

export function Reset2faModal({
  target,
  busy,
  csrfToken,
  error,
  notice,
  conflict,
  adminPassword,
  onAdminPassword,
  onSubmit,
  onReview,
  onClose,
}: {
  target: UserSummary | null;
  busy: boolean;
  csrfToken: string | null;
  error: string;
  notice: string;
  conflict: boolean;
  adminPassword: string;
  onAdminPassword: (value: string) => void;
  onSubmit: (event: FormEvent) => void;
  onReview: () => void;
  onClose: () => void;
}) {
  const confirmAction = useAdminConfirm();
  const titleId = useId();
  if (!target) return null;
  const title = __('Reset 2FA for {{username}}', { username: target.username });

  const handleCloseAttempt = async () => {
    if (busy) return;
    if (adminPassword && !(await confirmAction(__('Discard unsaved changes to this account?')))) return;
    onClose();
  };

  return (
    <ModalDialog
      key={`reset2fa-${target.id}`}
      ariaLabelledBy={titleId}
      testId="user-reset-2fa-dialog"
      busy={busy}
      onClose={() => void handleCloseAttempt()}
      maxWidthClass="w-[min(32rem,calc(100vw-2rem))]"
    >
      <ModalDialogHeader
        titleId={titleId}
        title={title}
        busy={busy}
        onClose={() => void handleCloseAttempt()}
      />
      <form onSubmit={onSubmit} className="space-y-4">
        <p className="text-xs text-zinc-600">
          {__('This disables two-factor authentication, clears recovery codes, and revokes all active sessions for this account.')}
        </p>
        {error && <AdminAlert tone="error">{error}</AdminAlert>}
        {notice && <AdminAlert tone="success">{notice}</AdminAlert>}
        {conflict && (
          <AdminButton type="button" variant="secondary" size="sm" disabled={busy || !csrfToken} onClick={onReview}>
            {__('Review latest account and keep changes')}
          </AdminButton>
        )}
        <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
          <span>{__('Your Admin password')}</span>
          <input
            type="password"
            data-testid="reset-2fa-admin-password"
            className={ADMIN_CONTROL_CLASS}
            value={adminPassword}
            disabled={busy}
            autoComplete="current-password"
            required
            autoFocus
            onChange={event => onAdminPassword(event.target.value)}
          />
        </label>
        <div className="flex flex-wrap justify-end gap-2">
          <AdminButton type="button" variant="secondary" disabled={busy} onClick={() => void handleCloseAttempt()}>
            {__('Cancel')}
          </AdminButton>
          <AdminButton type="submit" variant="danger" data-testid="reset-2fa-confirm" loading={busy} disabled={!csrfToken || conflict || !adminPassword}>
            {__('Confirm reset 2FA')}
          </AdminButton>
        </div>
      </form>
    </ModalDialog>
  );
}
