import { rebaseSettingsDraft } from '../shared/settingsDraft.ts';
import { useAdminConfirm } from '../../components/AdminConfirmProvider.tsx';
import { __, _x, useI18n } from '../../i18n/index.tsx';
import React, { useEffect, useRef, useState } from 'react';
import type { PluginSettingsSnapshot, PluginSummary } from '../../types.ts';
import { ApiClientError } from '../../api/client.ts';
import { createPlugin, deletePlugin, getPluginSettings, getPlugins, savePluginSettings } from '../../api/plugins.ts';
import { ZipUploadField } from '../../components/FormPrimitives.tsx';
import { ConfirmDialog } from '../../components/ConfirmDialog.tsx';
import {
  AdminAlert,
  AdminButton,
  AdminTabPanel,
  AdminTabs,
} from '../../components/AdminPrimitives.tsx';
const ignoreUnauthorized = () => {};
type PluginsTabId = 'installed' | 'settings' | 'workspace' | 'run' | 'logs';
import {
  buildOwnerOptionsSubmitPayload,
  OwnerOptionsForm,
} from '../shared/OwnerOptionsForm.tsx';
import { InstalledPluginCard } from './InstalledPluginCard.tsx';
import { PluginDeveloperConsole } from './PluginDeveloperConsole.tsx';
import { permissionDetails } from './pluginPermissions.ts';
import { DeclarativePluginUi } from './DeclarativePluginUi.tsx';
import { PluginLogsTab } from './PluginLogsTab.tsx';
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
function readableError(error: unknown): string {
  return error instanceof Error ? error.message : _x("Could not load plugins.", "api.plugins");
}
/**
 * Scope M3-S28 + Plugin S02: keep App-owned lifecycle/run mutations intact while
 * hosting owner-isolated plugin settings (`GET/PUT /api/admin/plugins/{id}/settings`)
 * through shared `<OwnerOptionsForm>`.
 */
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
  onUnauthorized, onDirtyChange, onNavigateHash, onPluginsChanged,
}) => {
  const confirmActionMessage = useAdminConfirm();
  const { __, _x } = useI18n();
  const [visiblePlugins, setVisiblePlugins] = useState<PluginSummary[]>(plugins);
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState('');
  const [pendingAction, setPendingAction] = useState('');
  const [notice, setNotice] = useState('');
  const [settingsPluginId, setSettingsPluginId] = useState('');
  const [settingsSnapshot, setSettingsSnapshot] = useState<PluginSettingsSnapshot | null>(null);
  const [settingsDraft, setSettingsDraft] = useState<Record<string, unknown>>({});
  const [settingsLoading, setSettingsLoading] = useState(false);
  const [settingsSaving, setSettingsSaving] = useState(false);
  const [logsPluginId, setLogsPluginId] = useState('');
  const [deleteTarget, setDeleteTarget] = useState<PluginSummary | null>(null);
  const [purgeData, setPurgeData] = useState(false);
  const [deleting, setDeleting] = useState(false);
  const [createOpen, setCreateOpen] = useState(false);
  const [newSlug, setNewSlug] = useState('');
  const [newName, setNewName] = useState('');
  const [newDesc, setNewDesc] = useState('');
  const [newTemplate, setNewTemplate] = useState<'basic' | 'routes-db'>('basic');
  const [settingsNotice, setSettingsNotice] = useState('');
  const [settingsError, setSettingsError] = useState('');
  const [settingsReloadTick, setSettingsReloadTick] = useState(0);
  const [activeTab, setActiveTab] = useState<PluginsTabId>('installed');
  const settingsCache = useRef(new Map<string, { snapshot: PluginSettingsSnapshot; draft: Record<string, unknown> }>());
  const currentSettingsDirty = Boolean(settingsSnapshot && JSON.stringify(settingsDraft) !== JSON.stringify(settingsSnapshot.values));
  const formDirty = currentSettingsDirty || [...settingsCache.current.values()].some(cached => JSON.stringify(cached.draft) !== JSON.stringify(cached.snapshot.values));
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
        setLoadError(readableError(error));
        setLoading(false);
      });
    return () => {
      mounted.current = false;
      controller.abort();
      latestRequest.current += 1;
    };
  }, []);
  // App's existing callbacks own mutation requests, global status and 401 logout.
  useEffect(() => {
    setVisiblePlugins(plugins);
  }, [plugins]);

  const settingsTargetPlugin = visiblePlugins.find(plugin => plugin.id === (settingsPluginId || selectedPluginId)) ?? visiblePlugins[0];
  const effectiveSettingsPluginId = settingsTargetPlugin?.id ?? '';

  useEffect(() => {
    if (mode !== 'list' || !effectiveSettingsPluginId) {
      setSettingsSnapshot(null);
      setSettingsDraft({});
      setSettingsError('');
      setSettingsNotice('');
      setSettingsLoading(false);
      return;
    }
    const cached = settingsCache.current.get(effectiveSettingsPluginId);
    if (cached && settingsReloadTick === 0) {
      setSettingsSnapshot(cached.snapshot); setSettingsDraft(cached.draft); setSettingsLoading(false);
      setSettingsError(''); setSettingsNotice(''); return;
    }
    const controller = new AbortController();
    let active = true;
    setSettingsLoading(true);
    setSettingsError('');
    setSettingsNotice('');
    void getPluginSettings(effectiveSettingsPluginId, controller.signal)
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
        setSettingsError(
          cause instanceof Error ? cause.message : __("Could not load plugin settings."),
        );
      })
      .finally(() => {
        if (active) setSettingsLoading(false);
      });
    return () => {
      active = false;
      controller.abort();
    };
  }, [mode, effectiveSettingsPluginId, settingsReloadTick]);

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
        setLoadError(readableError(error));
      }
    } finally {
      if (mounted.current && latestRequest.current === current) setLoading(false);
    }
  };

  const invoke = async (label: string, operation: () => void) => {
    if (pendingRef.current || isProcessing) return;
    pendingRef.current = true;
    setPendingAction(label);
    setNotice('');
    try {
      // The current App callbacks are async functions typed as void in this UI
      // contract. Await their actual returned promise before re-reading server state.
      await operation();
      await refresh();
    } finally {
      pendingRef.current = false;
      if (mounted.current) setPendingAction('');
    }
  };

  const upload = async (event: React.ChangeEvent<HTMLInputElement>) => {
    const input = event.currentTarget;
    const file = input.files?.[0];
    if (!file || pendingRef.current || isProcessing) return;
    if (!file.name.toLowerCase().endsWith('.zip')) {
      setNotice(__("Only plugin .zip files are accepted."));
      input.value = '';
      return;
    }
    if (file.size > 5 * 1024 * 1024) {
      setNotice(__("The plugin package exceeds the 5 MiB upload limit."));
      input.value = '';
      return;
    }
    // Existing packages use the separate Update action.
    if (visiblePlugins.length > 0 &&
        !(await confirmActionMessage(__("Install this plugin? It will stay disabled until you enable it. Use Update for an installed plugin.")))) {
      input.value = '';
      return;
    }
    void invoke(__("Installing the plugin ZIP..."), () => onPluginUpload(event));
  };

  const enable = async (plugin: PluginSummary) => {
    const grants = permissionDetails(plugin);
    const permissionText = grants.length > 0 ? grants.join('\n') : __("No SQLite or HTTP permissions declared.");
    if (!(await confirmActionMessage(__("Enable plugin {{name}} ({{id}})?\n\nManifest permissions:\n{{permissions}}", { name: plugin.name, id: plugin.id, permissions: permissionText })))) return;
    void invoke(__("Enabling {{name}}...", { name: plugin.name }), () => onEnablePlugin(plugin.id));
  };

  const disable = (plugin: PluginSummary) => {
    void invoke(__("Disabling {{name}}...", { name: plugin.name }), () => onDisablePlugin(plugin.id));
  };

  const reviewLatestSettings=async()=>{
    if(!settingsSnapshot||settingsSaving)return;
    setSettingsSaving(true);
    try {
      const latest=await getPluginSettings(settingsSnapshot.plugin_id);
      const draft=rebaseSettingsDraft(settingsSnapshot.values,settingsDraft,latest.values);
      settingsCache.current.set(latest.plugin_id,{snapshot:latest,draft});
      setSettingsSnapshot(latest);setSettingsDraft(draft);setSettingsError('');setSettingsNotice(__('Latest settings loaded. Review your changes before saving.'));
    }catch(cause){if(cause instanceof ApiClientError&&cause.status===401)onUnauthorized?.();setSettingsError(readableError(cause));}
    finally{setSettingsSaving(false);}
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
      setSettingsNotice(__("Plugin settings saved."));
    } catch (cause) {
      if (cause instanceof ApiClientError && cause.status === 401) {
        onUnauthorized?.();
        setSettingsError(
          __("Your session has expired (401). Unsaved changes have been retained."),
        );
      } else if (cause instanceof ApiClientError && cause.status === 412) {
        setSettingsError(
          __("Plugin settings changed in another session (412). Your changes have been retained."),
        );
      } else {
        setSettingsError(
          cause instanceof Error ? cause.message : __("Could not save plugin settings."),
        );
      }
    } finally {
      setSettingsSaving(false);
    }
  };

  const handleSettingsApiError = (cause: unknown, fallback: string) => {
    if (cause instanceof ApiClientError && cause.status === 401) {
      onUnauthorized?.();
    }
    setSettingsError(cause instanceof Error ? cause.message : fallback);
  };

  const busy = isProcessing || deleting || Boolean(pendingAction) || settingsSaving;
  const selected = visiblePlugins.find(plugin => plugin.id === selectedPluginId);

  return (
    <div id="plugin-management-section" className="min-w-0 space-y-5">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <p className="text-xs font-semibold uppercase tracking-widest text-od-accent">{__("System")}</p>
          <h2 className="mt-1 text-2xl font-bold tracking-tight text-zinc-950">{mode === 'install' ? _x("Install plugin", "feature.plugins") : __("Manage plugins")}</h2>
          <p className="mt-1 text-sm text-zinc-600">
            {mode === 'install'
              ? __("Install a plugin ZIP package, then enable it when you are ready.")
              : __("Review permissions, configure settings and enable or disable plugins running in the Wasmi sandbox.")}
          </p>
        </div>
        {mode === 'install' ? (
          <a
            href="#/plugins"
            className="inline-flex h-8 items-center rounded-md border border-zinc-300 bg-white px-3 text-xs font-medium text-zinc-800 no-underline transition-colors hover:border-zinc-400 hover:bg-zinc-50 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent"
          >
            {_x("Installed plugins", "plugins.tab_installed")}
          </a>
        ) : (
          <div className="flex flex-wrap items-center gap-2">
            {csrfToken && <AdminButton variant="primary" size="sm" onClick={() => setCreateOpen(v => !v)} disabled={busy || loading} data-testid="new-plugin-btn">{__("New Plugin")}</AdminButton>}
            <AdminButton variant="secondary" size="sm" loading={loading} disabled={busy} onClick={() => void refresh()}>{loading ? __("Loading...") : __("Reload list")}</AdminButton>
          </div>
        )}
      </div>

      {createOpen && csrfToken && (
        <form className="grid gap-3 rounded-xl border border-zinc-200 bg-zinc-50 p-4 sm:grid-cols-2" data-testid="create-plugin-form" onSubmit={e => {
          e.preventDefault();
          const slug = newSlug.trim();
          if (!slug) { setNotice(__("Slug is required.")); return; }
          void invoke(__("Creating plugin..."), async () => {
            try {
              const created = await createPlugin({ slug, name: newName.trim() || undefined, description: newDesc.trim() || undefined, template: newTemplate }, csrfToken);
              setCreateOpen(false); setNewSlug(''); setNewName(''); setNewDesc('');
              onNavigateHash?.(`#/plugins/${encodeURIComponent(created.plugin_id)}/code`);
            } catch (err) {
              setNotice(readableError(err));
            }
          });
        }}>
          <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">{__("Plugin slug")}
            <input type="text" required value={newSlug} onChange={e => setNewSlug(e.target.value)} placeholder={__("e.g. mini-shop")} data-testid="new-plugin-slug" className="h-9 rounded-md border border-zinc-300 bg-white px-2.5 font-mono text-sm text-zinc-900 focus:border-od-accent focus:outline-none" />
          </label>
          <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">{__("Display name")}
            <input type="text" value={newName} onChange={e => setNewName(e.target.value)} placeholder={__("Mini Shop")} data-testid="new-plugin-name" className="h-9 rounded-md border border-zinc-300 bg-white px-2.5 text-sm text-zinc-900 focus:border-od-accent focus:outline-none" />
          </label>
          <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">{__("Description")}
            <input type="text" value={newDesc} onChange={e => setNewDesc(e.target.value)} data-testid="new-plugin-description" className="h-9 rounded-md border border-zinc-300 bg-white px-2.5 text-sm text-zinc-900 focus:border-od-accent focus:outline-none" />
          </label>
          <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">{__("Starter template")}
            <select value={newTemplate} onChange={e => setNewTemplate(e.target.value as 'basic' | 'routes-db')} data-testid="new-plugin-template" className="h-9 rounded-md border border-zinc-300 bg-white px-2.5 text-sm text-zinc-900 focus:border-od-accent focus:outline-none">
              <option value="basic">{__("Basic hook handler")}</option>
              <option value="routes-db">{__("HTTP routes + SQLite database")}</option>
            </select>
          </label>
          <div className="flex items-center gap-2 sm:col-span-2">
            <AdminButton type="submit" variant="primary" size="sm" disabled={busy || !newSlug.trim()} data-testid="create-plugin-submit-btn">{__("Create Plugin")}</AdminButton>
            <AdminButton type="button" variant="secondary" size="sm" onClick={() => setCreateOpen(false)}>{__("Cancel")}</AdminButton>
          </div>
        </form>
      )}

      {mode === 'install' && <section className="rounded-xl border border-zinc-200 bg-zinc-50/50 p-4 sm:p-5">
        <ZipUploadField id="plugin-zip" label={__("Select plugin ZIP (up to 5 MiB)")} onChange={upload}
          disabled={busy || loading || Boolean(loadError)} />
        <p className="mt-2.5 text-xs leading-5 text-zinc-600">{__("New plugins stay disabled after installation. Use Update to replace an installed package while keeping its enabled state.")}</p>
      </section>}

      {pendingAction && <AdminAlert tone="info" aria-live="polite">{pendingAction}</AdminAlert>}
      {notice && <AdminAlert tone="error">{notice}</AdminAlert>}

      {mode === 'list' && <>
        <AdminTabs
          tabs={[
            { id: 'installed', label: _x("Installed plugins", "plugins.tab_installed"), badge: visiblePlugins.length },
            { id: 'settings', label: __("Plugin settings") },
            { id: 'workspace', label: __("Workspace") },
            { id: 'run', label: __("Developer Console (JSON)") },
            { id: 'logs', label: __("Logs") },
          ]}
          activeId={activeTab}
          onChange={setActiveTab}
          ariaLabel={__("Plugin management sections")}
          testId="plugins-tabs"
          idPrefix="plugins"
          wrap
        />

        <AdminTabPanel
          active={activeTab === 'installed'}
          id="plugins-panel-installed"
          labelledBy="plugins-tab-installed"
        >
      <section className="space-y-3" aria-labelledby="plugin-list-heading">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <h3 id="plugin-list-heading" className="text-sm font-semibold text-zinc-900">{__("Installed plugins (")}{visiblePlugins.length})
          </h3>
          {loading && <span role="status" className="text-xs text-zinc-500">{__("Synchronizing with the server...")}</span>}
        </div>
        {loadError && (
          <AdminAlert tone="error" className="space-y-2">
            <p>{__("Could not refresh the list:")}{' '}{loadError}</p>
            <AdminButton variant="secondary" size="sm" disabled={busy || loading} onClick={() => void refresh()}>{_x("Retry", "general.retry")}</AdminButton>
          </AdminAlert>
        )}
        {!loading && visiblePlugins.length === 0 && !loadError && (
          <p className="rounded-xl border border-dashed border-zinc-300 p-5 text-sm text-zinc-500">{__("No plugins yet. Select a ZIP package to install.")}</p>
        )}
        <div className="grid min-w-0 grid-cols-1 gap-3 xl:grid-cols-2">
          {visiblePlugins.map(plugin => <InstalledPluginCard key={plugin.id} csrfToken={csrfToken} onUpdated={() => void refresh()} onError={error => setNotice(readableError(error))} plugin={plugin} dev={devPlugins.includes(plugin.id)}
            settingsOpen={effectiveSettingsPluginId === plugin.id} selected={selectedPluginId === plugin.id} busy={busy} canDelete={Boolean(csrfToken)}
            onEnable={() => void enable(plugin)} onDisable={() => disable(plugin)}
            onSettings={() => { setSettingsReloadTick(0); setSettingsPluginId(plugin.id); setActiveTab('settings'); }}
            onWorkspace={() => { onSelectPlugin(plugin.id); setActiveTab('workspace'); }}
            onLogs={() => { setLogsPluginId(plugin.id); setActiveTab('logs'); }}
            onEditCode={onNavigateHash ? () => onNavigateHash(`#/plugins/${encodeURIComponent(plugin.id)}/code`) : undefined}
            onDelete={() => { setPurgeData(false); setDeleteTarget(plugin); }} />)}
        </div>
      </section>
        </AdminTabPanel>

        <AdminTabPanel
          active={activeTab === 'settings'}
          id="plugins-panel-settings"
          labelledBy="plugins-tab-settings"
        >
      <label className="mb-3 flex max-w-2xl flex-col gap-1 text-xs font-medium">
        <span>{__("Plugin settings")}</span>
        <select className="h-9 rounded-md border border-zinc-300 bg-white px-2.5 text-sm text-zinc-900 focus:border-od-accent focus:outline-none" value={effectiveSettingsPluginId}
          disabled={settingsSaving || busy} onChange={e => { setSettingsReloadTick(0); setSettingsPluginId(e.target.value); }}>
          {visiblePlugins.map(plugin => <option key={plugin.id} value={plugin.id}>{plugin.name} ({plugin.id})</option>)}
        </select>
      </label>
      {settingsTargetPlugin ? (
        <section className="min-w-0 max-w-2xl space-y-3" aria-labelledby="plugin-settings-heading">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <h3 id="plugin-settings-heading" className="text-sm font-semibold text-zinc-950">{__("Plugin settings:")}{' '}{settingsTargetPlugin.name} ({settingsTargetPlugin.id})
            </h3>
            <AdminButton
              variant="secondary"
              size="sm"
              loading={settingsLoading}
              disabled={settingsSaving || currentSettingsDirty}
              onClick={() => setSettingsReloadTick(n => n + 1)}
            >{__("Reload from server")}</AdminButton>
            {currentSettingsDirty&&<AdminButton disabled={settingsLoading||settingsSaving} onClick={()=>void reviewLatestSettings()}>{__("Review latest settings and keep changes")}</AdminButton>}
          </div>
          {settingsLoading && (
            <p role="status" className="text-sm text-zinc-600">{__("Loading plugin settings…")}</p>
          )}
          {!settingsLoading && !settingsSnapshot && settingsError && (
            <AdminAlert tone="error">{settingsError}</AdminAlert>
          )}
          {!settingsLoading && settingsSnapshot && settingsSnapshot.fields.length === 0 && (
            <p className="text-xs text-zinc-500">{__("This plugin does not declare a settings schema (settings_schema).")}</p>
          )}
          {!settingsLoading && settingsSnapshot && settingsSnapshot.fields.length > 0 && (
            <OwnerOptionsForm
              ownerKind="plugin"
              ownerId={settingsSnapshot.plugin_id}
              title={__("Plugin settings ({{value1}})", { value1: settingsTargetPlugin.name })}
              fields={settingsSnapshot.fields}
              values={settingsDraft}
              savedValues={settingsSnapshot.values}
              version={settingsSnapshot.version}
              csrfToken={csrfToken ?? null}
              saving={settingsSaving}
              notice={settingsNotice}
              error={settingsError}
              submitLabel={settingsSaving ? __("Saving…") : __("Save settings")}
              testId="plugin-settings-form"
              onChange={(next) => {
                settingsCache.current.set(settingsSnapshot.plugin_id, { snapshot: settingsSnapshot, draft: next });
                setSettingsDraft(next);
                setSettingsNotice('');
                setSettingsError('');
              }}
              onSubmit={() => void handleSaveSettings()}
              onApiError={handleSettingsApiError}
            />
          )}
        </section>
      ) : (
        <AdminAlert tone="info" className="max-w-2xl">
          {__("Select \"Settings\" on an installed plugin in the Installed plugins tab to configure its options.")}
        </AdminAlert>
      )}
        </AdminTabPanel>

        <AdminTabPanel active={activeTab === 'workspace'} id="plugins-panel-workspace" labelledBy="plugins-tab-workspace">
          <label className="flex max-w-2xl flex-col gap-1 text-xs font-medium">
            <span>{__("Plugin workspace")}</span>
            <select className="h-9 rounded-md border border-zinc-300 bg-white px-2.5 text-sm text-zinc-900 focus:border-od-accent focus:outline-none" value={selected?.id ?? ''} disabled={busy} onChange={e => onSelectPlugin(e.target.value)}>
              <option value="">{__("Select a plugin")}</option>
              {visiblePlugins.filter(plugin => plugin.enabled).map(plugin => <option key={plugin.id} value={plugin.id}>{plugin.name}</option>)}
            </select>
          </label>
          {selected?.enabled ? <DeclarativePluginUi key={selected.id} pluginId={selected.id} csrfToken={csrfToken ?? null}
            onUnauthorized={onUnauthorized ?? ignoreUnauthorized} /> : <p className="mt-3 text-sm text-zinc-500">{__("Select an enabled plugin to open its workspace.")}</p>}
        </AdminTabPanel>

        <AdminTabPanel
          active={activeTab === 'run'}
          id="plugins-panel-run"
          labelledBy="plugins-tab-run"
          className="space-y-4"
        >
          <PluginDeveloperConsole plugins={visiblePlugins} selected={selected} onSelect={onSelectPlugin}
            input={pluginInputJson} output={pluginRunOutput} busy={busy} onInputChange={onPluginInputChange}
            onRun={() => void invoke(__("Running plugin..."), onRunPlugin)} />
        </AdminTabPanel>

        <AdminTabPanel
          active={activeTab === 'logs'}
          id="plugins-panel-logs"
          labelledBy="plugins-tab-logs"
        >
          <PluginLogsTab
            plugins={visiblePlugins}
            selectedPluginId={logsPluginId || selectedPluginId}
            onSelectPluginId={setLogsPluginId}
          />
        </AdminTabPanel>
      </>}
      <ConfirmDialog
        open={Boolean(deleteTarget)}
        title={__("Uninstall plugin?")}
        description={__("Uninstall {{name}} ({{id}})? Entries, media and saved plugin options will be preserved.", {
          name: deleteTarget?.name ?? '',
          id: deleteTarget?.id ?? '',
        })}
        confirmLabel={__("Delete")}
        tone="danger"
        busy={deleting}
        testId="confirm-delete-plugin"
        onCancel={() => { setPurgeData(false); setDeleteTarget(null); }}
        onConfirm={() => {
          if (!deleteTarget || !csrfToken || deleting) return;
          if (!Number.isSafeInteger(deleteTarget.cas_version) || !deleteTarget.cas_version) { setNotice(__("Reload the plugin list before uninstalling.")); return; }
          setDeleting(true);
          void deletePlugin(deleteTarget.id, deleteTarget.cas_version, csrfToken, purgeData)
            .then(() => {
              settingsCache.current.delete(deleteTarget.id);
              setVisiblePlugins(prev => prev.filter(p => p.id !== deleteTarget.id));
              onPluginsChanged?.();
              setPurgeData(false);
              setDeleteTarget(null);
            })
            .catch(err => {
              if (err instanceof ApiClientError && err.status === 401) onUnauthorized?.();
              setPurgeData(false);
              setDeleteTarget(null);
              setNotice(readableError(err));
            })
            .finally(() => setDeleting(false));
        }}
      >
        <label className="mt-2 flex items-center gap-2 text-xs text-zinc-700">
          <input type="checkbox" checked={purgeData} onChange={e => setPurgeData(e.target.checked)} data-testid="plugin-delete-purge-data" className="h-4 w-4 shrink-0 rounded border-zinc-300 accent-od-accent" />
          <span>{__("Also permanently delete this plugin's isolated SQLite database (purge_data)")}</span>
        </label>
      </ConfirmDialog>
    </div>
  );
};
