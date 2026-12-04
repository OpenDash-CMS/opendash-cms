import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { after, test } from 'node:test';
import { fileURLToPath, pathToFileURL } from 'node:url';
import ts from 'typescript';
import { auditI18n, identity, parsePo, placeholders } from '../../scripts/i18n-inventory.mjs';

const root = fileURLToPath(new URL('../../../', import.meta.url));
const temp = fs.mkdtempSync(path.join(os.tmpdir(), 'od-i18n-unit-'));
after(() => fs.rmSync(temp, { recursive: true, force: true }));
fs.writeFileSync(path.join(temp, 'package.json'), '{"type":"module"}');
for (const name of ['metadata', 'metadataRefresh']) {
  const source = fs.readFileSync(path.join(root, `cms/admin/src/i18n/${name}.ts`), 'utf8').replaceAll("'./metadata.ts'", "'./metadata.mjs'");
  fs.writeFileSync(path.join(temp, `${name}.mjs`), ts.transpileModule(source, { compilerOptions: { module: ts.ModuleKind.ESNext, target: ts.ScriptTarget.ES2022 } }).outputText);
}
const m = await import(pathToFileURL(path.join(temp, 'metadata.mjs')));
const refresh = await import(pathToFileURL(path.join(temp, 'metadataRefresh.mjs')));
const dto = (labels, raw = {}) => ({ fields: [{ key: 'save', label: 'Save', default: { label: 'Save' } }], schema_token: 'same', ...raw,
  display_i18n: { locale: 'vi', catalog_version: 'v1', labels } });

test('only bound display leaves translate; authored values and serialized draft stay raw', () => {
  const data = dto({ '/fields/0/label': 'Lưu' });
  m.registerMetadataDisplay(data);
  assert.equal(m.metadataLabel(data.fields[0], 'label', data.fields[0].label), 'Lưu');
  const view = m.displayMetadata(data);
  assert.equal(view.fields[0].label, 'Lưu');
  assert.equal(view.fields[0].default.label, 'Save');
  assert.equal(data.fields[0].label, 'Save');
  assert.equal(JSON.stringify(data).includes('display_i18n'), false);
  assert.equal(m.displayMetadata(data), view, 'stable display references prevent form reinitialization');
  assert.equal(m.metadataLabel({ label: 'Save' }, 'label', 'Save'), 'Save');
});
test('escaped pointers work without translating an adjacent identical author label', () => {
  const raw = { 'a/b': { '~label': 'Save' }, label: 'Save', display_i18n: { locale: 'vi', catalog_version: 'v', labels: { '/a~1b/~0label': 'Lưu' } } };
  m.registerMetadataDisplay(raw);
  assert.equal(m.metadataLabel(raw['a/b'], '~label', raw['a/b']['~label']), 'Lưu');
  assert.equal(m.metadataLabel(raw, 'label', raw.label), 'Save');
});
test('read-only package view adapters follow source refresh without translating edited values', () => {
  const source = m.registerMetadataDisplay({ description: 'Package description', display_i18n: {locale:'vi',catalog_version:'1',labels:{'/description':'Mô tả gói'}} });
  const view = m.inheritMetadataDisplay({ description: source.description }, source);
  assert.equal(m.metadataLabel(view, 'description', view.description), 'Mô tả gói');
  m.refreshMetadataDisplay(source, m.registerMetadataDisplay({description:'Package description',display_i18n:{locale:'vi',catalog_version:'2',labels:{'/description':'Mô tả mới'}}}));
  assert.equal(m.metadataLabel(view, 'description', view.description), 'Mô tả mới');
  assert.equal(JSON.stringify(view), '{"description":"Package description"}');
  view.description = 'User edited description';
  assert.equal(m.metadataLabel(view, 'description', view.description), 'User edited description');
});
test('refresh changes only the view and removes obsolete provider bindings', () => {
  const current = m.registerMetadataDisplay(dto({ '/fields/0/label': 'Lưu' }));
  const before = JSON.stringify(current);
  const english = m.registerMetadataDisplay(dto({ '/fields/0/label': 'Save' }));
  assert.equal(m.refreshMetadataDisplay(current, english), true);
  assert.equal(m.displayMetadata(current).fields[0].label, 'Save');
  assert.equal(JSON.stringify(current), before);
  const removed = JSON.parse(before);
  assert.equal(m.refreshMetadataDisplay(current, removed), true);
  assert.equal(m.hasMetadataDisplay(current), false);
  assert.equal(m.metadataLabel(current.fields[0], 'label', 'Save'), 'Save');
});
test('dirty schema/token/order prevent refreshing pointers; requests never replace drafts', async () => {
  const current = m.registerMetadataDisplay(dto({ '/fields/0/label': 'Lưu' }));
  for (const change of [{ schema_token: 'new' }, { fields: [{ key: 'different', label: 'Save' }] }]) {
    assert.equal(m.refreshMetadataDisplay(current, m.registerMetadataDisplay(dto({ '/fields/0/label': 'Changed' }, change))), false);
    assert.equal(m.displayMetadata(current).fields[0].label, 'Save');
  }
  refresh.trackMetadataResponse('/api/admin/content-types', 'GET', current);
  await refresh.refreshMetadataResponses(async () => { throw Error('401'); });
  assert.equal(m.displayMetadata(current).fields[0].label, 'Save');
  assert.equal(refresh.isMetadataEndpoint('/api/admin/entries/post/1'), false);
});
test('saved PUT metadata snapshots refresh through GET without repeating the mutation', async () => {
  const saved = m.registerMetadataDisplay(dto({ '/fields/0/label': 'Lưu' }));
  const url = '/api/admin/plugins/example/settings';
  refresh.trackMetadataResponse(url, 'PUT', saved);
  const urls = [];
  await refresh.refreshMetadataResponses(async requested => {
    urls.push(requested);
    return m.registerMetadataDisplay(dto({ '/fields/0/label': 'Save' }));
  });
  assert.ok(urls.includes(url));
  assert.equal(m.displayMetadata(saved).fields[0].label, 'Save');
  assert.equal(saved.fields[0].label, 'Save');
});
test('unwrapped item metadata stays tracked while its raw fields are live; reordering is safe', async () => {
  let root = m.registerMetadataDisplay(dto({ '/fields/0/label': 'Lưu' }));
  const field = root.fields[0], weak = new WeakRef(root);
  const url = '/api/admin/builder/blocks';
  refresh.trackMetadataResponse(url, 'GET', { items: [root] });
  root = undefined;
  await new Promise(resolve => setImmediate(resolve));
  global.gc?.();
  assert.ok(weak.deref(), 'live raw fields retain their nonserialized provenance root');
  await refresh.refreshMetadataResponses(async requested => requested === url
    ? { items: [{ unrelated: true }, m.registerMetadataDisplay(dto({ '/fields/0/label': 'Save' }))] }
    : undefined);
  assert.equal(m.metadataLabel(field, 'label', field.label), 'Save');
  assert.equal(JSON.stringify(field), '{"key":"save","label":"Save","default":{"label":"Save"}}');
  assert.equal(Object.getOwnPropertySymbols({ ...field }).length, 0);
  // Catalog/provider withdrawal must clear the view while preserving the live root
  // for a later A/B/A reload; no raw values are retained in an external cache.
  await refresh.refreshMetadataResponses(async requested => requested === url ? { items: [JSON.parse(JSON.stringify(weak.deref()))] } : undefined);
  assert.equal(m.metadataLabel(field, 'label', field.label), 'Save');
  await new Promise(resolve => setImmediate(resolve)); global.gc?.();
  assert.ok(weak.deref());
  await refresh.refreshMetadataResponses(async requested => requested === url
    ? { items: [m.registerMetadataDisplay(dto({ '/fields/0/label': 'Lưu trở lại' }))] } : undefined);
  assert.equal(m.metadataLabel(field, 'label', field.label), 'Lưu trở lại');
});

