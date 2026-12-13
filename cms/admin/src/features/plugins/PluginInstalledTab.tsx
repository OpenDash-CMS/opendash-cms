import React, { useState } from 'react';
import { createPlugin } from '../../api/plugins.ts';
import {
  ADMIN_CONTROL_CLASS,
  AdminAlert,
  AdminButton,
  AdminEmptyState,
  AdminSubPanel,
} from '../../components/AdminPrimitives.tsx';
import { useI18n } from '../../i18n/index.tsx';
import type { PluginSummary } from '../../types.ts';
import { InstalledPluginCard } from './InstalledPluginCard.tsx';

export interface PluginInstalledTabProps {
  visiblePlugins: PluginSummary[];
  devPlugins: string[];
  selectedPluginId: string;
  csrfToken?: string | null;
  loading: boolean;
  loadError: string;
  busy: boolean;
  createOpen: boolean;
  onCloseCreate: () => void;
  onRefresh: () => void;
  onActionError: (message: string) => void;
  onNotice: (message: string) => void;
  onInvoke: (label: string, operation: () => Promise<void> | void) => void;
  onEnable: (plugin: PluginSummary) => void;
  onDisable: (plugin: PluginSummary) => void;
  onSettings: (pluginId: string) => void;
  onWorkspace: (pluginId: string) => void;
  onLogs: (pluginId: string) => void;
  onDelete: (plugin: PluginSummary) => void;
  onNavigateHash?: (hash: string) => void;
}

export const PluginInstalledTab: React.FC<PluginInstalledTabProps> = ({
  visiblePlugins,
  devPlugins,
  selectedPluginId,
  csrfToken,
  loading,
  loadError,
  busy,
  createOpen,
  onCloseCreate,
  onRefresh,
  onActionError,
  onNotice,
  onInvoke,
  onEnable,
  onDisable,
  onSettings,
  onWorkspace,
  onLogs,
  onDelete,
  onNavigateHash,
}) => {
  const { __, _x } = useI18n();
  const [newSlug, setNewSlug] = useState('');
  const [newName, setNewName] = useState('');
  const [newDesc, setNewDesc] = useState('');
  const [newTemplate, setNewTemplate] = useState<'basic' | 'routes-db'>('basic');

  return (
    <div className="space-y-4">
      {createOpen && csrfToken && (
        <AdminSubPanel
          as="div"
          divider={false}
          data-testid="create-plugin-panel"
        >
          <form
            className="grid gap-3 sm:grid-cols-2"
            data-testid="create-plugin-form"
            onSubmit={e => {
              e.preventDefault();
              const slug = newSlug.trim();
              if (!slug) {
                onActionError(__('Slug is required.'));
                return;
              }
              onInvoke(__('Creating plugin...'), async () => {
                try {
                  const created = await createPlugin(
                    {
                      slug,
                      name: newName.trim() || undefined,
                      description: newDesc.trim() || undefined,
                      template: newTemplate,
                    },
                    csrfToken,
                  );
                  onCloseCreate();
                  setNewSlug('');
                  setNewName('');
                  setNewDesc('');
                  onNotice(__('Created plugin {{id}}.', { id: created.plugin_id }));
                  onNavigateHash?.(`#/plugins/${encodeURIComponent(created.plugin_id)}/code`);
                } catch (err) {
                  onActionError(err instanceof Error ? err.message : _x('Could not load plugins.', 'api.plugins'));
                }
              });
            }}
          >
            <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
              <span>{__('Plugin slug')}</span>
              <input
                type="text"
                required
                className={`${ADMIN_CONTROL_CLASS} font-mono`}
                value={newSlug}
                placeholder={__('e.g. mini-shop')}
                data-testid="new-plugin-slug"
                onChange={e => setNewSlug(e.target.value)}
              />
            </label>
            <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
              <span>{__('Display name')}</span>
              <input
                type="text"
                className={ADMIN_CONTROL_CLASS}
                value={newName}
                placeholder={__('Mini Shop')}
                data-testid="new-plugin-name"
                onChange={e => setNewName(e.target.value)}
              />
            </label>
            <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
              <span>{__('Description')}</span>
              <input
                type="text"
                className={ADMIN_CONTROL_CLASS}
                value={newDesc}
                data-testid="new-plugin-description"
                onChange={e => setNewDesc(e.target.value)}
              />
            </label>
            <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
              <span>{__('Starter template')}</span>
              <select
                className={ADMIN_CONTROL_CLASS}
                value={newTemplate}
                data-testid="new-plugin-template"
                onChange={e => setNewTemplate(e.target.value as 'basic' | 'routes-db')}
              >
                <option value="basic">{__('Basic hook handler')}</option>
                <option value="routes-db">{__('HTTP routes + SQLite database')}</option>
              </select>
            </label>
            <div className="flex items-center gap-2 sm:col-span-2">
              <AdminButton type="submit" variant="primary" size="sm" disabled={busy || !newSlug.trim()} data-testid="create-plugin-submit-btn">
                {__('Create Plugin')}
              </AdminButton>
              <AdminButton type="button" variant="secondary" size="sm" onClick={onCloseCreate}>
                {__('Cancel')}
              </AdminButton>
            </div>
          </form>
        </AdminSubPanel>
      )}

      <section className="space-y-3" aria-labelledby="plugin-list-heading">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <h3 id="plugin-list-heading" className="text-sm font-semibold text-zinc-900">
            {__('Installed plugins (')}{visiblePlugins.length})
          </h3>
          {loading && <span role="status" className="text-xs text-zinc-500">{__('Synchronizing with the server...')}</span>}
        </div>
        {loadError && (
          <AdminAlert tone="error" className="space-y-2">
            <p>{__('Could not refresh the list:')}{' '}{loadError}</p>
            <AdminButton variant="secondary" size="sm" disabled={busy || loading} onClick={onRefresh}>
              {_x('Retry', 'general.retry')}
            </AdminButton>
          </AdminAlert>
        )}
        {!loading && visiblePlugins.length === 0 && !loadError && (
          <AdminEmptyState
            action={
              <a
                href="#/plugins/install"
                className="inline-flex h-8 items-center rounded-md bg-od-accent px-3 text-xs font-medium text-white no-underline transition-colors hover:bg-od-accent-hover focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent"
              >
                {_x('Install new plugin', 'feature.plugins')}
              </a>
            }
          >
            {__('No plugins yet. Select a ZIP package to install.')}
          </AdminEmptyState>
        )}
        <div className="min-w-0 divide-y divide-zinc-200 border-t border-zinc-200">
          {visiblePlugins.map(plugin => (
            <InstalledPluginCard
              key={plugin.id}
              csrfToken={csrfToken}
              onUpdated={onRefresh}
              onError={err => onActionError(err instanceof Error ? err.message : _x('Could not load plugins.', 'api.plugins'))}
              plugin={plugin}
              dev={devPlugins.includes(plugin.id)}
              settingsOpen={selectedPluginId === plugin.id}
              selected={selectedPluginId === plugin.id}
              busy={busy}
              canDelete={Boolean(csrfToken)}
              onEnable={() => onEnable(plugin)}
              onDisable={() => onDisable(plugin)}
              onSettings={() => onSettings(plugin.id)}
              onWorkspace={() => onWorkspace(plugin.id)}
              onLogs={() => onLogs(plugin.id)}
              onEditCode={onNavigateHash ? () => onNavigateHash(`#/plugins/${encodeURIComponent(plugin.id)}/code`) : undefined}
              onDelete={() => onDelete(plugin)}
            />
          ))}
        </div>
      </section>
    </div>
  );
};
