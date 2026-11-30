/** Widget rendering regressions; execute only during final feature verification. */
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';
import test from 'node:test';
import { build } from 'esbuild';
import React from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
const result = await build({
  stdin: { contents: `export { PluginDataNode } from './PluginDataNode.tsx';
    export { PluginNodeTabs, PluginNumberField } from './PluginUiControls.tsx';
    export { parseUiDataResponse } from './declarativeSchema.ts';`,
    resolveDir: fileURLToPath(new URL('.', import.meta.url)), loader: 'tsx' },
  bundle: true, write: false, platform: 'node', format: 'cjs', external: ['react', 'react/jsx-runtime'],
  plugins: [{ name: 'english-i18n', setup(build) {
    build.onResolve({ filter: /i18n\/index\.tsx$/ }, () => ({ path: 'i18n', namespace: 'test-i18n' }));
    build.onLoad({ filter: /.*/, namespace: 'test-i18n' }, () => ({
      contents: 'export const __ = value => value; export const _x = value => value; export const useI18n = () => ({ __, _x });', loader: 'js',
    }));
  } }],
});
const module = { exports: {} };
new Function('require', 'module', 'exports', result.outputFiles[0].text)(createRequire(import.meta.url), module, module.exports);
const { PluginDataNode, PluginNodeTabs, PluginNumberField, parseUiDataResponse } = module.exports;
const render = (Component, props) => renderToStaticMarkup(React.createElement(Component, props));
test('table renders typed scalar data safely and paginates static rows', () => {
  const html = render(PluginDataNode, { pluginId: 'test', csrfToken: null, onUnauthorized() {}, node: {
    kind: 'table', id: 'records', columns: ['name', 'quantity', 'enabled'], page_size: 1,
    rows: [{ name: '<script>bad</script>', quantity: 3, enabled: false }, { name: 'Hidden second row' }],
  } });
  assert.match(html, /<table/);
  assert.match(html, /&lt;script&gt;bad&lt;\/script&gt;/);
  assert.match(html, />3<\/td>/);
  assert.match(html, />No<\/td>/);
  assert.doesNotMatch(html, /Hidden second row|<script>/);
});
test('list renders records and remote nodes require explicit loading', () => {
  const html = render(PluginDataNode, { pluginId: 'test', csrfToken: 'token', onUnauthorized() {}, node: {
    kind: 'list', id: 'records', data_action: 'read_records', rows: [{ title: 'Example' }],
  } });
  assert.match(html, /<ul/);
  assert.match(html, /Example/);
  assert.match(html, /Load data/);
});
test('tabs expose only the selected panel', () => {
  const html = render(PluginNodeTabs, { prefix: 'test', node: { kind: 'tabs', id: 'tabs', children: [
    { kind: 'form', id: 'first', label: 'First' }, { kind: 'form', id: 'second', label: 'Second' },
  ] }, render: child => React.createElement('span', null, `Body ${child.id}`) });
  assert.match(html, /Body first/);
  assert.doesNotMatch(html, /Body second/);
  assert.equal((html.match(/role="tabpanel"/g) ?? []).length, 1);
});
test('numeric control renders numeric input and existing numeric draft', () => {
  const html = render(PluginNumberField, { id: 'count', label: 'Count', value: 7, disabled: false, onChange() {} });
  assert.match(html, /type="number"/);
  assert.match(html, /value="7"/);
});
test('action data parser accepts envelopes and rejects unsafe collections', () => {
  assert.deepEqual(parseUiDataResponse({ success: true, data: { items: [{ count: 4, enabled: true }], total: 12 } }), { rows: [{ count: 4, enabled: true }], total: 12 });
  assert.throws(() => parseUiDataResponse({ rows: [{ nested: {} }] }));
  assert.throws(() => parseUiDataResponse({ rows: [{ count: Infinity }] }));
  assert.throws(() => parseUiDataResponse({ rows: [], total: 1.5 }));
  assert.throws(() => parseUiDataResponse({ success: false, error: 'Failed' }));
});
