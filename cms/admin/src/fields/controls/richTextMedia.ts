import { getMedia, type MediaAsset } from '../../api/media.ts';
import { requestJson } from '../../api/client.ts';
const resolved = new Map<string, string>();
function localPath(source: string): string | null {
  try { const url = new URL(source, window.location.origin); return url.origin === window.location.origin ? url.pathname : null; } catch { return null; }
}
function matches(asset: MediaAsset, path: string): boolean {
  return [asset.original_relative_path, asset.thumbnail_relative_path].some(relative => relative && `/uploads/${relative}` === path);
}
export function canonicalRichImage(source: string, statedId: string | null): string | null {
  const path = localPath(source);
  const legacy = path?.match(/^\/(?:api\/admin\/)?media\/([a-f0-9]{64})(?:\/(?:file|thumbnail))?$/)?.[1];
  const id = legacy ?? (path ? resolved.get(path) : undefined);
  if (path?.startsWith('/uploads/') && !id) throw new Error('An image could not be resolved. Original content is retained.');
  return id && (!statedId || statedId === id) ? id : null;
}
/** Verify calendar URLs against authenticated media metadata before canonicalizing. */
export async function resolveRichTextMedia(raw: string): Promise<void> {
  const parsed = new DOMParser().parseFromString(raw, 'text/html');
  for (const image of Array.from(parsed.body.querySelectorAll('img'))) {
    const path = localPath(image.getAttribute('src') ?? '');
    if (!path?.startsWith('/uploads/') || resolved.has(path)) continue;
    const stated = image.getAttribute('data-od-media-id');
    if (stated && /^[a-f0-9]{64}$/.test(stated)) {
      const asset = await getMedia(stated);
      if (asset.kind === 'image' && matches(asset, path)) { resolved.set(path, asset.id); continue; }
      throw new Error('Image URL and media identity do not match. Original content is retained.');
    }
    const filename = path.slice(path.lastIndexOf('/') + 1);
    let found = false;
    for (let offset = 0; offset < 500; offset += 100) {
      const params = new URLSearchParams({ q: filename, kind: 'image', limit: '100', offset: String(offset) });
      const assets = await requestJson<MediaAsset[]>(`/api/admin/media?${params}`, { defaultErrorMessage: 'Could not resolve the image.' });
      const asset = assets.find(item => matches(item, path));
      if (asset) { resolved.set(path, asset.id); found = true; break; }
      if (assets.length < 100) break;
    }
    if (!found) throw new Error('An image could not be resolved. Original content is retained.');
  }
}
