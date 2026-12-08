import React, { useEffect, useRef, useState } from 'react';
import { ApiClientError } from '../../api/client.ts';
import { deletePlugin, getPluginSettings, getPlugins, savePluginSettings } from '../../api/plugins.ts';
import { useAdminConfirm } from '../../components/AdminConfirmProvider.tsx';
import {
  ADMIN_CHECKBOX_CLASS,
  ADMIN_CONTROL_CLASS,
  AdminAlert,
  AdminBadge,
  AdminButton,
  AdminPageHeader,
  AdminSubPanel,
  AdminTabPanel,
  AdminTabs,
} from '../../components/AdminPrimitives.tsx';
import { ConfirmDialog } from '../../components/ConfirmDialog.tsx';
import { ZipUploadField } from '../../components/FormPrimitives.tsx';
import { useI18n } from '../../i18n/index.tsx';
import type { PluginSettingsSnapshot, PluginSummary } from '../../types.ts';
import { rebaseSettingsDraft } from '../shared/settingsDraft.ts';
import { buildOwnerOptionsSubmitPayload } from '../shared/OwnerOptionsForm.tsx';
import { DeclarativePluginUi } from './DeclarativePluginUi.tsx';
import { PluginDeveloperConsole } from './PluginDeveloperConsole.tsx';
import { PluginInstalledTab } from './PluginInstalledTab.tsx';
import { PluginLogsTab } from './PluginLogsTab.tsx';
import { permissionDetails } from './pluginPermissions.ts';
import { PluginSettingsTab } from './PluginSettingsTab.tsx';

const ignoreUnauthorized = () => {};
type PluginsTabId = 'installed' | 'settings' | 'workspace' | 'logs';

interface PluginsPanelProps {
  mode?: 'list' | 'install';
  plugins: PluginSummary[];
  devPlugins?: string[];
  selectedPluginId: string;
  pluginInputJson: string;
  pluginRunOutput: string;
  isProcessing: boolean;
  onPluginUpload: (event: React.ChangeEvent<HTMLInputElement>) => void;
  onSelectPlugin: (id: string) => void;
  onDisablePlugin: (id: string) => void;
  onEnablePlugin: (id: string) => void;
  onPluginInputChange: (json: string) => void;
  onRunPlugin: () => void;
  onDirtyChange?: (dirty: boolean) => void;
  csrfToken?: string | null;
  onUnauthorized?: () => void;
  onNavigateHash?: (hash: string) => void;
  onPluginsChanged?: () => void;
}

function readableError(error: unknown, fallback: string): string {
  return error instanceof Error ? error.message : fallback;
}

