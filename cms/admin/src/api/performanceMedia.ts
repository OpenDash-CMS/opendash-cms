import { requestJson } from './client.ts';
import { __ } from '../i18n/index.tsx';

export type MediaInfo = {
  filename: string;
  mime: string;
  bytes: number;
  width: number;
  height: number;
  thumb?: string;
  variant?: { bytes: number; width: number; height: number; format: string } | null;
};
type Source = { path: string; occurrence: number; role: string; media_path: string; revision: string };
type Destination = { target: string; block_id: string; revision: string };
let pending: { source: Source; destination: Destination; expires: number } | undefined;
function post<T>(endpoint: string, body: unknown, csrfToken: string, signal?: AbortSignal) {
  return requestJson<T>('/api/admin/settings/performance/' + endpoint, {
    method: 'POST',
    csrfToken,
    contentType: 'application/json',
    body: JSON.stringify(body),
    signal,
    defaultErrorMessage: __('Media details unavailable.'),
  });
}
export function metadata(paths: string[], csrf: string, signal: AbortSignal) {
  return post<Record<string, MediaInfo>>('media-info', { paths }, csrf, signal);
}
export async function openImage(source: Source, csrf: string) {
  const destination = await post<Destination>('studio-target', source, csrf);
  if (
    !/^#\/studio\/entry\/(page|post)\/[1-9]\d*$/.test(destination.target) ||
    destination.revision !== source.revision
  )
    return false;
  pending = { source, destination, expires: Date.now() + 30000 };
  location.hash = destination.target;
  return true;
}
export async function imageSelection(target: string, version: number, csrf: string | null, dirty: boolean) {
  const handoff = pending;
  if (!handoff || handoff.destination.target !== target) return undefined;
  pending = undefined;
  if (dirty || !csrf || handoff.expires < Date.now() || String(version) !== handoff.source.revision)
    return null;
  try {
    const result = await post<Destination>('studio-target', handoff.source, csrf);
    return result.target === target &&
      result.revision === String(version) &&
      result.block_id === handoff.destination.block_id
      ? result.block_id
      : null;
  } catch {
    return null;
  }
}
