/** Provider defaults must stay distinct from saved site overrides. */
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import test from 'node:test';
import { transform } from 'esbuild';

const path = process.env.PERMALINK_MODEL_PATH ?? new URL('../src/features/settings/permalinkDraftPreviewModel.ts', import.meta.url);
const { code } = await transform(await readFile(path, 'utf8'), { loader: 'ts', format: 'esm' });
const { previewContentTypeBase: preview } = await import(`data:text/javascript;base64,${Buffer.from(code).toString('base64')}`);

test('plugin and theme inheritance use their provider base after removing a saved override', () => {
  assert.equal(preview('books', 'plugin', {}, 'library'), 'library');
  assert.equal(preview('projects', 'theme', {}, 'work/projects'), 'work/projects');
});
test('explicit System wins over a provider default', () => {
  assert.equal(preview('books', 'plugin', { books: null }, 'library'), 'books');
});
test('unsaved Custom wins over a provider default', () => {
  assert.equal(preview('books', 'plugin', { books: 'reading' }, 'library'), 'reading');
});
test('a provider without an active default inherits the system base', () => {
  assert.equal(preview('books', 'plugin', {}, null), 'books');
});
test('older DTOs remain unresolved for providers, while user and core retain system defaults', () => {
  assert.equal(preview('books', 'plugin', {}), null);
  assert.equal(preview('projects', 'user', {}), 'projects');
  assert.equal(preview('projects', 'core', {}), 'projects');
});