export const PluginsPanel: React.FC<PluginsPanelProps> = ({
  mode = 'list',
  plugins,
  devPlugins = [],
  selectedPluginId,
  pluginInputJson,
  pluginRunOutput,
  isProcessing,
  onPluginUpload,
  onSelectPlugin,
  onDisablePlugin,
  onEnablePlugin,
  onPluginInputChange,
  onRunPlugin,
  csrfToken,
  onUnauthorized,
  onDirtyChange,
  onNavigateHash,
  onPluginsChanged,
}) => {
  const confirmActionMessage = useAdminConfirm();
  const { __, _x } = useI18n();
  const [visiblePlugins, setVisiblePlugins] = useState<PluginSummary[]>(plugins);
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState('');
  const [pendingAction, setPendingAction] = useState('');
  const [notice, setNotice] = useState('');
  const [actionError, setActionError] = useState('');
  const [settingsSnapshot, setSettingsSnapshot] = useState<PluginSettingsSnapshot | null>(null);
  const [settingsDraft, setSettingsDraft] = useState<Record<string, unknown>>({});
  const [settingsLoading, setSettingsLoading] = useState(false);
  const [settingsSaving, setSettingsSaving] = useState(false);
  const [deleteTarget, setDeleteTarget] = useState<PluginSummary | null>(null);
  const [purgeData, setPurgeData] = useState(false);
  const [deleting, setDeleting] = useState(false);
  const [createOpen, setCreateOpen] = useState(false);
  const [devToolsOpen, setDevToolsOpen] = useState(false);
  const [settingsNotice, setSettingsNotice] = useState('');
  const [settingsError, setSettingsError] = useState('');
  const [settingsReloadTick, setSettingsReloadTick] = useState(0);
  const [activeTab, setActiveTab] = useState<PluginsTabId>('installed');
  const settingsCache = useRef(new Map<string, { snapshot: PluginSettingsSnapshot; draft: Record<string, unknown> }>());

  const currentSettingsDirty = Boolean(
    settingsSnapshot && JSON.stringify(settingsDraft) !== JSON.stringify(settingsSnapshot.values),
  );
  const formDirty =
    currentSettingsDirty ||
    [...settingsCache.current.values()].some(
      cached => JSON.stringify(cached.draft) !== JSON.stringify(cached.snapshot.values),
    );
  useEffect(() => { onDirtyChange?.(formDirty); }, [formDirty, onDirtyChange]);
  useEffect(() => () => onDirtyChange?.(false), [onDirtyChange]);

  const latestRequest = useRef(0);
  const pendingRef = useRef(false);
  const mounted = useRef(true);
  const onUnauthorizedRef = useRef(onUnauthorized);
  onUnauthorizedRef.current = onUnauthorized;

  useEffect(() => {
    mounted.current = true;
    const controller = new AbortController();
    const current = ++latestRequest.current;
    getPlugins(controller.signal)
      .then(list => {
        if (mounted.current && latestRequest.current === current) {
          setVisiblePlugins(list);
          setLoadError('');
          setLoading(false);
        }
      })
      .catch(error => {
        if (controller.signal.aborted || !mounted.current || latestRequest.current !== current) return;
        if (error instanceof ApiClientError && error.status === 401) onUnauthorizedRef.current?.();
        setLoadError(readableError(error, _x('Could not load plugins.', 'api.plugins')));
        setLoading(false);
      });
    return () => {
      mounted.current = false;
      controller.abort();
      latestRequest.current += 1;
    };
  }, [_x]);

  useEffect(() => {
    setVisiblePlugins(plugins);
  }, [plugins]);

  const settingsTargetPlugin = visiblePlugins.find(plugin => plugin.id === selectedPluginId) ?? visiblePlugins[0];
  const effectivePluginId = settingsTargetPlugin?.id ?? '';

  useEffect(() => {
    if (mode !== 'list' || !effectivePluginId) {
      setSettingsSnapshot(null);
      setSettingsDraft({});
      setSettingsError('');
      setSettingsNotice('');
      setSettingsLoading(false);
      return;
    }
    const cached = settingsCache.current.get(effectivePluginId);
    if (cached && settingsReloadTick === 0) {
      setSettingsSnapshot(cached.snapshot);
      setSettingsDraft(cached.draft);
      setSettingsLoading(false);
      setSettingsError('');
      setSettingsNotice('');
      return;
    }
    const controller = new AbortController();
    let active = true;
    setSettingsLoading(true);
    setSettingsError('');
    setSettingsNotice('');
    void getPluginSettings(effectivePluginId, controller.signal)
      .then(snapshot => {
        if (!active) return;
        setSettingsSnapshot(snapshot);
        setSettingsDraft(snapshot.values);
        settingsCache.current.set(snapshot.plugin_id, { snapshot, draft: snapshot.values });
      })
      .catch(cause => {
        if (!active || controller.signal.aborted) return;
        if (cause instanceof ApiClientError && cause.status === 401) {
          onUnauthorizedRef.current?.();
        }
        setSettingsSnapshot(null);
        setSettingsError(cause instanceof Error ? cause.message : __('Could not load plugin settings.'));
      })
      .finally(() => {
        if (active) setSettingsLoading(false);
      });
    return () => {
      active = false;
      controller.abort();
    };
  }, [mode, effectivePluginId, settingsReloadTick, __]);

  const refresh = async () => {
    const current = ++latestRequest.current;
    setLoading(true);
    try {
      const list = await getPlugins();
      if (mounted.current && latestRequest.current === current) {
        setVisiblePlugins(list);
        setLoadError('');
        onPluginsChanged?.();
      }
    } catch (error) {
      if (mounted.current && latestRequest.current === current) {
        setLoadError(readableError(error, _x('Could not load plugins.', 'api.plugins')));
      }
    } finally {
      if (mounted.current && latestRequest.current === current) setLoading(false);
    }
  };

  const invoke = async (label: string, operation: () => Promise<void> | void) => {
    if (pendingRef.current || isProcessing) return;
    pendingRef.current = true;
    setPendingAction(label);
    setNotice('');
    setActionError('');
    try {
      await operation();
      await refresh();
    } finally {
      pendingRef.current = false;
      if (mounted.current) setPendingAction('');
    }
  };

  const switchPlugin = async (nextId: string, nextTab?: PluginsTabId) => {
    if (nextId && nextId !== effectivePluginId && currentSettingsDirty && settingsSnapshot) {
      const confirmed = await confirmActionMessage(
        __('You have unsaved plugin settings changes. Discard them and switch plugin?'),
      );
      if (!confirmed) return;
      settingsCache.current.set(settingsSnapshot.plugin_id, {
        snapshot: settingsSnapshot,
        draft: settingsSnapshot.values,
      });
      setSettingsDraft(settingsSnapshot.values);
      setSettingsNotice('');
      setSettingsError('');
    }
    if (nextId !== selectedPluginId) {
      onSelectPlugin(nextId);
    }
    setSettingsReloadTick(0);
    if (nextTab) setActiveTab(nextTab);
  };

  const upload = async (event: React.ChangeEvent<HTMLInputElement>) => {
    const input = event.currentTarget;
    const file = input.files?.[0];
    if (!file || pendingRef.current || isProcessing) return;
    if (!file.name.toLowerCase().endsWith('.zip')) {
      setNotice('');
      setActionError(__('Only plugin .zip files are accepted.'));
      input.value = '';
      return;
    }
    if (file.size > 5 * 1024 * 1024) {
      setNotice('');
      setActionError(__('The plugin package exceeds the 5 MiB upload limit.'));
      input.value = '';
      return;
    }
    if (
      visiblePlugins.length > 0 &&
      !(await confirmActionMessage(
        __('Install this plugin? It will stay disabled until you enable it. Use Update for an installed plugin.'),
      ))
    ) {
      input.value = '';
      return;
    }
    void invoke(__('Installing the plugin ZIP...'), () => onPluginUpload(event));
  };

  const enable = async (plugin: PluginSummary) => {
    const grants = permissionDetails(plugin);
    const permissionText = grants.length > 0 ? grants.join('\n') : __('No SQLite or HTTP permissions declared.');
    if (
      !(await confirmActionMessage(
        __('Enable plugin {{name}} ({{id}})?\n\nManifest permissions:\n{{permissions}}', {
          name: plugin.name,
          id: plugin.id,
          permissions: permissionText,
        }),
      ))
    ) {
      return;
    }
    void invoke(__('Enabling {{name}}...', { name: plugin.name }), () => onEnablePlugin(plugin.id));
  };

  const reviewLatestSettings = async () => {
    if (!settingsSnapshot || settingsSaving) return;
    setSettingsSaving(true);
    try {
      const latest = await getPluginSettings(settingsSnapshot.plugin_id);
      const draft = rebaseSettingsDraft(settingsSnapshot.values, settingsDraft, latest.values);
      settingsCache.current.set(latest.plugin_id, { snapshot: latest, draft });
      setSettingsSnapshot(latest);
      setSettingsDraft(draft);
      setSettingsError('');
      setSettingsNotice(__('Latest settings loaded. Review your changes before saving.'));
    } catch (cause) {
      if (cause instanceof ApiClientError && cause.status === 401) onUnauthorized?.();
      setSettingsError(readableError(cause, __('Could not load plugin settings.')));
    } finally {
      setSettingsSaving(false);
    }
  };

  const handleSaveSettings = async () => {
    if (!settingsSnapshot || !csrfToken || settingsSaving) return;
    setSettingsSaving(true);
    setSettingsError('');
    setSettingsNotice('');
    try {
      const payload = buildOwnerOptionsSubmitPayload(settingsSnapshot.fields, settingsDraft);
      const saved = await savePluginSettings(
        settingsSnapshot.plugin_id,
        payload,
        settingsSnapshot.version,
        csrfToken,
      );
      settingsCache.current.set(saved.plugin_id, { snapshot: saved, draft: saved.values });
      setSettingsSnapshot(saved);
      setSettingsDraft(saved.values);
      setSettingsNotice(__('Plugin settings saved.'));
    } catch (cause) {
      if (cause instanceof ApiClientError && cause.status === 401) {
        onUnauthorized?.();
        setSettingsError(__('Your session has expired (401). Unsaved changes have been retained.'));
      } else if (cause instanceof ApiClientError && cause.status === 412) {
        setSettingsError(__('Plugin settings changed in another session (412). Your changes have been retained.'));
      } else {
        setSettingsError(cause instanceof Error ? cause.message : __('Could not save plugin settings.'));
      }
    } finally {
      setSettingsSaving(false);
    }
  };

  const handleConfirmUninstall = () => {
    if (!deleteTarget || !csrfToken || deleting) return;
    if (!Number.isSafeInteger(deleteTarget.cas_version) || !deleteTarget.cas_version) {
      setNotice('');
      setActionError(__('Reload the plugin list before uninstalling.'));
      return;
    }
    const removed = deleteTarget;
    setDeleting(true);
    void deletePlugin(removed.id, removed.cas_version!, csrfToken, purgeData)
      .then(() => {
        settingsCache.current.delete(removed.id);
        setVisiblePlugins(prev => prev.filter(p => p.id !== removed.id));
        onPluginsChanged?.();
        setPurgeData(false);
        setDeleteTarget(null);
        setActionError('');
        setNotice(__('Uninstalled plugin {{name}}.', { name: removed.name }));
      })
      .catch(err => {
        if (err instanceof ApiClientError && err.status === 401) onUnauthorized?.();
        setPurgeData(false);
        setDeleteTarget(null);
        setNotice('');
        setActionError(readableError(err, __('Could not uninstall the plugin.')));
      })
      .finally(() => setDeleting(false));
  };

  const busy = isProcessing || deleting || Boolean(pendingAction) || settingsSaving;
  const selected = visiblePlugins.find(plugin => plugin.id === selectedPluginId);

  return (
    <div id="plugin-management-section" className="min-w-0 space-y-5">
      <AdminPageHeader
        eyebrow={__('System')}
        title={mode === 'install' ? _x('Install plugin', 'feature.plugins') : __('Manage plugins')}
        description={
          mode === 'install'
            ? __('Install a plugin ZIP package, then enable it when you are ready.')
            : __('Review permissions, configure settings and enable or disable plugins running in the Wasmi sandbox.')
        }
        actions={
          mode === 'install' ? (
            <a
              href="#/plugins"
              className="inline-flex h-8 items-center rounded-md border border-zinc-300 bg-white px-3 text-xs font-medium text-zinc-800 no-underline transition-colors hover:border-zinc-400 hover:bg-zinc-50 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent"
            >
              {_x('Installed plugins', 'plugins.tab_installed')}
            </a>
          ) : (
            <>
              <AdminButton
                variant="ghost"
                size="sm"
                aria-expanded={devToolsOpen}
                data-testid="plugins-dev-tools-toggle"
                onClick={() => setDevToolsOpen(v => !v)}
              >
                <span>{__('Developer tools')}</span>
                {devPlugins.length > 0 && <AdminBadge tone="warning">{__('DEV MODE')}</AdminBadge>}
              </AdminButton>
              {csrfToken && (
                <AdminButton variant="primary" size="sm" onClick={() => setCreateOpen(v => !v)} disabled={busy || loading} data-testid="new-plugin-btn">
                  {__('New Plugin')}
                </AdminButton>
              )}
              <AdminButton variant="secondary" size="sm" loading={loading} disabled={busy} onClick={() => void refresh()}>
                {loading ? __('Loading...') : __('Reload list')}
              </AdminButton>
            </>
          )
        }
      />

      {mode === 'install' && (
        <AdminSubPanel as="section" className="p-4 sm:p-5">
          <ZipUploadField
            id="plugin-zip"
            label={__('Select plugin ZIP (up to 5 MiB)')}
            onChange={upload}
            disabled={busy || loading || Boolean(loadError)}
          />
          <p className="mt-2.5 text-xs leading-5 text-zinc-600">
            {__('New plugins stay disabled after installation. Use Update to replace an installed package while keeping its enabled state.')}
          </p>
        </AdminSubPanel>
      )}

      {pendingAction && <AdminAlert tone="info" aria-live="polite">{pendingAction}</AdminAlert>}
      {notice && <AdminAlert tone="success" data-testid="plugins-notice">{notice}</AdminAlert>}
      {actionError && <AdminAlert tone="error" data-testid="plugins-error">{actionError}</AdminAlert>}

      {mode === 'list' && devToolsOpen && (
        <AdminSubPanel data-testid="plugins-dev-tools-panel">
          <PluginDeveloperConsole
            plugins={visiblePlugins}
            selected={selected}
            onSelect={id => void switchPlugin(id)}
            input={pluginInputJson}
            output={pluginRunOutput}
            busy={busy}
            onInputChange={onPluginInputChange}
            onRun={() => void invoke(__('Running plugin...'), onRunPlugin)}
          />
        </AdminSubPanel>
      )}

      {mode === 'list' && (
        <>
          <AdminTabs
            tabs={[
              { id: 'installed', label: _x('Installed plugins', 'plugins.tab_installed'), badge: visiblePlugins.length },
              { id: 'settings', label: __('Plugin settings') },
              { id: 'workspace', label: __('Workspace') },
              { id: 'logs', label: __('Logs & Jobs') },
            ]}
            activeId={activeTab}
            onChange={setActiveTab}
            ariaLabel={__('Plugin management sections')}
            testId="plugins-tabs"
            idPrefix="plugins"
            wrap
          />

          <AdminTabPanel active={activeTab === 'installed'} id="plugins-panel-installed" labelledBy="plugins-tab-installed">
            <PluginInstalledTab
              visiblePlugins={visiblePlugins} devPlugins={devPlugins} selectedPluginId={selectedPluginId}
              csrfToken={csrfToken} loading={loading} loadError={loadError} busy={busy}
              createOpen={createOpen} onCloseCreate={() => setCreateOpen(false)}
              onRefresh={() => void refresh()}
              onActionError={msg => { setNotice(''); setActionError(msg); }}
              onNotice={msg => { setActionError(''); setNotice(msg); }}
              onInvoke={(label, op) => void invoke(label, op)}
              onEnable={plugin => void enable(plugin)}
              onDisable={plugin => void invoke(__('Disabling {{name}}...', { name: plugin.name }), () => onDisablePlugin(plugin.id))}
              onSettings={id => void switchPlugin(id, 'settings')}
              onWorkspace={id => void switchPlugin(id, 'workspace')}
              onLogs={id => void switchPlugin(id, 'logs')}
              onDelete={plugin => { setPurgeData(false); setDeleteTarget(plugin); }}
              onNavigateHash={onNavigateHash}
            />
          </AdminTabPanel>

          <AdminTabPanel active={activeTab === 'settings'} id="plugins-panel-settings" labelledBy="plugins-tab-settings">
            <PluginSettingsTab
              plugins={visiblePlugins} effectivePluginId={effectivePluginId} targetPlugin={settingsTargetPlugin}
              settingsSnapshot={settingsSnapshot} settingsDraft={settingsDraft} settingsLoading={settingsLoading}
              settingsSaving={settingsSaving} settingsNotice={settingsNotice} settingsError={settingsError}
              currentSettingsDirty={currentSettingsDirty} busy={busy} csrfToken={csrfToken}
              onSelectPlugin={id => void switchPlugin(id)}
              onReloadFromServer={() => setSettingsReloadTick(n => n + 1)}
              onReviewLatest={() => void reviewLatestSettings()}
              onDraftChange={next => {
                if (settingsSnapshot) settingsCache.current.set(settingsSnapshot.plugin_id, { snapshot: settingsSnapshot, draft: next });
                setSettingsDraft(next); setSettingsNotice(''); setSettingsError('');
              }}
              onDiscard={() => {
                if (!settingsSnapshot) return;
                settingsCache.current.set(settingsSnapshot.plugin_id, { snapshot: settingsSnapshot, draft: settingsSnapshot.values });
                setSettingsDraft(settingsSnapshot.values); setSettingsNotice(''); setSettingsError('');
              }}
              onSave={() => void handleSaveSettings()}
              onApiError={(cause, fallback) => {
                if (cause instanceof ApiClientError && cause.status === 401) onUnauthorized?.();
                setSettingsError(cause instanceof Error ? cause.message : fallback);
              }}
              onOpenWorkspace={id => void switchPlugin(id, 'workspace')}
              onOpenLogs={id => void switchPlugin(id, 'logs')}
            />
          </AdminTabPanel>

          <AdminTabPanel active={activeTab === 'workspace'} id="plugins-panel-workspace" labelledBy="plugins-tab-workspace">
            <label className="flex max-w-2xl flex-col gap-1 text-xs font-medium text-zinc-700">
              <span>{__('Plugin workspace')}</span>
              <select className={ADMIN_CONTROL_CLASS} value={selected?.id ?? ''} disabled={busy} onChange={e => void switchPlugin(e.target.value)}>
                <option value="">{__('Select a plugin')}</option>
                {visiblePlugins.filter(plugin => plugin.enabled).map(plugin => <option key={plugin.id} value={plugin.id}>{plugin.name}</option>)}
              </select>
            </label>
            {selected?.enabled ? (
              <DeclarativePluginUi key={selected.id} pluginId={selected.id} csrfToken={csrfToken ?? null} onUnauthorized={onUnauthorized ?? ignoreUnauthorized} />
            ) : (
              <p className="mt-3 text-sm text-zinc-500">{__('Select an enabled plugin to open its workspace.')}</p>
            )}
          </AdminTabPanel>

          <AdminTabPanel active={activeTab === 'logs'} id="plugins-panel-logs" labelledBy="plugins-tab-logs">
            <PluginLogsTab plugins={visiblePlugins} selectedPluginId={effectivePluginId} onSelectPluginId={id => void switchPlugin(id)} />
          </AdminTabPanel>
        </>
      )}

      <ConfirmDialog
        open={Boolean(deleteTarget)}
        title={__('Uninstall plugin?')}
        description={__('Uninstall {{name}} ({{id}})? Entries, media and saved plugin options will be preserved.', {
          name: deleteTarget?.name ?? '', id: deleteTarget?.id ?? '',
        })}
        confirmLabel={__('Delete')} tone="danger" busy={deleting} testId="confirm-delete-plugin"
        onCancel={() => { setPurgeData(false); setDeleteTarget(null); }}
        onConfirm={handleConfirmUninstall}
      >
        <label className="mt-2 flex items-center gap-2 text-xs text-zinc-700">
          <input type="checkbox" className={ADMIN_CHECKBOX_CLASS} data-testid="plugin-delete-purge-data" checked={purgeData} onChange={e => setPurgeData(e.target.checked)} />
          <span>{__("Also permanently delete this plugin's isolated SQLite database")}</span>
        </label>
      </ConfirmDialog>
    </div>
  );
};
