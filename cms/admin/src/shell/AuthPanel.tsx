import React, { useState } from 'react';
import { AdminButton } from '../components/AdminPrimitives.tsx';
import { TextInput } from '../components/FormPrimitives.tsx';
import { ToastBanner } from '../components/ToastBanner.tsx';
import { useI18n } from '../i18n/index.tsx';
import type { AuthUser } from '../types.ts';
import { AdminTopbarAccountMenu } from './AdminTopbarAccountMenu.tsx';
import { isPlainLeftClick } from './router.ts';

interface AuthPanelProps {
  user: AuthUser | null;
  setupRequired?: boolean;
  authUsername: string;
  authPassword: string;
  statusMessage: string;
  isError: boolean;
  statusErrorCode?: string | null;
  onDismissStatus?: () => void;
  isProcessing: boolean;
  onUsernameChange: (username: string) => void;
  onPasswordChange: (password: string) => void;
  onSetupEmailChange?: (email: string) => void;
  setupEmail?: string;
  onSetup: () => void;
  onLogin: () => void;
  onLogout: () => void;
  profileHref?: string;
  isProfileActive?: boolean;
  onNavigateProfile?: () => void;
  onNavigateHash?: (hash: string) => void;
}

const AUTH_INPUT_CLASS =
  'h-10 w-full rounded-md border border-zinc-300 bg-white px-3 text-sm text-zinc-900 ' +
  'placeholder:text-zinc-400 focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-od-accent ' +
  'disabled:cursor-not-allowed disabled:bg-zinc-50 disabled:opacity-60';

export const AuthPanel: React.FC<AuthPanelProps> = ({
  user, setupRequired = false, authUsername, authPassword, setupEmail = '',
  statusMessage, isError, statusErrorCode, onDismissStatus, isProcessing,
  onUsernameChange, onPasswordChange, onSetupEmailChange, onSetup, onLogin, onLogout,
  profileHref = '#/users/profile', isProfileActive = false, onNavigateProfile, onNavigateHash,
}) => {
  const { __ } = useI18n();
  const [showPassword, setShowPassword] = useState(false);

  const statusAction =
    isError && user?.role === 'admin' && statusErrorCode?.startsWith('media.') ? (
      <a
        href="#/tools/media-reconcile"
        onClick={event => {
          if (onNavigateHash && isPlainLeftClick(event)) {
            event.preventDefault();
            onNavigateHash('#/tools/media-reconcile');
          }
        }}
        className="underline hover:text-rose-900"
      >
        {__("Media reconciliation")}
      </a>
    ) : undefined;

  return (
    <div id="auth-bar">
      {!user ? (
        <form
          id="guest-panel"
          className="flex flex-col gap-3"
          onSubmit={event => {
            event.preventDefault();
            if (setupRequired) onSetup();
            else onLogin();
          }}
        >
          {statusMessage ? (
            <ToastBanner id="status" message={statusMessage} tone={isError ? 'error' : 'success'}
              floating={false} autoHideMs={isError ? null : 5000} onDismiss={onDismissStatus}
              className="!mt-0" action={statusAction} />
          ) : (
            <p id="status" role="status" className="sr-only" />
          )}

          <label htmlFor="auth-username" className="text-xs font-medium text-zinc-700">{__("Username")}</label>
          <TextInput id="auth-username" className={AUTH_INPUT_CLASS} placeholder={__("Username")}
            autoComplete="username" value={authUsername} onValueChange={onUsernameChange} disabled={isProcessing} />

          <div className="flex items-center justify-between gap-2">
            <label htmlFor="auth-password" className="text-xs font-medium text-zinc-700">{__("Password")}</label>
            <AdminButton type="button" variant="ghost" size="sm" aria-pressed={showPassword}
              onClick={() => setShowPassword(v => !v)} className="h-7 px-2 text-xs text-od-accent hover:text-od-accent-hover">
              {showPassword ? __("Hide password") : __("Show password")}
            </AdminButton>
          </div>
          <TextInput id="auth-password" type={showPassword ? 'text' : 'password'} className={AUTH_INPUT_CLASS}
            placeholder={__("Password")} autoComplete="current-password" value={authPassword}
            onValueChange={onPasswordChange} disabled={isProcessing} />

          {setupRequired && onSetupEmailChange && (
            <>
              <label htmlFor="auth-setup-email" className="text-xs font-medium text-zinc-700">
                {__("Recovery email (optional)")}
              </label>
              <TextInput id="auth-setup-email" type="email" className={AUTH_INPUT_CLASS}
                placeholder={__("name@example.com")} autoComplete="email" value={setupEmail}
                onValueChange={onSetupEmailChange} disabled={isProcessing} />
            </>
          )}

          <div className="mt-1 flex flex-col gap-2">
            {setupRequired ? (
              <>
                <AdminButton type="submit" id="auth-setup" variant="primary" className="h-10 w-full" disabled={isProcessing}>
                  {__("Set up admin (first time)")}
                </AdminButton>
                <AdminButton type="button" id="auth-login" variant="secondary" className="h-9 w-full text-zinc-700"
                  onClick={onLogin} disabled={isProcessing}>
                  {__("Sign in")}
                </AdminButton>
              </>
            ) : (
              <>
                <AdminButton type="submit" id="auth-login" variant="primary" className="h-10 w-full" disabled={isProcessing}>
                  {__("Sign in")}
                </AdminButton>
                <a
                  href="#/forgot-password"
                  data-testid="forgot-password-link"
                  onClick={event => {
                    if (onNavigateHash && isPlainLeftClick(event)) {
                      event.preventDefault();
                      onNavigateHash('#/forgot-password');
                    }
                  }}
                  className="self-start text-xs font-medium text-od-accent hover:underline"
                >
                  {__("Forgot password?")}
                </a>
              </>
            )}
          </div>
        </form>
      ) : (
        <>
          <AdminTopbarAccountMenu user={user} profileHref={profileHref} isProfileActive={isProfileActive}
            isProcessing={isProcessing} onNavigateProfile={onNavigateProfile} onLogout={onLogout} />
          {statusMessage ? (
            <ToastBanner id="status" message={statusMessage} tone={isError ? 'error' : 'success'}
              floating={true} autoHideMs={isError ? null : 5000} onDismiss={onDismissStatus} action={statusAction} />
          ) : (
            <p id="status" role="status" className="sr-only" />
          )}
        </>
      )}
    </div>
  );
};
