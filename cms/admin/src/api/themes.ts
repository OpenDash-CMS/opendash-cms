import { inheritMetadataDisplay } from '../i18n/metadata.ts';
import { packageKey, type CurrentPackage } from './packages.ts';
import { __, _x } from '../i18n/index.tsx';
import type { FieldSpec } from '../fields/types.ts';
import type { PluginRunResult } from '../types.ts';
import { requestJson, type TemplateDiagnostic } from './client.ts';

export interface ThemeRevisionSummary {
  name: string;
  description: string | null;
  screenshot_url: string | null;
  created_at: string | null;
  revision_id: string;
  theme_id: string;
  version: string;
  revision_digest: string;
  source_format: 'v1';
  source_kind?: 'zip' | 'folder';
  install_generation?: number;
  availability?: string;
  display_version?: string;
  load_error?: TemplateDiagnostic | null;
}

export interface ThemeOptionCompatWarning {
  key: string;
  scope: string;
  reason: string;
}

export interface ThemeSelection {
  revision_id: string | null;
  theme_id: string | null;
  version: number;
  source_format: 'v1' | null;
  option_warnings?: ThemeOptionCompatWarning[];
}

export interface ThemesSummary {
  version: number;
  revisions: ThemeRevisionSummary[];
  selection: ThemeSelection;
}

export interface ThemeDeleteResult {
  deleted: boolean;
  theme_id: string | null;
  deleted_revisions: string[];
}

export interface ThemeInstallResponse {
  revision_id: string;
  theme_id: string;
  version: string;
  revision_digest: string;
  source_format: 'v1';
  activated: false;
}

export function isV1ThemeInstall(response: ThemeInstallResponse): response is ThemeInstallResponse {
  return 'revision_id' in response;
}

export interface ThemeOptionsSnapshot {
  theme_id: string;
  version: number;
  fields: FieldSpec[];
  values: Record<string, unknown>;
  locale?: string;
}

export async function getThemes(): Promise<ThemesSummary> {
  const data = await requestJson<ThemesSummary | { items: CurrentPackage[]; active: { theme_id: string | null; selection_version: number }; storage_format: 2 }>('/api/admin/themes', {
    defaultErrorMessage: _x("Could not load themes.", "api.themes"),
  });
  if (!('items' in data)) return data;
  const revisions: ThemeRevisionSummary[] = data.items.map(p => inheritMetadataDisplay({
    name: p.name, description: p.description, screenshot_url: p.screenshot_url, created_at: null,
    revision_id: `current:${p.package_id}:${p.install_generation}`, theme_id: p.package_id,
    version: p.version, display_version: p.version, revision_digest: p.content_digest ?? '',
    source_format: 'v1', source_kind: 'folder', install_generation: p.install_generation, availability: p.availability,
    load_error: p.availability !== 'ready' ? { code: p.error_code ?? 'files_missing', message: p.availability === 'missing' ? __('Package files are missing.') : __('Package files changed. Upload a validated ZIP to update them.') } : null,
  }, p));
  const selected = revisions.find(p => p.theme_id === data.active.theme_id);
  return { version: data.active.selection_version, revisions, selection: {
    revision_id: selected?.revision_id ?? null, theme_id: data.active.theme_id, version: data.active.selection_version, source_format: selected ? 'v1' : null,
  }};
}

export function installTheme(file: File, csrfToken: string): Promise<ThemeInstallResponse> {
  return requestJson('/api/admin/themes', {
    method: 'POST',
    body: file,
    contentType: 'application/zip',
    csrfToken,
    defaultErrorMessage: __("Could not install the theme ZIP."),
  });
}

export function deleteTheme(
  themeId: string,
  version: number,
  csrfToken: string,
  deleteFiles = false,
): Promise<ThemeDeleteResult> {
  const qs = deleteFiles ? '?delete_files=true' : '';
  return requestJson(`/api/admin/themes/${encodeURIComponent(themeId)}${qs}`, {
    method: 'DELETE',
    csrfToken,
    ifMatchVersion: version,
    defaultErrorMessage: __("Could not delete the theme."),
  });
}

