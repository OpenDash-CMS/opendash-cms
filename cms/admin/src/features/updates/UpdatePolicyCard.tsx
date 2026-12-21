import React from 'react';
import type { UpdatesPolicyV1, UpdatesStateView } from '../../api/updates.ts';
import {
  ADMIN_CHECKBOX_CLASS,
  AdminBadge,
  AdminButton,
  AdminSubPanel,
} from '../../components/AdminPrimitives.tsx';
import { formatSiteDate } from '../../i18n/format.ts';
import { useI18n } from '../../i18n/index.tsx';

interface UpdatePolicyCardProps {
  policy: UpdatesPolicyV1;
  state: UpdatesStateView;
  dirty: boolean;
  busy: boolean;
  readOnly: boolean;
  onChangeCheckEnabled: (checked: boolean) => void;
  onDiscardPolicy: () => void;
  onSavePolicy: () => void;
}

export const UpdatePolicyCard: React.FC<UpdatePolicyCardProps> = ({
  policy,
  state,
  dirty,
  busy,
  readOnly,
  onChangeCheckEnabled,
  onDiscardPolicy,
  onSavePolicy,
}) => {
  const { __ } = useI18n();
  const checkedAtText = state.last_checked_at ? formatSiteDate(state.last_checked_at) : __('Never');
  const autoRunText = state.last_auto_run_at ? formatSiteDate(state.last_auto_run_at) : __('Never');
  const keyText = state.last_verified_key_id ?? __('None');
  const errorText = state.last_error ? __('Could not load official updates.') : '';

  return (
    <AdminSubPanel
      as="section"
      aria-labelledby="updates-policy-heading"
      data-testid="updates-policy-card"
    >
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div className="space-y-1">
          <div className="flex flex-wrap items-center gap-2">
            <h3 id="updates-policy-heading" className="text-base font-semibold text-zinc-950">
              {__('Automatic checks')}
            </h3>
            <AdminBadge tone={state.signature_verified ? 'success' : 'neutral'}>
              {state.signature_verified ? __('Ed25519 verified') : __('Unverified / offline')}
            </AdminBadge>
            {state.stale && <AdminBadge tone="warning">{__('Cached snapshot stale')}</AdminBadge>}
          </div>
          <p className="text-xs text-zinc-600">
            {__('Signed sequence: #{{seq}} · Key: {{key}} · Auto-update opt-ins: {{count}}', {
              seq: state.last_verified_sequence,
              key: keyText,
              count: policy.auto_update_packages.length,
            })}
          </p>
          <p className="text-xs text-zinc-500">
            {__('Last checked: {{checked}} · Last auto-update pass: {{autoRun}}', {
              checked: checkedAtText,
              autoRun: autoRunText,
            })}
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <AdminButton
            variant="secondary"
            size="sm"
            disabled={readOnly || busy || !dirty}
            onClick={onDiscardPolicy}
            data-testid="updates-discard-policy-btn"
          >
            {__('Discard')}
          </AdminButton>
          <AdminButton
            variant="primary"
            size="sm"
            loading={busy}
            disabled={readOnly || busy || !dirty}
            onClick={onSavePolicy}
            data-testid="updates-save-policy-btn"
          >
            {__('Save update policy')}
          </AdminButton>
        </div>
      </div>

      <div className="mt-3 flex items-start gap-2.5 border-t border-zinc-200/80 pt-3">
        <input
          id="updates-check-enabled"
          type="checkbox"
          className={ADMIN_CHECKBOX_CLASS}
          checked={policy.check_enabled}
          disabled={readOnly || busy}
          data-testid="updates-check-enabled-checkbox"
          onChange={(e) => onChangeCheckEnabled(e.target.checked)}
        />
        <label htmlFor="updates-check-enabled" className="text-sm text-zinc-800">
          {__('Automatically check the Official OpenDash feed and apply safe patch/minor updates for opted-in packages.')}
        </label>
      </div>

      {errorText && (
        <p className="mt-2 break-words text-xs text-rose-700" role="status">
          {__('Last feed check error:')} {errorText}
        </p>
      )}
    </AdminSubPanel>
  );
};
