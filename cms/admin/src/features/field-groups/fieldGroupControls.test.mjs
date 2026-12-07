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
      export { FieldSpecEditorCard } from './FieldSpecEditorCard.tsx';
      export { LocationChoicePicker } from './LocationValuePicker.tsx';
      export { UnifiedFieldForm } from '../../fields/UnifiedFieldForm.tsx';
      export { FieldVariantContext } from '../../fields/fieldControlTheme.ts';
      export { GroupControl, RepeaterControl } from '../../fields/controls/StructureControls.tsx';
      export { EntryRefControl } from '../../fields/controls/EntryRefControl.tsx';
      export { EditorLayoutSubgroups } from '../content/EditorLayoutSubgroups.tsx';
      export { ContentTypeRetainedTrashPanel } from '../content/ContentTypeRetainedTrashPanel.tsx';
      export { enumLabel } from '../../i18n/enumLabels.ts';`,
    resolveDir: fileURLToPath(new URL('.', import.meta.url)),
    loader: 'tsx',
  },
  bundle: true, write: false, platform: 'node', format: 'cjs',
  external: ['react', 'react/jsx-runtime'],
  plugins: [{ name: 'english-i18n', setup(build) {
    build.onResolve({ filter: /i18n\/index\.tsx$/ }, () => ({ path: 'i18n', namespace: 'test-i18n' }));
    build.onLoad({ filter: /.*/, namespace: 'test-i18n' }, () => ({
      contents: `const fmt = (v, vars) => vars ? v.replace(/\\{\\{(\\w+)\\}\\}/g, (_, k) => String(vars[k] ?? '')) : v;
        const _n = (s, p, n, vars) => fmt(n === 1 ? s : p, vars);
        export const __ = fmt; export const N__ = v => v; export const _x = (v, _c, vars) => fmt(v, vars);
        export { _n };
        export const getUiLocale = () => "en"; export const getEffectiveBcp47 = () => "en-US";
        export const useI18n = () => ({ __: fmt, N__: v => v, _x: (v, _c, vars) => fmt(v, vars), _n });`,
      loader: 'js',
    }));
  } }],
});
const module = { exports: {} };
new Function('require', 'module', 'exports', result.outputFiles[0].text)(createRequire(import.meta.url), module, module.exports);
const {
  FieldAdvancedSettings,
  FieldChoicesEditor,
  FieldSpecEditorCard,
  LocationChoicePicker,
  UnifiedFieldForm,
  FieldVariantContext,
  GroupControl,
  RepeaterControl,
  EntryRefControl,
  EditorLayoutSubgroups,
  ContentTypeRetainedTrashPanel,
  enumLabel,
} = module.exports;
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

test('UnifiedFieldForm decouples admin vs studio variants and applies od-label-left only when non-exempt', () => {
  const fields = [
    { key: 'title_note', label: 'Title Note', type: 'text' },
    { key: 'price', label: 'Price', type: 'number' },
    { key: 'accent', label: 'Accent', type: 'color' },
    { key: 'pad', label: 'Padding', type: 'spacing' },
    { key: 'agree', label: 'Agree', type: 'boolean' },
  ];
  const adminHtml = render(UnifiedFieldForm, {
    fields, values: { pad: { top: '8px' }, agree: true }, variant: 'admin', labelPlacement: 'left', onChange() {},
  });
  assert.match(adminHtml, /od-label-left/);
  assert.match(adminHtml, /h-9 min-w-0/);
  assert.doesNotMatch(adminHtml, /outline-sky|text-sky|bg-sky/);
  assert.match(adminHtml, /od-field-control/);

  const studioHtml = render(UnifiedFieldForm, {
    fields: [{ key: 'price', label: 'Price', type: 'number' }], values: {}, variant: 'studio', onChange() {},
  });
  assert.match(studioHtml, /h-8/);
  assert.doesNotMatch(studioHtml, /outline-sky/);
});

test('StructureControls preserve parent fieldPathPrefix without key doubling and enumLabel maps EntryRef statuses', () => {
  const seenPrefixes = [];
  const captureNested = ({ fieldPathPrefix }) => {
    seenPrefixes.push(fieldPathPrefix);
    return null;
  };
  render(GroupControl, {
    field: {
      key: 'hero', label: 'Hero', type: 'group',
      fields: [{ key: 'heading', label: 'Heading', type: 'text' }],
    },
    fieldPathPrefix: 'outer.hero',
    value: { heading: 'Hello' },
    onChange() {},
    renderNestedFields: captureNested,
  });
  assert.equal(seenPrefixes[0], 'outer.hero');

  render(RepeaterControl, {
    field: {
      key: 'items', label: 'Items', type: 'repeater',
      fields: [{ key: 'code', label: 'Code', type: 'text' }],
    },
    fieldPathPrefix: 'block.items',
    value: [{ code: 'A1' }],
    onChange() {},
    renderNestedFields: captureNested,
  });
  assert.equal(seenPrefixes[1], 'block.items[0]');

  const nestedHtml = render(UnifiedFieldForm, {
    fields: [
      { key: 'hero', label: 'Hero', type: 'group', fields: [{ key: 'heading', label: 'Heading', type: 'text' }] },
      { key: 'items', label: 'Items', type: 'repeater', fields: [{ key: 'code', label: 'Code', type: 'text' }] },
    ],
    values: { hero: { heading: '' }, items: [{ code: '' }] },
    fieldErrors: { 'hero.heading': 'Required heading', 'items[0].code': 'Invalid row code' },
    onChange() {},
  });
  assert.match(nestedHtml, /Required heading/);
  assert.match(nestedHtml, /Invalid row code/);
  assert.doesNotMatch(nestedHtml, /hero\.hero/);
  assert.doesNotMatch(nestedHtml, /items\.items/);

  assert.equal(enumLabel('draft'), 'Draft');
  assert.equal(enumLabel('published'), 'Published');
  assert.equal(enumLabel('provider_inactive'), 'Provider inactive');
  const refHtml = render(EntryRefControl, {
    field: { key: 'related', label: 'Related', type: 'entry_ref' },
    value: 7,
    onChange() {},
    onApiError() {},
  });
  assert.match(refHtml, /od-field-control/);
  assert.match(refHtml, /inline-flex h-8 w-8/);
  assert.doesNotMatch(refHtml, /outline-sky/);
});

test('EditorLayoutSubgroups and ContentTypeRetainedTrashPanel render S04 UX improvements cleanly', () => {
  const subHtml = render(EditorLayoutSubgroups, {
    panelId: 'p1',
    subgroups: [{ subgroup_id: 'sg1', title: 'Main Info', field_keys: ['a'] }, { subgroup_id: 'sg2', title: 'SEO', field_keys: [] }],
    panelFieldKeys: ['a', 'b'],
    effectiveCfg: null,
    newTitle: '',
    movedNotice: 'Moved field a from "SEO" to "Main Info".',
    onChangeNewTitle() {}, onAddSubgroup() {}, onRenameSubgroup() {}, onMoveSubgroup() {}, onRemoveSubgroup() {}, onToggleField() {},
  });
  assert.match(subHtml, /Move subgroup Main Info up/);
  assert.match(subHtml, /Moved field a/);

  const trashEmpty = render(ContentTypeRetainedTrashPanel, {
    activeKey: 'legacy_cpt', csrfToken: 't',
    retainedTrash: { key: 'legacy_cpt', data: { items: [], total: 0 } },
    retainedTrashOffset: 0, retainedTrashLoading: false, retainedTrashError: '', retainedTrashProviderActive: false, retainedTrashBusyId: null,
    onReload() {}, onChangeOffset() {}, onPurgeRow() {},
  });
  assert.match(trashEmpty, /No retained Trash entries/);

  const trashRows = render(ContentTypeRetainedTrashPanel, {
    activeKey: 'legacy_cpt', csrfToken: 't',
    retainedTrash: { key: 'legacy_cpt', data: { items: [{ id: 9, title: 'Old Item', slug: 'old-item', publication_status: 'draft', trashed_at: '2026-12-07T08:00:00Z' }], total: 1 } },
    retainedTrashOffset: 0, retainedTrashLoading: false, retainedTrashError: '', retainedTrashProviderActive: false, retainedTrashBusyId: null,
    onReload() {}, onChangeOffset() {}, onPurgeRow() {},
  });
  assert.doesNotMatch(trashRows, /08:00 UTC/);
});

test('FieldSpecEditorCard marks parent card and General tab when nested child field fails validation', () => {
  const html = render(FieldSpecEditorCard, {
    cardUid: 'uid-group-0',
    fieldPath: '0',
    field: {
      key: 'hero_group',
      label: 'Hero Group',
      type: 'group',
      fields: [{ key: 'sub_item', label: '', type: 'text' }],
    },
    index: 0,
    total: 1,
    siblings: [],
    rootFields: [],
    domain: 'content',
    location: [[{ param: 'content_type', op: 'eq', value: 'post' }]],
    adminOnlyLocation: false,
    depth: 0,
    expanded: true,
    validationErrors: {
      '0.0': { path: '0.0', fieldKey: 'sub_item', tab: 'general', message: 'Field label is required.' },
    },
    forceRevealSeq: 1,
    contentTypes: [],
    taxonomies: [],
    onChange() {},
    onMove() {},
    onDuplicate() {},
    onRemove() {},
  });
  assert.match(html, /data-field-path="0"/);
  assert.match(html, /border-rose-400/);
  assert.match(html, /General.*?>!<\/span>/);
});
