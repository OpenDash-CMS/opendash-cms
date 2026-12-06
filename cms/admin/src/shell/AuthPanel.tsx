import React, { useState } from 'react';
import { useI18n } from '../i18n/index.tsx';
import { AdminButton } from '../components/AdminPrimitives.tsx';
import { ToastBanner } from '../components/ToastBanner.tsx';
import { TextInput } from '../components/FormPrimitives.tsx';
import { AuthUser } from '../types.ts';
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
  user,
  setupRequired = false, authUsername,
  authPassword,
  setupEmail = '',
  statusMessage,
  isError,
  statusErrorCode,
  onDismissStatus,
  isProcessing,
  onUsernameChange,
  onPasswordChange,
  onSetupEmailChange,
  onSetup,
  onLogin,
  onLogout,
  profileHref = '#/users/profile',
  isProfileActive = false,
  onNavigateProfile,
  onNavigateHash,
}) => {
  const { __ } = useI18n();
  const [showPassword, setShowPassword] = useState(false);
  return (
    <div id="auth-bar">
      {!user ? (
        <form
          id="guest-panel"
          className="flex flex-col gap-3"
          onSubmit={event => {
            event.preventDefault();
            onLogin();
          }}
        >
          <label htmlFor="auth-username">{__("Username")}</label>
          <TextInput
            id="auth-username"
            className={AUTH_INPUT_CLASS}
            placeholder={__("Username")}
            autoComplete="username"
            value={authUsername}
            onValueChange={onUsernameChange}
            disabled={isProcessing}
          />
          <label htmlFor="auth-password">{__("Password")}</label>
          <TextInput
            id="auth-password"
            type={showPassword ? 'text' : 'password'}
            className={AUTH_INPUT_CLASS}
            placeholder={__("Password")}
            autoComplete="current-password"
            value={authPassword}
            onValueChange={onPasswordChange}
            disabled={isProcessing}
          />
          <button type="button" aria-pressed={showPassword} onClick={() => setShowPassword(v => !v)}>{showPassword ? __("Hide password") : __("Show password")}</button>
          {setupRequired && onSetupEmailChange && (
            <>
              <label htmlFor="auth-setup-email">{__("Recovery email (optional)")}</label>
              <TextInput
                id="auth-setup-email"
                type="email"
                className={AUTH_INPUT_CLASS}
                placeholder={__("name@example.com")}
                autoComplete="email"
                value={setupEmail}
                onValueChange={onSetupEmailChange}
                disabled={isProcessing}
              />
            </>
          )}
          <div className="mt-1 flex flex-col gap-2">
            <AdminButton
              type="submit"
              id="auth-login"
              variant="primary"
              className="h-10 w-full"
              disabled={isProcessing}
            >
              {__("Sign in")}
            </AdminButton>
            {setupRequired && <AdminButton
              type="button"
              id="auth-setup"
              variant="secondary"
              className="h-9 w-full text-zinc-700"
              onClick={onSetup}
              disabled={isProcessing}
            >
              {__("Set up admin (first time)")}
            </AdminButton>}
            {!setupRequired && (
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
            )}
          </div>
        </form>
      ) : (
        <div id="user-panel" className="flex items-center gap-3">
          <a
            id="user-info"
            href={profileHref}
            data-testid="topbar-profile-link"
            aria-current={isProfileActive ? 'page' : undefined}
            title={__("My profile")}
            onClick={event => {
              if (onNavigateProfile && isPlainLeftClick(event)) {
                event.preventDefault();
                onNavigateProfile();
              }
            }}
            className={
              'od-topbar-profile rounded-md px-2 py-1 text-xs font-medium no-underline transition-colors ' +
              (isProfileActive ? 'bg-od-accent-soft font-semibold text-od-accent' : 'text-zinc-600 hover:bg-zinc-100 hover:text-zinc-950')
            }
          >
            <span>{user.username}</span>{' '}
            <span className="text-zinc-400">({user.role === 'admin' ? __("Admin") : __("Editor")})</span>
          </a>
          <AdminButton
            id="auth-logout"
            variant="secondary"
            size="sm"
            onClick={onLogout}
            disabled={isProcessing}
          >
            {__("Sign out")}
          </AdminButton>
        </div>
      )}
      {statusMessage ? (
        <ToastBanner
          id="status"
          message={statusMessage}
          tone={isError ? 'error' : 'success'}
          floating={Boolean(user)}
          autoHideMs={isError ? null : 5000}
          onDismiss={onDismissStatus}
          action={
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
            ) : undefined
          }
        />
      ) : (
        <p id="status" role="status" className="sr-only" />
      )}
    </div>
  );
};
