import assert from 'node:assert/strict';
import test from 'node:test';
import { build } from 'esbuild';
const { outputFiles: [{ text }] } = await build({ entryPoints: [new URL('./contentStructureKeys.ts', import.meta.url).pathname], bundle: true, write: false, platform: 'node', format: 'esm' });
const { contentStructureKey } = await import(`data:text/javascript;base64,${Buffer.from(text).toString('base64')}`);
test('Vietnamese display names produce valid identifiers including crossed d', () => {
  assert.equal(contentStructureKey('Đội ngũ Dự án'), 'doi_ngu_du_an');
  assert.equal(contentStructureKey('123 dự án'), 'content_123_du_an');
  assert.equal(contentStructureKey(''), '');
  assert.equal(contentStructureKey('!!!'), '');
  assert.equal(contentStructureKey('A'.repeat(100)).length, 64);
});
