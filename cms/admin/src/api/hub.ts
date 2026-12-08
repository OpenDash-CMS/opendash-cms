import { __ } from '../i18n/index.tsx';
import { requestJson } from './client.ts';

export type OfficialPackageKind = 'theme' | 'plugin';

export interface HubFeedHealthDto {
  active_generation: string | null;
  prev_generation: string | null;
  item_count: number;
  sequence: number | null;
  generated_at: string | null;
  expires_at: string | null;
  expiry_warning: boolean;
  last_synced_at: string | null;
}

export interface HubTemplateWarningDto {
  entry_id: number;
  slug: string;
  title: string;
  message: string;
}

export interface HubPublishedCountsDto {
  cloud_templates: number;
  theme_packages: number;
  plugin_packages: number;
  core_releases: number;
}

export interface HubSyncEntrySummaryDto {
  entry_id: number;
  type_key: string;
  slug: string;
  title: string;
  publication_status: string;
  source_repo_url?: string | null;
  repo_subpath?: string | null;
  git_ref?: string | null;
  release_zip_url?: string | null;
  sync_status?: string | null;
  synced_source_key?: string | null;
  failed_source_key?: string | null;
  last_sync_error?: string | null;
  last_synced_at?: string | null;
}

export interface HubStatusResponse {
  hub_mode_enabled: boolean;
  active_theme_id: string | null;
  cloud_feed: HubFeedHealthDto;
  updates_feed: HubFeedHealthDto;
  vault_zip_count: number;
  vault_total_bytes: number;
  unreferenced_vault_zips: number;
  template_warnings: HubTemplateWarningDto[];
  published_counts: HubPublishedCountsDto;
  auto_sign_enabled?: boolean;
  sync_entries?: HubSyncEntrySummaryDto[];
}

export interface HubCloudSyncReport {
  generation: string;
  published_count: number;
  skipped_warnings: HubTemplateWarningDto[];
}

export interface HubTemplateImportResult {
  entry_id: number;
  slug: string;
  title: string;
  created: boolean;
  imported_assets: number;
  reused_assets: number;
}

export interface HubPackageUploadResult {
  kind: OfficialPackageKind;
  entry_id: number;
  slug: string;
  package_id: string;
  version: string;
  min_cms_version: string | null;
  zip_sha256: string;
  zip_size_bytes: number;
  content_digest: string;
  created: boolean;
  archived_previous_version: string | null;
}

export interface HubPreparedUpdatesResponse {
  raw_index_json: string;
  sequence: number;
  expires_at: string;
  package_count: number;
  core_version: string;
  skipped_packages: string[];
}

export interface UpdatesIndexSignatureV1 {
  schema_version: number;
  key_id: string;
  algorithm: string;
  signature_base64: string;
}

export interface HubPublishUpdatesResult {
  generation: string;
  sequence: number;
  key_id: string;
  expires_at: string;
  package_count: number;
}

export type HubRollbackResponse =
  | {
      mode: 'swapped';
      feed: string;
      active_generation: string;
    }
  | {
      mode: 'prepared_candidate';
      feed: string;
      candidate: HubPreparedUpdatesResponse;
    };

export interface HubVaultGcReport {
  removed_vault_zips: number;
  removed_feed_generations: number;
  freed_bytes: number;
}

export async function getHubStatus(signal?: AbortSignal): Promise<HubStatusResponse> {
  return requestJson<HubStatusResponse>('/api/admin/hub/status', {
    signal,
    defaultErrorMessage: __('Could not load Hub Publisher status.'),
  });
}

export async function syncHubTemplates(csrfToken: string | null): Promise<HubCloudSyncReport> {
  return requestJson<HubCloudSyncReport>('/api/admin/hub/templates/sync', {
    method: 'POST',
    csrfToken,
    contentType: 'application/json',
    body: '{}',
    defaultErrorMessage: __('Could not synchronize Cloud Library feed.'),
  });
}

export async function importHubTemplateZip(
  file: File,
  csrfToken: string | null,
): Promise<HubTemplateImportResult> {
  const form = new FormData();
  form.append('file', file, file.name);
  return requestJson<HubTemplateImportResult>('/api/admin/hub/templates/import-zip', {
    method: 'POST',
    csrfToken,
    body: form,
    defaultErrorMessage: __('Could not import Cloud Template ZIP.'),
    oversizeErrorMessage: __('Cloud Template ZIP exceeds the 52 MiB upload limit.'),
  });
}

export async function uploadHubPackageZip(
  file: File,
  kind: 'auto' | OfficialPackageKind,
  csrfToken: string | null,
): Promise<HubPackageUploadResult> {
  const form = new FormData();
  form.append('kind', kind);
  form.append('file', file, file.name);
  return requestJson<HubPackageUploadResult>(
    `/api/admin/hub/packages/upload?kind=${encodeURIComponent(kind)}`,
    {
      method: 'POST',
      csrfToken,
      body: form,
      defaultErrorMessage: __('Could not upload release ZIP to Hub Vault.'),
      oversizeErrorMessage: __('Package ZIP exceeds upload limit (64 MiB themes, 5 MiB plugins).'),
    },
  );
}

export async function prepareHubUpdates(
  expiresDays: number,
  csrfToken: string | null,
): Promise<HubPreparedUpdatesResponse> {
  return requestJson<HubPreparedUpdatesResponse>('/api/admin/hub/updates/prepare', {
    method: 'POST',
    csrfToken,
    contentType: 'application/json',
    body: JSON.stringify({ expires_days: expiresDays }),
    defaultErrorMessage: __('Could not prepare Official Updates feed candidate.'),
  });
}

export async function publishHubUpdates(
  rawIndexJson: string,
  signature: UpdatesIndexSignatureV1,
  csrfToken: string | null,
): Promise<HubPublishUpdatesResult> {
  return requestJson<HubPublishUpdatesResult>('/api/admin/hub/updates/publish', {
    method: 'POST',
    csrfToken,
    contentType: 'application/json',
    body: JSON.stringify({ raw_index_json: rawIndexJson, signature }),
    defaultErrorMessage: __('Could not verify and publish Updates feed.'),
  });
}

export async function rollbackHubFeed(
  feed: 'cloud_library' | 'updates',
  csrfToken: string | null,
): Promise<HubRollbackResponse> {
  return requestJson<HubRollbackResponse>('/api/admin/hub/updates/rollback', {
    method: 'POST',
    csrfToken,
    contentType: 'application/json',
    body: JSON.stringify({ feed }),
    defaultErrorMessage: __('Could not roll back Hub feed.'),
  });
}

export async function gcHubVault(csrfToken: string | null): Promise<HubVaultGcReport> {
  return requestJson<HubVaultGcReport>('/api/admin/hub/vault/gc', {
    method: 'POST',
    csrfToken,
    contentType: 'application/json',
    body: '{}',
    defaultErrorMessage: __('Could not clean up Hub Vault.'),
  });
}
