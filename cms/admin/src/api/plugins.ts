import { __, _x } from '../i18n/index.tsx';
import { PluginRunResult, PluginSettingsSnapshot, PluginSummary } from '../types.ts';
import { requestJson, requestText } from './client.ts';

export async function getPlugins(signal?: AbortSignal): Promise<PluginSummary[]> {
  return requestJson<PluginSummary[]>('/api/admin/plugins', {
    method: 'GET',
    signal,
    defaultErrorMessage: _x("Could not load plugins.", "api.plugins"),
  });
}

export async function installPlugin(
  file: File,
  csrfToken: string,
): Promise<PluginSummary> {
  return requestJson<PluginSummary>('/api/admin/plugins', {
    method: 'POST',
    csrfToken,
    contentType: 'application/zip',
    body: file,
    defaultErrorMessage: _x("Could not install the plugin.", "api.plugins"),
    oversizeErrorMessage: __("The ZIP file exceeds the 5 MiB plugin limit."),
  });
}

export async function runPlugin(
  id: string,
  inputJson: string,
  csrfToken: string,
): Promise<PluginRunResult> {
  return requestJson<PluginRunResult>(`/api/admin/plugins/${encodeURIComponent(id)}/run`, {
    method: 'POST',
    csrfToken,
    contentType: 'application/json',
    body: inputJson || '{}',
    defaultErrorMessage: _x("Could not run the plugin.", "api.plugins"),
    oversizeErrorMessage: __("The payload exceeds the 1 MiB JSON input limit."),
  });
}

export interface PluginEditorFileEntry {
  path: string;
  kind: string;
  size: number;
  editable: boolean;
  binary: boolean;
  mtime: number | null;
  etag: string;
}

export interface PluginEditorListResponse {
  plugin_id: string;
  folder_slug: string | null;
  enabled: boolean;
  editable: boolean;
  readonly_reason: string | null;
  files: PluginEditorFileEntry[];
}

export interface ReadPluginFileResponse {
  path: string;
  content: string;
  size: number;
  etag: string;
  kind: string;
  editable: boolean;
}

export interface SavePluginFileResponse {
  path: string;
  etag: string;
  created: boolean;
  synced: boolean;
  version: string;
}

export interface CreatePluginResponse {
  plugin_id: string;
  folder_slug: string;
  version: string;
  files: PluginEditorFileEntry[];
}

const encodePluginPath = (relPath: string): string =>
  relPath.split('/').filter(Boolean).map(encodeURIComponent).join('/');

export function createPlugin(
  payload: { slug: string; name?: string; description?: string; template?: string },
  csrfToken: string,
): Promise<CreatePluginResponse> {
  return requestJson<CreatePluginResponse>('/api/admin/plugins/create', {
    method: 'POST',
    contentType: 'application/json',
    csrfToken,
    body: JSON.stringify(payload),
    defaultErrorMessage: __('Could not create the plugin.'),
  });
}

export function listPluginFiles(id: string): Promise<PluginEditorListResponse> {
  return requestJson<PluginEditorListResponse>(`/api/admin/plugins/${encodeURIComponent(id)}/files`, {
    method: 'GET',
    defaultErrorMessage: __('Could not load plugin files.'),
  });
}

export function readPluginFile(id: string, relPath: string): Promise<ReadPluginFileResponse> {
  return requestJson<ReadPluginFileResponse>(
    `/api/admin/plugins/${encodeURIComponent(id)}/files/${encodePluginPath(relPath)}`,
    {
      method: 'GET',
      defaultErrorMessage: __('Could not read the plugin file.'),
    },
  );
}

export function savePluginFile(
  id: string,
  relPath: string,
  content: string,
  csrfToken: string,
  opts?: { ifMatch?: string; ifNoneMatch?: '*' },
): Promise<SavePluginFileResponse> {
  return requestJson<SavePluginFileResponse>(
    `/api/admin/plugins/${encodeURIComponent(id)}/files/${encodePluginPath(relPath)}`,
    {
      method: 'PUT',
      contentType: 'application/json',
      csrfToken,
      ifMatch: opts?.ifMatch,
      ifNoneMatch: opts?.ifNoneMatch,
      body: JSON.stringify({ content }),
      defaultErrorMessage: __('Could not save plugin file.'),
    },
  );
}

