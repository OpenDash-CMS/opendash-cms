import assert from 'node:assert/strict';
import test from 'node:test';
import { build } from 'esbuild';
import { fileURLToPath } from 'node:url';

const deferred = () => { let resolve, reject; const promise = new Promise((yes, no) => { resolve = yes; reject = no; }); return { promise, resolve, reject }; };
const settle = () => new Promise(resolve => setImmediate(resolve));
function runtime() {
  const state = [], effects = [], refs = [], dependencies = [], cleanups = [];
  return {
    cursor: 0, requests: [], writes: [], navigations: [], generalWrites: [],
    useState(initial) { const index = this.cursor++; if (!(index in state)) state[index] = typeof initial === 'function' ? initial() : initial; return [state[index], value => { state[index] = typeof value === 'function' ? value(state[index]) : value; }]; },
    useRef(initial) { const index = this.cursor++; return refs[index] ??= { current: initial }; },
    useEffect(callback, deps) { const index = this.cursor++; if (!dependencies[index] || deps.some((value, i) => !Object.is(value, dependencies[index][i]))) { dependencies[index] = deps; effects.push(() => { cleanups[index]?.(); cleanups[index] = callback(); }); } },
    flush() { effects.splice(0).forEach(effect => effect()); },
    read(...args) { const request = { ...deferred(), args }; this.requests.push(request); return request.promise; },
    write(...args) { const request = { ...deferred(), args }; this.writes.push(request); return request.promise; },
    render(hook, params) { this.cursor = 0; globalThis.__studioLifecycle = this; return hook(params); },
  };
}
const plugins = [{ name: 'controlled-lifecycle', setup(build) {
  build.onResolve({ filter: /^react(?:\/.*)?$/ }, args => ({ path: args.path, namespace: 'lifecycle' }));
  build.onResolve({ filter: /i18n\/index\.tsx$/ }, () => ({ path: 'i18n', namespace: 'lifecycle' }));
  build.onResolve({ filter: /api\/studio\.ts$/ }, () => ({ path: 'studio', namespace: 'lifecycle' }));
  build.onResolve({ filter: /api\/builder\.ts$/ }, () => ({ path: 'builder', namespace: 'lifecycle' }));
  build.onResolve({ filter: /api\/settings\.ts$/ }, () => ({ path: 'settings', namespace: 'lifecycle' }));
  build.onLoad({ filter: /.*/, namespace: 'lifecycle' }, args => {
    const sources = {
      i18n: 'export const __ = value => value; export const _x = value => value;',
      studio: 'export const getStudioTemplateDocument = (...args) => globalThis.__studioLifecycle.read(...args); export const getStudioTargets = async () => ({items:[]});',
      builder: 'export const putTemplateOverride = (...args) => globalThis.__studioLifecycle.write(...args);',
      settings: 'export const saveGeneralSettings = async (...args) => {globalThis.__studioLifecycle.generalWrites.push(args);return {...args[0],version:2};}; export const saveGlobalSiteOptions = async () => ({});export const saveReadingSettings = async () => ({});',
    };
    return { contents: sources[args.path] ?? 'export const createContext = (defaultValue) => ({ _currentValue: defaultValue, Provider: "Provider" });export const useContext = (ctx) => ctx?._currentValue;export const useState = (...args) => globalThis.__studioLifecycle.useState(...args);export const useRef = (...args) => globalThis.__studioLifecycle.useRef(...args);export const useEffect = (...args) => globalThis.__studioLifecycle.useEffect(...args);export const useLayoutEffect = (...args) => globalThis.__studioLifecycle.useEffect(...args);export const useMemo = (fn) => fn();export const useCallback = (fn) => fn;export const useId = () => "id";export const jsx = (type,props) => ({type,props});export const jsxs = jsx;export const Fragment = "Fragment";', loader: 'js' };
  });
} }];
async function load(name) {
  const bundle = await build({ entryPoints: [fileURLToPath(new URL('../src/studio/' + name, import.meta.url))], bundle: true, write: false, platform: 'node', format: 'esm', plugins });
  return import('data:text/javascript;base64,' + Buffer.from(bundle.outputFiles[0].text).toString('base64'));
}
const { useStudioTemplateDocument } = await load('useStudioTemplateDocument.ts');
const { useStudioTemplateScope } = await load('useStudioTemplateScope.tsx');
const { useStudioMode1Controller } = await load('useStudioMode1Controller.ts');
const doc = text => ({ schema_version: 1, blocks: [{ id: 'heading', block_id: 'core/heading', props: { text } }] });
const snapshot = (key = 'index', token = 'baseline') => ({ target: { kind: key }, canonical_target_key: key,
  active_theme_id: 'A', editable: true, document: doc('Saved'), source_token: token, own_source_token: 'own',
  version: 1, override_id: 1, region_key: 'main', references: [], effective_source: { kind: 'db_override' } });
