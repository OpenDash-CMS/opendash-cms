import assert from 'node:assert/strict';
import test from 'node:test';
import { build } from 'esbuild';
import { fileURLToPath } from 'node:url';

const { outputFiles: [{ text }] } = await build({
  entryPoints: [fileURLToPath(new URL('../src/features/media/library/bulkSelection.ts', import.meta.url))],
  bundle: true, write: false, platform: 'node', format: 'esm',
});
const { captureMediaSelection, reconcileMediaSelection, mediaDeleteFailures } = await import(`data:text/javascript;base64,${Buffer.from(text).toString('base64')}`);
const rows = Array.from({ length: 36 }, (_, i) => ({ id: String(i), filename: `image-${i}.png`, version: 3, generation: 2 }));

test('selection snapshot excludes other pages and keeps the captured concurrency versions', () => {
  const selected = captureMediaSelection(rows, ['0', '0', '35', '36']);
  assert.deepEqual(selected.map(item => item.id), ['0', '35']);
  rows[0].version = 4;
  assert.equal(selected[0].version, 3);
  assert.equal(selected[0].generation, 2);
});

test('same-query refresh removes vanished IDs without losing retained selections', () => {
  assert.deepEqual(reconcileMediaSelection(['1', '1', '2', '37'], [rows[2], rows[1]]), ['1', '2']);
  assert.equal(captureMediaSelection(rows, rows.map(item => item.id)).length, 36);
});

test('mixed result distinguishes references, concurrency and uncertain completion', () => {
  const failures = mediaDeleteFailures(rows.slice(0, 4), {
    deleted: ['0'], pinned: [{ id: '1' }], conflicts: ['2'], errors: ['3'],
  });
  assert.deepEqual(failures.map(item => item.reason), ['in-use', 'changed', 'failed']);
  // A tombstoned error can disappear from the active grid; its diagnostic must survive.
  const refreshed = [rows[1], rows[2]];
  assert.deepEqual(reconcileMediaSelection(failures.map(item => item.id), refreshed), ['1', '2']);
  assert.equal(failures[2].filename, 'image-3.png');
});

test('unreported selected items are uncertain, never silently counted as deleted', () => {
  assert.equal(mediaDeleteFailures([rows[4]], { deleted: [], pinned: [], conflicts: [], errors: [] })[0].reason, 'failed');
});
