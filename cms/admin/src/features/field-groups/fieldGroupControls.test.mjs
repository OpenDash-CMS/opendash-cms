/** Run with node --test; held for final feature verification under the Tier 0 rule. */
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';
import test from 'node:test';
import { build } from 'esbuild';
import React from 'react';
import { renderToStaticMarkup } from 'react-dom/server';

const result = await build({
  stdin: {
    contents: `export { FieldAdvancedSettings } from './FieldAdvancedSettings.tsx';
      export { FieldChoicesEditor } from './FieldChoicesEditor.tsx';
      export { LocationChoicePicker } from './LocationValuePicker.tsx';`,
    resolveDir: fileURLToPath(new URL('.', import.meta.url)),
    loader: 'tsx',
  },
  bundle: true, write: false, platform: 'node', format: 'cjs',
  external: ['react', 'react/jsx-runtime'],
  plugins: [{ name: 'english-i18n', setup(build) {
    build.onResolve({ filter: /i18n\/index\.tsx$/ }, () => ({ path: 'i18n', namespace: 'test-i18n' }));
    build.onLoad({ filter: /.*/, namespace: 'test-i18n' }, () => ({
      contents: 'export const __ = value => value; export const useI18n = () => ({});', loader: 'js',
    }));
  } }],
});
const module = { exports: {} };
new Function('require', 'module', 'exports', result.outputFiles[0].text)(createRequire(import.meta.url), module, module.exports);
const { FieldAdvancedSettings, FieldChoicesEditor, LocationChoicePicker } = module.exports;
const render = (Component, props) => renderToStaticMarkup(React.createElement(Component, props));
const settings = (type, section = 'general', extra = {}) => render(FieldAdvancedSettings, {
  field: { key: 'example', label: 'Example', type, ...extra }, section, onChange() {},
});

test('advanced validation follows core attribute hygiene by type', () => {
  assert.match(settings('date', 'validation'), /Earliest date/);
  assert.match(settings('date', 'validation'), /Latest date/);
  assert.doesNotMatch(settings('date', 'validation'), /Min chars|Min value/);
  assert.match(settings('gallery', 'validation'), /Minimum items/);
  assert.match(settings('number', 'validation'), /Step/);
  assert.doesNotMatch(settings('number', 'validation'), /Minimum items|Min chars/);
});

test('advanced presentation covers textarea, media, affixes and repeater controls', () => {
  assert.match(settings('textarea', 'general', { rows: 7 }), /value="7"/);
  assert.match(settings('media'), /value="file"/);
  assert.doesNotMatch(settings('gallery'), /value="file"/);
  assert.match(settings('text', 'general', { prepend: '$', append: 'USD' }), /value="USD"/);
  const repeater = settings('repeater', 'general', { fields: [{ key: 'title', label: 'Title', type: 'text' }] });
  assert.match(repeater, /Add item button label/);
  assert.match(repeater, /value="title"/);
  assert.match(repeater, /value="table"/);
});

test('structured choices preserve separators and safely escape labels', () => {
  const html = render(FieldChoicesEditor, {
    options: [{ value: 'one|two', label: '<Label>', icon: 'star' }], disabled: true, onChange() {},
  });
  assert.match(html, /value="one\|two"/);
  assert.match(html, /value="&lt;Label&gt;"/);
  assert.match(html, /value="star"/);
  assert.match(html, /fieldset[^>]*disabled/);
  assert.doesNotMatch(html, /textarea/);
});

test('location selector retains an unavailable saved provider target', () => {
  const html = render(LocationChoicePicker, {
    value: 'custom:removed_page', choices: [{ value: 'site_global', label: 'Site settings' }], onChange() {},
  });
  assert.match(html, /value="custom:removed_page" selected=""/);
  assert.match(html, /Search rule targets/);
});
