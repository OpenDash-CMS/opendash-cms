import React, { useEffect, useState } from 'react';
import { getProfile, updateProfile, type UpdateProfileInput, type UserProfile } from '../../api/users.ts';
import {
  ADMIN_CONTROL_CLASS,
  AdminAlert,
  AdminBadge,
  AdminButton,
  AdminPageHeader,
  AdminTabPanel,
  AdminTabs,
} from '../../components/AdminPrimitives.tsx';
import { enumLabel } from '../../i18n/enumLabels.ts';
import { useI18n } from '../../i18n/index.tsx';
import { ProfileSessionsTab } from './ProfileSessionsTab.tsx';
import { ProfileTwoFactorTab } from './ProfileTwoFactorTab.tsx';
import { UserPasswordFields } from './UserPasswordFields.tsx';
import { userCreatedAt } from './userAccountHelpers.ts';

type ProfileTabId = 'account' | 'security' | 'sessions' | 'password';

function resolveProfileTab(raw?: string, lock2fa?: boolean): ProfileTabId {
  if (raw === 'security' || raw === 'sessions') return raw;
  if (lock2fa) return 'security';
  if (raw === 'password' || raw === 'account') return raw;
  return 'account';
}

interface UserProfilePanelProps {
  onDirtyChange?: (dirty: boolean) => void;
  csrfToken: string | null;
  initialTab?: string;
  totpSetupRequired?: boolean;
  onApiError: (error: unknown, fallback: string) => void;
  onProfileUpdated?: (profile: UserProfile) => void;
  onTwoFactorChanged?: () => Promise<void> | void;
}

