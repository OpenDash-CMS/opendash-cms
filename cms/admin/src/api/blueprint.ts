import { __ } from '../i18n/index.tsx';
import { ApiClientError, requestJson } from './client.ts';

export type BlueprintApplyMode = 'upsert' | 'create_only';

export interface BlueprintFieldError {
  path: string;
  message: string;
}

export interface BlueprintApplyCounts {
  content_types: number;
  field_groups: number;
  taxonomies: number;
  terms: number;
  entries: number;
  menus: number;
  media?: number;
  contact_forms?: number;
}

export interface BlueprintApplyReport {
  ok: boolean;
  dry_run: boolean;
  mode: BlueprintApplyMode;
  counts: BlueprintApplyCounts;
  warnings: string[];
  media_ids?: Record<string, string>;
  form_ids?: Record<string, number>;
}

export interface BlueprintApplyRequestOptions {
  dryRun: boolean;
  mode: BlueprintApplyMode;
  csrfToken: string | null;
  oversizeErrorMessage?: string;
  defaultErrorMessage?: string;
  signal?: AbortSignal;
}

function buildQuery(dryRun: boolean, mode: BlueprintApplyMode): string {
  const dry = dryRun ? 'true' : 'false';
  return `dry_run=${dry}&mode=${encodeURIComponent(mode)}`;
}

export async function applyBlueprintJson(
  file: File,
  options: BlueprintApplyRequestOptions,
): Promise<BlueprintApplyReport> {
  return requestJson<BlueprintApplyReport>(
    `/api/admin/blueprint/apply?${buildQuery(options.dryRun, options.mode)}`,
    {
      method: 'POST',
      body: file,
      contentType: 'application/json',
      csrfToken: options.csrfToken,
      oversizeErrorMessage:
        options.oversizeErrorMessage ?? __('Blueprint JSON exceeds the 16 MiB limit.'),
      defaultErrorMessage:
        options.defaultErrorMessage ?? __('Could not apply blueprint JSON.'),
      signal: options.signal,
    },
  );
}

export async function applyBlueprintZip(
  file: File,
  options: BlueprintApplyRequestOptions,
): Promise<BlueprintApplyReport> {
  return requestJson<BlueprintApplyReport>(
    `/api/admin/blueprint/apply-zip?${buildQuery(options.dryRun, options.mode)}`,
    {
      method: 'POST',
      body: file,
      contentType: 'application/zip',
      csrfToken: options.csrfToken,
      oversizeErrorMessage:
        options.oversizeErrorMessage ?? __('Blueprint ZIP exceeds the 32 MiB limit.'),
      defaultErrorMessage:
        options.defaultErrorMessage ?? __('Could not apply blueprint ZIP.'),
      signal: options.signal,
    },
  );
}

export function isBlueprintZipFile(file: File): boolean {
  return file.name.toLowerCase().endsWith('.zip');
}

export async function applyBlueprintFile(
  file: File,
  options: BlueprintApplyRequestOptions,
): Promise<BlueprintApplyReport> {
  if (isBlueprintZipFile(file)) {
    return applyBlueprintZip(file, options);
  }
  return applyBlueprintJson(file, options);
}

export function extractBlueprintFieldErrors(error: unknown): BlueprintFieldError[] {
  if (!(error instanceof ApiClientError) || !error.details || typeof error.details !== 'object') {
    return [];
  }
  const raw = (error.details as Record<string, unknown>).field_errors;
  if (!Array.isArray(raw)) {
    return [];
  }
  const parsed: BlueprintFieldError[] = [];
  for (const item of raw.slice(0, 100)) {
    if (!item || typeof item !== 'object') continue;
    const record = item as Record<string, unknown>;
    const path = typeof record.path === 'string' ? record.path : '';
    const message = typeof record.message === 'string' ? record.message : '';
    if (path || message) {
      parsed.push({ path, message });
    }
  }
  return parsed;
}