const params = target => ({ enabled: true, authenticated: true, owner: { site: 'site', user: 1, role: 'admin', reset: 0 }, theme: 'A', target, region: 'main', locale: 'vi', revision: 1, reload: 0, onError() {} });
async function loadedDraft(r) {
  let result = r.render(useStudioTemplateDocument, params('index')); r.flush(); r.requests.at(-1).resolve(snapshot()); await settle();
  result = r.render(useStudioTemplateDocument, params('index')); result.setDocument(doc('Retained draft'));
  r.render(useStudioTemplateDocument, params('index'));
  r.render(useStudioTemplateDocument, params('archive')); r.flush(); r.requests.at(-1).resolve(snapshot('archive')); await settle();
  r.render(useStudioTemplateDocument, params('archive'));
  r.render(useStudioTemplateDocument, params('index')); r.flush();
  return r.render(useStudioTemplateDocument, params('index'));
}

test('a delayed retained-document GET cannot restore the baseline superseded by Save', async () => {
  const r = runtime(); let result = await loadedDraft(r);
  const read = r.requests.at(-1);
  const saving = result.save('csrf', 'candidate');
  r.writes.at(-1).resolve({ id: 1, version: 2, ast_json: doc('Retained draft'), source_token: 'saved-token', own_source_token: 'saved-own' });
  await saving;
  result = r.render(useStudioTemplateDocument, params('index'));
  assert.equal(result.snapshot.source_token, 'saved-token');
  read.resolve(snapshot()); await settle();
  result = r.render(useStudioTemplateDocument, params('index'));
  assert.equal(result.snapshot.source_token, 'saved-token');
  assert.equal(result.dirty, false);
});

test('a delayed component reference cannot navigate after another navigation or theme change', async () => {
  const r = runtime();
  let p = { identity: 'A', target: 'index', locale: 'vi', dirty: false, canSave: true, snapshot: snapshot(), save: async () => {}, navigate: (...args) => r.navigations.push(args), onError() {} };
  let result = r.render(useStudioTemplateScope, p); r.flush();
  const reference = { kind: 'block_ref', reference_id: 'ref', target_key: 'part:hero', node_id: 'hero', label: 'Hero' };
  result.open(reference);
  result.navigate('archive');
  p = { ...p, identity: 'B', target: 'archive' }; r.render(useStudioTemplateScope, p); r.flush();
  r.requests.at(-1).resolve({ references: [reference] }); await settle();
  assert.deepEqual(r.navigations.map(args => args[0]), ['archive']);
});

test('child-only source refresh is explicit and retains parent edits; own-source changes cannot refresh', async () => {
  const r = runtime(); let result = await loadedDraft(r);
  r.requests.at(-1).resolve({ ...snapshot('index', 'child-new'), own_source_token: 'own' }); await settle();
  result = r.render(useStudioTemplateDocument, params('index'));
  assert.equal(result.canRefreshComponentBaseline, true);
  assert.equal(result.snapshot.source_token, 'baseline');
  result.refreshComponentBaseline();
  result = r.render(useStudioTemplateDocument, params('index'));
  assert.equal(result.snapshot.source_token, 'child-new');
  assert.equal(result.document.blocks[0].props.text, 'Retained draft');
  assert.equal(result.dirty, true);
});

