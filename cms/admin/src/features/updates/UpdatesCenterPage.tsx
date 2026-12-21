import React, { useCallback, useEffect, useState } from 'react';
import { ApiClientError } from '../../api/client.ts';
import {
  applyOfficialUpdate,
  getUpdatesStatus,
  rollbackOfficialUpdate,
  saveUpdatesPolicy,
  type PackageUpdateItemDto,
  type UpdatesPolicyV1,
  type UpdatesStatusResponse,
} from '../../api/updates.ts';
import { AdminAlert, AdminButton, AdminPageHeader } from '../../components/AdminPrimitives.tsx';
import { useI18n } from '../../i18n/index.tsx';
import { CoreUpdateNoticeCard } from './CoreUpdateNoticeCard.tsx';
import { PackageUpdatesList } from './PackageUpdatesList.tsx';
import {
  UpdateConfirmModals,
  type ApplyConfirmState,
  type RollbackConfirmState,
} from './UpdateConfirmModals.tsx';
import { UpdatePolicyCard } from './UpdatePolicyCard.tsx';
import { invalidateUpdatesSummaryCache } from './UpdatesNoticeBanners.tsx';

interface UpdatesCenterPageProps {
  csrfToken: string | null;
  onApiError: (error: unknown, fallback: string) => void;
  onPackagesChanged?: () => void;
}

function asStringArray(value: unknown): string[] {
  return Array.isArray(value) ? value.filter((v): v is string => typeof v === 'string') : [];
}

