import React from 'react';
import type { PackageUpdateItemDto } from '../../api/updates.ts';
import { ADMIN_CHECKBOX_CLASS, AdminAlert } from '../../components/AdminPrimitives.tsx';
import { ConfirmDialog } from '../../components/ConfirmDialog.tsx';
import { useI18n } from '../../i18n/index.tsx';

export interface ApplyConfirmState {
  item: PackageUpdateItemDto;
  modifiedFiles: string[];
  addedPermissions: string[];
  newPublicAssets: string[];
  requiresLocalOverwrite: boolean;
  requiresPermConfirm: boolean;
  requiresMajorConfirm: boolean;
  overwriteChecked: boolean;
  permsChecked: boolean;
  majorChecked: boolean;
}

export interface RollbackConfirmState {
  item: PackageUpdateItemDto;
  modifiedFiles: string[];
  requiresLocalOverwrite: boolean;
  overwriteChecked: boolean;
}

interface UpdateConfirmModalsProps {
  applyState: ApplyConfirmState | null;
  rollbackState: RollbackConfirmState | null;
  busy: boolean;
  onUpdateApplyState: (next: ApplyConfirmState | null) => void;
  onUpdateRollbackState: (next: RollbackConfirmState | null) => void;
  onConfirmApply: () => void;
  onConfirmRollback: () => void;
}

