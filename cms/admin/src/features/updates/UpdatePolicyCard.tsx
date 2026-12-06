import React from 'react';
import type { UpdatesPolicyV1, UpdatesStateView } from '../../api/updates.ts';
import {
  ADMIN_CHECKBOX_CLASS,
  AdminBadge,
  AdminButton,
} from '../../components/AdminPrimitives.tsx';
import { formatSiteDate } from '../../i18n/format.ts';
import { useI18n } from '../../i18n/index.tsx';

interface UpdatePolicyCardProps {
  policy: UpdatesPolicyV1;
  state: UpdatesStateView;
  busy: boolean;
  readOnly: boolean;
  onChangeCheckEnabled: (checked: boolean) => void;
  onSavePolicy: () => void;
}

export const UpdatePolicyCard: React.FC<UpdatePolicyCardProps> = ({
  policy,
  state,
  busy,
  readOnly,
  onChangeCheckEnabled,
  onSavePolicy,
}) => {
  const { __ } = useI18n();
  const checkedAtText = state.last_checked_at ? formatSiteDate(state.last_checked_at) : __('Never');
  const autoRunText = state.last_auto_run_at ? formatSiteDate(state.last_auto_run_at) : __('Never');
  const keyText = state.last_verified_key_id ?? __('None');
  const errorText = state.last_error;

  return (
    <section
      className="rounded-xl border border-zinc-200 bg-white p-4"
      aria-labelledby="updates-policy-heading"
      data-testid="updates-policy-card"
    >
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div className="space-y-1">
          <div className="flex flex-wrap items-center gap-2">
            <h3 id="updates-policy-heading" className="text-base font-semibold text-zinc-950">
              {__('Update schedule & signature verification')}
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

        <AdminButton
          variant="primary"
          size="sm"
          loading={busy}
          disabled={readOnly || busy}
          onClick={onSavePolicy}
          data-testid="updates-save-policy-btn"
        >
          {__('Save update policy')}
        </AdminButton>
      </div>

      <div className="mt-3 flex items-start gap-2.5 border-t border-zinc-100 pt-3">
        <input
          id="updates-check-enabled"
          type="checkbox"
          className={ADMIN_CHECKBOX_CLASS}
          checked={policy.check_enabled}
          disabled={readOnly || busy}
          onChange={(e) => onChangeCheckEnabled(e.target.checked)}
          data-testid="updates-check-enabled-checkbox"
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
    </section>
  );
};
