import { __ } from '../i18n/index.tsx';
import { requestJson } from './client.ts';
import type { AdminBadgeTone } from '../components/AdminPrimitives.tsx';

export type ImportSourceKind =
  | 'wordpress_wxr'
  | 'woocommerce_csv'
  | 'shopify_csv'
  | 'shopee_export'
  | 'universal_csv';

export type ImportConflictMode = 'upsert' | 'skip';

export type ImportPhase =
  | 'queued'
  | 'terms'
  | 'entries'
  | 'redirects'
  | 'finalizing'
  | 'done';

export type ImportJobState =
  | 'staged'
  | 'queued'
  | 'running'
  | 'succeeded'
  | 'failed'
  | 'cancelled'
  | 'interrupted'
  | 'rolled_back';

export interface WxrRunOptions {
  conflict_mode: ImportConflictMode;
  sideload_media: boolean;
  sideload_external_images: boolean;
  generate_redirects: boolean;
  force_draft: boolean;
  strip_shortcodes: boolean;
  preserve_publish_dates: boolean;
}

export const DEFAULT_WXR_RUN_OPTIONS: WxrRunOptions = {
  conflict_mode: 'upsert',
  sideload_media: true,
  sideload_external_images: false,
  generate_redirects: true,
  force_draft: false,
  strip_shortcodes: true,
  preserve_publish_dates: true,
};

export const MAX_WXR_UPLOAD_BYTES = 64 * 1024 * 1024;

export interface ImportWarningItem {
  code: string;
  severity: 'info' | 'warning';
  external_id: string | null;
  message: string;
}

export interface WxrPreflightCounts {
  posts: number;
  pages: number;
  categories: number;
  tags: number;
  attachments: number;
  seo_entries: number;
  existing_mapped_entries: number;
  unmapped_slug_collisions: number;
  trashed_slug_collisions: number;
}

export interface WxrPreflightSampleItem {
  external_id: string;
  post_type: string;
  title: string;
  slug: string;
  status: string;
  action: string;
}

export interface WxrPreflightReport {
  site_title: string;
  base_site_url: string | null;
  resolved_source_scope: string;
  target_locale: string;
  counts: WxrPreflightCounts;
  ignored_post_types: Record<string, number>;
  sample_items: WxrPreflightSampleItem[];
  warnings: ImportWarningItem[];
  total_warnings: number;
}

export interface ImportProgressSnapshot {
  phase: ImportPhase;
  terms_done: number;
  terms_total: number;
  entries_done: number;
  entries_total: number;
  media_downloaded: number;
  media_reused: number;
  redirects_created: number;
  warnings_count: number;
}

export interface ImportExecutionSummary {
  terms_created: number;
  terms_reused: number;
  entries_created: number;
  entries_updated: number;
  entries_skipped: number;
  media_downloaded: number;
  media_reused: number;
  media_failed: number;
  redirects_created: number;
  warnings_count: number;
}

export interface ImportRollbackSummary {
  redirects_deleted: number;
  entries_deleted: number;
  entries_skipped_protected: number;
  terms_deleted: number;
  terms_skipped_referenced: number;
  media_retained_count: number;
  warnings_count: number;
}

export interface RollbackCreatedCounts {
  redirects: number;
  entries: number;
  terms: number;
  media: number;
}

export interface DataImportLocaleDto {
  code: string;
  label: string;
  bcp47_tag: string;
  is_default: boolean;
}

export interface DataImportJobListItemDto {
  id: string;
  source_kind: ImportSourceKind;
  source_scope: string;
  target_locale: string;
  version: number;
  state: ImportJobState;
  original_filename: string;
  file_bytes: number;
  progress: ImportProgressSnapshot;
  summary: ImportExecutionSummary | null;
  rollback_summary: ImportRollbackSummary | null;
  warnings_total: number;
  can_rollback: boolean;
  rollback_created_counts: RollbackCreatedCounts;
  error_code: string | null;
  error_message: string | null;
  error_message_display: string | null;
  created_at: string;
  started_at: string | null;
  finished_at: string | null;
  rolled_back_at: string | null;
}

export interface DataImportJobDetailDto {
  id: string;
  source_kind: ImportSourceKind;
  source_scope: string;
  target_locale: string;
  version: number;
  state: ImportJobState;
  original_filename: string;
  file_bytes: number;
  options: WxrRunOptions;
  preflight: WxrPreflightReport | null;
  progress: ImportProgressSnapshot;
  summary: ImportExecutionSummary | null;
  rollback_summary: ImportRollbackSummary | null;
  warnings: ImportWarningItem[];
  warnings_total: number;
  can_rollback: boolean;
  rollback_created_counts: RollbackCreatedCounts;
  error_code: string | null;
  error_message: string | null;
  error_message_display: string | null;
  created_at: string;
  started_at: string | null;
  finished_at: string | null;
  rolled_back_at: string | null;
}

