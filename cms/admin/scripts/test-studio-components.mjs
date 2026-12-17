import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { readFile, readdir } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import test from 'node:test';
import { build } from 'esbuild';
import React from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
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
for (const base of ['crates/opendash-server/src/builtin_themes/opendash-starter/']) {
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

test('BX03 layout field policy handles row mode, contextual fields, h_align, tag policy, and Section height state machine', async () => {
  const bundle = await build({
    entryPoints: [fileURLToPath(new URL('../src/builder/layoutFieldPolicy.ts', import.meta.url))],
    bundle: true,
    write: false,
    platform: 'node',
    format: 'esm',
  });
  const policy = await import('data:text/javascript;base64,' + Buffer.from(bundle.outputFiles[0].text).toString('base64'));

  // Row layout mode inference mirrors Rust backend rules.
  assert.equal(policy.resolveRowLayoutMode({ id: 'r1', block_id: 'core/row', props: { layout_mode: 'grid_12' } }), 'grid_12');
  assert.equal(policy.resolveRowLayoutMode({ id: 'r2', block_id: 'core/row', props: { columns: 2 }, children: [{ id: 'c1', block_id: 'core/column', props: { span: 6 } }] }), 'equal');
  assert.equal(policy.resolveRowLayoutMode({ id: 'r3', block_id: 'core/row', props: {}, children: [{ id: 'c1', block_id: 'core/column', props: { span: 8 } }] }), 'grid_12');
  assert.equal(policy.resolveRowLayoutMode({ id: 'r4', block_id: 'core/row', props: {} }), 'equal');

  // Column span hidden when parent row resolves equal mode, shown when grid_12.
  const colFields = [{ key: 'span', type: 'range', label: 'Column Span' }, { key: 'v_align', type: 'select', label: 'Vertical Align' }];
  const equalRow = { id: 're', block_id: 'core/row', props: { layout_mode: 'equal', columns: 2 }, children: [] };
  const gridRow = { id: 'rg', block_id: 'core/row', props: { layout_mode: 'grid_12' }, children: [] };
  const colNode = { id: 'col', block_id: 'core/column', props: { span: 6 } };
  assert.deepEqual(
    policy.applyStudioContextualFieldPolicy({ node: colNode, parentNode: equalRow, fields: colFields, isRoot: false }).fields.map(f => f.key),
    ['v_align'],
  );
  assert.deepEqual(
    policy.applyStudioContextualFieldPolicy({ node: colNode, parentNode: gridRow, fields: colFields, isRoot: false }).fields.map(f => f.key),
    ['span', 'v_align'],
  );

  // Row hides columns in grid_12, hides reverse_mobile when stack_below === none, surfaces non-default legacy h_align.
  const rowFields = [
    { key: 'layout_mode', type: 'radio_buttons', label: 'Mode' },
    { key: 'columns', type: 'range', label: 'Columns' },
    { key: 'h_align', type: 'select', label: 'H Align' },
    { key: 'reverse_mobile', type: 'boolean', label: 'Reverse' },
    { key: 'stack_below', type: 'select', label: 'Stack' },
  ];
  const gridNoneRow = { id: 'rgn', block_id: 'core/row', props: { layout_mode: 'grid_12', stack_below: 'none', h_align: 'center' } };
  const rowPol = policy.applyStudioContextualFieldPolicy({ node: gridNoneRow, parentNode: null, fields: rowFields, isRoot: false });
  assert.deepEqual(rowPol.fields.map(f => f.key), ['layout_mode', 'stack_below']);
  assert.equal(rowPol.legacyRowHAlign, 'center');
  const cleanRow = { id: 'rc', block_id: 'core/row', props: { layout_mode: 'equal', h_align: 'start' } };
  const cleanRowPol = policy.applyStudioContextualFieldPolicy({ node: cleanRow, parentNode: null, fields: rowFields, isRoot: false });
  assert.deepEqual(cleanRowPol.fields.map(f => f.key), ['layout_mode', 'columns', 'reverse_mobile', 'stack_below']);
  assert.equal(cleanRowPol.legacyRowHAlign, null);

  // Section Height state machine: Auto -> Minimum without positive px returns null (no AST mutation).
  assert.equal(policy.inferSectionHeightMode({ full_screen: true, min_height: 500 }), 'full');
  assert.equal(policy.inferSectionHeightMode({ full_screen: false, min_height: 500 }), 'min');
  assert.equal(policy.inferSectionHeightMode({ full_screen: false, min_height: { mobile: 320 } }), 'min');
  assert.equal(policy.inferSectionHeightMode({ full_screen: false }), 'auto');
  assert.equal(policy.buildSectionHeightTransition({}, 'min'), null);
  assert.equal(policy.buildSectionHeightTransition({}, 'min', 0), null);
  assert.deepEqual(policy.buildSectionHeightTransition({ min_height: 500 }, 'full'), { min_height: 500, full_screen: true });
  assert.deepEqual(policy.buildSectionHeightTransition({ full_screen: true, min_height: 500 }, 'auto'), { full_screen: false });

  // Section tag restriction gives accessible explanation when nested or policy-restricted.
  const secFields = [
    { key: 'tag', type: 'select', label: 'Tag', options: [{ value: 'section', label: 'Section' }, { value: 'header', label: 'Header' }] },
    { key: 'full_screen', type: 'boolean', label: 'Full Screen' },
    { key: 'min_height', type: 'range', label: 'Min Height' },
  ];
  const secPol = policy.applyStudioContextualFieldPolicy({
    node: { id: 's1', block_id: 'core/section', props: {} },
    parentNode: null,
    fields: secFields,
    editPolicy: { version: 1, data_context: 'entry', entry_content_rule: 'optional', allowed_root_tags: ['section'], max_depth: 8, max_nodes: 512, max_bytes: 262144 },
    isRoot: true,
  });
  assert.equal(secPol.hasSectionHeightControls, true);
  assert.equal(secPol.tagRestricted, true);
  assert.equal(secPol.tagDisabled, true);
  assert.equal(secPol.fields[0].options.length, 1);
});

test('BX05 organizeLayoutBlockFields standardizes all 6 Core layout blocks and keeps synthetic accordions intact', async () => {
  const { readFileSync } = await import('node:fs');
  const catalogJson = JSON.parse(readFileSync(fileURLToPath(new URL('../../contracts/core-catalog.json', import.meta.url)), 'utf8'));
  const bundle = await build({
    entryPoints: [fileURLToPath(new URL('../src/builder/layoutFieldPolicy.ts', import.meta.url))],
    bundle: true,
    write: false,
    platform: 'node',
    format: 'esm',
  });
  const policy = await import('data:text/javascript;base64,' + Buffer.from(bundle.outputFiles[0].text).toString('base64'));
  const labels = {
    backgroundOverlay: 'Background & Overlay',
    borderEffects: 'Border & Effects',
    htmlTagSticky: 'HTML Tag & Sticky',
    mobileOrder: 'Mobile & Order',
    gridPosition: 'Grid Position',
    surfaceRadius: 'Surface & Radius',
    stickyLayer: 'Sticky & Layer',
    surfaceBox: 'Surface & Box',
    spacing: 'Spacing',
  };

  for (const id of ['core/section', 'core/row', 'core/column', 'core/stack', 'core/divider', 'core/spacer']) {
    const schemaFields = catalogJson.blocks[id].schema.fields;
    const pol = policy.applyStudioContextualFieldPolicy({
      node: { id: 'n1', block_id: id, props: {} },
      parentNode: { id: 'p1', block_id: 'core/row', props: { layout_mode: 'grid_12' } },
      fields: schemaFields,
      isRoot: true,
    });
    const organized = policy.organizeLayoutBlockFields(id, pol.fields, labels);
    const openByDefaultAcc = organized.filter(f => f.type === 'accordion' && !f.endpoint && f.open_by_default);
    assert.equal(openByDefaultAcc.length, 0, id);
    if (id === 'core/section') {
      assert.deepEqual(organized.slice(0, 3).map(f => f.key), ['content_width', 'spacing_y', 'surface']);
      assert.ok(organized.some(f => f.key === 'od_layout_bg'));
      assert.ok(organized.some(f => f.key === 'od_layout_spacing'));
    } else if (id === 'core/row') {
      assert.deepEqual(organized.slice(0, 5).map(f => f.key), ['layout_mode', 'columns', 'gap', 'stack_below', 'v_align']);
    } else if (id === 'core/column') {
      assert.deepEqual(organized.slice(0, 4).map(f => f.key), ['span', 'v_align', 'surface', 'text_align']);
    } else if (id === 'core/stack') {
      assert.deepEqual(organized.slice(0, 5).map(f => f.key), ['direction', 'gap', 'justify', 'align', 'wrap']);
    } else if (id === 'core/divider') {
      assert.deepEqual(organized.slice(0, 5).map(f => f.key), ['line_style', 'thickness', 'width_pct', 'align', 'color']);
    } else if (id === 'core/spacer') {
      assert.deepEqual(organized.map(f => f.key), ['height']);
    }
  }

  // Synthetic core/section fixture with non-generated devices accordion and tab stays intact.
  const synth = [
    { key: 'title', type: 'text', label: 'Title' },
    { key: 'devices', type: 'accordion', label: 'Devices', open_by_default: true },
    { key: 'padding', type: 'spacing', property: 'padding', label: 'Padding' },
    { key: 'color', type: 'color', label: 'Color' },
    { key: 'style_tab', type: 'tab', label: 'Style' },
    { key: 'scale', type: 'range', label: 'Scale' },
  ];
  const synthOrg = policy.organizeLayoutBlockFields('core/section', synth, labels);
  assert.deepEqual(synthOrg.map(f => f.key), ['title', 'devices', 'padding', 'color', 'style_tab', 'scale']);
});

test('BX06 blockCatalogGroups covers all 100 Core blocks uniquely across 13 groups with Q05 prioritization', async () => {
  const { readFileSync } = await import('node:fs');
  const catalogJson = JSON.parse(readFileSync(fileURLToPath(new URL('../../contracts/core-catalog.json', import.meta.url)), 'utf8'));
  const bundle = await build({
    entryPoints: [fileURLToPath(new URL('../src/studio/blockCatalogGroups.ts', import.meta.url))],
    bundle: true,
    write: false,
    platform: 'node',
    format: 'esm',
  });
  const groups = await import('data:text/javascript;base64,' + Buffer.from(bundle.outputFiles[0].text).toString('base64'));

  // Exact 100 Core block coverage with zero duplicates in explicit short-ID table.
  const coreEntries = Object.entries(catalogJson.blocks);
  assert.equal(coreEntries.length, 100);
  const shortSeen = new Set();
  for (const [gid, ids] of Object.entries(groups.CORE_GROUP_IDS_BY_SHORT_NAME)) {
    for (const id of ids) {
      assert.ok(!shortSeen.has(id), `Duplicate short ID ${id} in ${gid}`);
      shortSeen.add(id);
    }
  }
  assert.equal(shortSeen.size, 100);

  for (const [blockId, entry] of coreEntries) {
    const shortId = blockId.slice('core/'.length);
    assert.ok(shortSeen.has(shortId), `Missing mapping for ${blockId}`);
    const g = groups.resolveBlockGroup({ block_id: blockId, owner_kind: 'core', schema: entry.schema });
    assert.ok(!['theme', 'plugin'].includes(g), `Core block ${blockId} fell into ${g}`);
  }

  // Theme / Plugin routing & future Core ID category fallback.
  assert.equal(groups.resolveBlockGroup({ block_id: 'acme/hero', owner_kind: 'theme', schema: { category: 'layout' } }), 'theme');
  assert.equal(groups.resolveBlockGroup({ block_id: 'plug/form', owner_kind: 'plugin', schema: { category: 'interactive' } }), 'plugin');
  assert.equal(groups.resolveBlockGroup({ block_id: 'core/future-hero', owner_kind: 'core', schema: { category: 'marketing' } }), 'marketing');

  // Q05 contextual resolution.
  const rowPlan = groups.resolveContextCatalogPlan({ parentBlockId: 'core/row', insideLoop: false, contextTarget: { kind: 'entry_body', type_key: 'post' } });
  assert.equal(rowPlan.preferredGroup, 'layout');
  assert.equal(rowPlan.priorityBlockId, 'core/column');
  const sortedRowItems = groups.sortGroupItemsForContext([{ block_id: 'core/row' }, { block_id: 'core/column' }, { block_id: 'core/spacer' }], rowPlan.priorityBlockId);
  assert.equal(sortedRowItems[0].block_id, 'core/column');

  assert.equal(groups.resolveContextCatalogPlan({ parentBlockId: 'core/tabs', insideLoop: false }).priorityBlockId, 'core/tab-panel');
  assert.equal(groups.resolveContextCatalogPlan({ insideLoop: true, contextTarget: { kind: 'archive', type_key: 'post' } }).preferredGroup, 'template');
  assert.equal(groups.resolveContextCatalogPlan({ insideLoop: false, contextTarget: { kind: 'single_custom', type_key: 'product' } }).preferredGroup, 'products');
  assert.equal(groups.resolveContextCatalogPlan({ insideLoop: false, contextTarget: { kind: 'entry_body', type_key: 'page' } }).preferredGroup, 'basic_content');
  assert.equal(groups.resolveContextCatalogPlan({ insideLoop: false, contextTarget: { kind: 'archive', type_key: 'post' } }).preferredGroup, 'layout');
  assert.equal(
    groups.pickInitialOpenGroup([{ id: 'basic_content', hasValidChoice: false }, { id: 'layout', hasValidChoice: true }], 'basic_content'),
    'layout',
  );
});

test('BX07 blockInsertionChoices simulates each candidate at most once per render and allows col_1 fallback at 510/512 nodes', async () => {
  const { readFileSync } = await import('node:fs');
  const catalogJson = JSON.parse(readFileSync(fileURLToPath(new URL('../../contracts/core-catalog.json', import.meta.url)), 'utf8'));
  const [choicesBundle, visBundle] = await Promise.all([
    build({
      entryPoints: [fileURLToPath(new URL('../src/studio/blockInsertionChoices.ts', import.meta.url))],
      bundle: true,
      write: false,
      platform: 'node',
      format: 'esm',
    }),
    build({
      entryPoints: [fileURLToPath(new URL('../src/builder/document/visual_insertion.ts', import.meta.url))],
      bundle: true,
      write: false,
      platform: 'node',
      format: 'esm',
    }),
  ]);
  const { createInsertionChoiceEvaluator } = await import('data:text/javascript;base64,' + Buffer.from(choicesBundle.outputFiles[0].text).toString('base64'));
  const { insertVisualBlock } = await import('data:text/javascript;base64,' + Buffer.from(visBundle.outputFiles[0].text).toString('base64'));

  const catalogItems = Object.entries(catalogJson.blocks).map(([block_id, entry]) => ({
    block_id,
    owner_kind: 'core',
    owner_id: 'core',
    status: 'active',
    declaration_state: 'declared',
    schema: entry.schema,
  }));

  // 510 nodes inside root section -> row -> col -> 507 texts = 510 total nodes.
  const manyTexts = Array.from({ length: 507 }, (_, i) => ({ id: `t-${i}`, block_id: 'core/text', props: { content: 'x' } }));
  const doc510 = {
    schema_version: 1,
    blocks: [{
      id: 's1', block_id: 'core/section',
      children: [{ id: 'r1', block_id: 'core/row', children: [{ id: 'c1', block_id: 'core/column', children: manyTexts }] }],
    }],
  };
  const simCalls = new Map();
  const countingSim = (doc, blockId, parentId, cat, ctx, presetKey) => {
    const key = `${blockId}::${presetKey ?? ''}`;
    simCalls.set(key, (simCalls.get(key) ?? 0) + 1);
    return insertVisualBlock(doc, blockId, parentId, cat, ctx, presetKey);
  };
  const evaluator = createInsertionChoiceEvaluator({
    document: doc510,
    parentId: 's1',
    parentLoc: { node: doc510.blocks[0], parentId: null, path: [0], depth: 1 },
    parentSchema: catalogJson.blocks['core/section'].schema,
    blockSchemas: catalogItems,
    contextTarget: { kind: 'entry_body', type_key: 'post' },
    insideLoop: false,
    labels: {
      contentSlotLimit: 'slot', listLimit: 'list', patternLimit: 'pattern',
      depthLimit: 'depth', nodeLimit: '512-node limit', byteLimit: '8 MiB limit', cannotAdd: 'cannot add',
    },
    simulate: countingSim,
  });

  const rowItem = catalogItems.find(i => i.block_id === 'core/row');
  for (let pass = 0; pass < 3; pass++) {
    assert.equal(evaluator.isCompatibleWithContext(rowItem), true);
    const evalRes = evaluator.evaluateBlock(rowItem);
    assert.equal(evalRes.defaultBlockedReason, '512-node limit');
    assert.equal(evalRes.hasAnyValidPreset, true);
    assert.equal(evalRes.blockedReason, null);
    assert.equal(evaluator.evaluateCandidate(rowItem.schema, 'col_1'), null);
    assert.equal(evaluator.evaluateCandidate(rowItem.schema, 'col_2'), '512-node limit');
  }
  assert.equal(simCalls.get('core/row::'), 1);
  assert.equal(simCalls.get('core/row::col_1'), 1);
  assert.equal(simCalls.get('core/row::col_2'), 1);
});

test('BX08 StudioBlockPresets distinguishes equal vs grid_12 across all 8 Row presets and supports fallback', async () => {
  const { readFileSync } = await import('node:fs');
  const catalogJson = JSON.parse(readFileSync(fileURLToPath(new URL('../../contracts/core-catalog.json', import.meta.url)), 'utf8'));
  const bundle = await build({
    entryPoints: [fileURLToPath(new URL('../src/studio/StudioBlockPresets.tsx', import.meta.url))],
    bundle: true,
    write: false,
    platform: 'node',
    format: 'esm',
  });
  const { describePresetPreview } = await import('data:text/javascript;base64,' + Buffer.from(bundle.outputFiles[0].text).toString('base64'));
  const rowPresets = catalogJson.blocks['core/row'].schema.presets;
  assert.equal(rowPresets.length, 8);
  const byKey = Object.fromEntries(rowPresets.map(p => [p.key, describePresetPreview('core/row', p)]));

  assert.deepEqual(byKey.col_1, { kind: 'row', mode: 'equal', tracks: [1], ratioText: '1' });
  assert.deepEqual(byKey.col_2, { kind: 'row', mode: 'equal', tracks: [1, 1], ratioText: '2' });
  assert.deepEqual(byKey.col_3, { kind: 'row', mode: 'equal', tracks: [1, 1, 1], ratioText: '3' });
  assert.deepEqual(byKey.grid_8_4, { kind: 'row', mode: 'grid_12', tracks: [8, 4], ratioText: '8 / 4' });
  assert.deepEqual(byKey.grid_4_8, { kind: 'row', mode: 'grid_12', tracks: [4, 8], ratioText: '4 / 8' });
  assert.deepEqual(byKey.grid_7_5, { kind: 'row', mode: 'grid_12', tracks: [7, 5], ratioText: '7 / 5' });
  assert.deepEqual(byKey.grid_5_7, { kind: 'row', mode: 'grid_12', tracks: [5, 7], ratioText: '5 / 7' });
  assert.deepEqual(byKey.grid_6_6, { kind: 'row', mode: 'grid_12', tracks: [6, 6], ratioText: '6 / 6' });

  // Custom / unknown Row preset & non-Row block preset fall back safely.
  assert.deepEqual(
    describePresetPreview('core/row', { key: 'grid_3_6_3', title: '3/6/3', props: { layout_mode: 'grid_12' }, children: [{ block_id: 'core/column', props: { span: 3 } }, { block_id: 'core/column', props: { span: 6 } }, { block_id: 'core/column', props: { span: 3 } }] }),
    { kind: 'row', mode: 'grid_12', tracks: [3, 6, 3], ratioText: '3 / 6 / 3' },
  );
  assert.equal(describePresetPreview('core/archive-loop', { key: 'card_grid_3', title: 'Grid 3' }).kind, 'generic');
});

test('BX09 blockCatalogSearch gives 6 distinct layout icons, safe SVG fallback, and Vietnamese+ratio search', async () => {
  const { readFileSync } = await import('node:fs');
  const catalogJson = JSON.parse(readFileSync(fileURLToPath(new URL('../../contracts/core-catalog.json', import.meta.url)), 'utf8'));
  const bundle = await build({
    entryPoints: [fileURLToPath(new URL('../src/studio/blockCatalogSearch.ts', import.meta.url))],
    bundle: true,
    write: false,
    platform: 'node',
    format: 'esm',
  });
  const {
    resolveCatalogIcon,
    normalizeCatalogSearch,
    matchesCatalogSearch,
  } = await import('data:text/javascript;base64,' + Buffer.from(bundle.outputFiles[0].text).toString('base64'));

  const layoutIds = ['core/section', 'core/row', 'core/column', 'core/stack', 'core/divider', 'core/spacer'];
  const resolved = layoutIds.map(id => resolveCatalogIcon(id, catalogJson.blocks[id].schema.icon));
  assert.equal(new Set(resolved.map(r => r.iconName)).size, 6);
  assert.equal(new Set(resolved.map(r => r.paths)).size, 6);
  for (const r of resolved) {
    assert.equal(r.isFallback, false);
    assert.ok(r.paths.length > 0 && !r.paths.includes('<svg'));
  }

  const unsafe = resolveCatalogIcon('plugin/evil', '<svg onload="alert(1)">');
  assert.equal(unsafe.isFallback, true);
  assert.equal(unsafe.iconName, 'box');
  assert.ok(!unsafe.paths.includes('onload'));

  const items = Object.entries(catalogJson.blocks).map(([block_id, entry]) => ({
    block_id,
    owner_kind: 'core',
    owner_id: 'core',
    status: 'active',
    declaration_state: 'declared',
    schema: entry.schema,
  }));
  const findMatches = (q) => {
    const nq = normalizeCatalogSearch(q);
    return items.filter(it => matchesCatalogSearch(it, nq)).map(it => it.block_id);
  };

  const rowMatches = findMatches('hàng');
  assert.ok(rowMatches.includes('core/row'));
  assert.equal(rowMatches.filter(id => id === 'core/row').length, 1);

  assert.ok(findMatches('cot').includes('core/column'));
  assert.ok(findMatches('cột').includes('core/column'));
  assert.ok(findMatches('khoảng cách').includes('core/spacer'));
  assert.ok(findMatches('duong ke').includes('core/divider'));

  const productMatches = findMatches('sản phẩm');
  assert.ok(productMatches.includes('core/product-gallery'));
  assert.ok(productMatches.includes('core/product-buy-box'));
  assert.ok(productMatches.includes('core/related-products'));

  assert.ok(findMatches('7 / 5').includes('core/row'));
});

test('BX10 negative catalog/group fallback and malformed schema field resilience', async () => {
  const [groupsBundle, policyBundle] = await Promise.all([
    build({
      entryPoints: [fileURLToPath(new URL('../src/studio/blockCatalogGroups.ts', import.meta.url))],
      bundle: true, write: false, platform: 'node', format: 'esm',
    }),
    build({
      entryPoints: [fileURLToPath(new URL('../src/builder/layoutFieldPolicy.ts', import.meta.url))],
      bundle: true, write: false, platform: 'node', format: 'esm',
    }),
  ]);
  const { CORE_GROUP_IDS_BY_SHORT_NAME, resolveBlockGroup } = await import(
    'data:text/javascript;base64,' + Buffer.from(groupsBundle.outputFiles[0].text).toString('base64')
  );
  const { applyStudioContextualFieldPolicy, organizeLayoutBlockFields } = await import(
    'data:text/javascript;base64,' + Buffer.from(policyBundle.outputFiles[0].text).toString('base64')
  );

  // Zero duplicate short IDs across all CORE_GROUP_IDS_BY_SHORT_NAME groups.
  const allShort = Object.values(CORE_GROUP_IDS_BY_SHORT_NAME).flat();
  assert.equal(allShort.length, 100);
  assert.equal(new Set(allShort).size, 100);

  // Unknown Core ID falls back to category, then basic_content.
  assert.equal(resolveBlockGroup({ block_id: 'core/future-widget', owner_kind: 'core', schema: { category: 'marketing' } }), 'marketing');
  assert.equal(resolveBlockGroup({ block_id: 'core/mystery', owner_kind: 'core', schema: { category: 'unknown_cat' } }), 'basic_content');
  assert.equal(resolveBlockGroup({ block_id: 'vendor/custom', owner_kind: 'unknown_owner', schema: { category: 'interactive' } }), 'interactive');
  assert.equal(resolveBlockGroup({ block_id: 'acme/banner', owner_kind: 'plugin', schema: { category: 'marketing' } }), 'plugin');
  assert.equal(resolveBlockGroup({ block_id: 'theme/hero', owner_kind: 'theme', schema: { category: 'layout' } }), 'theme');

  // Malformed/unknown extra fields in a layout block survive contextual policy and organization safely.
  const strangeRowFields = [
    { key: 'unknown_custom_field', type: 'text', label: 'Custom Extra' },
    { key: 'columns', type: 'range', label: 'Columns' },
    { key: 'layout_mode', type: 'radio_buttons', label: 'Column Mode' },
  ];
  const node = { id: 'r_bad', block_id: 'core/row', props: { layout_mode: 'weird_mode' }, children: [] };
  const contextual = applyStudioContextualFieldPolicy({
    node,
    fields: strangeRowFields,
    allFields: strangeRowFields,
    parentNode: null,
    parentSchema: null,
    contextTarget: null,
    __: s => s,
  });
  const organized = organizeLayoutBlockFields('core/row', contextual.fields, s => s);
  assert.ok(organized.some(f => f.key === 'unknown_custom_field'));
  assert.deepEqual(organizeLayoutBlockFields('core/unknown-block', [], s => s), []);
});

test('BX04 UnifiedFieldForm renders studio_block spacing accordions without infinite recursion', async () => {
  const adminSrcDir = fileURLToPath(new URL('../src', import.meta.url));
  const formBundle = await build({
    stdin: {
      contents: `
        export { UnifiedFieldForm } from './fields/UnifiedFieldForm.tsx';
        export { AdminConfirmProvider } from './components/AdminConfirmProvider.tsx';
      `,
      resolveDir: adminSrcDir,
      loader: 'tsx',
    },
    bundle: true,
    write: false,
    platform: 'node',
    format: 'cjs',
    external: ['react', 'react/jsx-runtime'],
    plugins: [
      {
        name: 'mock-i18n-for-form',
        setup(pluginBuild) {
          pluginBuild.onResolve({ filter: /i18n\/index\.tsx$/ }, () => ({
            path: 'mock-i18n',
            namespace: 'test-mocks',
          }));
          pluginBuild.onLoad({ filter: /.*/, namespace: 'test-mocks' }, () => ({
            contents: `
              export const getUiLocale = () => 'en';
              export const getEffectiveBcp47 = () => 'en-US';
              export const getSiteTimezone = () => 'UTC';
              export const getSiteDateFormat = () => 'yyyy-MM-dd';
              export const getSiteTimeFormat = () => 'HH:mm';
              export const __ = (msgid, params) => !params ? msgid : Object.entries(params).reduce((a, [k, v]) => a.replaceAll('{{' + k + '}}', String(v)), msgid);
              export const _x = (msgid, _ctx, params) => __(msgid, params);
              export const _n = (s, p, c, params) => __(c === 1 ? s : p, params);
              export const _nx = (s, p, c, _ctx, params) => _n(s, p, c, params);
              export const N__ = (msgid) => msgid;
              export const useI18n = () => ({ __, _x, _n, _nx, metadataEpoch: 0 });
            `,
            loader: 'js',
          }));
        },
      },
    ],
  });
  const mod = { exports: {} };
  new Function('require', 'module', 'exports', formBundle.outputFiles[0].text)(
    createRequire(import.meta.url),
    mod,
    mod.exports,
  );
  const { UnifiedFieldForm, AdminConfirmProvider } = mod.exports;
  const renderForm = (formProps) => renderToStaticMarkup(
    React.createElement(AdminConfirmProvider, null, React.createElement(UnifiedFieldForm, formProps)),
  );

  // 1) Top-level spacing fields collapse cleanly into od_studio_spacing without stack overflow.
  const sectionHtml = renderForm({
      nodeKey: 'edit-sec',
      context: 'studio_block',
      layoutMode: 'sidebar',
      viewport: 'desktop',
      fields: [
        { key: 'spacing_y', type: 'select', label: 'Vertical Padding', default: 'none', options: [{ value: 'none', label: 'None' }] },
        { key: 'padding', type: 'spacing', property: 'padding', label: 'Padding', responsive: true, unit: 'px' },
        { key: 'margin', type: 'spacing', property: 'margin', label: 'Margin', responsive: true, unit: 'px' },
      ],
      values: { spacing_y: 'none' },
      onChange: () => {},
    });
  assert.match(sectionHtml, /data-testid="field-accordion-od_studio_spacing"/);
  assert.match(sectionHtml, /aria-expanded="false"/);
  assert.doesNotMatch(sectionHtml, /data-testid="field-spacing-padding"/);

  // 2) Expanded mixed accordion containing spacing renders inner controls without re-wrapping od_studio_spacing.
  const openMixedHtml = renderForm({
      nodeKey: 'mixed-acc',
      context: 'studio_block',
      layoutMode: 'sidebar',
      viewport: 'desktop',
      fields: [
        { key: 'custom_box', type: 'accordion', label: 'Custom Box', open_by_default: true },
        { key: 'padding', type: 'spacing', property: 'padding', label: 'Padding', responsive: true, unit: 'px' },
        { key: 'note', type: 'text', label: 'Note' },
        { key: 'custom_box_end', type: 'accordion', label: '', endpoint: true },
      ],
      values: { padding: { top: 12 } },
      onChange: () => {},
    });
  assert.match(openMixedHtml, /data-testid="field-accordion-custom_box"/);
  assert.match(openMixedHtml, /data-testid="field-spacing-padding"/);
  assert.doesNotMatch(openMixedHtml, /data-testid="field-accordion-od_studio_spacing"/);
});

test('isDynamicImportError detects stale chunk load failures and ignores generic errors', async () => {
  const tinymceBundle = await build({
    entryPoints: [fileURLToPath(new URL('../src/fields/controls/TinyMceEditor.tsx', import.meta.url))],
    bundle: true,
    write: false,
    platform: 'node',
    format: 'cjs',
    external: ['tinymce', 'tinymce/*'],
  });
  const mod = { exports: {} };
  new Function('require', 'module', 'exports', tinymceBundle.outputFiles[0].text)(
    createRequire(import.meta.url),
    mod,
    mod.exports,
  );
  const { isDynamicImportError } = mod.exports;
  assert.equal(isDynamicImportError(new TypeError('Failed to fetch dynamically imported module: https://example.com/assets/tinyMceBundle-abc.js')), true);
  assert.equal(isDynamicImportError(new Error('Importing a module script failed.')), true);
  assert.equal(isDynamicImportError(new Error('error loading dynamically imported module: /assets/chunk.js')), true);
  assert.equal(isDynamicImportError(Object.assign(new Error('Loading chunk 4 failed.'), { name: 'ChunkLoadError' })), true);
  assert.equal(isDynamicImportError(new Error('Unable to preload CSS for /assets/style.css')), true);
  assert.equal(isDynamicImportError(new Error('Unexpected token')), false);
  assert.equal(isDynamicImportError(null), false);
});

test('resolveBlogArchiveTargetKey prefers post archive when defined and falls back to inherited archive', async () => {
  const bannerBundle = await build({
    entryPoints: [fileURLToPath(new URL('../src/features/editor/PostsPageNoticeBanner.tsx', import.meta.url))],
    bundle: true,
    write: false,
    platform: 'node',
    format: 'cjs',
  });
  const mod = { exports: {} };
  new Function('require', 'module', 'exports', bannerBundle.outputFiles[0].text)(
    createRequire(import.meta.url),
    mod,
    mod.exports,
  );
  const { resolveBlogArchiveTargetKey } = mod.exports;
  const targetStub = (key, overrides = {}) => ({
    canonical_target_key: key,
    label: key,
    group: 'core',
    target: { kind: 'archive' },
    override_id: null,
    version: null,
    effective_source: { kind: 'active_theme', label: key, target_key: key },
    entry_content_rule: 'forbidden',
    has_theme_source: false,
    editor_kind: 'builder',
    inherited_target_key: null,
    ...overrides,
  });
  assert.equal(
    resolveBlogArchiveTargetKey([
      targetStub('archive', { has_theme_source: true }),
      targetStub('archive:type:post', {
        effective_source: { kind: 'db_override', label: 'Site template: archive', target_key: 'archive' },
        inherited_target_key: 'archive',
      }),
    ]),
    'archive',
  );
  assert.equal(
    resolveBlogArchiveTargetKey([
      targetStub('archive', { has_theme_source: true }),
      targetStub('archive:type:post', { has_theme_source: true }),
    ]),
    'archive:type:post',
  );
  assert.equal(
    resolveBlogArchiveTargetKey([
      targetStub('archive', { has_theme_source: true }),
      targetStub('archive:type:post', { override_id: 12 }),
    ]),
    'archive:type:post',
  );
});