export async function deletePluginFile(
  id: string,
  relPath: string,
  ifMatch: string,
  csrfToken: string,
): Promise<void> {
  await requestJson<{ deleted: boolean }>(
    `/api/admin/plugins/${encodeURIComponent(id)}/files/${encodePluginPath(relPath)}`,
    {
      method: 'DELETE',
      csrfToken,
      ifMatch,
      defaultErrorMessage: __('Could not delete plugin file.'),
    },
  );
}

export function validatePluginDisk(
  id: string,
  csrfToken: string,
): Promise<{ plugin_id: string; folder_slug: string; valid: boolean; version: string }> {
  return requestJson(`/api/admin/plugins/${encodeURIComponent(id)}/validate`, {
    method: 'POST',
    csrfToken,
    defaultErrorMessage: __('Plugin validation failed.'),
  });
}

export function reloadPluginFromDisk(
  id: string,
  csrfToken: string,
): Promise<{ reloaded: boolean; plugin_id: string; folder_slug: string; version: string; enabled: boolean }> {
  return requestJson(`/api/admin/plugins/${encodeURIComponent(id)}/reload`, {
    method: 'POST',
    csrfToken,
    defaultErrorMessage: __('Could not reload plugin from disk.'),
  });
}

export async function disablePlugin(id: string, csrfToken: string): Promise<void> {
  await requestText(`/api/admin/plugins/${encodeURIComponent(id)}/disable`, {
    method: 'POST',
    csrfToken,
    defaultErrorMessage: __("Could not disable the plugin."),
  });
}

export async function enablePlugin(id: string, csrfToken: string): Promise<void> {
  await requestText(`/api/admin/plugins/${encodeURIComponent(id)}/enable`, {
    method: 'POST',
    csrfToken,
    defaultErrorMessage: __("Could not enable the plugin."),
  });
}

export interface PluginLogEntry {
  id: number;
  correlation_id: string;
  level: string;
  message: string;
  created_at: string;
}

export interface PluginLogsResponse {
  plugin_id: string;
  items: PluginLogEntry[];
}

export async function getPluginLogs(
  id: string,
  limit = 50,
  signal?: AbortSignal,
): Promise<PluginLogsResponse> {
  return requestJson<PluginLogsResponse>(
    `/api/admin/plugins/${encodeURIComponent(id)}/logs?limit=${encodeURIComponent(String(limit))}`,
    {
      method: 'GET',
      signal,
      defaultErrorMessage: __("Could not load plugin logs."),
    },
  );
}

export async function deletePlugin(
  id: string,
  casVersion: number,
  csrfToken: string,
  purgeData = false,
): Promise<void> {
  const suffix = purgeData ? '?purge_data=true' : '';
  await requestText(`/api/admin/plugins/${encodeURIComponent(id)}${suffix}`, {
    method: 'DELETE',
    csrfToken,
    ifMatch: `"${casVersion}"`,
    defaultErrorMessage: __("Could not uninstall the plugin."),
  });
}

export type PluginAdminPageRenderMode = 'declarative' | 'iframe';

export interface PluginAdminPageItem {
  plugin_id: string;
  local_key: string;
  title: string;
  menu_label: string;
  parent_menu: string;
  menu_icon?: string | null;
  order: number;
  required_role: 'admin' | 'editor';
  render_mode: PluginAdminPageRenderMode;
  route_id?: string | null;
  route_path?: string | null;
  screen_id?: string | null;
}

export async function listPluginPages(signal?: AbortSignal): Promise<PluginAdminPageItem[]> {
  const res = await requestJson<{ items?: PluginAdminPageItem[] }>('/api/admin/plugin-pages', {
    method: 'GET',
    signal,
    defaultErrorMessage: __("Could not load plugin admin pages."),
  });
  return Array.isArray(res.items) ? res.items : [];
}

export async function getPluginUiSchema(
  id: string,
  signal?: AbortSignal,
  routeId?: string,
): Promise<unknown> {
  const query = routeId ? `?route_id=${encodeURIComponent(routeId)}` : '';
  return requestJson<unknown>(`/api/admin/plugins/${encodeURIComponent(id)}/ui-schema${query}`, {
    method: 'GET',
    signal,
    defaultErrorMessage: __("Could not load the declarative UI."),
  });
}