export const UserProfilePanel: React.FC<UserProfilePanelProps> = ({
  csrfToken,
  initialTab,
  totpSetupRequired = false,
  onDirtyChange,
  onApiError,
  onProfileUpdated,
  onTwoFactorChanged,
}) => {
  const { __ } = useI18n();
  const [retry, setRetry] = useState(0);
  const [profile, setProfile] = useState<UserProfile | null>(null);
  const [username, setUsername] = useState('');
  const [email, setEmail] = useState('');
  const [emailCurrentPassword, setEmailCurrentPassword] = useState('');
  const [currentPassword, setCurrentPassword] = useState('');
  const [newPassword, setNewPassword] = useState('');
  const [confirmation, setConfirmation] = useState('');
  const [saving, setSaving] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [activeTab, setActiveTab] = useState<ProfileTabId>(() => resolveProfileTab(initialTab, totpSetupRequired));

  useEffect(() => {
    setActiveTab(prev => {
      const next = resolveProfileTab(initialTab, totpSetupRequired);
      return initialTab || totpSetupRequired ? next : prev;
    });
  }, [initialTab, totpSetupRequired]);

  const emailDirty = Boolean(profile && email.trim().toLowerCase() !== (profile.email ?? '').toLowerCase());
  const accountDirty = Boolean(profile && (username !== profile.username || emailDirty || emailCurrentPassword));
  const passwordDirty = Boolean(currentPassword || newPassword || confirmation);
  const formDirty = accountDirty || passwordDirty;
  useEffect(() => { onDirtyChange?.(formDirty); }, [formDirty, onDirtyChange]);
  useEffect(() => () => onDirtyChange?.(false), [onDirtyChange]);

  useEffect(() => {
    let active = true;
    getProfile()
      .then(data => {
        if (!active) return;
        setProfile(data);
        setUsername(data.username);
        setEmail(data.email ?? '');
      })
      .catch(err => {
        if (active) {
          setErrorMsg(__('Could not load your profile.'));
          onApiError(err, __('Could not load your profile.'));
        }
      });
    return () => { active = false; };
  }, [retry, __, onApiError]);

  const handleAccountSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!profile || !csrfToken || saving || totpSetupRequired) return;
    const payload: UpdateProfileInput = {};
    if (username.trim() && username.trim() !== profile.username) {
      payload.username = username.trim();
    }
    const nextEmail = email.trim();
    if (nextEmail.toLowerCase() !== (profile.email ?? '').toLowerCase()) {
      payload.email = nextEmail ? nextEmail : null;
      payload.current_password = emailCurrentPassword;
    }
    if (!payload.username && payload.email === undefined) {
      setErrorMsg(__('There are no changes to save.'));
      return;
    }
    setSaving(true);
    setMessage(null);
    setErrorMsg(null);
    try {
      const updated = await updateProfile(profile.version, payload, csrfToken);
      setProfile(updated);
      setUsername(updated.username);
      setEmail(updated.email ?? '');
      setEmailCurrentPassword('');
      setMessage(__('Your profile has been updated.'));
      onProfileUpdated?.(updated);
    } catch (err) {
      const msg = err instanceof Error ? err.message : __('Could not update your profile.');
      setErrorMsg(msg);
      onApiError(err, msg);
    } finally {
      setSaving(false);
    }
  };

  const handlePasswordSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!profile || !csrfToken || saving || totpSetupRequired) return;
    if (newPassword !== confirmation) {
      setErrorMsg(__('Passwords do not match.'));
      return;
    }
    setSaving(true);
    setMessage(null);
    setErrorMsg(null);
    try {
      const updated = await updateProfile(
        profile.version,
        { current_password: currentPassword, new_password: newPassword },
        csrfToken,
      );
      setProfile(updated);
      setCurrentPassword('');
      setNewPassword('');
      setConfirmation('');
      setMessage(__('Your profile has been updated.'));
      onProfileUpdated?.(updated);
    } catch (err) {
      const msg = err instanceof Error ? err.message : __('Could not update your profile.');
      setErrorMsg(msg);
      onApiError(err, msg);
    } finally {
      setSaving(false);
    }
  };

  if (!profile && errorMsg) {
    return (
      <AdminAlert tone="error">
        {errorMsg}{' '}
        <AdminButton size="sm" variant="secondary" onClick={() => { setErrorMsg(null); setRetry(v => v + 1); }}>
          {__('Retry')}
        </AdminButton>
      </AdminAlert>
    );
  }
  if (!profile) {
    return <p className="text-sm text-zinc-500">{__('Loading profile...')}</p>;
  }

  return (
    <section className="min-w-0 space-y-5" data-testid="user-profile-panel">
      <AdminPageHeader
        eyebrow={__('System')}
        title={__('My profile')}
        description={profile.created_at ? `${__('Created')}: ${userCreatedAt(profile.created_at)}` : undefined}
        actions={
          <AdminBadge tone={profile.role === 'admin' ? 'success' : 'neutral'}>
            {enumLabel(profile.role)}
          </AdminBadge>
        }
      />

      {message && <AdminAlert tone="success">{message}</AdminAlert>}
      {errorMsg && <AdminAlert tone="error">{errorMsg}</AdminAlert>}

      <AdminTabs
        tabs={[
          {
            id: 'account',
            label: __('Account info'),
            disabled: totpSetupRequired,
            dirty: Boolean((username.trim() && username.trim() !== profile.username) || emailDirty),
          },
          { id: 'security', label: __('Security & 2FA') },
          { id: 'sessions', label: __('Active sessions') },
          { id: 'password', label: __('Password'), disabled: totpSetupRequired, dirty: passwordDirty },
        ]}
        activeId={activeTab}
        onChange={setActiveTab}
        ariaLabel={__('Profile sections')}
        testId="profile-tabs"
        idPrefix="profile"
        wrap
      />

      <AdminTabPanel
        active={activeTab === 'account'}
        id="profile-panel-account"
        labelledBy="profile-tab-account"
        className="max-w-xl"
      >
        <form onSubmit={e => void handleAccountSubmit(e)} className="space-y-4">
          <label className="flex flex-col gap-1 text-sm font-medium text-zinc-800">
            <span>{__('Username / Display name')}</span>
            <input
              type="text"
              className={ADMIN_CONTROL_CLASS}
              value={username}
              disabled={saving}
              minLength={3}
              maxLength={32}
              required
              onChange={e => setUsername(e.target.value)}
            />
          </label>
          <label className="flex flex-col gap-1 text-sm font-medium text-zinc-800">
            <span>{__('Recovery email (optional)')}</span>
            <input
              type="email"
              data-testid="profile-email-input"
              className={ADMIN_CONTROL_CLASS}
              value={email}
              disabled={saving}
              placeholder={__('name@example.com')}
              onChange={e => setEmail(e.target.value)}
            />
          </label>
          {emailDirty && (
            <label className="flex flex-col gap-1 text-sm font-medium text-zinc-800">
              <span>{__('Current password (required to change email)')}</span>
              <input
                type="password"
                className={ADMIN_CONTROL_CLASS}
                value={emailCurrentPassword}
                disabled={saving}
                autoComplete="current-password"
                required
                onChange={e => setEmailCurrentPassword(e.target.value)}
              />
            </label>
          )}
          <div className="flex flex-wrap items-center gap-2 pt-1">
            <AdminButton type="submit" variant="primary" loading={saving} disabled={!csrfToken || !accountDirty || totpSetupRequired}>
              {saving ? __('Saving...') : __('Save profile')}
            </AdminButton>
            <AdminButton
              type="button"
              variant="secondary"
              disabled={saving || !accountDirty}
              onClick={() => {
                setUsername(profile.username);
                setEmail(profile.email ?? '');
                setEmailCurrentPassword('');
                setErrorMsg(null);
              }}
              data-testid="profile-account-discard-btn"
            >
              {__('Discard changes')}
            </AdminButton>
          </div>
        </form>
      </AdminTabPanel>

      <AdminTabPanel
        active={activeTab === 'password'}
        id="profile-panel-password"
        labelledBy="profile-tab-password"
        className="max-w-xl"
      >
        <form onSubmit={e => void handlePasswordSubmit(e)} className="space-y-4">
          <div>
            <h3 className="text-sm font-semibold text-zinc-900">{__('Change password')}</h3>
            <p className="mt-0.5 text-xs text-zinc-500">{__('Your current password is required when changing your password.')}</p>
          </div>
          <UserPasswordFields
            password={newPassword}
            confirmation={confirmation}
            required
            onPassword={setNewPassword}
            onConfirmation={setConfirmation}
            disabled={saving}
            currentPassword={currentPassword}
            onCurrentPassword={setCurrentPassword}
          />
          <div className="flex flex-wrap items-center gap-2 pt-1">
            <AdminButton type="submit" variant="primary" loading={saving} disabled={!csrfToken || !passwordDirty || totpSetupRequired}>
              {saving ? __('Saving...') : __('Save profile')}
            </AdminButton>
            <AdminButton
              type="button"
              variant="secondary"
              disabled={saving || !passwordDirty}
              onClick={() => {
                setCurrentPassword('');
                setNewPassword('');
                setConfirmation('');
                setErrorMsg(null);
              }}
              data-testid="profile-password-discard-btn"
            >
              {__('Discard changes')}
            </AdminButton>
          </div>
        </form>
      </AdminTabPanel>

      <AdminTabPanel
        active={activeTab === 'security'}
        id="profile-panel-security"
        labelledBy="profile-tab-security"
        className="space-y-3"
      >
        <ProfileTwoFactorTab
          csrfToken={csrfToken}
          username={profile.username}
          userRole={profile.role}
          onApiError={onApiError}
          onTwoFactorChanged={async () => {
            setRetry(v => v + 1);
            await onTwoFactorChanged?.();
          }}
        />
      </AdminTabPanel>

      <AdminTabPanel
        active={activeTab === 'sessions'}
        id="profile-panel-sessions"
        labelledBy="profile-tab-sessions"
        className="space-y-3"
      >
        <ProfileSessionsTab csrfToken={csrfToken} onApiError={onApiError} />
      </AdminTabPanel>
    </section>
  );
};
