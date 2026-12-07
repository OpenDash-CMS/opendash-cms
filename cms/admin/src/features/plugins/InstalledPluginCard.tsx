import { metadataLabel } from '../../i18n/metadata.ts';
import { PackageUpdateButton } from '../shared/PackageUpdateButton.tsx';
import { PackageUpdateNoticePill } from '../updates/UpdatesNoticeBanners.tsx';
import React from 'react';
import type { PluginSummary } from '../../types.ts';
import { AdminAlert, AdminBadge, AdminButton } from '../../components/AdminPrimitives.tsx';
import { __, _x, useI18n } from '../../i18n/index.tsx';
import { permissionDetails } from './pluginPermissions.ts';
export const InstalledPluginCard: React.FC<{
  plugin: PluginSummary; dev: boolean; settingsOpen: boolean; selected: boolean; busy: boolean; canDelete: boolean;
  csrfToken?: string | null; onUpdated?: () => void; onError?: (error: unknown) => void;
  onEnable: () => void; onDisable: () => void; onSettings: () => void; onWorkspace: () => void; onLogs: () => void; onDelete: () => void; onEditCode?: () => void;
}> = ({ plugin, dev, settingsOpen, selected, busy, canDelete, csrfToken, onUpdated, onError, onEnable, onDisable, onSettings, onWorkspace, onLogs, onDelete, onEditCode }) => {
  useI18n();
  const grants = permissionDetails(plugin);
  const installed = Number.isSafeInteger(plugin.cas_version) && (plugin.cas_version ?? 0) > 0;
  const isFolder = plugin.source_origin ? plugin.source_origin === 'folder' : plugin.source_kind === 'folder';
  return <article className="min-w-0 rounded-xl border border-zinc-200 bg-zinc-50/50 p-4" data-plugin-id={plugin.id}>
    <div className="flex flex-wrap items-start justify-between gap-3">
      <div className="min-w-0 flex-1">
        <h4 className="break-words text-sm font-semibold text-zinc-950">{plugin.name}</h4>
        <p className="mt-0.5 break-all text-xs text-zinc-500">{plugin.id} · v{plugin.version}{plugin.source_kind === 'folder' ? ' · folder' : ''}</p>
      </div>
      <div className="flex flex-wrap items-center gap-1.5">
        <PackageUpdateNoticePill kind="plugin" packageId={plugin.id} />
        {plugin.permissions?.cron && <AdminBadge tone="neutral">{__("Scheduled cron")}</AdminBadge>}
        {dev && <AdminBadge tone="warning">{__("DEV MODE")}</AdminBadge>}
        <AdminBadge tone={plugin.enabled ? 'success' : 'neutral'}>{plugin.enabled ? __("Enabled") : _x("Disabled", "multilingual.inactive")}</AdminBadge>
      </div>
    </div>
    {plugin.description && <p className="mt-2.5 break-words text-sm text-zinc-600">{metadataLabel(plugin, 'description', plugin.description)}</p>}
    <div className="mt-3 border-t border-zinc-200 pt-3">
      {(plugin.availability === 'missing' || plugin.availability === 'invalid') && <p role="status" className="mt-2 text-sm text-amber-700">{plugin.availability === 'missing' ? __('Package files are missing.') : __('Package files changed. Upload a validated ZIP to update them.')}</p>}
      <h5 className="text-[11px] font-semibold uppercase tracking-wider text-zinc-500">{__("Manifest permissions")}</h5>
      {grants.length === 0 ? <p className="mt-1 text-xs text-zinc-500">{__("No SQLite or HTTP permissions required.")}</p>
        : <ul className="mt-1.5 space-y-1 text-xs text-zinc-700">{grants.map((grant, index) => <li key={index} className="break-all">{grant}</li>)}</ul>}
    </div>
    {plugin.last_error && <AdminAlert tone="error" role="status" className="mt-3 break-words text-xs">{__("Last error:")}{' '}{plugin.last_error}</AdminAlert>}
    <div className="mt-3.5 flex flex-wrap gap-2">
      {plugin.install_generation !== undefined && <PackageUpdateButton kind="plugin" id={plugin.id} generation={plugin.install_generation} csrfToken={csrfToken ?? null} disabled={busy || dev} onUpdated={onUpdated ?? (() => {})} onError={onError ?? (() => {})} />}
      {plugin.enabled
        ? <AdminButton variant="secondary" size="sm" disabled={busy} onClick={onDisable} aria-label={__("Disable plugin {{name}}", { name: plugin.name })}>{__("Disable")}</AdminButton>
        : <AdminButton variant="secondary" size="sm" disabled={busy || plugin.availability === 'missing' || plugin.availability === 'invalid'} onClick={onEnable} aria-label={__("Enable plugin {{name}}", { name: plugin.name })}>{__("Enable / Retry")}</AdminButton>}
      <AdminButton variant={settingsOpen ? 'primary' : 'secondary'} size="sm" disabled={busy} onClick={onSettings}
        aria-pressed={settingsOpen} aria-label={__("Plugin settings: {{name}}", { name: plugin.name })}>{settingsOpen ? __("Configuring") : __("Settings")}</AdminButton>
      <AdminButton variant={selected ? 'primary' : 'secondary'} size="sm" disabled={busy || !plugin.enabled} onClick={onWorkspace}
        aria-pressed={selected}>{selected ? __("Selected workspace") : __("Open workspace")}</AdminButton>
      <AdminButton variant="secondary" size="sm" disabled={busy} onClick={onLogs} data-testid={`plugin-logs-btn-${plugin.id}`}>{__("Logs")}</AdminButton>
      {isFolder && onEditCode && <AdminButton variant="secondary" size="sm" disabled={busy} onClick={onEditCode} data-testid={`plugin-edit-code-btn-${plugin.id}`}>{__("Edit Code")}</AdminButton>}
      {installed && !plugin.enabled && !dev && <AdminButton variant="danger" size="sm" disabled={busy || !canDelete} onClick={onDelete}
        data-testid={`plugin-delete-btn-${plugin.id}`}>{__("Delete")}</AdminButton>}
    </div>
  </article>;
};
