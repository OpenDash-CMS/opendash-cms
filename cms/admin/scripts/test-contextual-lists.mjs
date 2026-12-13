import test from 'node:test';
import assert from 'node:assert/strict';
import { fileURLToPath } from 'node:url';
import { build } from 'esbuild';
const src = new URL('../src/builder/document/listTransition.ts', import.meta.url);
const { outputFiles: [out] } = await build({ entryPoints: [fileURLToPath(src)], bundle: true, write: false, platform: 'node', format: 'esm' });
const { listTransition } = await import('data:text/javascript;base64,' + Buffer.from(out.text).toString('base64'));
test('context changes clear conflicting filters without mutating saved inputs or other blocks', () => {
  const start = { taxonomy_key: 'category', term_id: 1, term_ids: [1], taxonomy_filter: { show_taxonomy_filter: true } };
  const next = { ...start, term_source: 'current_term', include_descendants: true };
  const scoped = listTransition('core/list', start, next);
  assert.deepEqual(scoped, { taxonomy_key: 'category', term_source: 'current_term', include_descendants: true });
  assert.deepEqual(listTransition('core/list', scoped, { ...scoped, query_mode: 'manual' }), { taxonomy_key: 'category', query_mode: 'manual' });
  assert.equal(listTransition('core/entry-related', start, next), next);
  assert.deepEqual(start.term_ids, [1]);
});
