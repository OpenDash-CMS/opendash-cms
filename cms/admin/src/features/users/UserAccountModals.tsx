import type { FormEvent } from 'react';
import type { UserRole, UserSummary } from '../../api/auth.ts';
import { AdminAlert, AdminButton } from '../../components/AdminPrimitives.tsx';
import { ModalDialog } from '../../components/ModalDialog.tsx';
import { __ } from '../../i18n/index.tsx';
import { UserPasswordFields, userFieldClass } from './UserPasswordFields.tsx';

interface UserAccountModalsProps {
  editing: UserSummary | null; resetting: UserSummary | null; busy: boolean; csrfToken: string | null;
  error: string; notice: string; conflict: boolean; editUsername: string; editRole: UserRole;
  resetPassword: string; resetConfirmation: string;
  onUsername: (value: string) => void; onRole: (value: UserRole) => void;
  onPassword: (value: string) => void; onConfirmation: (value: string) => void;
  onSave: (event: FormEvent) => void; onReset: (event: FormEvent) => void;
  onClose: () => void; onReview: () => void;
}

export function UserAccountModals(props: UserAccountModalsProps) {
  const { editing, resetting, busy, csrfToken, error, conflict, onClose } = props;
  const account = editing ?? resetting;
  if (!account) return null;
  const title = editing ? __("Edit account {{username}}", { username: account.username })
    : __("Change password for {{username}}", { username: account.username });
  return <ModalDialog key={`${editing ? 'edit' : 'reset'}-${account.id}`} title={title}
    testId={editing ? 'user-edit-dialog' : 'user-reset-dialog'} busy={busy} onClose={onClose}
    maxWidthClass="w-[min(32rem,calc(100vw-2rem))]">
    <form onSubmit={editing ? props.onSave : props.onReset} className="space-y-4">
      <div className="flex items-start justify-between gap-2">
        <h3 className="text-base font-semibold text-zinc-950">{title} (v{account.version})</h3>
        <AdminButton type="button" variant="ghost" size="sm" disabled={busy} onClick={onClose} aria-label={__("Close")}>
          ×
        </AdminButton>
      </div>
      <p className="text-xs text-zinc-500">{__("Changing a username, role or password will revoke active sessions for that account.")}</p>
      {error && <AdminAlert tone="error">{error}</AdminAlert>}
      {props.notice && <AdminAlert tone="success">{props.notice}</AdminAlert>}
      {conflict && <AdminButton type="button" variant="secondary" size="sm" disabled={busy || !csrfToken}
        onClick={props.onReview}>{__("Review latest account and keep changes")}</AdminButton>}
      {editing ? <>
        <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700"><span>{__("Username")}</span>
          <input autoFocus className={userFieldClass} autoComplete="off" required minLength={3} maxLength={32}
            value={props.editUsername} disabled={busy} onChange={event => props.onUsername(event.target.value)} />
        </label>
        <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700"><span>{__("Role")}</span>
          <select className={userFieldClass} value={props.editRole} disabled={busy}
            onChange={event => props.onRole(event.target.value as UserRole)}>
            <option value="admin">{__("Admin")}</option><option value="editor">{__("Editor")}</option>
          </select>
        </label>
      </> : <UserPasswordFields autoFocus password={props.resetPassword} confirmation={props.resetConfirmation}
        onPassword={props.onPassword} onConfirmation={props.onConfirmation} disabled={busy} />}
      <div className="flex flex-wrap justify-end gap-2">
        <AdminButton type="button" variant="secondary" disabled={busy} onClick={onClose}>{__("Cancel")}</AdminButton>
        <AdminButton type="submit" variant="primary" loading={busy} disabled={!csrfToken || conflict}>
          {editing ? __("Save changes") : __("Reset password")}
        </AdminButton>
      </div>
    </form>
  </ModalDialog>;
}