export const UpdateConfirmModals: React.FC<UpdateConfirmModalsProps> = ({
  applyState,
  rollbackState,
  busy,
  onUpdateApplyState,
  onUpdateRollbackState,
  onConfirmApply,
  onConfirmRollback,
}) => {
  const { __ } = useI18n();

  const applyReady = Boolean(
    applyState
      && (!applyState.requiresLocalOverwrite || applyState.overwriteChecked)
      && (!applyState.requiresPermConfirm || applyState.permsChecked)
      && (!applyState.requiresMajorConfirm || applyState.majorChecked),
  );
  const rollbackReady = Boolean(
    rollbackState && (!rollbackState.requiresLocalOverwrite || rollbackState.overwriteChecked),
  );

  const applyTitle = applyState
    ? __('Confirm official update for {{name}}', { name: applyState.item.name })
    : '';
  const applyDesc = applyState
    ? __('Review warnings below before replacing files with official release v{{ver}}.', {
        ver: applyState.item.latest_version ?? '',
      })
    : '';
  const rollbackTitle = rollbackState
    ? __('Roll back {{name}}', { name: rollbackState.item.name })
    : '';
  const rollbackDesc = rollbackState
    ? __('Restore v{{ver}} from the pre-update snapshot. Existing plugin SQLite database data is preserved.', {
        ver: rollbackState.item.rollback_version ?? __('previous version'),
      })
    : '';

  return (
    <>
      <ConfirmDialog
        open={Boolean(applyState)}
        title={applyTitle}
        description={applyDesc}
        confirmLabel={__('Apply official update')}
        cancelLabel={__('Cancel')}
        tone={applyState?.requiresLocalOverwrite || applyState?.requiresPermConfirm ? 'danger' : 'primary'}
        confirmDisabled={!applyReady}
        busy={busy}
        testId="updates-apply-confirm-dialog"
        onCancel={() => onUpdateApplyState(null)}
        onConfirm={onConfirmApply}
      >
        {applyState && (
          <div className="space-y-3 text-xs text-zinc-700">
            {applyState.requiresLocalOverwrite && (
              <div className="space-y-2 rounded-lg border border-rose-200 bg-rose-50/60 p-3">
                <p className="font-semibold text-rose-900">
                  {__('Local edits on disk will be overwritten')}
                </p>
                {applyState.modifiedFiles.length > 0 && (
                  <ul className="max-h-24 list-disc overflow-y-auto pl-4 font-mono text-[11px] text-rose-800">
                    {applyState.modifiedFiles.map((file, idx) => (
                      <li key={idx}>{file}</li>
                    ))}
                  </ul>
                )}
                <label className="flex items-start gap-2 text-rose-900">
                  <input
                    type="checkbox"
                    className={ADMIN_CHECKBOX_CLASS}
                    checked={applyState.overwriteChecked}
                    onChange={(e) =>
                      onUpdateApplyState({ ...applyState, overwriteChecked: e.target.checked })
                    }
                    data-testid="updates-confirm-overwrite-checkbox"
                  />
                  <span>{__('I understand local file changes on disk will be replaced.')}</span>
                </label>
              </div>
            )}

            {applyState.requiresPermConfirm && (
              <div className="space-y-2 rounded-lg border border-amber-200 bg-amber-50/60 p-3">
                <p className="font-semibold text-amber-950">
                  {__('Permission or public asset expansion detected')}
                </p>
                {applyState.addedPermissions.length > 0 && (
                  <ul className="list-disc pl-4 font-mono text-[11px] text-amber-900">
                    {applyState.addedPermissions.map((perm, idx) => (
                      <li key={idx}>{perm}</li>
                    ))}
                  </ul>
                )}
                {applyState.newPublicAssets.length > 0 && (
                  <ul className="list-disc pl-4 font-mono text-[11px] text-amber-900">
                    {applyState.newPublicAssets.map((asset, idx) => (
                      <li key={idx}>{asset}</li>
                    ))}
                  </ul>
                )}
                <label className="flex items-start gap-2 text-amber-950">
                  <input
                    type="checkbox"
                    className={ADMIN_CHECKBOX_CLASS}
                    checked={applyState.permsChecked}
                    onChange={(e) =>
                      onUpdateApplyState({ ...applyState, permsChecked: e.target.checked })
                    }
                    data-testid="updates-confirm-perms-checkbox"
                  />
                  <span>{__('Approve newly requested permissions and public assets.')}</span>
                </label>
              </div>
            )}

            {applyState.requiresMajorConfirm && (
              <div className="space-y-2 rounded-lg border border-amber-200 bg-amber-50/60 p-3">
                <p className="font-semibold text-amber-950">
                  {__('Major or 0.x minor series upgrade')}
                </p>
                <label className="flex items-start gap-2 text-amber-950">
                  <input
                    type="checkbox"
                    className={ADMIN_CHECKBOX_CLASS}
                    checked={applyState.majorChecked}
                    onChange={(e) =>
                      onUpdateApplyState({ ...applyState, majorChecked: e.target.checked })
                    }
                    data-testid="updates-confirm-major-checkbox"
                  />
                  <span>{__('Confirm major upgrade compatibility before applying.')}</span>
                </label>
              </div>
            )}
          </div>
        )}
      </ConfirmDialog>

      <ConfirmDialog
        open={Boolean(rollbackState)}
        title={rollbackTitle}
        description={rollbackDesc}
        confirmLabel={__('Confirm rollback')}
        cancelLabel={__('Cancel')}
        tone="danger"
        confirmDisabled={!rollbackReady}
        busy={busy}
        testId="updates-rollback-confirm-dialog"
        onCancel={() => onUpdateRollbackState(null)}
        onConfirm={onConfirmRollback}
      >
        {rollbackState && (
          <div className="space-y-3 text-xs">
            {rollbackState.item.plugin_db_schema_changed && (
              <AdminAlert tone="warning" className="text-xs">
                {__('Plugin SQLite schema changed since the previous version. Live database data will be kept, so verify plugin behavior after rolling back.')}
              </AdminAlert>
            )}
            {rollbackState.requiresLocalOverwrite && (
              <div className="space-y-2 rounded-lg border border-rose-200 bg-rose-50/60 p-3">
                <p className="font-semibold text-rose-900">
                  {__('Local edits on disk will be overwritten during rollback')}
                </p>
                {rollbackState.modifiedFiles.length > 0 && (
                  <ul className="max-h-24 list-disc overflow-y-auto pl-4 font-mono text-[11px] text-rose-800">
                    {rollbackState.modifiedFiles.map((file, idx) => (
                      <li key={idx}>{file}</li>
                    ))}
                  </ul>
                )}
                <label className="flex items-start gap-2 text-rose-900">
                  <input
                    type="checkbox"
                    className={ADMIN_CHECKBOX_CLASS}
                    checked={rollbackState.overwriteChecked}
                    onChange={(e) =>
                      onUpdateRollbackState({
                        ...rollbackState,
                        overwriteChecked: e.target.checked,
                      })
                    }
                    data-testid="updates-rollback-overwrite-checkbox"
                  />
                  <span>{__('Overwrite modified files and restore previous version.')}</span>
                </label>
              </div>
            )}
          </div>
        )}
      </ConfirmDialog>
    </>
  );
};
