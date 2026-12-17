import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { after, describe, it } from 'node:test';
import { fileURLToPath, pathToFileURL } from 'node:url';
import ts from 'typescript';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const SRC_FIELDS_DIR = path.resolve(__dirname, '../src/fields');

const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), 'opendash-field-engine-'));
fs.writeFileSync(path.join(tmpDir, 'package.json'), JSON.stringify({ type: 'module' }));

function transpileTsFile(sourcePath, name) {
  const source = fs.readFileSync(sourcePath, 'utf8')
    .replace(/(from\s+['"](?:\.{1,2}\/)+[a-zA-Z0-9_/-]+)\.(?:ts|tsx)(['"])/g, '$1.mjs$2')
    .replace(/(from\s+['"]\.\/[a-zA-Z0-9_]+)\.(?:ts|tsx)(['"])/g, '$1.mjs$2')
    .replace(/(from\s+['"]\.\.\/[a-zA-Z0-9_/-]+)\.(?:ts|tsx)(['"])/g, (m, p1, p2) => `${p1}.mjs${p2}`);
  const { outputText } = ts.transpileModule(source, {
    compilerOptions: {
      module: ts.ModuleKind.ESNext,
      target: ts.ScriptTarget.ES2022,
      isolatedModules: true,
    },
    fileName: sourcePath,
  });
  const outPath = path.join(tmpDir, `${name}.mjs`);
  fs.mkdirSync(path.dirname(outPath), { recursive: true });
  fs.writeFileSync(outPath, outputText, 'utf8');
  return pathToFileURL(outPath).href;
}

const SRC_FIELD_GROUPS_DIR = path.resolve(__dirname, '../src/features/field-groups');
fs.mkdirSync(path.join(tmpDir, 'i18n'), { recursive: true });
fs.writeFileSync(
  path.join(tmpDir, 'i18n/index.mjs'),
  'export const __ = v => v; export const N__ = v => v; export const _x = v => v;\n',
  'utf8',
);
transpileTsFile(path.resolve(__dirname, '../src/i18n/markers.ts'), 'i18n/markers');
const typesUrl = transpileTsFile(path.join(SRC_FIELDS_DIR, 'types.ts'), 'fields/types');
const colorFormatUrl = transpileTsFile(path.join(SRC_FIELDS_DIR, 'colorFormat.ts'), 'fields/colorFormat');
const iconsUrl = transpileTsFile(path.join(SRC_FIELDS_DIR, 'icons.ts'), 'fields/icons');
const helpersUrl = transpileTsFile(path.join(SRC_FIELDS_DIR, 'helpers.ts'), 'fields/helpers');
const spacingEdgesUrl = transpileTsFile(path.join(SRC_FIELDS_DIR, 'spacingEdges.ts'), 'fields/spacingEdges');
const conditionsUrl = transpileTsFile(path.join(SRC_FIELDS_DIR, 'conditions.ts'), 'fields/conditions');
const locEvalUrl = transpileTsFile(path.join(SRC_FIELD_GROUPS_DIR, 'locationRulesEvaluator.ts'), 'features/field-groups/locationRulesEvaluator');
const builderHelpersUrl = transpileTsFile(path.join(SRC_FIELD_GROUPS_DIR, 'fieldBuilderHelpers.ts'), 'features/field-groups/fieldBuilderHelpers');
const prefillUrl = transpileTsFile(path.join(SRC_FIELD_GROUPS_DIR, 'fieldGroupPrefill.ts'), 'features/field-groups/fieldGroupPrefill');
const validationUrl = transpileTsFile(path.join(SRC_FIELD_GROUPS_DIR, 'fieldGroupValidation.ts'), 'features/field-groups/fieldGroupValidation');
const editorHelpersUrl = transpileTsFile(path.resolve(__dirname, '../src/features/editor/singleEditHelpers.ts'), 'editor-helpers');
const menuMovesUrl = transpileTsFile(path.resolve(__dirname, '../src/studio/StudioMenuMoveHelpers.ts'), 'menu-moves');
const draftStoreUrl = transpileTsFile(path.resolve(__dirname, '../src/features/editor/EditorDraftStore.ts'), 'draft-store');

await import(typesUrl);
const colorFormat = await import(colorFormatUrl);
const icons = await import(iconsUrl);
const helpers = await import(helpersUrl);
const spacingEdges = await import(spacingEdgesUrl);
const conditions = await import(conditionsUrl);
const locEval = await import(locEvalUrl);
const builderHelpers = await import(builderHelpersUrl);
const prefill = await import(prefillUrl);
const fgValidation = await import(validationUrl);
const { slugFromTitle } = await import(editorHelpersUrl);
const { moveMenuSubtree, canMoveMenuSubtree } = await import(menuMovesUrl);
const { diffEditorPayload } = await import(draftStoreUrl);

after(() => {
  fs.rmSync(tmpDir, { recursive: true, force: true });
});

describe('CORE_ICONS parity', () => {
  it('matches the unique icons and SVG paths in the curated catalog', () => {
    const catalog = JSON.parse(fs.readFileSync(path.resolve(__dirname, '../../icons/catalog.json'), 'utf8'));
    assert.equal(icons.CORE_ICONS.length, Object.keys(catalog).length);
    assert.deepEqual(new Set(icons.CORE_ICON_NAMES), new Set(Object.keys(catalog)));
    for (const {name, paths} of icons.CORE_ICONS) assert.equal(paths, catalog[name].paths);
    assert.equal(icons.lookupCoreIconPaths('star')?.includes('<path'), true);
    assert.equal(icons.lookupCoreIconPaths('missing-icon'), null);
  });
});

describe('helpers.ts pure logic', () => {
  it('computes canonicalEmptyValue across all 25 data types and 3 UI layouts', () => {
    const cases = [
      [{ type: 'text', key: 'a', label: 'A' }, ''],
      [{ type: 'textarea', key: 'a', label: 'A' }, ''],
      [{ type: 'email', key: 'a', label: 'A' }, ''],
      [{ type: 'url', key: 'a', label: 'A' }, ''],
      [{ type: 'richtext', key: 'a', label: 'A' }, ''],
      [{ type: 'color', key: 'a', label: 'A' }, ''],
      [{ type: 'icon', key: 'a', label: 'A' }, ''],
      [{ type: 'date', key: 'a', label: 'A' }, ''],
      [{ type: 'datetime', key: 'a', label: 'A' }, ''],
      [{ type: 'time', key: 'a', label: 'A' }, ''],
      [{ type: 'radio_buttons', key: 'a', label: 'A' }, ''],
      [{ type: 'select', key: 'a', label: 'A' }, ''],
      [{ type: 'select', key: 'a', label: 'A', multiple: true }, []],
      [{ type: 'checkbox', key: 'a', label: 'A' }, []],
      [{ type: 'gallery', key: 'a', label: 'A' }, []],
      [{ type: 'repeater', key: 'a', label: 'A' }, []],
      [{ type: 'entry_ref', key: 'a', label: 'A' }, null],
      [{ type: 'entry_ref', key: 'a', label: 'A', multiple: true }, []],
      [{ type: 'term_ref', key: 'a', label: 'A' }, null],
      [{ type: 'term_ref', key: 'a', label: 'A', multiple: true }, []],
      [{ type: 'boolean', key: 'a', label: 'A' }, false],
      [{ type: 'group', key: 'a', label: 'A' }, {}],
      [{ type: 'spacing', key: 'a', label: 'A' }, {}],
      [{ type: 'link', key: 'a', label: 'A' }, { url: '', label: '', new_tab: false, nofollow: false }],
      [{ type: 'number', key: 'a', label: 'A' }, null],
      [{ type: 'range', key: 'a', label: 'A' }, null],
      [{ type: 'media', key: 'a', label: 'A' }, null],
      [{ type: 'secret', key: 'a', label: 'A' }, null],
      [{ type: 'tab', key: 't', label: 'T' }, null],
      [{ type: 'accordion', key: 'ac', label: 'Ac' }, null],
      [{ type: 'message', key: 'm', label: 'M' }, null],
    ];
    for (const [spec, expected] of cases) {
      assert.deepEqual(helpers.canonicalEmptyValue(spec), expected);
    }
  });

  it('skips UI-only items in initialValuesFromFields and flattenDataFields while cloning nested objects', () => {
    const specs = [
      { type: 'tab', key: 't1', label: 'General' },
      { type: 'accordion', key: 'a1', label: 'Box' },
      { type: 'message', key: 'm1', label: 'Info', body: 'Hello' },
      { type: 'text', key: 'title', label: 'Title', default: 'Default' },
      {
        type: 'group',
        key: 'card',
        label: 'Card',
        fields: [
          { type: 'boolean', key: 'visible', label: 'Visible', default: true },
          { type: 'message', key: 'sub_msg', label: 'Sub', body: 'Note' },
        ],
      },
      { type: 'accordion', key: 'a_end', label: '', endpoint: true },
    ];

    const flat = helpers.flattenDataFields(specs);
    assert.deepEqual(flat.map(f => f.key), ['title', 'card']);
    const leaves = helpers.collectLeafDataFields(specs);
    assert.deepEqual(leaves.map(f => f.key), ['title', 'visible']);

    const initDefault = helpers.initialValuesFromFields(specs);
    assert.deepEqual(initDefault, { title: 'Default', card: { visible: true } });
    assert.equal('t1' in initDefault, false);

    const saved = { card: { visible: false } };
    const merged = helpers.initialValuesFromFields(specs, saved);
    assert.deepEqual(merged, { title: 'Default', card: { visible: false } });
    merged.card.visible = true;
    assert.equal(saved.card.visible, false);
  });

  it('normalizes spacing values for padding vs negative margin and -0', () => {
    assert.deepEqual(
      helpers.normalizeSpacingValue({ top: -16, right: -0, bottom: 300, left: 8 }, 'padding'),
      { top: 0, right: 0, bottom: 256, left: 8 },
    );
    assert.equal(
      Object.is(helpers.normalizeSpacingValue({ top: -0 }, 'margin').top, -0),
      false,
    );
    assert.deepEqual(
      helpers.normalizeSpacingValue({ top: -64, right: 32, bottom: -300 }, 'margin', -256, 256),
      { top: -64, right: 32, bottom: -256 },
    );
    assert.deepEqual(
      helpers.normalizeSpacingValue({ top: -200, bottom: -300 }, 'margin'),
      { top: -128, bottom: -128 },
    );
  });

  it('formats and parses datetime across UTC, +07:00, and DST timezones', () => {
    assert.equal(
      helpers.formatDateTimeForSiteTz('2026-11-26T08:30:00Z', 'Asia/Ho_Chi_Minh'),
      '2026-11-26T15:30',
    );
    assert.equal(
      helpers.parseSiteTzToUtcIso('2026-11-26T15:30', 'Asia/Ho_Chi_Minh'),
      '2026-11-26T08:30:00Z',
    );
    // Summer EDT (-04:00) vs Winter EST (-05:00)
    assert.equal(
      helpers.parseSiteTzToUtcIso('2026-07-01T10:00', 'America/New_York'),
      '2026-07-01T14:00:00Z',
    );
    assert.equal(
      helpers.parseSiteTzToUtcIso('2026-12-01T10:00', 'America/New_York'),
      '2026-12-01T15:00:00Z',
    );
    // Rejects nonexistent calendar dates
    assert.equal(helpers.parseSiteTzToUtcIso('2026-02-30T10:00', 'UTC'), '');
  });
});

describe('conditions.ts DNF evaluation parity with Rust', () => {
  it('evaluates all 8 operators in DNF OR/AND form', () => {
    const specs = [
      { type: 'select', key: 'mode', label: 'Mode', options: [{ value: 'a', label: 'A' }, { value: 'b', label: 'B' }] },
      { type: 'number', key: 'count', label: 'Count' },
      { type: 'text', key: 'note', label: 'Note' },
      { type: 'checkbox', key: 'tags', label: 'Tags', options: [{ value: 'x', label: 'X' }] },
    ];
    const values = { mode: 'b', count: 15, note: 'keep_value', tags: ['x'] };

    assert.equal(conditions.evaluateConditions([[{ field: 'mode', op: 'eq', value: 'b' }]], specs, values, specs, values), true);
    assert.equal(conditions.evaluateConditions([[{ field: 'mode', op: 'neq', value: 'a' }]], specs, values, specs, values), true);
    assert.equal(conditions.evaluateConditions([[{ field: 'mode', op: 'in', value: ['b', 'c'] }]], specs, values, specs, values), true);
    assert.equal(conditions.evaluateConditions([[{ field: 'tags', op: 'contains', value: 'x' }]], specs, values, specs, values), true);
    assert.equal(conditions.evaluateConditions([[{ field: 'note', op: 'contains', value: 'keep' }]], specs, values, specs, values), true);
    assert.equal(conditions.evaluateConditions([[{ field: 'note', op: 'not_empty' }]], specs, values, specs, values), true);
    assert.equal(conditions.evaluateConditions([[{ field: 'count', op: 'gt', value: 10 }, { field: 'count', op: 'lt', value: 20 }]], specs, values, specs, values), true);

    // DNF OR: false group || true group => true
    assert.equal(
      conditions.evaluateConditions(
        [
          [{ field: 'mode', op: 'eq', value: 'a' }],
          [{ field: 'count', op: 'gt', value: 10 }],
        ],
        specs,
        values,
        specs,
        values,
      ),
      true,
    );

    values.note = '   ';
    assert.equal(conditions.evaluateConditions([[{ field: 'note', op: 'empty' }]], specs, values, specs, values), true);
  });

  it('compares datetime via UTC millis (.000Z vs Z) and time via seconds', () => {
    const specs = [
      { type: 'datetime', key: 'pub', label: 'Pub' },
      { type: 'time', key: 'tm', label: 'Time' },
      { type: 'date', key: 'dt', label: 'Date' },
    ];
    const values = {
      pub: '2026-11-26T10:00:00Z',
      tm: '09:30:00',
      dt: '2026-11-26',
    };

    assert.equal(conditions.evaluateConditions([[{ field: 'pub', op: 'gt', value: '2026-11-26T10:00:00.000Z' }]], specs, values, specs, values), false);
    assert.equal(conditions.evaluateConditions([[{ field: 'pub', op: 'gt', value: '2026-11-26T09:59:59.500Z' }]], specs, values, specs, values), true);
    assert.equal(conditions.evaluateConditions([[{ field: 'tm', op: 'lt', value: '09:30' }]], specs, values, specs, values), false);
    assert.equal(conditions.evaluateConditions([[{ field: 'tm', op: 'lt', value: '09:30:01' }]], specs, values, specs, values), true);
    assert.equal(conditions.evaluateConditions([[{ field: 'dt', op: 'gt', value: '2026-11-25' }]], specs, values, specs, values), true);
  });

  it('handles cascade A -> B -> C preserved values and sibling vs root scope fallback', () => {
    const rootSpecs = [
      { type: 'boolean', key: 'show_b', label: 'Show B', default: false },
      { type: 'text', key: 'b', label: 'B', conditions: [[{ field: 'show_b', op: 'eq', value: true }]] },
      { type: 'text', key: 'c', label: 'C', conditions: [[{ field: 'b', op: 'contains', value: 'keep' }]] },
    ];
    const rootValues = { show_b: false, b: 'keep_saved', c: '' };

    // B is hidden, yet C reading B still sees the preserved value
    assert.equal(conditions.evaluateConditions(rootSpecs[1].conditions, rootSpecs, rootValues, rootSpecs, rootValues), false);
    assert.equal(conditions.evaluateConditions(rootSpecs[2].conditions, rootSpecs, rootValues, rootSpecs, rootValues), true);

    // Nested child prefers same-key sibling over same-key root
    const childSpecs = [{ type: 'text', key: 'b', label: 'Child B' }];
    const childValues = { b: 'sibling_only' };
    assert.equal(
      conditions.evaluateConditions([[{ field: 'b', op: 'eq', value: 'sibling_only' }]], childSpecs, childValues, rootSpecs, rootValues),
      true,
    );
    // Child falls back to root show_b
    assert.equal(
      conditions.evaluateConditions([[{ field: 'show_b', op: 'eq', value: false }]], childSpecs, childValues, rootSpecs, rootValues),
      true,
    );
  });
});

describe('locationRulesEvaluator.ts DNF parity with Rust', () => {
  it('evaluates Content, Term, OptionsPage, EntryTaxonomy, SpecialPage, EntryId, and UserRole in OR-of-ANDs', () => {
    const contentRules = [
      [
        { param: 'content_type', op: 'eq', value: 'page' },
        { param: 'page_layout', op: 'eq', value: 'landing' },
      ],
      [
        { param: 'content_type', op: 'eq', value: 'article' },
        { param: 'entry_taxonomy', op: 'eq', value: 'category:12' },
        { param: 'user_role', op: 'eq', value: 'admin' },
      ],
    ];
    assert.equal(locEval.evaluateLocationRules(contentRules, {
      content_type: 'page',
      page_layout: 'landing',
      user_role: 'editor',
    }), true);
    assert.equal(locEval.evaluateLocationRules(contentRules, {
      content_type: 'page',
      page_layout: 'default',
      user_role: 'admin',
    }), false);
    assert.equal(locEval.evaluateLocationRules(contentRules, {
      content_type: 'article',
      entry_term_pairs: [['category', 12]],
      user_role: 'admin',
    }), true);
    assert.equal(locEval.evaluateLocationRules(contentRules, {
      content_type: 'article',
      entry_term_pairs: [['category', 12]],
      user_role: 'editor',
    }), false);
    assert.equal(locEval.evaluateLocationRules(
      [[{ param: 'special_page', op: 'eq', value: 'homepage' }, { param: 'entry_id', op: 'neq', value: '99' }]],
      { content_type: 'page', special_page: 'homepage', entry_id: 5, user_role: 'editor' },
    ), true);
    assert.equal(locEval.evaluateLocationRules(
      [[{ param: 'taxonomy_term', op: 'eq', value: 'all' }]],
      { taxonomy_term: 'genre', user_role: 'editor' },
    ), true);
    assert.equal(locEval.evaluateLocationRules(
      [[{ param: 'options_page', op: 'eq', value: 'custom:company_info' }]],
      { options_page: 'custom:company_info', user_role: 'editor' },
    ), true);
  });

  it('infers domains, detects admin-only restriction, and serializes options safely', () => {
    assert.equal(builderHelpers.inferDomainFromLocation([[{ param: 'taxonomy_term', op: 'eq', value: 'category' }]]), 'term');
    assert.equal(builderHelpers.inferDomainFromLocation([[{ param: 'options_page', op: 'eq', value: 'site_global' }]]), 'options_page');
    assert.equal(builderHelpers.isLocationRestrictedToAdminOnly([
      [{ param: 'content_type', op: 'eq', value: 'post' }, { param: 'user_role', op: 'eq', value: 'admin' }],
    ]), true);
    assert.equal(builderHelpers.isLocationRestrictedToAdminOnly([
      [{ param: 'content_type', op: 'eq', value: 'post' }, { param: 'user_role', op: 'eq', value: 'admin' }],
      [{ param: 'content_type', op: 'eq', value: 'page' }],
    ]), false);
    const parsed = builderHelpers.parseSelectOptions('red|Red\nblue|Blue|star');
    assert.deepEqual(parsed, [{ value: 'red', label: 'Red' }, { value: 'blue', label: 'Blue', icon: 'star' }]);
    assert.equal(builderHelpers.serializeSelectOptions(parsed), 'red|Red\nblue|Blue|star');
  });
});

describe('Admin safety regressions', () => {
  it('preserves Vietnamese d and produces stable leading-digit slugs', () => {
    assert.equal(slugFromTitle('Đánh giá 2026'), 'danh-gia-2026');
    assert.equal(slugFromTitle('2026 Roadmap'), 'item-2026-roadmap');
    assert.equal(slugFromTitle('2026 Roadmap'), slugFromTitle('2026 Roadmap'));
    assert.equal(builderHelpers.snakeKeyFromLabel('Đánh giá'), 'danh_gia');
  });
  it('moves a complete sibling subtree without orphaning nested items', () => {
    const rows = [
      { localKey: 'a', parentLocalKey: null }, { localKey: 'aa', parentLocalKey: 'a' },
      { localKey: 'aaa', parentLocalKey: 'aa' }, { localKey: 'b', parentLocalKey: null },
      { localKey: 'bb', parentLocalKey: 'b' },
    ];
    const moved = moveMenuSubtree(rows, 0, 1);
    assert.deepEqual(moved.map(row => row.localKey), ['b', 'bb', 'a', 'aa', 'aaa']);
    assert.deepEqual(moved.map(row => row.parentLocalKey), [null, 'b', null, 'a', 'aa']);
    assert.deepEqual(moveMenuSubtree(moved, 2, -1), rows);
    assert.equal(canMoveMenuSubtree(rows, 1, -1), false);
  });
  it('tracks timestamp-only drafts and allocates unique maximum-length field keys', () => {
    const baseline = { values: {}, cleared_fields: [] };
    assert.deepEqual(diffEditorPayload(baseline, { ...baseline, custom_updated_at: '2026-01-01 12:00:00' }), ['custom_updated_at']);
    const key = 'x'.repeat(64);
    const copy = builderHelpers.uniqueFieldKey(key, [{ key }]);
    assert.equal(copy.length, 64);
    assert.notEqual(copy, key);
    assert.notEqual(builderHelpers.uniqueFieldKey(key, [{ key }, { key: copy }]), copy);
  });
});

describe('Field group prefill & validation (S05)', () => {
  it('builds and validates safe attach-field-group hashes', () => {
    const hash = prefill.buildAttachFieldGroupHash('options_page', 'custom:brand_config');
    assert.equal(hash, '#/content-structure/field-groups/new?param=options_page&value=custom%3Abrand_config');
    assert.deepEqual(prefill.parseFieldGroupPrefillFromHash(hash), {
      param: 'options_page',
      value: 'custom:brand_config',
    });
    assert.equal(prefill.parseFieldGroupPrefillFromHash('#/content-structure/field-groups/new?param=user_role&value=admin'), null);
    assert.equal(prefill.parseFieldGroupPrefillFromHash('#/content-structure/field-groups/new?param=content_type&value=../evil'), null);
  });

  it('collects per-field validation tabs and paths across root & nested fields', () => {
    const res = fgValidation.validateFieldGroupForm({
      title: 'Specs',
      localKey: 'specs_fg',
      domain: 'content',
      adminOnlyLocation: false,
      location: [[{ param: 'content_type', op: 'eq', value: 'post' }]],
      fields: [
        { key: 'num', label: 'Num', type: 'number', min: 20, max: 10 },
        { key: 'css', label: 'Css', type: 'color', css_var: 'bad_var' },
        { key: 'grp', label: 'Group', type: 'group', fields: [{ key: '', label: '', type: 'text' }] },
      ],
    });
    assert.equal(res.firstPath, '0');
    assert.equal(res.fieldErrors['0']?.tab, 'validation');
    assert.equal(res.fieldErrors['1']?.tab, 'presentation');
    assert.equal(res.fieldErrors['2.0']?.tab, 'general');
  });
});

import { matrix, fixture } from './field-control-matrix.mjs';
it('covers the exact block control matrix, including nested selects and non-persisted UI', () => {
  const types = 'text textarea richtext email url link date time datetime number range boolean select radio_buttons checkbox media gallery icon entry_ref term_ref color spacing group repeater tab accordion message'.split(' ');
  const expected = types.map(t => t+'/single/static/base');
  for (const t of ['number','range','select','radio_buttons','spacing']) expected.push(t+'/single/static/responsive');
  for (const t of ['select','entry_ref','term_ref']) expected.push(t+'/many/static/base');
  expected.push('select/single/content_types/base','select/many/content_types/base');
  assert.deepEqual(matrix.map(c=>c.id).sort(),expected.sort());
  assert.equal(new Set(matrix.map(c=>c.path)).size,37);
  assert.equal(fixture.filter(f=>!['accordion','tab','message'].includes(f.type)).length,32);
  for (const c of matrix) assert.equal(c.expected===undefined,c.operation==='navigate');
});

it('distinguishes fallback, legacy values and resettable device overrides', () => {
  const state = helpers.responsiveState;
  assert.equal(state(undefined,'mobile',0).source,'default');
  assert.equal(state(undefined,'tablet').source,'unset');
  assert.equal(state(0,'mobile',1).source,'shared');
  assert.equal(state({top:0},'mobile').source,'shared');
  const raw = {desktop:4,tablet:0,mobile:null};
  assert.deepEqual(state(raw,'mobile'),{source:'tablet',current:0,afterReset:raw,canReset:false});
  assert.deepEqual(state(raw,'desktop').afterReset,{desktop:4});
  assert.equal(state({mobile:0},'mobile').afterReset,undefined);
  assert.equal(state({tablet:12},'desktop',10).current,10);
  assert.equal(state({tablet:12},'desktop').afterReset,undefined);
  assert.deepEqual(state({desktop:4,mobile:4},'mobile').afterReset,{desktop:4});
  assert.equal(state({desktop:4,mobile:4},'mobile').source,'own');
  assert.deepEqual(raw,{desktop:4,tablet:0,mobile:null});
});

const typed = await import(transpileTsFile(path.join(SRC_FIELDS_DIR, 'typedValues.ts'), 'fields/typedValues'));
it('preserves unfinished numbers and separates empty, zero, bounds and decimal steps', () => {
  const parse = raw => typed.parseTypedNumber(raw, {min:-1, max:3, step:0.1});
  for (const bad of ['-', '.', '1.', '1.01', '1e', 'Infinity', '-2', '4', '0x10']) assert.equal(parse(bad), undefined);
  assert.equal(parse(''), null);
  assert.equal(parse('0'), 0);
  assert.equal(parse('-0,5'), -0.5);
  assert.equal(parse('0.3'), 0.3);
  assert.equal(parse('3'), 3);
  assert.equal(typed.parseTypedNumber('1.25', {min:1.05,step:0.1}), 1.25);
});
it('accepts site paths, anchors, phone and mail links and rejects invalid URLs and email', () => {
  for (const s of ['/danh-mục', '#main', '#', 'https://example.org', 'mailto:a@b.org', 'tel:+84111']) assert.ok(typed.validFieldUrl(s),s);
  for (const s of ['//host','/a/../b','javascript:foo','https://a:b@host','mailto:a@b','tel:abc','/a b']) assert.ok(!typed.validFieldUrl(s),s);
  for (const s of ['a@b.c', 'a@b', 'a..b@example.org', 'a@b-.org']) assert.ok(!typed.validFieldEmail(s),s);
  assert.ok(typed.validFieldEmail('hello+news@example.org'));
});
it('rejects a skipped wall time and round-trips repeated times using the established offset policy', () => {
  const zone = 'America/New_York';
  assert.equal(helpers.parseSiteTzToUtcIso('2026-03-08T02:30',zone),'');
  const repeated = '2026-11-01T01:30';
  assert.equal(helpers.formatDateTimeForSiteTz(helpers.parseSiteTzToUtcIso(repeated,zone),zone),repeated);
  assert.equal(helpers.parseSiteTzToUtcIso('2026-12-01T00:00:01','Asia/Ho_Chi_Minh'),'2026-11-30T17:00:01Z');
});

describe('nested field errors', () => {
  it('keeps paths across nested moves, identical copies, deletion, undo and ambiguous names', async () => {
    for (const name of ['rowIdentity', 'fieldErrors']) transpileTsFile(path.join(SRC_FIELDS_DIR, name + '.ts'), name);
    const { errorSnapshot } = await import(pathToFileURL(path.join(tmpDir, 'fieldErrors.mjs')));
    const { identifyRows, rowIds } = await import(pathToFileURL(path.join(tmpDir, 'rowIdentity.mjs')));
    const title = { type: 'text', key: 'title' };
    const inner = { type: 'repeater', key: 'items', fields: [title] };
    const fields = [{ type: 'repeater', key: 'sets', fields: [inner] },
      { type: 'group', key: 'hero', fields: [title, {type:'text',key:'unique'}] }];
    const items = [{title:'T'}, {title:'T'}];
    const sets = [{items}, {items:structuredClone(items)}];
    const resolve = errorSnapshot(fields, {sets});
    const moved = identifyRows([...items].reverse(), [...rowIds(items)].reverse());
    const current = {sets:identifyRows([sets[1], {items:moved}], [...rowIds(sets)].reverse())};
    const errors = {'sets[0].items[1].title':'Check',title:'Ambiguous',unique:'Fallback'};
    const result = resolve(errors,current);
    assert.deepEqual({...result.messages},{'sets[1].items[0].title':'Check','hero.unique':'Fallback'});
    assert.deepEqual(result.form,['Ambiguous']);
    assert.equal(resolve(errors,{sets}).messages['sets[0].items[1].title'],'Check');
    const removed = {sets:identifyRows([{items:[]}], [rowIds(sets)[0]])};
    assert.equal(resolve(errors,removed).messages['sets[0].items'],'Check');
    assert.deepEqual({...resolve({unique:'A','hero.unique':'B'},current).messages},{'hero.unique':'B'});
  });
});
it('keeps shared widgets independent from the Studio inspector', () => {
  for (const folder of ['widgets','controls']) {
    for (const file of fs.readdirSync(path.join(SRC_FIELDS_DIR,folder))) {
      if (!/\.tsx?$/.test(file)) continue;
      const source = fs.readFileSync(path.join(SRC_FIELDS_DIR,folder,file),'utf8');
      assert.doesNotMatch(source,/from ['"][^'"]*builder\/StudioFieldControls/,file);
    }
  }
});

describe('BX04 spacingEdges.ts partial-side & collapsed Spacing group', () => {
  it('patches partial sides without zeroing siblings, keeps 0 vs unset distinct, and promotes flat -> responsive only for narrower viewports', () => {
    assert.deepEqual(spacingEdges.patchSpacingBox(undefined, { top: 20 }), { top: 20 });
    assert.deepEqual(spacingEdges.patchSpacingBox({ top: 20 }, { bottom: 0 }), { top: 20, bottom: 0 });
    assert.deepEqual(spacingEdges.patchSpacingBox({ top: 20, bottom: 0 }, { top: undefined }), { bottom: 0 });
    assert.equal(spacingEdges.patchSpacingBox({ bottom: 0 }, { bottom: undefined }), undefined);

    // Desktop edit on flat value keeps flat shape; mobile edit promotes flat -> { desktop, mobile }.
    assert.deepEqual(spacingEdges.patchResponsiveSpacingBox({ top: 16 }, 'desktop', { top: 24 }), { top: 24 });
    assert.deepEqual(
      spacingEdges.patchResponsiveSpacingBox({ top: 16 }, 'mobile', { top: 20 }),
      { desktop: { top: 16 }, mobile: { top: 20 } },
    );
    assert.deepEqual(
      spacingEdges.patchResponsiveSpacingBox({ desktop: { top: 16 }, mobile: { top: 20 } }, 'mobile', undefined),
      { desktop: { top: 16 } },
    );

    // Inherited per-side resolution and mixed-value detection.
    assert.deepEqual(
      spacingEdges.resolveSpacingInheritedBox({ desktop: { top: 16, left: 8 }, tablet: { top: 0 } }, 'mobile'),
      { top: 0, left: 8 },
    );
    assert.equal(spacingEdges.hasMixedDefinedValues([16, 8, 16, 16]), true);
    assert.equal(spacingEdges.hasMixedDefinedValues([16, undefined, 16, 16]), true);
    assert.equal(spacingEdges.hasMixedDefinedValues([16, 16, 16, 16]), false);
  });

  it('normalizes Section Gap / spacing-only accordions into one collapsed Spacing accordion while preserving mixed accordions', () => {
    const sectionFields = [
      { key: 'surface', type: 'select', label: 'Surface' },
      { key: 'od_fs_acc_1', type: 'accordion', label: 'Gap', open_by_default: true },
      { key: 'padding', type: 'spacing', property: 'padding', label: 'Padding' },
      { key: 'margin', type: 'spacing', property: 'margin', label: 'Margin' },
      { key: 'od_fs_end_1', type: 'accordion', label: '', endpoint: true },
    ];
    const normalized = spacingEdges.normalizeStudioSpacingGroups(sectionFields, 'Spacing');
    assert.equal(normalized.filter(f => f.type === 'accordion' && !f.endpoint).length, 1);
    assert.equal(normalized[1].key, spacingEdges.STUDIO_SPACING_ACCORDION_KEY);
    assert.equal(normalized[1].label, 'Spacing');
    assert.equal(normalized[1].open_by_default, false);

    // Preserves mixed non-spacing accordions (e.g. devices containing [padding, color]).
    const mixedFields = [
      { key: 'devices', type: 'accordion', label: 'Devices', open_by_default: true },
      { key: 'padding', type: 'spacing', property: 'padding', label: 'Padding' },
      { key: 'color', type: 'color', label: 'Color' },
    ];
    const untouched = spacingEdges.normalizeStudioSpacingGroups(mixedFields, 'Spacing');
    assert.deepEqual(untouched.map(f => f.key), ['devices', 'padding', 'color']);

    // Omits Spacing group if no spacing fields exist.
    const spacerFields = [{ key: 'height', type: 'range', label: 'Height' }];
    assert.deepEqual(spacingEdges.normalizeStudioSpacingGroups(spacerFields, 'Spacing'), spacerFields);

    // Summary reflects Unset vs configured spacing.
    assert.equal(
      spacingEdges.summarizeSpacingGroup(sectionFields, {}, 'desktop', { unset: 'Unset', padding: 'Padding', margin: 'Margin' }),
      'Unset',
    );
    assert.equal(
      spacingEdges.summarizeSpacingGroup(
        sectionFields,
        { padding: { top: 16, right: 16, bottom: 16, left: 16 }, margin: { mobile: { top: 8 } } },
        'mobile',
        { unset: 'Unset', padding: 'Padding', margin: 'Margin' },
      ),
      'Padding 16px · Margin',
    );
  });
});

describe('colorFormat.ts rgb/rgba & token helpers', () => {
  it('parses hex, rgb, and rgba into normalized rgbHex and integer alpha', () => {
    assert.deepEqual(colorFormat.parseColorHexAlpha('#abc'), { rgbHex: '#aabbcc', alpha: 255 });
    assert.deepEqual(colorFormat.parseColorHexAlpha('#1f1f1f40'), { rgbHex: '#1f1f1f', alpha: 64 });
    assert.deepEqual(colorFormat.parseColorHexAlpha('rgb(15, 23, 42)'), { rgbHex: '#0f172a', alpha: 255 });
    assert.deepEqual(colorFormat.parseColorHexAlpha('rgba(31, 31, 31, 0.25)'), { rgbHex: '#1f1f1f', alpha: 64 });
    assert.deepEqual(colorFormat.parseColorHexAlpha('RGBA(0,0,0,.5)'), { rgbHex: '#000000', alpha: 128 });
    assert.equal(colorFormat.parseColorHexAlpha('rgb (0, 0, 0)'), null);
    assert.equal(colorFormat.parseColorHexAlpha('var(--od-token-primary)'), null);
  });

  it('validates all 9 tokens, rgb/rgba bounds, and allowAlpha gating', () => {
    for (const tok of colorFormat.ALLOWED_COLOR_TOKENS) {
      assert.equal(colorFormat.isValidColorInput(tok, false), true, tok);
    }
    assert.equal(colorFormat.ALLOWED_COLOR_TOKENS.length, 9);
    assert.equal(colorFormat.isValidColorInput('transparent', false), true);
    assert.equal(colorFormat.isValidColorInput('currentColor', false), true);
    assert.equal(colorFormat.isValidColorInput('rgb(1, 2, 3)', false), true);
    assert.equal(colorFormat.isValidColorInput('rgba(31, 31, 31, 0.25)', true), true);
    assert.equal(colorFormat.isValidColorInput('rgba(31, 31, 31, 0.25)', false), false);
    assert.equal(colorFormat.isValidColorInput('#123456aa', true), true);
    assert.equal(colorFormat.isValidColorInput('#123456aa', false), false);
    assert.equal(colorFormat.isValidColorInput('var(--od-token-unknown)', true), false);
    assert.equal(colorFormat.isValidColorInput('rgb (1, 2, 3)', true), false);
    assert.equal(colorFormat.isValidColorInput(' rgba(1, 2, 3, 0.5)', true), false);
    assert.equal(colorFormat.isValidColorInput('rgba(1, 2, 3, 1.2)', true), false);
  });
});
