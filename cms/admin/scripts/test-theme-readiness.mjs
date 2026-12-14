import assert from 'node:assert/strict';
import test from 'node:test';
import { build } from 'esbuild';
import { fileURLToPath } from 'node:url';

async function load(path) {
  const result = await build({
    entryPoints: [fileURLToPath(new URL(path, import.meta.url))],
    bundle: true,
    write: false,
    platform: 'node',
    format: 'esm',
  });
  return import('data:text/javascript;base64,' + Buffer.from(result.outputFiles[0].text).toString('base64'));
}
const { AuditPages } = await load('../src/features/themes/auditPages.ts');
const { routes, coreLayout, creationPath, validateLayout } = await load('../src/studio/commerceLayout.ts');
test('Core defaults and locale precedence', () => {
  assert.equal(routes.length, 7);
  for (const route of routes) {
    validateLayout(route, coreLayout(route));
    const path = 'templates/commerce/' + route + '.json';
    assert.equal(creationPath(route, 'vi', false, [], ['vi']), path);
    assert.equal(creationPath(route, 'vi', true, [], ['vi']), undefined);
    assert.equal(creationPath(route, 'vi', false, [{ path }], ['vi']), undefined);
    const local = 'templates/commerce/vi/' + route + '.json';
    assert.equal(creationPath(route, 'vi', true, [{ path }], ['vi', 'en']), local);
    assert.equal(creationPath(route, 'vi', false, [{ path: local }], ['vi', 'en']), undefined);
  }
});
const target = { target: 'index', check: 'source' };
const row = (row_type, data) => ({ row_type, data: { ...target, ...data } });
const block = (path) =>
  row('block', {
    path,
    named: true,
    opaque: false,
    protected_descendant: false,
    local_policy: 'none',
    inherited_policy: 'none',
    effective_policy: 'none',
  });
const rows = [row('target', { block_count: 513 })];
for (let n = 0; n < 513; n++) {
  const path = n === 500 ? 'blocks[499].children[0]' : 'blocks[' + n + ']';
  rows.push(block(path));
  if (n >= 387) rows.push(row('reference', { path: path + '.props.image', kind: 'media', block_path: path }));
}
const page = (start, end) => ({
  truncated: false,
  status: 'pass',
  editability: {
    version: 2,
    scan_interrupted: false,
    snapshot: 'a'.repeat(64),
    start,
    next_cursor: end < rows.length ? 'next' : null,
    rows: rows.slice(start, end),
    scanned: { targets: 1, blocks: 513, references: 126 },
  },
});
test('513 blocks, 126 references split across parent and child', () => {
  const a = new AuditPages();
  a.accept(page(0, 614));
  a.accept(page(614, 640));
  a.verifyPage(page(0, 614), 0);
  a.verifyPage(page(614, 640), 1);
  assert.throws(() => a.verifyPage(page(0, 613), 0));
  assert.throws(() => a.verifyPage(page(0, 614), 1));
  assert.equal(a.named, 513);
  assert.equal(a.refs.media, 126);
  assert.equal(a.cursor, null);
});
test('reject stale, missing and duplicated rows or wrong parent', () => {
  const a = new AuditPages();
  a.accept(page(0, 614));
  assert.throws(() => a.accept(page(0, 614)));
  assert.throws(() => a.accept(page(615, 640)));
  const b = page(614, 640);
  b.editability.snapshot = 'b'.repeat(64);
  assert.throws(() => a.accept(b));
  const c = structuredClone(page(614, 640));
  c.editability.rows[0].data.path = 'blocks[23].children[0]';
  assert.throws(() => a.accept(c));
});
