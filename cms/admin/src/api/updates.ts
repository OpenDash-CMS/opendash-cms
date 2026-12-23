import { __ } from '../i18n/index.tsx';
import { requestJson } from './client.ts';

export type OfficialPackageKind = 'theme' | 'plugin';
export type DeploymentChannel = 'docker' | 'linux_systemd' | 'macos' | 'windows';

export interface PermissionDiffDto {
  added: string[];
  removed: string[];
  new_public_assets: string[];
}

export interface CoreNoticeDto {
  current_version: string;
  latest_version: string | null;
  update_available: boolean;
  security_advisory: boolean;
  released_at: string | null;
  release_url: string | null;
  changelog_highlights: string[];
  deployment_channel: DeploymentChannel;
  upgrade_commands: Record<DeploymentChannel, string>;
}

export interface PackageUpdateItemDto {
  is_active: boolean;
  kind: OfficialPackageKind;
  package_id: string;
  folder_slug: string | null;
  name: string;
  source_origin: string;
  install_generation: number;
  installed_version: string | null;
  latest_version: string | null;
  update_available: boolean;
  managed_by_core: boolean;
  dev_overlay_active: boolean;
  compatible_with_cms: boolean;
  min_cms_version: string | null;
  major_upgrade_required: boolean;
  auto_update_enabled: boolean;
  auto_update_eligible: boolean;
  local_modified: boolean;
  modified_files: string[];
  permission_changes: PermissionDiffDto;
  security_advisory: boolean;
  changelog_summary: string | null;
  release_url: string | null;
  content_digest: string | null;
  rollback_available: boolean;
  rollback_version: string | null;
  plugin_db_schema_changed: boolean;
}

export interface UpdatesPolicyV1 {
  schema_version: number;
  check_enabled: boolean;
  auto_update_packages: string[];
}

export interface UpdatesStateView {
  feed_protocol?: 'v1' | 'v2';
  last_success_at?: string | null;
  failure_since?: string | null;
  prolonged_failure?: boolean;
  last_verified_sequence: number;
  last_checked_at: string | null;
  last_auto_run_at: string | null;
  last_error: string | null;
  last_verified_key_id: string | null;
  cached_at_age_secs: number | null;
  stale: boolean;
  signature_verified: boolean;
}

interface UpdateSources {
  inventory_status?: 'ready' | 'unavailable';
  feed_status?: 'fresh' | 'stale' | 'unavailable';
}

export function hasInventory(value: UpdateSources): boolean {
  return value.inventory_status === 'ready' && ['fresh', 'stale', 'unavailable'].includes(value.feed_status ?? '');
}

export function updateCount(value: UpdatesSummaryResponse): number {
  if (value.feed_status !== 'fresh') return 0;
  return Number(value.core_update_available) + (hasInventory(value) ? value.package_updates_count : 0);
}

export interface UpdatesStatusResponse extends UpdateSources {
  inventory_warning?: boolean;
  policy_guard?: {policy: UpdatesPolicyV1; generations: Record<string, number>} | null;
  policy: UpdatesPolicyV1;
  state: UpdatesStateView;
  safe_mode: boolean;
  updates_disabled: boolean;
  dev_mode: boolean;
  degraded_error: string | null;
  core_notice: CoreNoticeDto;
  packages: PackageUpdateItemDto[];
}

export interface UpdatesSummaryResponse extends UpdateSources {
  core_update_available: boolean;
  core_latest_version: string | null;
  core_security_advisory: boolean;
  package_updates_count: number;
  rollback_available_count: number;
  safe_mode: boolean;
  updates_disabled: boolean;
}

export interface ApplyOfficialUpdateRequest {
  kind: OfficialPackageKind;
  package_id: string;
  expected_version: string;
  expected_content_digest: string;
  expected_generation: number;
  allow_overwrite_modified?: boolean;
  confirm_permission_changes?: boolean;
  confirm_major_upgrade?: boolean;
}

export interface RollbackOfficialUpdateRequest {
  kind: OfficialPackageKind;
  package_id: string;
  expected_generation: number;
  allow_overwrite_modified?: boolean;
}

export interface ApplyUpdateResponse {
  updated: boolean;
  kind: OfficialPackageKind;
  package_id: string;
  previous_version: string | null;
  version: string;
  install_generation: number;
  rollback_available: boolean;
}

export interface RollbackUpdateResponse {
  rolled_back: boolean;
  kind: OfficialPackageKind;
  package_id: string;
  version: string;
  install_generation: number;
  data_preserved: boolean;
  plugin_db_schema_changed: boolean;
}

export async function getUpdatesStatus(
  refresh = false,
  signal?: AbortSignal,
): Promise<UpdatesStatusResponse> {
  const url = refresh ? '/api/admin/updates?refresh=true&include_status=true' : '/api/admin/updates';
  const result = await requestJson<UpdatesStatusResponse>(url, {
    signal,
    defaultErrorMessage: __('Could not load official updates.'),
  });
  if (!hasInventory(result)) {
    return { ...result, packages: [], policy_guard: null, policy: { ...result.policy, auto_update_packages: [] } };
  }
  return result;
}

export async function getUpdatesSummary(signal?: AbortSignal): Promise<UpdatesSummaryResponse> {
  const result = await requestJson<UpdatesSummaryResponse>('/api/admin/updates/summary', {
    signal,
    defaultErrorMessage: __('Could not load update summary.'),
  });
  return hasInventory(result) ? result : { ...result, package_updates_count: 0, rollback_available_count: 0 };
}

export async function saveUpdatesPolicy(
  policy: UpdatesPolicyV1,
  csrfToken: string,
  policy_guard: UpdatesStatusResponse['policy_guard'],
): Promise<UpdatesPolicyV1> {
  return requestJson<UpdatesPolicyV1>('/api/admin/updates/policy', {
    method: 'PUT',
    csrfToken,
    contentType: 'application/json',
    body: JSON.stringify({ ...policy, policy_guard }),
    defaultErrorMessage: __('Could not save update policy.'),
  });
}

export async function applyOfficialUpdate(
  payload: ApplyOfficialUpdateRequest,
  csrfToken: string,
): Promise<ApplyUpdateResponse> {
  return requestJson<ApplyUpdateResponse>('/api/admin/updates/apply', {
    method: 'POST',
    csrfToken,
    contentType: 'application/json',
    ifMatch: `"pkg-${payload.expected_generation}"`,
    body: JSON.stringify(payload),
    defaultErrorMessage: __('Could not apply official package update.'),
  });
}

export async function rollbackOfficialUpdate(
  payload: RollbackOfficialUpdateRequest,
  csrfToken: string,
): Promise<RollbackUpdateResponse> {
  return requestJson<RollbackUpdateResponse>('/api/admin/updates/rollback', {
    method: 'POST',
    csrfToken,
    contentType: 'application/json',
    ifMatch: `"pkg-${payload.expected_generation}"`,
    body: JSON.stringify(payload),
    defaultErrorMessage: __('Could not roll back package.'),
  });
}
