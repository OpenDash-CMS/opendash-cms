import React, { useEffect, useState } from 'react';
import { requestPasswordReset } from '../../api/auth.ts';
import { scrubResetTokenFromUrl } from '../../auth/authSessionHelpers.ts';
import { AdminAlert, AdminButton, AdminLinkButton } from '../../components/AdminPrimitives.tsx';
import { TextInput } from '../../components/FormPrimitives.tsx';
import { useI18n } from '../../i18n/index.tsx';
import { AuthPanel } from '../../shell/AuthPanel.tsx';
import type { ParsedRoute } from '../../shell/router.ts';
import { LoginExtensionSlots, useAuthLoginSlots } from '../extensions/LoginExtensionSlots.tsx';
import { ResetPasswordPage } from './ResetPasswordPage.tsx';

const AUTH_INPUT_CLASS =
  'h-10 w-full rounded-md border border-zinc-300 bg-white px-3 text-sm text-zinc-900 ' +
  'placeholder:text-zinc-400 focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-od-accent ' +
  'disabled:cursor-not-allowed disabled:bg-zinc-50 disabled:opacity-60';

export interface GuestAuthCardProps {
  route: ParsedRoute;
  setupRequired: boolean;
  passwordResetAvailable: boolean;
  mfaChallengeToken: string | null;
  authUsername: string;
  authPassword: string;
  setupEmail: string;
  statusMessage: string;
  isError: boolean;
  statusErrorCode?: string | null;
  onDismissStatus?: () => void;
  isProcessing: boolean;
  onUsernameChange: (username: string) => void;
  onPasswordChange: (password: string) => void;
  onSetupEmailChange: (email: string) => void;
  onSetup: () => void;
  onLogin: () => void;
  onVerify2fa: (code: string) => Promise<void>;
  onCancel2fa: () => void;
  onNavigateGuestHash: (hash: string) => void;
}

export const GuestAuthCard: React.FC<GuestAuthCardProps> = (props) => {
  const { __ } = useI18n();
  const {
    route,
    setupRequired,
    passwordResetAvailable,
    mfaChallengeToken,
    onNavigateGuestHash,
  } = props;

  const heading =
    route.view === 'forgot-password'
      ? __("Forgot password")
      : route.view === 'reset-password'
        ? __("Reset password")
        : mfaChallengeToken
          ? __("Two-factor authentication")
          : __("Admin sign in");

  const subtitle =
    route.view === 'forgot-password'
      ? __("Enter your account username or email address to receive a password reset link.")
      : route.view === 'reset-password'
        ? __("Choose a new strong password for your OpenDash account.")
        : mfaChallengeToken
          ? __("Enter the 6-digit verification code from your authenticator app or a recovery code.")
          : __("Manage website content and design in one workspace.");

  const loginSlotMode =
    route.view === 'forgot-password'
      ? 'forgot_password'
      : route.view === 'reset-password'
        ? 'reset_password'
        : mfaChallengeToken
          ? 'mfa'
          : setupRequired
            ? 'setup'
            : 'login';
  const loginSlots = useAuthLoginSlots(loginSlotMode);

  return (
    <>
      <h1 className="mt-1.5 text-2xl font-bold tracking-tight text-zinc-950">{heading}</h1>
      <p className="mb-6 mt-1.5 text-sm text-zinc-600">{subtitle}</p>
      <LoginExtensionSlots
        items={loginSlots}
        position="before_form"
        mode={loginSlotMode}
        onQuickFill={
          loginSlotMode === 'login'
            ? (username, password) => {
                props.onUsernameChange(username);
                if (password !== undefined && password !== null) {
                  props.onPasswordChange(password);
                }
              }
            : undefined
        }
      />
      {route.view === 'forgot-password' ? (
        <ForgotPasswordForm
          passwordResetAvailable={passwordResetAvailable}
          onBackToLogin={() => onNavigateGuestHash('#/dashboard')}
        />
      ) : route.view === 'reset-password' ? (
        <ResetPasswordPage
          initialToken={route.resetToken}
          onBackToLogin={() => onNavigateGuestHash('#/dashboard')}
        />
      ) : mfaChallengeToken ? (
        <TwoFactorChallengeForm
          isProcessing={props.isProcessing}
          statusMessage={props.statusMessage}
          isError={props.isError}
          onSubmitCode={props.onVerify2fa}
          onCancel={props.onCancel2fa}
        />
      ) : (
        <AuthPanel
          setupRequired={setupRequired}
          user={null}
          authUsername={props.authUsername}
          authPassword={props.authPassword}
          setupEmail={props.setupEmail}
          statusMessage={props.statusMessage}
          isError={props.isError}
          statusErrorCode={props.statusErrorCode}
          onDismissStatus={props.onDismissStatus}
          isProcessing={props.isProcessing}
          onUsernameChange={props.onUsernameChange}
          onPasswordChange={props.onPasswordChange}
          onSetupEmailChange={props.onSetupEmailChange}
          onSetup={props.onSetup}
          onLogin={props.onLogin}
          onNavigateHash={onNavigateGuestHash}
        />
      )}
      <LoginExtensionSlots items={loginSlots} position="after_form" mode={loginSlotMode} />
      <LoginExtensionSlots items={loginSlots} position="footer" mode={loginSlotMode} />
    </>
  );
};