export function deleteThemeRevision(
  themeId: string,
  revisionId: string,
  version: number,
  csrfToken: string,
  deleteFiles = false,
): Promise<ThemesSummary> {
  if (revisionId.startsWith('current:')) {
    const generation = Number(revisionId.split(':').slice(-1)[0]);
    return requestJson(`/api/admin/themes/package/${packageKey(themeId)}?selection_version=${version}`, {
      method: 'DELETE', csrfToken, ifMatch: `"pkg-${generation}"`, defaultErrorMessage: __('Could not delete the theme.'),
    });
  }
  const qs = deleteFiles ? '?delete_files=true' : '';
  return requestJson(`/api/admin/themes/${encodeURIComponent(themeId)}/revisions/${encodeURIComponent(revisionId)}${qs}`, {
    method: 'DELETE',
    csrfToken,
    ifMatchVersion: version,
    defaultErrorMessage: __("Could not delete the theme revision."),
  });
}

export interface ThemeLayoutCatalog {
  active_theme_id: string | null;
  page_layouts: Array<{ key: string; label: string }>;
  custom_templates: Array<{ custom_key: string; label: string; allowed_types: string[] }>;
}

export function getActiveThemeLayouts(): Promise<ThemeLayoutCatalog> {
  return requestJson('/api/admin/themes/active/layouts', {
    defaultErrorMessage: __("Could not load page layouts and custom single templates."),
  });
}

export async function activateThemeRevision(revisionId: string, selectionVersion: number, csrfToken: string): Promise<ThemeSelection> {
  const current = revisionId.startsWith('current:');
  return requestJson('/api/admin/themes/active', {
    method: 'PUT', csrfToken, ifMatch: current ? `"theme-selection-${selectionVersion}"` : `"v${selectionVersion}"`,
    contentType: 'application/json', body: JSON.stringify(current ? { theme_id: revisionId.split(':')[1] } : { revision_id: revisionId }),
    defaultErrorMessage: __('Could not activate the theme revision.'),
  });
}

export function getThemeOptions(
  themeId: string,
  locale?: string | null,
): Promise<ThemeOptionsSnapshot> {
  const query = locale ? `?locale=${encodeURIComponent(locale)}` : '';
  return requestJson(`/api/themes/${encodeURIComponent(themeId)}/options${query}`, {
    defaultErrorMessage: __("Could not load theme options."),
  });
}

export function saveThemeOptions(
  themeId: string,
  values: Record<string, unknown>,
  version: number,
  csrfToken: string,
  locale?: string | null,
): Promise<ThemeOptionsSnapshot> {
  const query = locale ? `?locale=${encodeURIComponent(locale)}` : '';
  return requestJson(`/api/themes/${encodeURIComponent(themeId)}/options${query}`, {
    method: 'PUT',
    csrfToken,
    ifMatchVersion: version,
    contentType: 'application/json',
    body: JSON.stringify({ values }),
    defaultErrorMessage: __("Could not save theme options."),
  });
}

export type SampleGroup = 'pages' | 'menus' | 'media' | 'settings';

export interface ImportPlanItem {
  resource_kind: SampleGroup;
  object_key: string;
  logical_target: string;
  action: 'create' | 'skip' | 'missing_dependency';
  reason: string | null;
  publication_implication: string;
  dependencies: string[];
}

export interface UnselectedDependency {
  required_group: SampleGroup;
  object_key: string;
  referenced_by_group: SampleGroup;
  referenced_by_object: string;
}

export interface ImportPlan {
  theme_id: string;
  revision_id: string;
  revision_digest: string;
  sample_key: string;
  selected_groups: SampleGroup[];
  items: ImportPlanItem[];
  unselected_dependencies: UnselectedDependency[];
  expected_versions: {
    theme_selection_version: number;
    theme_options_version: number;
    menu_versions: Record<string, number>;
  };
  requires_public_ack: boolean;
  publication_implications: string[];
  plan_digest: string;
}

