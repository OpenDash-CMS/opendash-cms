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
const { routes, components, validateLayout, parseLayout, editLayout, form, layoutPaths } =
  await load('../src/studio/commerceLayout.ts');
const { EditorDraftStore } = await load('../src/features/editor/EditorDraftStore.ts');
const core = await readFile(new URL('../../crates/opendash-core/src/builder/commerce_layout.rs', import.meta.url), 'utf8');
const fixtures = [...core.split('pub fn parse')[0].matchAll(/"([a-z-]+)"\s*=>\s*&\[([^\]]+)\]/g)]
  .map(([, route, values]) => [route, [...values.matchAll(/"([a-z-]+)"/g)].map(match => match[1])]);
assert.equal(fixtures.length, 7);
assert.deepEqual(Object.fromEntries(fixtures), components);
assert.equal(routes.length, 7);
for (const [route, leaves] of fixtures) {
  test(route + ' retains every mandatory control', () => {
    const nodes = leaves.map((key, i) => ({ id: 'group-' + (i + 1), block_id: 'core/' + key, meta: null }));
    const make = items => ({ schema_version: 1, blocks: route === 'checkout'
      ? [{ id: 'root', block_id: form, children: items }] : items });
    const doc = make(nodes);
    assert.deepEqual(parseLayout(route, JSON.stringify(doc)), doc);
    const id = nodes[0].id;
    if (nodes.length === 1) assert.throws(() => editLayout(route, doc, id, 'down'));
    else {
      const move = editLayout(route, doc, id, 'down');
      assert.notDeepEqual(move.doc, doc);
      assert.deepEqual(editLayout(route, move.doc, id, 'up').doc, doc);
    }
    const wrap = editLayout(route, doc, id, 'wrap', 'core/row', nodes.length);
    assert.ok(!nodes.some(n => n.id === wrap.selected));
    const group = editLayout(route, wrap.doc, wrap.selected, 'type', 'core/column');
    assert.deepEqual(editLayout(route, group.doc, wrap.selected, 'ungroup').doc, doc);
    for (const bad of [nodes.slice(1), [...nodes, nodes[0]], [...nodes, { ...nodes[0], id: 'extra' }],
      [{ id: 'bad', block_id: 'core/text' }, ...nodes], [{ id: 'bad', block_id: 'core/stack' }, ...nodes],
      [{ id: 'form', block_id: form, children: nodes }]]) assert.throws(() => validateLayout(route, make(bad)));
    for (const bad of [{ id: '' }, { id: 'a'.repeat(129) }, { meta: {} }, { props: { total: 1 } }, { children: null }, { html: '' }])
      assert.throws(() => validateLayout(route, make([{ ...nodes[0], ...bad }, ...nodes.slice(1)])));
    if (route === 'checkout') {
      assert.throws(() => editLayout(route, doc, 'root', 'wrap'));
      assert.throws(() => validateLayout(route, { ...doc, blocks: nodes }));
    }
    let nested = doc;
    for (let i = route === 'checkout' ? 2 : 1; i < 8; i++) nested = editLayout(route, nested, id, 'wrap').doc;
    assert.throws(() => editLayout(route, nested, id, 'wrap'));
  });
}
test('language resolution is exact and source changes invalidate shared saves', () => {
  const base = 'templates/commerce/cart.json';
  const local = 'templates/commerce/vi-vn/cart.json';
  const files = [base, local, 'templates/commerce/vi/cart.html'].map(path => ({ path }));
  assert.equal(layoutPaths('cart', 'vi', files).effective, base);
  assert.equal(layoutPaths('cart', 'vi-VN', files).effective, local);
  assert.equal(layoutPaths('cart', 'vi-VN', files.slice(0, 1)).effective, base);
  assert.equal(layoutPaths('checkout', 'vi', files).effective, undefined);
});
test('only the same resource and owner can recover after authentication', () => {
  const store = new EditorDraftStore();
  const draft = { owner: 'site-1/admin/1', theme: 'theme', locale: 'en', path: 'cart.json', draft: '{}', etag: 'original' };
  const epoch = store.getSessionEpoch();
  store.retainCommerce(draft, epoch);
  store.quarantineAll();
  store.retainCommerce({ ...draft, etag: 'stale' }, epoch);
  const args = [draft.owner, draft.theme, draft.locale, draft.path];
  assert.equal(store.restoreCommerce(...args, epoch), undefined);
  for (const i of args.keys()) assert.equal(store.restoreCommerce(...args.with(i, 'other'), store.getSessionEpoch()), undefined);
  assert.equal(store.restoreCommerce(...args, store.getSessionEpoch()).etag, 'original');
  store.clear();
  assert.equal(store.restoreCommerce(...args, store.getSessionEpoch()), undefined);
});
