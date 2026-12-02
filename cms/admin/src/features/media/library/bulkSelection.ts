import type { MediaAsset, bulkDeleteMedia } from '../../../api/media.ts';

type BulkResult = Awaited<ReturnType<typeof bulkDeleteMedia>>;
export type MediaDeleteFailure = { id: string; filename: string; reason: 'in-use' | 'changed' | 'failed' };

/** Capture only currently loaded rows, including their concurrency versions. */
export function captureMediaSelection(assets: MediaAsset[], checked: readonly string[]): MediaAsset[] {
  const ids = new Set(checked);
  return assets.filter(asset => ids.has(asset.id)).map(asset => ({ ...asset }));
}

export function reconcileMediaSelection(checked: readonly string[], assets: MediaAsset[]): string[] {
  const visible = new Set(assets.map(asset => asset.id));
  return [...new Set(checked)].filter(id => visible.has(id));
}

export function mediaDeleteFailures(items: MediaAsset[], result: BulkResult): MediaDeleteFailure[] {
  const deleted = new Set(result.deleted);
  const pinned = new Set(result.pinned.map(item => item.id));
  const changed = new Set(result.conflicts);
  return items.filter(item => !deleted.has(item.id)).map(item => ({
    id: item.id, filename: item.filename,
    reason: pinned.has(item.id) ? 'in-use' : changed.has(item.id) ? 'changed' : 'failed',
  }));
}
