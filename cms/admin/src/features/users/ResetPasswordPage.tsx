import React, { useEffect, useState } from 'react';
import { confirmPasswordReset } from '../../api/auth.ts';
import { scrubResetTokenFromUrl } from '../../auth/authSessionHelpers.ts';
import { AdminAlert, AdminButton } from '../../components/AdminPrimitives.tsx';
import { useI18n } from '../../i18n/index.tsx';
import { UserPasswordFields, userFieldClass } from './UserPasswordFields.tsx';

interface ResetPasswordPageProps {
  initialToken?: string;
  onBackToLogin: () => void;
}

export const ResetPasswordPage: React.FC<ResetPasswordPageProps> = ({
  initialToken,
  onBackToLogin,
}) => {
  const { __ } = useI18n();
  const [token, setToken] = useState(() => initialToken?.trim() ?? '');
  const [newPassword, setNewPassword] = useState('');
  const [confirmation, setConfirmation] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const [successMsg, setSuccessMsg] = useState('');

  useEffect(() => {
    if (initialToken?.trim()) {
      setToken(initialToken.trim());
    }
    scrubResetTokenFromUrl();
  }, [initialToken]);

  const handleSubmit = async (event: React.FormEvent) => {
    event.preventDefault();
    if (busy) return;
    if (!token.trim()) {
      setError(__("Please enter a valid reset token from your email."));
      return;
    }
    if (newPassword !== confirmation) {
      setError(__("Passwords do not match."));
      return;
    }
    setBusy(true);
    setError('');
    try {
      const res = await confirmPasswordReset(token.trim(), newPassword);
      const reply = res.message;
      setSuccessMsg(reply);
      setToken('');
      setNewPassword('');
      setConfirmation('');
      scrubResetTokenFromUrl();
    } catch (err) {
      setError(err instanceof Error ? err.message : __("Could not reset password."));
    } finally {
      setBusy(false);
    }
  };

  if (successMsg) {
    return (
      <div className="space-y-4" data-testid="reset-password-success">
        <AdminAlert tone="success">{successMsg}</AdminAlert>
        <AdminButton
          type="button"
          variant="primary"
          className="h-10 w-full"
          onClick={onBackToLogin}
        >
          {__("Back to sign in")}
        </AdminButton>
      </div>
    );
  }

  return (
    <form className="space-y-4" data-testid="reset-password-form" onSubmit={handleSubmit}>
      {error && <AdminAlert tone="error">{error}</AdminAlert>}
      {!initialToken?.trim() && (
        <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
          <span>{__("Reset token")}</span>
          <input
            type="text"
            className={userFieldClass}
            value={token}
            onChange={event => setToken(event.target.value)}
            disabled={busy}
            autoComplete="off"
            required
          />
        </label>
      )}
      <UserPasswordFields
        password={newPassword}
        confirmation={confirmation}
        onPassword={setNewPassword}
        onConfirmation={setConfirmation}
        disabled={busy}
        autoFocus={Boolean(initialToken?.trim())}
      />
      <div className="flex flex-col gap-2 pt-1">
        <AdminButton
          type="submit"
          variant="primary"
          className="h-10 w-full"
          loading={busy}
          id="reset-password-submit"
        >
          {__("Set new password")}
        </AdminButton>
        <AdminButton
          type="button"
          variant="ghost"
          className="h-9 w-full"
          disabled={busy}
          onClick={() => {
            scrubResetTokenFromUrl();
            onBackToLogin();
          }}
        >
          {__("Back to sign in")}
        </AdminButton>
      </div>
    </form>
  );
};