export async function invokePluginAction(
  id: string,
  action: string,
  payload: unknown,
  csrfToken: string | null,
  signal?: AbortSignal,
): Promise<unknown> {
  return requestJson<unknown>(
    `/api/admin/plugins/${encodeURIComponent(id)}/actions/${encodeURIComponent(action)}`,
    {
      method: 'POST',
      csrfToken: csrfToken ?? undefined,
      contentType: 'application/json',
      body: JSON.stringify(payload ?? {}),
      signal,
      expectLifecycleConfirmation: true,
      defaultErrorMessage: __("Could not execute the action."),
    },
  );
}


export async function runPluginAction(
  id: string,
  actionId: string,
  payload: unknown,
  csrfToken: string,
): Promise<PluginRunResult> {
  return requestJson<PluginRunResult>(
    `/api/admin/plugins/${encodeURIComponent(id)}/actions/${encodeURIComponent(actionId)}`,
    {
      method: 'POST',
      csrfToken,
      contentType: 'application/json',
      body: JSON.stringify(payload ?? {}),
      expectLifecycleConfirmation: true,
      defaultErrorMessage: __("Could not execute the plugin action."),
    },
  );
}

export async function confirmPluginLifecycleAction(
  id: string,
  actionId: string,
  confirmationId: string,
  decision: 'confirm' | 'cancel',
  csrfToken: string,
  signal?: AbortSignal,
): Promise<PluginRunResult> {
  return requestJson<PluginRunResult>(
    `/api/admin/plugins/${encodeURIComponent(id)}/actions/${encodeURIComponent(actionId)}/confirm-lifecycle`,
    {
      method: 'POST',
      csrfToken,
      contentType: 'application/json',
      body: JSON.stringify({ confirmation_id: confirmationId, decision }),
      signal,
      defaultErrorMessage: __("Could not resolve plugin lifecycle confirmation."),
    },
  );
}

export function getPluginSettings(
  id: string,
  signal?: AbortSignal,
): Promise<PluginSettingsSnapshot> {
  return requestJson<PluginSettingsSnapshot>(
    `/api/admin/plugins/${encodeURIComponent(id)}/settings`,
    {
      signal,
      defaultErrorMessage: __("Could not load plugin settings."),
    },
  );
}

export function savePluginSettings(
  id: string,
  values: Record<string, unknown>,
  version: number,
  csrfToken: string,
): Promise<PluginSettingsSnapshot> {
  return requestJson<PluginSettingsSnapshot>(
    `/api/admin/plugins/${encodeURIComponent(id)}/settings`,
    {
      method: 'PUT',
      csrfToken,
      ifMatchVersion: version,
      contentType: 'application/json',
      body: JSON.stringify({ values }),
      defaultErrorMessage: __("Could not save plugin settings."),
    },
  );
}

export interface PluginCronRunRecord {
  job_id: string;
  schedule: string;
  description: string | null;
  last_run_at: string | null;
  next_run_at: string | null;
  last_status: string;
  last_error: string | null;
}

export interface PluginJobRecord {
  id: string;
  plugin_id: string;
  job_name: string;
  idempotency_key: string | null;
  payload_json: string;
  enqueued_by_principal: string;
  status: 'pending' | 'running' | 'succeeded' | 'failed' | string;
  attempts: number;
  max_attempts: number;
  available_at: string;
  locked_at: string | null;
  last_error: string | null;
  created_at: string;
  updated_at: string;
}

export function getPluginCronRuns(
  pluginId: string,
  signal?: AbortSignal,
): Promise<{ items: PluginCronRunRecord[] }> {
  return requestJson<{ items: PluginCronRunRecord[] }>(
    `/api/admin/plugins/${encodeURIComponent(pluginId)}/cron`,
    {
      method: 'GET',
      signal,
      defaultErrorMessage: __("Could not load plugin scheduled cron status."),
    },
  );
}

export function getPluginJobs(
  pluginId: string,
  status?: string,
  signal?: AbortSignal,
): Promise<{ items: PluginJobRecord[] }> {
  const query = status ? `?status=${encodeURIComponent(status)}` : '';
  return requestJson<{ items: PluginJobRecord[] }>(
    `/api/admin/plugins/${encodeURIComponent(pluginId)}/jobs${query}`,
    {
      method: 'GET',
      signal,
      defaultErrorMessage: __("Could not load plugin background jobs."),
    },
  );
}