function fixture() {
  const dir = fs.mkdtempSync(path.join(temp, 'guard-'));
  for (const p of ['cms/admin/src', 'cms/scripts', 'cms/l10n']) fs.mkdirSync(path.join(dir, p), { recursive: true });
  fs.symlinkSync(path.join(root, 'cms/admin/node_modules'), path.join(dir, 'cms/admin/node_modules'));
  fs.writeFileSync(path.join(dir, 'cms/admin/package.json'), '{}');
  fs.writeFileSync(path.join(dir, 'cms/l10n/error_codes.json'), '{"exact":[],"templates":[]}');
  fs.writeFileSync(path.join(dir, 'cms/l10n/opendash.pot'), 'msgid "Save"\nmsgstr ""\n');
  fs.writeFileSync(path.join(dir, 'cms/l10n/vi.po'), 'msgid "Save"\nmsgstr "Lưu"\n');
  const inventory = { catalogs: [{ domain: 'opendash', pot: 'cms/l10n/opendash.pot', vi: 'cms/l10n/vi.po' }], items: [] };
  const writeInventory = () => fs.writeFileSync(path.join(dir, 'cms/scripts/check-i18n-inventory.json'), JSON.stringify(inventory));
  writeInventory();
  return { dir, inventory, writeInventory, write: (p, text) => { fs.mkdirSync(path.dirname(path.join(dir, p)), { recursive: true }); fs.writeFileSync(path.join(dir, p), text); } };
}
test('guard rejects English JSX, unmarked Vietnamese metadata and unknown dynamic gettext', () => {
  for (const source of ['<button>Save</button>', '<input title="Tóm tắt" />', 'const x = __(value);']) {
    const f = fixture(); f.write('cms/admin/src/View.tsx', source);
    assert.match(auditI18n(f.dir).failures.join('\n'), /Unclassified/);
  }
  const core = fixture();
  core.write('cms/crates/opendash-core/src/content/roles/editor_panels.rs', 'fn x() { core_panel("core:seo", "seo", "Tóm tắt"); }');
  assert.match(auditI18n(core.dir).failures.join('\n'), /Unclassified unmarked-core-metadata/);
  const validator = fixture();
  validator.write('cms/crates/opendash-core/src/validation.rs', 'fn x() { return Err("New English validation message"); }');
  assert.match(auditI18n(validator.dir).failures.join('\n'), /Unclassified rust-error/);
});
test('guard requires coverage for trusted theme diagnostics and their hints', () => {
  for (const source of [
    'diag_err(path, "invalid", "New host diagnostic")',
    'bad_request_err(path, "invalid", "New host diagnostic")',
    'TemplateDiagnostic::new(path, "invalid", "New host diagnostic")',
    'ThemeValidationError::from_diag("New host diagnostic", diagnostic, error)',
    'ThemeValidationError::from_summary("New host diagnostic", error)',
    'diagnostic.with_hint("New host diagnostic")',
  ]) {
    const f = fixture(); f.write('cms/crates/opendash-server/src/theme/validation.rs', source);
    assert.match(auditI18n(f.dir).failures.join('\n'), /Unclassified rust-error/);
  }
});
test('an exact literal containing format placeholders does not prove runtime error coverage', () => {
  const f = fixture();
  f.write('cms/crates/opendash-core/src/validation.rs', 'fn x() { return Err(format!("Problem with {name}")); }');
  f.write('cms/l10n/error_codes.json', JSON.stringify({ exact: [['test.problem', 'Có lỗi {name}', 'Problem with {name}']], templates: [] }));
  assert.match(auditI18n(f.dir).failures.join('\n'), /Unclassified rust-error/);
});
test('guard rejects missing key, empty/fuzzy VI, context/plural and placeholder mismatches', () => {
  const cases = [
    ['__("Missing")', 'msgid "Save"\nmsgstr "Lưu"\n', /Missing POT/],
    ['__("Save")', 'msgid "Save"\nmsgstr ""\n', /empty/],
    ['__("Save")', '#, fuzzy\nmsgid "Save"\nmsgstr "Lưu"\n', /fuzzy/],
    ['_x("Save", "button")', 'msgid "Save"\nmsgstr "Lưu"\n', /Missing POT/],
    ['_n("Save", "Saves", n)', 'msgid "Save"\nmsgstr "Lưu"\n', /Plural mismatch/],
    ['__("Save")', 'msgid "Save"\nmsgstr "Lưu {{name}}"\n', /Placeholder mismatch/],
  ];
  for (const [src, po, pattern] of cases) { const f = fixture(); f.write('cms/admin/src/View.tsx', src); f.write('cms/l10n/vi.po', po); assert.match(auditI18n(f.dir).failures.join('\n'), pattern); }
});
test('nested package metadata requires its owning domain, authored defaults do not', () => {
  const f = fixture(); f.write('cms/examples/theme/theme.json', JSON.stringify({ theme_id: 'demo', text_domain: 'demo', fields: [{ label: 'Save', default: { label: 'Authored' } }] }));
  const r = auditI18n(f.dir);
  assert.match(r.failures.join('\n'), /Missing POT demo:/);
  assert.equal(r.candidates.some(c => c.msgid === 'Authored'), false);
});
test('finite tables require catalog membership and exact exclusions become stale after edits', () => {
  const f = fixture(); f.write('cms/admin/src/i18n/tinyMceMessages.json', '{"messages":{"Missing":"Thiếu"}}');
  assert.match(auditI18n(f.dir).failures.join('\n'), /Missing POT/);
  f.write('cms/admin/src/i18n/tinyMceMessages.json', '{"messages":{}}');
  const file = 'cms/admin/src/View.tsx'; f.write(file, '<span>px</span>');
  f.inventory.items.push({ id: identity(file, 'jsx-text', 'px'), disposition: 'technical', reason: 'CSS length unit', consumer: 'Spacing control' }); f.writeInventory();
  assert.deepEqual(auditI18n(f.dir).failures, []);
  f.write(file, '<span>New text</span>');
  assert.match(auditI18n(f.dir).failures.join('\n'), /Stale disposition/);
});
test('PO parser rejects duplicate identities and captures context/plural forms', () => {
  assert.throws(() => parsePo('msgid "x"\nmsgstr "a"\n\nmsgid "x"\nmsgstr "b"'), /Duplicate/);
  assert.deepEqual(placeholders('{{name}} {0} %1$s'), ['%1$s', '{0}', '{{name}}']);
});

test('PO entries need no blank separator; duplicate identities and next-entry flags remain visible', () => {
  const adjacent = 'msgid "Save"\nmsgstr "Lưu"\nmsgid "Delete"\nmsgstr "Xóa"';
  assert.equal(parsePo(adjacent).size, 2);
  assert.throws(() => parsePo(adjacent + '\nmsgid "Save"\nmsgstr "Khác"'), /Duplicate/);
  const contextual = parsePo(adjacent + '\n#, fuzzy\nmsgctxt "button"\nmsgid "Save"\nmsgstr "Lưu"');
  assert.equal(contextual.size, 3);
  assert.equal(contextual.get(JSON.stringify(['button', 'Save'])).fuzzy, true);
  assert.equal(contextual.get(JSON.stringify([null, 'Delete'])).fuzzy, undefined);
});
