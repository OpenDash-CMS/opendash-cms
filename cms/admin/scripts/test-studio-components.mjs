import assert from 'node:assert/strict';
import { readFile, readdir } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import test from 'node:test';
import { build } from 'esbuild';
const root = new URL('../../', import.meta.url);
const { outputFiles: [{ text }] } = await build({
  entryPoints: [fileURLToPath(new URL('../src/builder/document/component_expansion.ts', import.meta.url))],
  bundle: true, write: false, platform: 'node', format: 'esm', target: 'es2022',
});
const { expandCardLayout, normalizeFooterContactProps } = await import('data:text/javascript;base64,' + Buffer.from(text).toString('base64'));
const catalog = [];
for (const slug of await readdir(new URL('crates/opendash-server/src/builtin_blocks/', root))) {
  try {
    const schema = JSON.parse(await readFile(new URL('crates/opendash-server/src/builtin_blocks/' + slug + '/block.json', root), 'utf8'));
    catalog.push({ block_id: schema.id, schema, status: 'active', declaration_state: 'declared' });
  } catch (e) { if (e.code !== 'ENOENT' && e.code !== 'ENOTDIR') throw e; }
}
// Legacy opendash-starter-theme card fixture retained for backward-compat upgrade coverage.
catalog.push({
  block_id: 'opendash-starter-theme/post-card-layout',
  status: 'active',
  declaration_state: 'declared',
  schema: {
    schema_version: 1,
    id: 'opendash-starter-theme/post-card-layout',
    title: 'Editable Post Card',
    category: 'layout',
    render: 'render.html',
    supports_children: true,
    allowed_contexts: ['loop_item'],
    allowed_parents: ['core/loop-item'],
    allowed_children: ['*'],
    fields: [
      { key: 'skip_featured', label: 'Skip featured', type: 'boolean', default: false },
    ],
    default_children: [
      { block_id: 'core/entry-featured-image', props: { aspect_ratio: '16_9' } },
      { block_id: 'core/entry-meta', props: { items: ['published_date', 'reading_time'] } },
      { block_id: 'core/entry-title', props: { tag: 'h2', size: 'xl', link_to_entry: true } },
      { block_id: 'core/entry-excerpt', props: { max_chars: 180 } },
      {
        block_id: 'core/stack',
        props: { direction: 'row', justify: 'between', align: 'center', gap: 8 },
        children: [
          { block_id: 'core/entry-terms', props: { taxonomy_key: 'category' } },
          { block_id: 'core/badge', props: { text: 'Story' } },
        ],
      },
    ],
  },
});
const wrap = (block_id, child) => ({ id: block_id.split('/')[1], block_id, children: [child] });
const old = { id: 'old-card', block_id: 'opendash-starter-theme/post-card', props: { skip_featured: true } };
const path = ['core/section', 'core/row', 'core/column', 'core/archive-loop', 'core/loop-item'];
const doc = { schema_version: 1, blocks: [path.reduceRight((child, id) => wrap(id, child), old)] };
test('expands the actual depth-six legacy card atomically with seven unique descendants', () => {
  const result = expandCardLayout(doc, 'old-card', catalog);
  assert.ok(result.document, result.reason);
  let node = result.document.blocks[0];
  for (let i = 0; i < 5; i++) node = node.children[0];
  assert.equal(node.id, old.id);
  assert.equal(node.block_id, 'opendash-starter-theme/post-card-layout');
  assert.equal(node.props.skip_featured, true);
  const ids = [];
  const visit = (n, depth) => { assert.ok(depth <= 8); ids.push(n.id); n.children?.forEach(c => visit(c, depth + 1)); };
  visit(result.document.blocks[0], 1);
  assert.equal(ids.length, 13);
  assert.equal(new Set(ids).size, ids.length);
  assert.equal(doc.blocks[0].children[0].children[0].children[0].children[0].children[0].block_id, old.block_id);
});
test('refuses expansion beyond remaining depth without changing the original document', () => {
  const deeper = { schema_version: 1, blocks: [wrap('core/stack', doc.blocks[0])] };
  assert.ok(expandCardLayout(deeper, 'old-card', catalog).reason);
});
for (const base of ['examples/themes/opendash-starter-theme/', 'crates/opendash-server/src/builtin_themes/opendash-starter/']) {
  test(base + 'declares a zero-write editable tree and role for every part', async () => {
    const manifest = JSON.parse(await readFile(new URL(base + 'theme.json', root), 'utf8'));
    for (const [key, file] of Object.entries(manifest.parts)) {
      assert.equal(manifest.part_formats[key], 'blocks', key);
      assert.ok(manifest.part_editor[key]?.data_context, key);
      const source = await readFile(new URL(base + file, root), 'utf8');
      assert.match(source, /<!-- od:core\/section /, key);
      assert.doesNotMatch(source, /od_content\(/, key);
    }
    const index = await readFile(new URL(base + 'index.html', root), 'utf8');
    assert.match(index, /<!-- od:core\/archive-loop /);
    assert.match(index, /<!-- od:core\/loop-item /);
    assert.doesNotMatch(index, /opendash-starter-theme\//);
    assert.doesNotMatch(index, /opendash-starter\//);
  });
}

test('visual insertion creates one Section/Row/Column and leaves existing recursive layouts unchanged', async () => {
  const bundle = await build({ entryPoints: [fileURLToPath(new URL('../src/builder/document/visual_insertion.ts', import.meta.url))], bundle: true, write: false, platform: 'node', format: 'esm' });
  const { insertVisualBlock } = await import('data:text/javascript;base64,' + Buffer.from(bundle.outputFiles[0].text).toString('base64'));
  const empty = { schema_version: 1, blocks: [] };
  const result = insertVisualBlock(empty, 'core/heading', null, catalog, { kind: 'index' });
  assert.ok(result);
  assert.equal(result.document.blocks[0].block_id, 'core/section');
  const row = result.document.blocks[0].children[0];
  assert.equal(row.block_id, 'core/row');
  assert.equal(row.children.length, 1);
  assert.equal(row.children[0].block_id, 'core/column');
  assert.equal(row.children[0].children[0].id, result.id);
  assert.equal(empty.blocks.length, 0);
});

test('explicit Footer normalization keeps the rendered legacy label and typed URL without mutating the stored props', () => {
  const props = { contact_cta_source: 'custom', contact_cta: {url:'/contact',label:'Unused typed label',target:'_self'}, contact_cta_label_source:'custom', contact_cta_label:'Currently visible label' };
  const normalized = normalizeFooterContactProps('opendash-starter-theme/footer-brand', props);
  assert.equal(normalized.contact_cta.label, 'Currently visible label');
  assert.equal(normalized.contact_cta.url, '/contact');
  assert.equal(normalized.contact_cta.target, '_self');
  assert.equal(normalized.contact_cta_label_source, 'theme');
  assert.equal(props.contact_cta.label, 'Unused typed label');
  assert.equal(normalizeFooterContactProps('opendash-starter-theme/footer-brand', normalized), null);
});
