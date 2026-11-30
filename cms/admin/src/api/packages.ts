import { requestJson } from './client.ts';
import { __ } from '../i18n/index.tsx';
export interface CurrentPackage {
  package_id: string; id_key: string; kind: 'theme' | 'plugin';
  folder_slug: string | null; version: string; source_origin: string;
  availability: 'ready' | 'missing' | 'invalid'; error_code: string | null;
  install_generation: number; content_digest: string | null; registered: boolean;
  name: string; description: string | null; screenshot_url: string | null;
}
export function packageKey(id: string): string {
  return Array.from(new TextEncoder().encode(id), b => b.toString(16).padStart(2, '0')).join('');
}
export async function updatePackage(kind: 'theme' | 'plugin', id: string, generation: number, file: File, csrfToken: string): Promise<CurrentPackage> {
  const url = kind === 'theme' ? `/api/admin/themes/package/${packageKey(id)}` : `/api/admin/plugins/${encodeURIComponent(id)}/package`;
  return requestJson(url, { method: 'PUT', body: file, contentType: 'application/zip', csrfToken,
    ifMatch: `"pkg-${generation}"`, defaultErrorMessage: __('Could not install the theme ZIP.') });
}
