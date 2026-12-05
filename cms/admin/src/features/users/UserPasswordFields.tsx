import { useState } from 'react';
import { __ } from '../../i18n/index.tsx';

export const userFieldClass = 'h-9 w-full min-w-0 rounded-md border border-zinc-300 bg-white px-3 text-sm text-zinc-900 focus:border-od-accent focus:outline-none disabled:opacity-50';

export function UserPasswordFields({ password, confirmation, onPassword, onConfirmation, disabled,
  required = true, currentPassword, onCurrentPassword, passwordLabel = __("New password"), autoFocus = false,
}: {
  password: string; confirmation: string; onPassword: (value: string) => void;
  onConfirmation: (value: string) => void; disabled: boolean; required?: boolean;
  currentPassword?: string; onCurrentPassword?: (value: string) => void;
  passwordLabel?: string; autoFocus?: boolean;
}) {
  const [show, setShow] = useState(false);
  return <div className="space-y-3">
    {onCurrentPassword && <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
      <span>{__("Current password")}</span>
      <input type={show ? 'text' : 'password'} className={userFieldClass} value={currentPassword ?? ''}
        required={Boolean(password)} maxLength={128} autoComplete="current-password" disabled={disabled}
        onChange={event => onCurrentPassword(event.target.value)} />
    </label>}
    <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
      <span>{passwordLabel}</span>
      <input type={show ? 'text' : 'password'} className={userFieldClass} required={required}
        minLength={8} maxLength={128} autoComplete="new-password" value={password} disabled={disabled}
        autoFocus={autoFocus} onChange={event => onPassword(event.target.value)} />
    </label>
    <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
      <span>{__("Confirm new password")}</span>
      <input type={show ? 'text' : 'password'} className={userFieldClass} required={required || Boolean(password)}
        maxLength={128} autoComplete="new-password" value={confirmation} disabled={disabled}
        onChange={event => onConfirmation(event.target.value)} />
    </label>
    <label className="flex items-center gap-2 text-xs text-zinc-700">
      <input
        type="checkbox"
        checked={show}
        disabled={disabled}
        onChange={event => setShow(event.target.checked)}
        className="h-4 w-4 shrink-0 rounded border-zinc-300 accent-od-accent"
      />
      {__("Show passwords")}
    </label>
  </div>;
}
