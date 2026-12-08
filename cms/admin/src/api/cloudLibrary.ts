import { requestBlob, requestJson } from './client.ts';
import { __ } from '../i18n/index.tsx';
import type { BuilderContextTarget, BuilderDocument } from '../builder/document.ts';

export type CloudTemplateKind = 'section' | 'page';

export interface CloudCatalogCategory {
  key: string;
  label: string;
  description?: string | null;
}

export interface CloudCatalogCollection {
  key: string;
  label: string;
  description?: string | null;
}

export interface CloudItemCompatibility {
  compatible: boolean;
  missing_blocks: string[];
  requires_newer_cms: boolean;
}

export interface CloudCatalogItem {
  slug: string;
  title: string;
  kind: CloudTemplateKind;
  category: string;
  collection?: string | null;
  tags: string[];
  description?: string | null;
  preview_url?: string | null;
  mobile_preview_url?: string | null;
  block_count: number;
  required_blocks: string[];
  min_cms_version?: string | null;
  updated_at?: string | null;
  compatibility: CloudItemCompatibility;
  saved_pattern_id?: number | null;
}

export interface CloudCatalogResponse {
  schema_version: number;
  generated_at: string;
  cached_at_age_secs: number;
  stale: boolean;
  categories: CloudCatalogCategory[];
  collections: CloudCatalogCollection[];
  items: CloudCatalogItem[];
}

export type CloudImportMode = 'prepare_document' | 'save_pattern' | 'create_draft_page';

export interface CloudPrepareDocumentResult {
  mode: 'prepare_document';
  slug: string;
  title: string;
  kind: CloudTemplateKind;
  document: BuilderDocument;
}

export interface CloudSavePatternResult {
  mode: 'save_pattern';
  pattern_id: number;
  slug: string;
  title: string;
  studio_hash: string;
}

export interface CloudCreateDraftPageResult {
  mode: 'create_draft_page';
  entry_id: number;
  slug: string;
  title: string;
  studio_hash: string;
}

export type CloudImportResult =
  | CloudPrepareDocumentResult
  | CloudSavePatternResult
  | CloudCreateDraftPageResult;

export interface ListCloudCatalogParams {
  kind?: 'all' | CloudTemplateKind;
  category?: string;
  collection?: string;
  q?: string;
  refresh?: boolean;
  signal?: AbortSignal;
}

export function listCloudCatalog(params: ListCloudCatalogParams = {}): Promise<CloudCatalogResponse> {
  const qs = new URLSearchParams();
  if (params.kind && params.kind !== 'all') qs.set('kind', params.kind);
  if (params.category && params.category !== 'all') qs.set('category', params.category);
  if (params.collection && params.collection !== 'all') qs.set('collection', params.collection);
  if (params.q?.trim()) qs.set('q', params.q.trim());
  if (params.refresh) qs.set('refresh', 'true');
  const query = qs.toString();
  return requestJson<CloudCatalogResponse>(`/api/admin/cloud-library${query ? `?${query}` : ''}`, {
    signal: params.signal,
    defaultErrorMessage: 'Failed to load Cloud Template Library.',
  });
}

export function importCloudTemplate(
  payload: {
    slug: string;
    mode: CloudImportMode;
    target_context?: BuilderContextTarget | null;
    title?: string;
  },
  csrfToken: string,
  signal?: AbortSignal,
): Promise<CloudImportResult> {
  return requestJson<CloudImportResult>('/api/admin/cloud-library/import', {
    method: 'POST',
    csrfToken,
    contentType: 'application/json',
    signal,
    body: JSON.stringify(payload),
    defaultErrorMessage: 'Failed to import cloud template.',
  });
}

export function exportCloudPackageZip(
  sourceKind: 'pattern' | 'page',
  id: number,
  opts?: {
    slug?: string;
    title?: string;
    category?: string;
    collection?: string;
    description?: string;
  },
  signal?: AbortSignal,
): Promise<Blob> {
  const qs = new URLSearchParams();
  if (opts?.slug?.trim()) qs.set('slug', opts.slug.trim());
  if (opts?.title?.trim()) qs.set('title', opts.title.trim());
  if (opts?.category?.trim()) qs.set('category', opts.category.trim());
  if (opts?.collection?.trim()) qs.set('collection', opts.collection.trim());
  if (opts?.description?.trim()) qs.set('description', opts.description.trim());
  const query = qs.toString();
  return requestBlob(
    `/api/admin/cloud-library/export/${sourceKind}/${id}${query ? `?${query}` : ''}`,
    {
      signal,
      defaultErrorMessage: __('Failed to export Cloud template package.'),
    },
  );
}
