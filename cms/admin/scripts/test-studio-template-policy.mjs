import assert from 'node:assert/strict';
import test from 'node:test';
import { build } from 'esbuild';
import { fileURLToPath } from 'node:url';
const { outputFiles: [{ text }] } = await build({ entryPoints: [fileURLToPath(new URL('../src/studio/studioTemplatePolicy.ts', import.meta.url))], bundle: true, write: false, platform: 'node', format: 'esm' });
const { validateStudioTemplate } = await import('data:text/javascript;base64,' + Buffer.from(text).toString('base64'));
const policy = { version: 1, data_context: 'entry', entry_content_rule: 'required_or_entry_block', allowed_root_tags: ['section'], max_depth: 8, max_nodes: 512, max_bytes: 262144 };
const document = (...blocks) => ({ schema_version: 1, blocks });
const slot = { id: 'body-slot', block_id: 'core/entry-content' };
test('main requires exactly one content slot; parts forbid it', () => {
  assert.equal(validateStudioTemplate(document(slot), policy).length, 0);
  assert.equal(validateStudioTemplate(document(), policy)[0].code, 'template_content_slot_invalid');
  assert.equal(validateStudioTemplate(document(slot), { ...policy, entry_content_rule: 'forbidden' })[0].code, 'template_content_slot_invalid');
});
test('body aliases and misplaced landmarks cannot bypass slot policy', () => {
  const issues = validateStudioTemplate(document(slot, { id: 'field', block_id: 'core/entry-field', props: { field_key: 'body' } }, { id: 'section', block_id: 'core/section', props: { tag: 'header' } }), policy);
  assert.deepEqual(issues.map(i => i.code), ['template_body_field_forbidden', 'template_landmark_invalid']);
  assert.deepEqual(issues.map(i => i.node_id), ['field', 'section']);
});