export interface DataImportListResponseDto {
  active_job: DataImportJobListItemDto | null;
  recent_jobs: DataImportJobListItemDto[];
  default_locale: string;
  enabled_locales: DataImportLocaleDto[];
}

export interface PreflightWxrOptions {
  targetLocale: string;
  sourceScope?: string;
}

export function isActiveImportState(state: ImportJobState): boolean {
  return state === 'queued' || state === 'running';
}

export function computeImportProgressPercent(progress: ImportProgressSnapshot): number {
  const total = Math.max(0, progress.terms_total) + Math.max(0, progress.entries_total);
  const done = Math.max(0, progress.terms_done) + Math.max(0, progress.entries_done);
  if (total === 0) {
    return progress.phase === 'done' || progress.phase === 'finalizing' ? 100 : 0;
  }
  const pct = Math.round((Math.min(done, total) / total) * 100);
  return Math.max(0, Math.min(100, pct));
}

export function importStateBadgeTone(state: ImportJobState): AdminBadgeTone {
  switch (state) {
    case 'succeeded':
      return 'success';
    case 'queued':
    case 'running':
    case 'interrupted':
      return 'warning';
    case 'failed':
      return 'danger';
    case 'staged':
    case 'cancelled':
    case 'rolled_back':
    default:
      return 'neutral';
  }
}

export function listDataImports(signal?: AbortSignal): Promise<DataImportListResponseDto> {
  return requestJson<DataImportListResponseDto>('/api/admin/operations/imports', {
    method: 'GET',
    signal,
    defaultErrorMessage: __("Could not load data imports."),
  });
}

export function getDataImportJob(id: string, signal?: AbortSignal): Promise<DataImportJobDetailDto> {
  return requestJson<DataImportJobDetailDto>(`/api/admin/operations/imports/${encodeURIComponent(id)}`, {
    method: 'GET',
    signal,
    defaultErrorMessage: __("Could not load the import job details."),
  });
}

export function preflightWxrImport(
  csrfToken: string,
  file: File,
  opts: PreflightWxrOptions,
): Promise<DataImportJobDetailDto> {
  const query = new URLSearchParams();
  query.set('target_locale', opts.targetLocale);
  if (opts.sourceScope && opts.sourceScope.trim()) {
    query.set('source_scope', opts.sourceScope.trim());
  }
  const contentType = file.type === 'text/xml' || file.type === 'application/xml'
    ? file.type
    : 'application/xml';
  return requestJson<DataImportJobDetailDto>(`/api/admin/operations/imports/wxr/preflight?${query.toString()}`, {
    method: 'POST',
    csrfToken,
    contentType,
    uploadFilename: file.name,
    body: file,
    defaultErrorMessage: __("Could not analyze the WXR export file."),
    oversizeErrorMessage: __("The WXR file exceeds the 64 MiB upload limit."),
  });
}

export function startDataImportJob(
  csrfToken: string,
  id: string,
  expectedVersion: number,
  options: WxrRunOptions,
): Promise<DataImportJobDetailDto> {
  return requestJson<DataImportJobDetailDto>(`/api/admin/operations/imports/${encodeURIComponent(id)}/start`, {
    method: 'POST',
    csrfToken,
    contentType: 'application/json',
    body: JSON.stringify({
      expected_version: expectedVersion,
      options,
    }),
    defaultErrorMessage: __("Could not start the data import job."),
  });
}

export function cancelDataImportJob(
  csrfToken: string,
  id: string,
  expectedVersion?: number,
): Promise<DataImportJobDetailDto> {
  return requestJson<DataImportJobDetailDto>(`/api/admin/operations/imports/${encodeURIComponent(id)}/cancel`, {
    method: 'POST',
    csrfToken,
    contentType: 'application/json',
    body: JSON.stringify(expectedVersion != null ? { expected_version: expectedVersion } : {}),
    defaultErrorMessage: __("Could not cancel the data import job."),
  });
}

export function rollbackDataImportJob(
  csrfToken: string,
  id: string,
  expectedVersion: number,
): Promise<DataImportJobDetailDto> {
  return requestJson<DataImportJobDetailDto>(`/api/admin/operations/imports/${encodeURIComponent(id)}/rollback`, {
    method: 'POST',
    csrfToken,
    contentType: 'application/json',
    body: JSON.stringify({
      expected_version: expectedVersion,
      confirm: true,
    }),
    defaultErrorMessage: __("Could not roll back the data import job."),
  });
}
