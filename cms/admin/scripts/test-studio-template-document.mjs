/** Draft identity regressions: running the real pure draft helpers. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { build } from 'esbuild';
import { fileURLToPath } from 'node:url';
const { outputFiles: [{ text }] } = await build({
  entryPoints: [fileURLToPath(new URL('../src/studio/studioTemplateDraft.ts', import.meta.url))], bundle: true, write: false,
  platform: 'node', format: 'esm', target: 'es2022',
});
const { templateDraftIdentity, templateDocumentDirty } = await import(`data:text/javascript;base64,${Buffer.from(text).toString('base64')}`);
const owner = { site: 'site-a', user: 7, role: 'admin', reset: 0 };
test('A/B/A identities retain each exact theme and region namespace', () => {
  const a = templateDraftIdentity(owner, 'theme-a', 'single', 'main', 'en');
  const b = templateDraftIdentity(owner, 'theme-b', 'single', 'main', 'en');
  const drafts = new Map([[a, 'A unsaved'], [b, 'B unsaved']]);
  assert.equal(drafts.get(templateDraftIdentity(owner, 'theme-a', 'single', 'main', 'en')), 'A unsaved');
  assert.notEqual(a, b);
  assert.notEqual(a, templateDraftIdentity(owner, 'theme-a', 'single', null, 'en'));
  assert.notEqual(a, templateDraftIdentity(owner, 'theme-a', 'single', 'main', 'vi'));
  assert.notEqual(a, templateDraftIdentity({ ...owner, user: 8 }, 'theme-a', 'single', 'main', 'en'));
  assert.notEqual(a, templateDraftIdentity({ ...owner, reset: 1 }, 'theme-a', 'single', 'main', 'en'));
  assert.equal(templateDraftIdentity(owner, '', 'single', 'main', 'en'), null);
});
test('opening an unsaved theme default is clean; an explicit HTML replacement is dirty', () => {
  const document = { schema_version: 1, blocks: [] };
  assert.equal(templateDocumentDirty(document, structuredClone(document), false), false);
  assert.equal(templateDocumentDirty(document, document, true), true);
  assert.equal(templateDocumentDirty({ ...document, blocks: [{ id: 'changed' }] }, document, false), true);
});
