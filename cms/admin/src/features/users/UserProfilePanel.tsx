import { __, useI18n } from '../../i18n/index.tsx';
import { UserPasswordFields } from './UserPasswordFields.tsx';
import { userCreatedAt } from './userAccountHelpers.ts';
import { ProfileSessionsTab } from './ProfileSessionsTab.tsx';
import { ProfileTwoFactorTab } from './ProfileTwoFactorTab.tsx';
import React, { useEffect, useState } from 'react';
import { getProfile, updateProfile, type UpdateProfileInput, type UserProfile } from '../../api/users.ts';
import {
  AdminAlert,
  AdminBadge,
  AdminButton,
  AdminTabPanel,
  AdminTabs,
} from '../../components/AdminPrimitives.tsx';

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

const INPUT_CLASS =
  'h-9 w-full rounded-md border border-zinc-300 bg-white px-3 text-sm text-zinc-900 ' +
  'focus:border-od-accent focus:outline-none disabled:opacity-50';

export const UserProfilePanel: React.FC<UserProfilePanelProps> = ({
  csrfToken,
  initialTab,
  totpSetupRequired = false,
  onDirtyChange, onApiError,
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
  const formDirty = Boolean(profile && (username !== profile.username || emailDirty || emailCurrentPassword || currentPassword || newPassword || confirmation));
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
      .catch(err => { if (active) { setErrorMsg(__("Could not load your profile.")); onApiError(err, __("Could not load your profile.")); } });
    return () => {
      active = false;
    };
  }, [retry]);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!profile || !csrfToken || saving || totpSetupRequired) return;
    if (newPassword !== confirmation) { setErrorMsg(__("Passwords do not match.")); return; }
    setSaving(true);
    setMessage(null);
    setErrorMsg(null);
    try {
      const payload: UpdateProfileInput = {};
      if (username.trim() && username.trim() !== profile.username) {
        payload.username = username.trim();
      }
      const nextEmail = email.trim();
      if (nextEmail.toLowerCase() !== (profile.email ?? '').toLowerCase()) {
        payload.email = nextEmail ? nextEmail : null;
      }
      if (newPassword) {
        payload.current_password = currentPassword;
        payload.new_password = newPassword;
      } else if (payload.email !== undefined) {
        payload.current_password = emailCurrentPassword;
      }
      if (!payload.username && payload.email === undefined && !payload.new_password) {
        setErrorMsg(__("There are no changes to save."));
        setSaving(false);
        return;
      }
      const updated = await updateProfile(profile.version, payload, csrfToken);
      setProfile(updated);
      setUsername(updated.username);
      setEmail(updated.email ?? '');
      setEmailCurrentPassword('');
      setCurrentPassword('');
      setNewPassword('');
      setConfirmation('');
      setMessage(__("Your profile has been updated."));
      onProfileUpdated?.(updated);
    } catch (err) {
      const msg = err instanceof Error ? err.message : __("Could not update your profile.");
      setErrorMsg(msg);
      onApiError(err, msg);
    } finally {
      setSaving(false);
    }
  };

  if (!profile && errorMsg) return <AdminAlert tone="error">{errorMsg}<AdminButton onClick={() => { setErrorMsg(null); setRetry(v => v + 1); }}>{__("Retry")}</AdminButton></AdminAlert>;
  if (!profile) {
    return <p className="text-sm text-zinc-500">{__("Loading profile...")}</p>;
  }

  return (
    <section className="min-w-0 space-y-5" data-testid="user-profile-panel">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <p className="text-xs font-semibold uppercase tracking-widest text-od-accent">{__("System")}</p>
          <h2 className="mt-1 text-2xl font-bold tracking-tight text-zinc-950">{__("My profile")}</h2>
          <p className="mt-1 text-xs text-zinc-500">
            {__("Version v")}{profile.version}
            {profile.created_at ? <> · {__("Created")}: {userCreatedAt(profile.created_at)}</> : null}
          </p>
        </div>
        <AdminBadge tone={profile.role === 'admin' ? 'success' : 'neutral'} className="uppercase">
          {profile.role}
        </AdminBadge>
      </div>
      {message && <AdminAlert tone="success">{message}</AdminAlert>}
      {errorMsg && <AdminAlert tone="error">{errorMsg}</AdminAlert>}
      <AdminTabs
        tabs={[
          {
            id: 'account',
            label: __("Account info"),
            disabled: totpSetupRequired,
            dirty: Boolean((username.trim() && username.trim() !== profile.username) || emailDirty),
          },
          {
            id: 'security',
            label: __("Security & 2FA"),
          },
          {
            id: 'sessions',
            label: __("Active sessions"),
          },
          {
            id: 'password',
            label: __("Password"),
            disabled: totpSetupRequired,
            dirty: Boolean(currentPassword || newPassword || confirmation),
          },
        ]}
        activeId={activeTab}
        onChange={setActiveTab}
        ariaLabel={__("Profile sections")}
        testId="profile-tabs"
        idPrefix="profile"
        wrap
      />
      {(activeTab === 'account' || activeTab === 'password') && (
        <form onSubmit={handleSubmit} className="space-y-4">
          <AdminTabPanel
            active={activeTab === 'account'}
            id="profile-panel-account"
            labelledBy="profile-tab-account"
            className="max-w-xl space-y-3"
          >
            <label className="flex flex-col gap-1 text-sm font-medium text-zinc-800">
              <span>{__("Username / Display name")}</span>
              <input
                type="text"
                className={INPUT_CLASS}
                value={username}
                disabled={saving}
                minLength={3}
                maxLength={32}
                onChange={e => setUsername(e.target.value)}
                required
              />
            </label>
            <label className="flex flex-col gap-1 text-sm font-medium text-zinc-800">
              <span>{__("Recovery email (optional)")}</span>
              <input
                type="email"
                data-testid="profile-email-input"
                className={INPUT_CLASS}
                value={email}
                disabled={saving}
                placeholder={__("name@example.com")}
                onChange={e => setEmail(e.target.value)}
              />
            </label>
            {emailDirty && (
              <label className="flex flex-col gap-1 text-sm font-medium text-zinc-800">
                <span>{__("Current password (required to change email)")}</span>
                <input
                  type="password"
                  className={INPUT_CLASS}
                  value={emailCurrentPassword}
                  disabled={saving}
                  autoComplete="current-password"
                  onChange={e => setEmailCurrentPassword(e.target.value)}
                  required
                />
              </label>
            )}
          </AdminTabPanel>
          <AdminTabPanel
            active={activeTab === 'password'}
            id="profile-panel-password"
            labelledBy="profile-tab-password"
            className="max-w-xl space-y-3"
          >
            <div>
              <h3 className="text-sm font-semibold text-zinc-900">{__("Change password (optional)")}</h3>
              <p className="mt-0.5 text-xs text-zinc-500">{__("Your current password is required when changing your password.")}</p>
            </div>
            <UserPasswordFields password={newPassword} confirmation={confirmation} required={false}
              onPassword={setNewPassword} onConfirmation={setConfirmation} disabled={saving}
              currentPassword={currentPassword} onCurrentPassword={setCurrentPassword} />
          </AdminTabPanel>
          <AdminButton type="submit" variant="primary" loading={saving} disabled={!csrfToken}>
            {saving ? __("Saving...") : __("Save profile")}
          </AdminButton>
        </form>
      )}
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