export const UpdatesCenterPage: React.FC<UpdatesCenterPageProps> = ({
  csrfToken,
  onApiError,
  onPackagesChanged,
}) => {
  const { __ } = useI18n();
  const [data, setData] = useState<UpdatesStatusResponse | null>(null);
  const [draftPolicy, setDraftPolicy] = useState<UpdatesPolicyV1 | null>(null);
  const [loading, setLoading] = useState(true);
  const [refreshing, setRefreshing] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const [notice, setNotice] = useState('');
  const [applyConfirm, setApplyConfirm] = useState<ApplyConfirmState | null>(null);
  const [rollbackConfirm, setRollbackConfirm] = useState<RollbackConfirmState | null>(null);

  const loadStatus = useCallback(
    async (refresh = false, signal?: AbortSignal) => {
      if (refresh) setRefreshing(true);
      else setLoading(true);
      setError('');
      try {
        const res = await getUpdatesStatus(refresh, signal);
        if (signal?.aborted) return;
        setData(res);
        setDraftPolicy(res.policy);
      } catch (cause) {
        if (signal?.aborted) return;
        setError(cause instanceof Error ? cause.message : __('Could not load official updates.'));
        if (cause instanceof ApiClientError && cause.status === 401) {
          onApiError(cause, __('Your session has expired.'));
        }
      } finally {
        if (!signal?.aborted) {
          setLoading(false);
          setRefreshing(false);
        }
      }
    },
    [onApiError, __],
  );

  useEffect(() => {
    const controller = new AbortController();
    void loadStatus(false, controller.signal);
    return () => controller.abort();
  }, [loadStatus]);

  const executeApply = async (
    item: PackageUpdateItemDto,
    opts: { overwrite: boolean; confirmPerms: boolean; confirmMajor: boolean },
  ) => {
    if (!csrfToken || !item.latest_version || !item.content_digest) return;
    setBusy(true);
    setError('');
    setNotice('');
    try {
      const res = await applyOfficialUpdate(
        {
          kind: item.kind,
          package_id: item.package_id,
          expected_version: item.latest_version,
          expected_content_digest: item.content_digest,
          expected_generation: item.install_generation,
          allow_overwrite_modified: opts.overwrite,
          confirm_permission_changes: opts.confirmPerms,
          confirm_major_upgrade: opts.confirmMajor,
        },
        csrfToken,
      );
      setApplyConfirm(null);
      setNotice(__('Updated {{name}} to v{{ver}}.', { name: item.name, ver: res.version }));
      invalidateUpdatesSummaryCache();
      onPackagesChanged?.();
      await loadStatus(false);
    } catch (cause) {
      if (cause instanceof ApiClientError) {
        const code = cause.bodyCode ?? cause.errorCode;
        if (
          cause.status === 422
          && (code === 'updates.local_modified_confirm'
            || code === 'updates.permissions_confirm'
            || code === 'updates.major_confirm')
        ) {
          setApplyConfirm((prev) => ({
            item,
            modifiedFiles:
              asStringArray(cause.details?.modified_files).length > 0
                ? asStringArray(cause.details?.modified_files)
                : (prev?.modifiedFiles ?? item.modified_files),
            addedPermissions:
              asStringArray(cause.details?.permission_changes).length > 0
                ? asStringArray(cause.details?.permission_changes)
                : (prev?.addedPermissions ?? item.permission_changes.added),
            newPublicAssets:
              asStringArray(cause.details?.new_public_assets).length > 0
                ? asStringArray(cause.details?.new_public_assets)
                : (prev?.newPublicAssets ?? item.permission_changes.new_public_assets),
            requiresLocalOverwrite:
              Boolean(prev?.requiresLocalOverwrite) || code === 'updates.local_modified_confirm',
            requiresPermConfirm:
              Boolean(prev?.requiresPermConfirm) || code === 'updates.permissions_confirm',
            requiresMajorConfirm:
              Boolean(prev?.requiresMajorConfirm) || code === 'updates.major_confirm',
            overwriteChecked: opts.overwrite,
            permsChecked: opts.confirmPerms,
            majorChecked: opts.confirmMajor,
          }));
          return;
        }
        setError(cause.message);
      } else {
        setError(__('Could not apply official package update.'));
      }
      setApplyConfirm(null);
    } finally {
      setBusy(false);
    }
  };

  const handleRequestApply = (item: PackageUpdateItemDto) => {
    const needsPerms =
      item.permission_changes.added.length > 0 || item.permission_changes.new_public_assets.length > 0;
    if (item.local_modified || item.major_upgrade_required || needsPerms) {
      setApplyConfirm({
        item,
        modifiedFiles: item.modified_files,
        addedPermissions: item.permission_changes.added,
        newPublicAssets: item.permission_changes.new_public_assets,
        requiresLocalOverwrite: item.local_modified,
        requiresPermConfirm: needsPerms,
        requiresMajorConfirm: item.major_upgrade_required,
        overwriteChecked: !item.local_modified,
        permsChecked: !needsPerms,
        majorChecked: !item.major_upgrade_required,
      });
      return;
    }
    void executeApply(item, { overwrite: false, confirmPerms: false, confirmMajor: false });
  };

  const executeRollback = async (item: PackageUpdateItemDto, allowOverwrite: boolean) => {
    if (!csrfToken) return;
    setBusy(true);
    setError('');
    setNotice('');
    try {
      const res = await rollbackOfficialUpdate(
        {
          kind: item.kind,
          package_id: item.package_id,
          expected_generation: item.install_generation,
          allow_overwrite_modified: allowOverwrite,
        },
        csrfToken,
      );
      setRollbackConfirm(null);
      setNotice(__('Rolled back {{name}} to v{{ver}}. Plugin SQLite database preserved.', {
        name: item.name,
        ver: res.version,
      }));
      invalidateUpdatesSummaryCache();
      onPackagesChanged?.();
      await loadStatus(false);
    } catch (cause) {
      if (cause instanceof ApiClientError) {
        const code = cause.bodyCode ?? cause.errorCode;
        if (cause.status === 422 && code === 'updates.local_modified_confirm') {
          setRollbackConfirm({
            item,
            modifiedFiles: asStringArray(cause.details?.modified_files),
            requiresLocalOverwrite: true,
            overwriteChecked: false,
          });
          return;
        }
        setError(cause.message);
      } else {
        setError(__('Could not roll back package.'));
      }
      setRollbackConfirm(null);
    } finally {
      setBusy(false);
    }
  };

  const handleSavePolicy = async (nextPolicy: UpdatesPolicyV1) => {
    if (!csrfToken) return;
    setBusy(true);
    setError('');
    setNotice('');
    try {
      const saved = await saveUpdatesPolicy(nextPolicy, csrfToken, data?.policy_guard);
      setDraftPolicy(saved);
      setNotice(__('Update policy saved.'));
      invalidateUpdatesSummaryCache();
      await loadStatus(false);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : __('Could not save update policy.'));
    } finally {
      setBusy(false);
    }
  };

  const handleTogglePackageAutoUpdate = async (item: PackageUpdateItemDto, enabled: boolean) => {
    if (!data || !csrfToken) return;
    const key = `${item.kind}:${item.package_id}`;
    const set = new Set(data.policy.auto_update_packages);
    if (enabled) set.add(key);
    else set.delete(key);
    const nextPackages = Array.from(set).sort();
    const nextSavedPolicy: UpdatesPolicyV1 = {
      ...data.policy,
      auto_update_packages: nextPackages,
    };
    const previousData = data;
    setDraftPolicy((prev) => (prev ? { ...prev, auto_update_packages: nextPackages } : nextSavedPolicy));
    setData((prev) =>
      prev
        ? {
            ...prev,
            packages: prev.packages.map((pkg) =>
              pkg.kind === item.kind && pkg.package_id === item.package_id
                ? { ...pkg, auto_update_enabled: enabled }
                : pkg,
            ),
          }
        : prev,
    );
    setBusy(true);
    setError('');
    setNotice('');
    try {
      const saved = await saveUpdatesPolicy(nextSavedPolicy, csrfToken, data.policy_guard);
      setData((prev) => (prev ? { ...prev, policy: saved } : prev));
      setDraftPolicy((prev) =>
        prev ? { ...prev, auto_update_packages: saved.auto_update_packages } : saved,
      );
      setNotice(__('Update policy saved.'));
      invalidateUpdatesSummaryCache();
    } catch (cause) {
      setData(previousData);
      setDraftPolicy((prev) =>
        prev ? { ...prev, auto_update_packages: previousData.policy.auto_update_packages } : previousData.policy,
      );
      setError(cause instanceof Error ? cause.message : __('Could not save update policy.'));
    } finally {
      setBusy(false);
    }
  };

  const errorText = error;
  const noticeText = notice;
  const degradedText = data?.degraded_error ?? '';
  const policyDirty = Boolean(data && draftPolicy && draftPolicy.check_enabled !== data.policy.check_enabled);

  return (
    <section className="space-y-4" data-testid="updates-center-page">
      <AdminPageHeader
        eyebrow={__('Utilities')}
        title={__('Official Updates')}
        description={__('Review verified OpenDash Core release notices, update official themes and plugins, or roll back safely.')}
        actions={
          <AdminButton
            variant="secondary"
            size="sm"
            loading={refreshing}
            disabled={busy || refreshing || loading || Boolean(data?.safe_mode) || Boolean(data?.updates_disabled)}
            onClick={() => void loadStatus(true)}
            data-testid="updates-refresh-btn"
          >
            {refreshing ? __('Checking…') : __('Check now')}
          </AdminButton>
        }
      />

      {data?.safe_mode && (
        <AdminAlert tone="warning" data-testid="updates-safe-mode-banner">
          {__('Safe Mode is active: official updates, policy edits, and rollbacks are paused until the site recovers.')}
        </AdminAlert>
      )}
      {data?.updates_disabled && (
        <AdminAlert tone="info" data-testid="updates-disabled-banner">
          {__('Remote official updates checks are disabled via OPENDASH_UPDATES_DISABLED. Offline rollback remains available unless Safe Mode is active.')}
        </AdminAlert>
      )}
      {degradedText && (
        <AdminAlert tone="warning" data-testid="updates-degraded-banner">
          {__('Could not reach the Official OpenDash update feed; showing local status only:')} {degradedText}
        </AdminAlert>
      )}
      {noticeText && <AdminAlert tone="success" data-testid="updates-notice-alert">{noticeText}</AdminAlert>}
      {errorText && <AdminAlert tone="error" data-testid="updates-error-alert">{errorText}</AdminAlert>}

      {loading && !data ? (
        <p role="status" className="text-sm text-zinc-600">{__('Loading official updates…')}</p>
      ) : data && draftPolicy ? (
        <div className="space-y-4">
          <CoreUpdateNoticeCard core={data.core_notice} />
          <UpdatePolicyCard
            policy={draftPolicy}
            state={data.state}
            dirty={policyDirty}
            busy={busy}
            readOnly={data.safe_mode || !csrfToken}
            onChangeCheckEnabled={(checked) =>
              setDraftPolicy((prev) => (prev ? { ...prev, check_enabled: checked } : prev))
            }
            onDiscardPolicy={() =>
              setDraftPolicy((prev) => (prev ? { ...prev, check_enabled: data.policy.check_enabled } : prev))
            }
            onSavePolicy={() => void handleSavePolicy({ ...data.policy, check_enabled: draftPolicy.check_enabled })}
          />
          <PackageUpdatesList
            packages={data.packages}
            safeMode={data.safe_mode}
            updatesDisabled={data.updates_disabled}
            busy={busy}
            onRequestApply={handleRequestApply}
            onRequestRollback={(item) =>
              setRollbackConfirm({
                item,
                modifiedFiles: [],
                requiresLocalOverwrite: false,
                overwriteChecked: false,
              })
            }
            onToggleAutoUpdate={(item, enabled) => void handleTogglePackageAutoUpdate(item, enabled)}
          />
        </div>
      ) : null}

      <UpdateConfirmModals
        applyState={applyConfirm}
        rollbackState={rollbackConfirm}
        busy={busy}
        onUpdateApplyState={setApplyConfirm}
        onUpdateRollbackState={setRollbackConfirm}
        onConfirmApply={() => {
          if (!applyConfirm) return;
          void executeApply(applyConfirm.item, {
            overwrite: applyConfirm.overwriteChecked,
            confirmPerms: applyConfirm.permsChecked,
            confirmMajor: applyConfirm.majorChecked,
          });
        }}
        onConfirmRollback={() => {
          if (!rollbackConfirm) return;
          void executeRollback(rollbackConfirm.item, rollbackConfirm.overwriteChecked);
        }}
      />
    </section>
  );
};
