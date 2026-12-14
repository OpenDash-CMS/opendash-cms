import { __ } from '../i18n/index.tsx';
import { requestJson } from './client.ts';

export type ThemeFileKind =
  | 'manifest'
  | 'functions'
  | 'template'
  | 'template_part'
  | 'page_layout'
  | 'loader_template'
  | 'pattern'
  | 'block'
  | 'icon'
  | 'l10n'
  | 'asset'
  | 'docs'
  | 'other';

export interface ThemeEditorFileEntry {
  path: string;
  kind: ThemeFileKind | string;
  size: number;
  editable: boolean;
  binary: boolean;
  mtime: number | null;
  etag: string;
  preview_url: string | null;
}

export interface ThemeEditorListResponse {
  theme_id: string;
  folder_slug: string | null;
  is_active: boolean;
  editable: boolean;
  readonly_reason: string | null;
  files: ThemeEditorFileEntry[];
  commerce_create?: {snapshot:string;locales:string[]}|null;
}

export interface ThemeEditorReadResponse {
  path: string;
  content: string;
  size: number;
  etag: string;
  kind: string;
  editable: boolean;
}

export interface ThemeEditorSaveResponse {
  path: string;
  etag: string;
  size: number;
  created: boolean;
  synced_block: boolean;
  is_active: boolean;
  warnings: string[];
  display_warnings?: string[];
}

export interface ThemeEditorDeleteResponse {
  deleted: boolean;
  path: string;
  is_active: boolean;
}

export interface ThemeEditorReloadResponse {
  reloaded: boolean;
  theme_id: string;
  folder_slug: string;
  version: string;
  is_active: boolean;
  content_digest: string;
  warnings: string[];
  display_warnings?: string[];
}

export function encodeThemeFileSegments(relPath: string): string {
  return relPath
    .split('/')
    .filter(Boolean)
    .map(segment => encodeURIComponent(segment))
    .join('/');
}

export function listThemeFiles(themeId: string): Promise<ThemeEditorListResponse> {
  return requestJson<ThemeEditorListResponse>(
    `/api/admin/themes/${encodeURIComponent(themeId)}/files`,
    {
      defaultErrorMessage: __('Could not load theme files.'),
    },
  );
}

export function readThemeFile(themeId: string, relPath: string): Promise<ThemeEditorReadResponse> {
  return requestJson<ThemeEditorReadResponse>(
    `/api/admin/themes/${encodeURIComponent(themeId)}/files/${encodeThemeFileSegments(relPath)}`,
    {
      defaultErrorMessage: __('Could not read theme file.'),
    },
  );
}

export function saveThemeFile(
  themeId: string,
  relPath: string,
  content: string,
  csrfToken: string,
  precondition: { ifMatch?: string; ifNoneMatch?: '*'; commerceCreate?: string },
): Promise<ThemeEditorSaveResponse> {
  return requestJson<ThemeEditorSaveResponse>(
    `/api/admin/themes/${encodeURIComponent(themeId)}/files/${encodeThemeFileSegments(relPath)}`,
    {
      method: 'PUT',
      contentType: 'application/json',
      body: JSON.stringify({ content }),
      csrfToken,
      ifMatch: precondition.ifMatch,
      ifNoneMatch: precondition.ifNoneMatch,
      commerceCreate: precondition.commerceCreate,
      defaultErrorMessage: __('Could not save theme file.'),
    },
  );
}

export function deleteThemeFile(
  themeId: string,
  relPath: string,
  ifMatch: string,
  csrfToken: string,
): Promise<ThemeEditorDeleteResponse> {
  return requestJson<ThemeEditorDeleteResponse>(
    `/api/admin/themes/${encodeURIComponent(themeId)}/files/${encodeThemeFileSegments(relPath)}`,
    {
      method: 'DELETE',
      csrfToken,
      ifMatch,
      defaultErrorMessage: __('Could not delete theme file.'),
    },
  );
}

export function reloadThemeFromDisk(
  themeId: string,
  csrfToken: string,
): Promise<ThemeEditorReloadResponse> {
  return requestJson<ThemeEditorReloadResponse>(
    `/api/admin/themes/${encodeURIComponent(themeId)}/reload`,
    {
      method: 'POST',
      csrfToken,
      defaultErrorMessage: __('Could not reload theme from disk.'),
    },
  );
}