function TwoFactorChallengeForm({
  isProcessing,
  statusMessage,
  isError,
  onSubmitCode,
  onCancel,
}: {
  isProcessing: boolean;
  statusMessage: string;
  isError: boolean;
  onSubmitCode: (code: string) => Promise<void>;
  onCancel: () => void;
}) {
  const { __ } = useI18n();
  const [code, setCode] = useState('');
  const [useRecovery, setUseRecovery] = useState(false);

  return (
    <form
      data-testid="login-2fa-form"
      className="flex flex-col gap-3"
      onSubmit={event => {
        event.preventDefault();
        if (!code.trim() || isProcessing) return;
        void onSubmitCode(code.trim());
      }}
    >
      {statusMessage && <AdminAlert tone={isError ? 'error' : 'info'}>{statusMessage}</AdminAlert>}
      <label htmlFor="login-2fa-code" className="text-sm font-medium text-zinc-800">
        {useRecovery ? __("Recovery code") : __("6-digit verification code")}
      </label>
      <TextInput
        id="login-2fa-code"
        className={AUTH_INPUT_CLASS}
        placeholder={useRecovery ? __("XXXX-XXXX-XXXX") : __("123456")}
        autoComplete="one-time-code"
        inputMode={useRecovery ? 'text' : 'numeric'}
        value={code}
        onValueChange={setCode}
        disabled={isProcessing}
        autoFocus
      />
      <AdminLinkButton
        tone="accent"
        data-testid="toggle-recovery-code"
        className="self-start text-xs underline"
        disabled={isProcessing}
        onClick={() => {
          setUseRecovery(prev => !prev);
          setCode('');
        }}
      >
        {useRecovery ? __("Use authenticator 6-digit code instead") : __("Use a recovery code instead")}
      </AdminLinkButton>
      <div className="mt-1 flex flex-col gap-2">
        <AdminButton
          type="submit"
          id="login-2fa-submit"
          variant="primary"
          className="h-10 w-full"
          loading={isProcessing}
          disabled={!code.trim()}
        >
          {__("Verify and sign in")}
        </AdminButton>
        <AdminButton
          type="button"
          data-testid="back-to-login"
          variant="ghost"
          className="h-9 w-full"
          disabled={isProcessing}
          onClick={onCancel}
        >
          {__("Back to sign in")}
        </AdminButton>
      </div>
    </form>
  );
}