test('pending template validation prevents Cmd+S from writing any dirty settings', async () => {
  const r = runtime();
  const p = { active: true, isMode2: false, user: { id: 1 }, csrfToken: 'csrf', loading: false,
    savingRef: { current: false }, setSaving() {}, setConflict() {}, setStatus() {}, onApiError() {}, onNavigateHash() {},
    panel: 'templates', optionsRoute: { kind: 'root' }, selectedTarget: { target: { kind: 'index' }, canonical_target_key: 'index', entry_content_rule: 'forbidden' },
    activeThemeId: 'A', appearanceOptionsPages: [], mode1Dirty: true, localeDraftBlocked: false, hydratedPreviewLocale: 'vi', effectivePreviewLocale: 'vi',
    generalDirty: true, generalSaved: { version: 1 }, generalDraft: { site_title: 'Changed' }, setGeneralSaved() {}, setGeneralDraft() {},
    optionsState: { snapshotsByRef: {}, saveThemeOptionsIfDirty: async () => false, saveDirtyOptionsPages: async () => [] },
    templateDirty: true, templateCanSave: false, templateDoc: doc('Retained'), saveTemplateDocument: async () => { throw new Error('Unvalidated'); }, setTargets() {}, conflict: false };
  const result = r.render(useStudioMode1Controller, p);
  await result.handleSaveMode1();
  assert.equal(r.generalWrites.length, 0);
});

const { useStudioHistory } = await load('useStudioHistory.ts');
test('parent Undo and Redo survive component scope and exact theme A/B/A without sharing stacks', () => {
  const r = runtime();
  let h = r.render(useStudioHistory, 'site:actor:A:index:vi'); r.flush();
  h.undoStackRef.current.push('parent edit');
  h.redoStackRef.current.push('parent redo');
  h = r.render(useStudioHistory, 'site:actor:A:hero:vi'); r.flush();
  assert.equal(h.undoStackRef.current.length, 0);
  h.undoStackRef.current.push('hero edit');
  h = r.render(useStudioHistory, 'site:actor:B:index:vi'); r.flush();
  assert.equal(h.undoStackRef.current.length, 0);
  h = r.render(useStudioHistory, 'site:actor:A:index:vi'); r.flush();
  assert.deepEqual(h.undoStackRef.current, ['parent edit']);
  assert.deepEqual(h.redoStackRef.current, ['parent redo']);
  h.clearHistory();
  h = r.render(useStudioHistory, 'site:actor:A:hero:vi');
  assert.equal(h.undoStackRef.current.length, 0);
});

const { useStudioEntryLink } = await load('useStudioEntryLink.ts');
test('entry URLs follow publication, locale and navigation without replacing draft state', async () => {
  const app = runtime();
  const state = { authority: 'site', loadSeqRef: { current: 1 }, entryId: 2, entryTypeKey: 'page', entryLocale: 'vi', entryVersion: 4, entryPublicationStatus: 'published', enabled: true };
  const opened = { entry_id: 2, type_key: 'page', locale: 'vi', version: 4, publication_status: 'published', public_url: '/shop' };
  const view = () => app.render(useStudioEntryLink, state);
  view().setEntryLink(opened, 1);
  assert.equal(view().entryUrl, '/shop');
  for (const diff of [{ entry_id: 3 }, { type_key: 'post' }, { locale: 'en' }, { version: 3 }, { publication_status: 'draft' }, { public_url: '//other.site' }, { public_url: 'javascript:alert(1)' }]) {
    view().setEntryLink({ ...opened, ...diff }, 1);
    assert.equal(view().entryUrl, null);
  }
  const late = deferred();
  view().setEntryLink(late.promise, 1);
  view().setEntryLink(opened, 1);
  late.resolve({ ...opened, public_url: '/old' });
  await settle();
  assert.equal(view().entryUrl, '/shop');
  view().setEntryLink(Promise.reject(new Error('401')), 1);
  await settle();
  assert.equal(view().entryUrl, null);
  const pending = deferred();
  view().setEntryLink(pending.promise, 1);
  state.loadSeqRef.current++;
  pending.resolve(opened);
  await settle();
  assert.equal(view().entryUrl, null);
});
