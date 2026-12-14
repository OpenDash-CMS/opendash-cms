/** Draft identity regressions: running the real pure draft helpers. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { build } from 'esbuild';
import { fileURLToPath } from 'node:url';
const { outputFiles: [{ text }] } = await build({
  entryPoints: [fileURLToPath(new URL('../src/studio/studioTemplateDraft.ts', import.meta.url))], bundle: true, write: false,
  platform: 'node', format: 'esm', target: 'es2022',
});
const { templateDraftIdentity, templateDocumentDirty, templateEntryContentValid } = await import(`data:text/javascript;base64,${Buffer.from(text).toString('base64')}`);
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

test('Entry layouts keep exactly one body slot even when dynamic Entry blocks remain', () => {
  const content = [{ id: 'title', block_id: 'core/entry-title' }];
  const document = { schema_version: 1, blocks: [{ id: 'section', block_id: 'core/section', children: [
    { id: 'row', block_id: 'core/row', children: [{ id: 'column', block_id: 'core/column', children: content }] },
  ] }] };
  assert.equal(templateEntryContentValid(document, 'required_or_entry_block'), false, 'title alone cannot replace the body');
  assert.equal(templateEntryContentValid(document, 'optional_max_one'), true);
  assert.equal(templateEntryContentValid(document, 'forbidden'), true);
  content.push({ id: 'body', block_id: 'core/entry-content' });
  assert.equal(templateEntryContentValid(document, 'required_or_entry_block'), true);
  assert.equal(templateEntryContentValid(document, 'optional_max_one'), true);
  assert.equal(templateEntryContentValid(document, 'forbidden'), false);
  content.push({ id: 'duplicate-body', block_id: 'core/entry-content' });
  assert.equal(templateEntryContentValid(document, 'required_or_entry_block'), false);
  assert.equal(templateEntryContentValid(document, 'optional_max_one'), false);
});

test('Accordion mapping validates literal keys and preserves manual items', async () => {
  const { readFileSync } = await import('node:fs');
  const schema = JSON.parse(readFileSync(new URL('../../crates/opendash-server/src/builtin_blocks/accordion/block.json', import.meta.url)));
  const { outputFiles: [out] } = await build({
    entryPoints: [fileURLToPath(new URL('../src/builder/document.ts', import.meta.url))],
    bundle: true, write: false, platform: 'node', format: 'esm', target: 'es2022',
  });
  const { instantiateBlockNode, pluginValuesReadyForFreshNode, setNodeProps, isContainerBlock } =
    await import('data:text/javascript;base64,' + Buffer.from(out.text).toString('base64'));
  const doc = { schema_version: 1, blocks: [] };
  const props = { source: 'term_repeater', taxonomy_key: 'category', field_key: 'faq', title_key: 'question', body_key: 'answer' };
  const dynamic = instantiateBlockNode(schema, doc, [], { propsOverride: props });
  assert.deepEqual(dynamic.children, []);
  assert.equal(pluginValuesReadyForFreshNode(dynamic.props, schema), true);
  assert.equal(pluginValuesReadyForFreshNode({ ...props, title_key: 'rows[0].title' }, schema), false);
  const manual = instantiateBlockNode(schema, doc);
  assert.equal(manual.children.length, 2);
  doc.blocks.push(manual);
  const catalog = [{ schema, block_id: schema.id, status: 'active', declaration_state: 'declared' }];
  const changed = setNodeProps(doc, manual.id, props, catalog);
  assert.equal(isContainerBlock(changed.blocks[0], catalog), false);
  const restored = setNodeProps(changed, manual.id, {source: 'manual'}, catalog);
  assert.deepEqual(restored.blocks[0].children, manual.children);
});