function ForgotPasswordForm({
  passwordResetAvailable,
  onBackToLogin,
}: {
  passwordResetAvailable: boolean;
  onBackToLogin: () => void;
}) {
  const { __ } = useI18n();
  const [identifier, setIdentifier] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const [sentMessage, setSentMessage] = useState('');

  if (!passwordResetAvailable) {
    return (
      <div className="space-y-4" data-testid="forgot-password-unavailable">
        <AdminAlert tone="warning">
          {__("Email password reset is not configured yet. Ask a site administrator to configure Email Notifications, or use offline CLI recovery on the server.")}
        </AdminAlert>
        <AdminButton type="button" variant="secondary" className="h-10 w-full" onClick={onBackToLogin}>
          {__("Back to sign in")}
        </AdminButton>
      </div>
    );
  }

  if (sentMessage) {
    return (
      <div className="space-y-4" data-testid="forgot-password-sent">
        <AdminAlert tone="success">{sentMessage}</AdminAlert>
        <AdminButton type="button" variant="primary" className="h-10 w-full" onClick={onBackToLogin}>
          {__("Back to sign in")}
        </AdminButton>
      </div>
    );
  }

  return (
    <form
      data-testid="forgot-password-form"
      className="flex flex-col gap-3"
      onSubmit={async event => {
        event.preventDefault();
        if (!identifier.trim() || busy) return;
        setBusy(true);
        setError('');
        try {
          const res = await requestPasswordReset(identifier.trim());
          const reply = res.message;
          setSentMessage(reply);
        } catch (err) {
          setError(err instanceof Error ? err.message : __("Could not request password reset."));
        } finally {
          setBusy(false);
        }
      }}
    >
      {error && <AdminAlert tone="error">{error}</AdminAlert>}
      <label htmlFor="forgot-password-identifier" className="text-sm font-medium text-zinc-800">
        {__("Username or email")}
      </label>
      <TextInput
        id="forgot-password-identifier"
        className={AUTH_INPUT_CLASS}
        placeholder={__("admin or name@example.com")}
        autoComplete="username"
        value={identifier}
        onValueChange={setIdentifier}
        disabled={busy}
        autoFocus
      />
      <div className="mt-1 flex flex-col gap-2">
        <AdminButton
          type="submit"
          id="forgot-password-submit"
          variant="primary"
          className="h-10 w-full"
          loading={busy}
          disabled={!identifier.trim()}
        >
          {__("Send reset instructions")}
        </AdminButton>
        <AdminButton type="button" variant="ghost" className="h-9 w-full" disabled={busy} onClick={onBackToLogin}>
          {__("Back to sign in")}
        </AdminButton>
      </div>
    </form>
  );
}

export function SignedInResetGuardCard({
  username,
  onSignOut,
  onBackToDashboard,
}: {
  username: string;
  onSignOut: () => void;
  onBackToDashboard: () => void;
}) {
  const { __ } = useI18n();
  useEffect(() => {
    scrubResetTokenFromUrl();
  }, []);

  return (
    <section className="od-admin-card max-w-xl space-y-4" data-testid="reset-password-signed-in-guard">
      <h2 className="text-lg font-semibold text-zinc-950">{__("Sign out before resetting password")}</h2>
      <p className="text-sm text-zinc-600">
        {__("You are currently signed in as {{username}}. Sign out first if you want to use a password reset link, or update your password from your profile.", { username })}
      </p>
      <div className="flex flex-wrap gap-2">
        <AdminButton type="button" variant="primary" onClick={onSignOut}>
          {__("Sign out and continue")}
        </AdminButton>
        <AdminButton type="button" variant="secondary" onClick={onBackToDashboard}>
          {__("Back to dashboard")}
        </AdminButton>
      </div>
    </section>
  );
}

export function MandatoryTwoFactorBanner({ onGoSecurity }: { onGoSecurity: () => void }) {
  const { __ } = useI18n();
  return (
    <AdminAlert tone="warning" className="mb-4 flex flex-wrap items-center justify-between gap-2" data-testid="mandatory-2fa-banner">
      <span>{__("Two-factor authentication (2FA) is required by your site's security policy before accessing other workspace tools.")}</span>
      <AdminButton type="button" size="sm" variant="secondary" onClick={onGoSecurity}>
        {__("Go to 2FA setup")}
      </AdminButton>
    </AdminAlert>
  );
}