export interface ImportExecutionOutcome {
  run_id: string;
  theme_id: string;
  revision_id: string;
  sample_key: string;
  plan_digest: string;
  created: Array<{ resource_kind: SampleGroup; object_key: string; target_id: string; status: string; reason: string | null }>;
  skipped: Array<{ resource_kind: SampleGroup; object_key: string; target_id: string; status: string; reason: string | null }>;
}

export function dryRunSampleImport(
  themeId: string,
  groups: SampleGroup[],
  csrfToken: string,
): Promise<ImportPlan> {
  return requestJson(`/api/themes/${encodeURIComponent(themeId)}/import/dry-run`, {
    method: 'POST',
    csrfToken,
    contentType: 'application/json',
    body: JSON.stringify({ groups }),
    defaultErrorMessage: __("Could not preview the sample data import plan."),
  });
}

export function executeSampleImport(
  themeId: string,
  plan: ImportPlan,
  acknowledgePublicChanges: boolean,
  csrfToken: string,
): Promise<ImportExecutionOutcome> {
  return requestJson(`/api/themes/${encodeURIComponent(themeId)}/import/execute`, {
    method: 'POST',
    csrfToken,
    contentType: 'application/json',
    body: JSON.stringify({
      groups: plan.selected_groups,
      revision_id: plan.revision_id,
      plan_digest: plan.plan_digest,
      expected_versions: plan.expected_versions,
      acknowledge_public_changes: acknowledgePublicChanges,
    }),
    defaultErrorMessage: __("Could not import sample data."),
  });
}

export interface ThemeFunctionActionDecl {
  id: string;
  title: string;
  description?: string;
  required_role: string;
  capabilities: string[];
}

export interface ThemeFunctionsSettingsSnapshot {
  theme_id: string | null;
  revision_id: string | null;
  has_functions: boolean;
  version: number;
  fields: FieldSpec[];
  values: Record<string, unknown>;
  actions: ThemeFunctionActionDecl[];
}

export interface ThemeFunctionLogItem {
  id: number;
  correlation_id: string;
  level: string;
  message: string;
  created_at: string;
}

export interface ThemeFunctionsLogsResponse {
  theme_id: string | null;
  items: ThemeFunctionLogItem[];
}

export interface DevSyncResponse {
  synced_theme: string | null;
  synced_plugins: string[];
}

export function getActiveThemeFunctionsSettings(
  signal?: AbortSignal,
): Promise<ThemeFunctionsSettingsSnapshot> {
  return requestJson('/api/admin/themes/active/functions/settings', {
    signal,
    defaultErrorMessage: __("Could not load Theme Functions settings."),
  });
}

export function saveActiveThemeFunctionsSettings(
  values: Record<string, unknown>,
  version: number,
  csrfToken: string,
): Promise<ThemeFunctionsSettingsSnapshot> {
  return requestJson('/api/admin/themes/active/functions/settings', {
    method: 'PUT',
    csrfToken,
    ifMatchVersion: version,
    contentType: 'application/json',
    body: JSON.stringify({ values }),
    defaultErrorMessage: __("Could not save Theme Functions settings."),
  });
}

export function runActiveThemeAction(
  actionId: string,
  payload: Record<string, unknown>,
  csrfToken: string,
): Promise<PluginRunResult> {
  return requestJson(`/api/admin/themes/active/actions/${encodeURIComponent(actionId)}`, {
    method: 'POST',
    csrfToken,
    contentType: 'application/json',
    body: JSON.stringify(payload),
    defaultErrorMessage: __("Could not execute theme action."),
  });
}

export function getActiveThemeFunctionsLogs(
  limit = 50,
  signal?: AbortSignal,
): Promise<ThemeFunctionsLogsResponse> {
  return requestJson(`/api/admin/themes/active/functions/logs?limit=${encodeURIComponent(String(limit))}`, {
    signal,
    defaultErrorMessage: __("Could not load Theme Functions logs."),
  });
}

export function syncDevManifest(csrfToken: string): Promise<DevSyncResponse> {
  return requestJson('/api/admin/dev/sync', {
    method: 'POST',
    csrfToken,
    contentType: 'application/json',
    body: '{}',
    defaultErrorMessage: __("Could not sync Dev Manifest."),
  });
}
