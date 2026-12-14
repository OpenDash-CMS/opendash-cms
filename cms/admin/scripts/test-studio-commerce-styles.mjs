import { readFileSync } from 'node:fs';
import assert from 'node:assert/strict';
import test from 'node:test';
import { build } from 'esbuild';
import { fileURLToPath } from 'node:url';

async function load(path) {
  const result = await build({ entryPoints: [fileURLToPath(new URL(path, import.meta.url))],
    bundle: true, write: false, platform: 'node', format: 'esm' });
  return import('data:text/javascript;base64,' + Buffer.from(result.outputFiles[0].text).toString('base64'));
}
test('Themes tab delegates visual options to Customize Studio cleanly', () => {
  const read = path => readFileSync(new URL('../src/' + path, import.meta.url), 'utf8');
  const panel = read('features/themes/ThemeOptionsAndFunctionsTab.tsx');
  const guards = read('shell/useAdminDirtyNavigation.ts');
  assert.match(panel, /themes-options-open-studio/);
  assert.match(panel, /<ThemeFunctionsSection/);
  assert.doesNotMatch(panel + guards, /store.?styles|commerceStyleTokens|theme\.json|ThemeOptionsForm/i);
});

test('lowContrast checks WCAG 4.5:1 threshold', async () => {
  const { lowContrast } = await load('../src/studio/studioDesignTokenControls.tsx');
  assert.equal(lowContrast('#000000', '#FFFFFF'), false);
  assert.equal(lowContrast('#DDDDDD', '#FFFFFF'), true);
});

test('option drafts stay separate across owners and stale sessions', async () => {
  const source = '{}';
  const {EditorDraftStore} = await load('../src/features/editor/EditorDraftStore.ts');
  const store = new EditorDraftStore();
  const draft = {original: source, etag:'"v1"', draft:'{"tagline":"intro"}'};
  const epoch = store.getSessionEpoch();
  store.retainThemeDraft('owner1:one:options',draft,epoch);
  assert.equal(store.restoreThemeDraft('owner1:one:options',epoch).draft,draft.draft);
  assert.equal(store.restoreThemeDraft('owner2:one:options',epoch),undefined);
  store.quarantineAll();
  assert.equal(store.restoreThemeDraft('owner1:one:options',epoch),undefined);
  store.retainThemeDraft('owner1:one:options',{...draft,draft:'stale'},epoch);
  const next = store.getSessionEpoch();
  assert.equal(store.restoreThemeDraft('owner1:one:options',next).draft,draft.draft);
  store.clear();
  assert.equal(store.restoreThemeDraft('owner1:one:options',store.getSessionEpoch()),undefined);
});
