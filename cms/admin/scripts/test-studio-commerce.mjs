import assert from 'node:assert/strict';
import test from 'node:test';
import { readFile } from 'node:fs/promises';
import { build } from 'esbuild';
import { fileURLToPath } from 'node:url';

async function load(path) {
  const result = await build({ entryPoints: [fileURLToPath(new URL(path, import.meta.url))],
    bundle: true, write: false, platform: 'node', format: 'esm' });
  return import('data:text/javascript;base64,' + Buffer.from(result.outputFiles[0].text).toString('base64'));
}
const { EditorDraftStore } = await load('../src/features/editor/EditorDraftStore.ts');
const source = path => readFile(new URL('../src/' + path, import.meta.url), 'utf8');

test('no entry point, creation preset or client precondition for legacy layouts', async () => {
  for (const file of ['studio/StudioWorkspace.tsx', 'studio/StudioCustomizerNav.tsx',
    'features/theme-editor/ThemeFileTree.tsx', 'features/theme-editor/presets.ts',
    'api/client.ts', 'api/themeEditor.ts']) {
    assert.doesNotMatch(await source(file), /commerce_create|Commerce-Create|commerceCreate|CommerceLayout|commerce-layouts|commerceDocument|value="commerce"/);
  }
});

test('options and styles recover independently and logout clears both', () => {
  const store = new EditorDraftStore();
  const epoch = store.getSessionEpoch();
  const key = (path, owner = 'alice') => JSON.stringify([owner, 'theme', path]);
  for (const path of ['options', 'theme.json']) {
    store.retainThemeDraft(key(path), { original:'{}', etag:'1', draft:path }, epoch);
  }
  store.quarantineAll();
  assert.equal(store.restoreThemeDraft(key('options'), epoch), undefined);
  const next = store.getSessionEpoch();
  assert.equal(store.restoreThemeDraft(key('options', 'bob'), next), undefined);
  assert.equal(store.restoreThemeDraft(key('options'), next).draft, 'options');
  store.clearThemeDraft(key('theme.json'));
  assert.equal(store.restoreThemeDraft(key('options'), next).draft, 'options');
  store.clear();
  assert.equal(store.restoreThemeDraft(key('options'), store.getSessionEpoch()), undefined);
});
