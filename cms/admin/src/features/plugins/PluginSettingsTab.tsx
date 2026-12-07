import React from 'react';
import {
  ADMIN_CONTROL_CLASS,
  AdminAlert,
  AdminButton,
  AdminEmptyState,
  AdminSubPanel,
} from '../../components/AdminPrimitives.tsx';
import { useI18n } from '../../i18n/index.tsx';
import type { PluginSettingsSnapshot, PluginSummary } from '../../types.ts';
import { OwnerOptionsForm } from '../shared/OwnerOptionsForm.tsx';

export interface PluginSettingsTabProps {
  plugins: PluginSummary[];
  effectivePluginId: string;
  targetPlugin?: PluginSummary;
  settingsSnapshot: PluginSettingsSnapshot | null;
  settingsDraft: Record<string, unknown>;
  settingsLoading: boolean;
  settingsSaving: boolean;
  settingsNotice: string;
  settingsError: string;
  currentSettingsDirty: boolean;
  busy: boolean;
  csrfToken?: string | null;
  onSelectPlugin: (pluginId: string) => void;
  onReloadFromServer: () => void;
  onReviewLatest: () => void;
  onDraftChange: (next: Record<string, unknown>) => void;
  onDiscard: () => void;
  onSave: () => void;
  onApiError: (error: unknown, fallback: string) => void;
  onOpenWorkspace: (pluginId: string) => void;
  onOpenLogs: (pluginId: string) => void;
}

export const PluginSettingsTab: React.FC<PluginSettingsTabProps> = ({
  plugins,
  effectivePluginId,
  targetPlugin,
  settingsSnapshot,
  settingsDraft,
  settingsLoading,
  settingsSaving,
  settingsNotice,
  settingsError,
  currentSettingsDirty,
  busy,
  csrfToken,
  onSelectPlugin,
  onReloadFromServer,
  onReviewLatest,
  onDraftChange,
  onDiscard,
  onSave,
  onApiError,
  onOpenWorkspace,
  onOpenLogs,
}) => {
  const { __ } = useI18n();

  return (
    <div className="space-y-4">
      <label className="flex max-w-2xl flex-col gap-1 text-xs font-medium text-zinc-700">
        <span>{__('Plugin settings')}</span>
        <select
          className={ADMIN_CONTROL_CLASS}
          value={effectivePluginId}
          disabled={settingsSaving || busy || plugins.length === 0}
          onChange={e => onSelectPlugin(e.target.value)}
        >
          {plugins.length === 0 && <option value="">{__('No plugins installed')}</option>}
          {plugins.map(plugin => (
            <option key={plugin.id} value={plugin.id}>
              {plugin.name} ({plugin.id})
            </option>
          ))}
        </select>
      </label>

      {targetPlugin ? (
        <AdminSubPanel as="section" className="max-w-2xl space-y-4" aria-labelledby="plugin-settings-heading">
          <div className="flex flex-wrap items-center justify-between gap-2 border-b border-zinc-200/80 pb-3">
            <h3 id="plugin-settings-heading" className="text-sm font-semibold text-zinc-950">
              {__('Plugin settings:')}{' '}{targetPlugin.name} ({targetPlugin.id})
            </h3>
            <div className="flex flex-wrap items-center gap-2">
              <AdminButton
                variant="secondary"
                size="sm"
                loading={settingsLoading}
                disabled={settingsSaving || currentSettingsDirty}
                onClick={onReloadFromServer}
              >
                {__('Reload from server')}
              </AdminButton>
              {currentSettingsDirty && (
                <AdminButton
                  variant="secondary"
                  size="sm"
                  disabled={settingsLoading || settingsSaving}
                  onClick={onReviewLatest}
                >
                  {__('Review latest settings and keep changes')}
                </AdminButton>
              )}
            </div>
          </div>

          {settingsLoading && (
            <p role="status" className="text-sm text-zinc-600">
              {__('Loading plugin settings…')}
            </p>
          )}
          {!settingsLoading && !settingsSnapshot && settingsError && (
            <AdminAlert tone="error">{settingsError}</AdminAlert>
          )}
          {!settingsLoading && settingsSnapshot && settingsSnapshot.fields.length === 0 && (
            <AdminEmptyState
              data-testid="plugin-settings-empty-state"
              action={
                <div className="flex flex-wrap items-center justify-center gap-2">
                  {targetPlugin.enabled && (
                    <AdminButton variant="secondary" size="sm" onClick={() => onOpenWorkspace(targetPlugin.id)}>
                      {__('Open workspace')}
                    </AdminButton>
                  )}
                  <AdminButton variant="ghost" size="sm" onClick={() => onOpenLogs(targetPlugin.id)}>
                    {__('View logs')}
                  </AdminButton>
                </div>
              }
            >
              {__('This plugin has no configurable settings.')}
            </AdminEmptyState>
          )}
          {!settingsLoading && settingsSnapshot && settingsSnapshot.fields.length > 0 && (
            <OwnerOptionsForm
              ownerKind="plugin"
              ownerId={settingsSnapshot.plugin_id}
              title={__('Plugin settings ({{value1}})', { value1: targetPlugin.name })}
              fields={settingsSnapshot.fields}
              values={settingsDraft}
              savedValues={settingsSnapshot.values}
              version={settingsSnapshot.version}
              csrfToken={csrfToken ?? null}
              saving={settingsSaving}
              notice={settingsNotice}
              error={settingsError}
              embedded
              hideVersionBadge
              submitLabel={settingsSaving ? __('Saving…') : __('Save settings')}
              testId="plugin-settings-form"
              onChange={onDraftChange}
              onDiscard={onDiscard}
              onSubmit={onSave}
              onApiError={onApiError}
            />
          )}
        </AdminSubPanel>
      ) : (
        <AdminAlert tone="info" className="max-w-2xl">
          {__('Select "Settings" on an installed plugin in the Installed plugins tab to configure its options.')}
        </AdminAlert>
      )}
    </div>
  );
};
