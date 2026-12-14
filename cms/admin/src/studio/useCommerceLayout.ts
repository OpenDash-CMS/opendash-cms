import { useCommerceStyles } from './useCommerceStyles.ts';
import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { getCommerceSettings } from '../api/commerce.ts';
import { ApiClientError } from '../api/client.ts';
import { listThemeFiles, readThemeFile, saveThemeFile, type ThemeEditorListResponse } from '../api/themeEditor.ts';
import { useAdminConfirm } from '../components/AdminConfirmProvider.tsx';
import { editorDraftStore as store } from '../features/editor/EditorDraftStore.ts';
import { __ } from '../i18n/index.tsx';
import type { AuthUser } from '../types.ts';
import { coreLayout, creationPath, editLayout, form, InvalidLayout, layoutPaths, parseLayout, validateLayout, type Layout, type Operation, type Route } from './commerceLayout.ts';

interface Scope {
  siteInstanceId: string;
  user: AuthUser | null;
  authGeneration: number;
  csrfToken: string | null;
  resetToken: number;
  active: boolean;
  theme: string | null;
  locale: string;
  onApiError: (error: unknown, fallback: string) => void;
  onSavedSettingsOrTheme?: () => void;
}
interface Source { list: ThemeEditorListResponse; enabled: boolean }
interface Step { doc: Layout; selected: string }
interface FileState {
  creating?:{snapshot:string;local:boolean;html:boolean};
  route: Route;
  path: string;
  original: string;
  baseline: string;
  etag: string;
  writable: boolean;
  step: Step;
  past: Step[];
  future: Step[];
}

function describe(error: unknown) {
  if (error instanceof InvalidLayout) {
    const issues = {
      shape: __('Expected a version 1 layout with supported fields.'),
      id: __('Invalid or duplicate layout ID.'),
      bounds: __('The layout exceeds its nesting or size limit.'),
      component: __('Unexpected or repeated store component.'),
      missing: __('Required store component missing.'),
      root: __('Checkout requires one fixed form.'),
      empty: __('Groups cannot be empty.'),
      static: __('Store components cannot contain options or metadata.'),
      json: __('Invalid JSON.'),
    };
    return error.message + ' — ' + issues[error.issue];
  }
  if (error instanceof ApiClientError && error.status === 412) return __('This file changed elsewhere. Copy your draft before reloading.');
  return error instanceof Error ? error.message : __('Could not load the layout.');
}

async function inspect(theme: string): Promise<Source> {
  const [list, settings] = await Promise.all([listThemeFiles(theme), getCommerceSettings()]);
  if (list.theme_id !== theme) throw new Error(__('The active theme changed.'));
  return { list, enabled: settings.enabled === true };
}

function allowed(s: Source, path: string) {
  return s.enabled && s.list.is_active && s.list.editable &&
    s.list.files.some(f => f.path === path && f.editable && !f.binary);
}

function first(doc: Layout) {
  const n = doc.blocks[0];
  return n.block_id === form ? n.children![0].id : n.id;
}

export function useCommerceLayout(scope: Scope) {
  const { user, theme, locale, csrfToken, resetToken, authGeneration, active } = scope;
  const owner = user && JSON.stringify([scope.siteInstanceId, user.id, user.role]);
  const available = !!(active && theme && locale && csrfToken && user?.role === 'admin');
  const [open, setOpen] = useState(false);
  const [source, setSource] = useState<Source>();
  const [file, setFile] = useState<FileState>();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const [notice, setNotice] = useState('');
  const [blocked, setBlocked] = useState(false);
  const confirm = useAdminConfirm();
  const seq = useRef(0);
  const pending = useRef(false);
  const previous = useRef({ owner, resetToken });
  const styles = useCommerceStyles({
    owner, theme, csrfToken, run, busy, source, inspect, allowed, setSource, setNotice,
    onSaved: scope.onSavedSettingsOrTheme,
  });
  function target(s:Source, route:Route, local:boolean){
    const settings=s.list.commerce_create;
    if(s.enabled && s.list.editable && s.list.is_active && settings){
      return creationPath(route,locale,local,s.list.files,settings.locales);
    }
  }
  function writable(s:Source, f:FileState){
    return f.creating ? target(s,f.route,f.creating.local)===f.path && s.list.commerce_create?.snapshot===f.creating.snapshot
      : allowed(s,f.path);
  }
  const dirty = !!file?.creating || styles.dirty || !!file && file.baseline !== JSON.stringify(file.step.doc);
  const canSave = !!(file && dirty && file.writable && source && writable(source, file) && !blocked && !busy && available);

  useLayoutEffect(() => {
    if (previous.current.resetToken !== resetToken || (owner && previous.current.owner && previous.current.owner !== owner)) {
      store.clearCommerce();
    }
    previous.current = { owner: owner ?? previous.current.owner, resetToken };
    styles.detach();
    setOpen(false);
    setSource(undefined);
    setFile(undefined);
    setError('');
    setNotice('');
    pending.current = false;
    setBusy(false);
    return () => { ++seq.current; };
  }, [owner, resetToken, authGeneration, theme, locale, active, available]);

  useEffect(() => {
    if (!open) return;
    const key = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && ['s', 'z', 'y'].includes(e.key.toLowerCase())) {
        e.preventDefault();
        e.stopImmediatePropagation();
      }
    };
    const leave = (e: BeforeUnloadEvent) => { if (dirty) e.preventDefault(); };
    window.addEventListener('keydown', key, true);
    window.addEventListener('beforeunload', leave);
    return () => {
      window.removeEventListener('keydown', key, true);
      window.removeEventListener('beforeunload', leave);
    };
  }, [open, dirty]);

  async function run(task: (valid: () => boolean, epoch: number) => Promise<void>) {
    if (!available || pending.current) return;
    const serial = ++seq.current;
    const epoch = store.getSessionEpoch();
    const valid = () => serial === seq.current && epoch === store.getSessionEpoch();
    pending.current = true;
    setBusy(true);
    setError('');
    setNotice('');
    try { await task(valid, epoch); }
    catch (err) {
      if (!valid()) return;
      setError(describe(err));
      if (err instanceof ApiClientError && err.status === 401) scope.onApiError(err, describe(err));
      if (err instanceof ApiClientError && [409, 412, 423].includes(err.status)) setBlocked(true);
    } finally {
      if (serial === seq.current) { pending.current = false; setBusy(false); }
    }
  }

  function show() {
    if (!theme || !available) return;
    setOpen(true);
    void run(async valid => {
      const current = await inspect(theme);
      if (valid()) setSource(current);
    });
  }

  function ensureLoaded() {
    if (!theme || !available || source || busy) return;
    void run(async valid => {
      const current = await inspect(theme);
      if (valid()) setSource(current);
    });
  }

  function startCreate(current: Source, route: Route, local: boolean) {
    if (!theme || !owner || !current.list.commerce_create) return;
    const path = target(current, route, local);
    if (!path) return;
    const { snapshot } = current.list.commerce_create;
    const html = current.list.files.some(f => f.path === 'commerce/' + route + '.html' || f.path === 'templates/commerce/' + route + '.html');
    const key = 'create:' + path;
    const recovery = store.restoreCommerce(owner, theme, locale, key, store.getSessionEpoch());
    const doc = recovery ? parseLayout(route, recovery.draft) : coreLayout(route);
    const original = JSON.stringify(coreLayout(route));
    const stale = !!recovery && recovery.etag !== snapshot;
    const etag = recovery?.etag ?? snapshot;
    setBlocked(stale);
    setError(stale ? __('This file changed elsewhere. Copy your draft before reloading.') : '');
    setNotice(recovery ? __('Recovered your unsaved layout.') : '');
    setFile({ route, path, creating: { local, snapshot: etag, html }, original, etag, baseline: '', writable: true,
      step: { doc, selected: first(doc) }, past: [], future: [] });
    store.retainCommerce({ owner, theme, locale, path: key, original, etag, draft: JSON.stringify(doc) }, store.getSessionEpoch());
  }

  async function loadExisting(current: Source, route: Route, path: string, valid: () => boolean, epoch: number) {
    if (!theme || !owner) return;
    const entry = current.list.files.find(f => f.path === path);
    if (!entry || entry.binary) throw new Error(__('This file cannot be opened.'));
    const read = await readThemeFile(theme, path);
    if (!valid()) return;
    if (read.path !== path || !read.etag) throw new Error(__('Source changed. Reload the layout list.'));
    const original = parseLayout(route, read.content);
    const recovery = store.restoreCommerce(owner, theme, locale, path, epoch);
    const stale = !!recovery && recovery.etag !== read.etag;
    const doc = recovery ? parseLayout(route, recovery.draft) : original;
    const baseline = recovery ? parseLayout(route, recovery.original) : original;
    setFile({ route, path, original: recovery?.original ?? read.content, baseline: JSON.stringify(baseline),
      etag: recovery?.etag ?? read.etag, writable: read.editable, step: { doc, selected: first(doc) }, past: [], future: [] });
    setBlocked(stale);
    if (stale) setError(__('This file changed elsewhere. Copy your draft before reloading.'));
    else if (recovery) setNotice(__('Recovered your unsaved layout.'));
  }

  function openRoute(route: Route) {
    if (!theme || !available || !owner) return;
    setOpen(true);
    void run(async (valid, epoch) => {
      const current = await inspect(theme);
      if (!valid()) return;
      setSource(current);
      const { effective } = layoutPaths(route, locale, current.list.files);
      if (effective) {
        await loadExisting(current, route, effective, valid, epoch);
        return;
      }
      if (target(current, route, false)) {
        startCreate(current, route, false);
      }
    });
  }

  async function leave(close: boolean) {
    const serial = seq.current;
    if (pending.current || (dirty && !await confirm(styles.file ? __('Discard unsaved store styles?') : __('Discard changes to this store layout?'))) || serial !== seq.current) return;
    if (styles.file) styles.discard();
    if (file) store.clearLayout();
    setFile(undefined);
    setNotice('');
    setError('');
    setBlocked(false);
    if (close) { setOpen(false); setSource(undefined); }
    else show();
  }

  function create(route: Route, local: boolean) {
    if (!source || pending.current) return;
    startCreate(source, route, local);
  }
  function select(route: Route, path: string) {
    if (!theme || !owner || !source || layoutPaths(route, locale, source.list.files).effective !== path) return;
    void run((valid, epoch) => loadExisting(source, route, path, valid, epoch));
  }

  function update(next: FileState) {
    if (!theme || !owner || !available || pending.current || blocked || !next.writable || !source || !writable(source, next)) return;
    const draft = JSON.stringify(next.step.doc);
    if (draft === next.baseline) store.clearLayout();
    else store.retainCommerce({ owner, theme, locale, path: next.creating?'create:'+next.path:next.path, original: next.original, etag: next.etag, draft }, store.getSessionEpoch());
    setFile(next);
    setError('');
    setNotice('');
  }
  function edit(op: Operation, group?: string, count?: number) {
    if (!file) return;
    try {
      const step = editLayout(file.route, file.step.doc, file.step.selected, op, group, count);
      update({ ...file, step, past: [...file.past.slice(-49), file.step], future: [] });
    } catch (err) { setError(describe(err)); }
  }
  function history(redo: boolean) {
    if (!file) return;
    const from = redo ? 'future' : 'past';
    const to = redo ? 'past' : 'future';
    const step = file[from].at(-1);
    if (step) update({ ...file, step, [from]: file[from].slice(0, -1), [to]: [...file[to], file.step] });
  }

  function save() {
    if (!canSave || !file || !theme || !csrfToken) return;
    void run(async valid => {
      const { route, path, etag, step } = file;
      if (!await confirm(__('Save this theme file? Changes can appear on the live store immediately.') + ' ' + path) || !valid()) return;
      if(file.creating?.html && (!await confirm(__('A custom HTML template exists. JSON takes priority. Keep the HTML file and use the new layout?'))||!valid()))return;
      validateLayout(route, step.doc);
      const content = JSON.stringify(step.doc, null, 2) + '\n';
      const before = await inspect(theme);
      if (!valid()) return;
      setSource(before);
      if (!writable(before,file) || (!file.creating && layoutPaths(route, locale, before.list.files).effective !== path)) {
        setBlocked(true);
        throw new Error(__('Source changed. Reload the layout list.'));
      }
      if(file.creating)setBlocked(true);
      const saved = await saveThemeFile(theme, path, content, csrfToken, file.creating?{
        ifNoneMatch:'*',commerceCreate:[file.creating.snapshot,locale.toLowerCase(),file.creating.html?'1':'0'].join('.')
      }:{ ifMatch: etag });
      if (!valid()) return;
      setBlocked(true);
      setNotice(__('File written. Checking the active layout…'));
      const read = await readThemeFile(theme, path);
      if (!valid()) return;
      const after = await inspect(theme);
      if (!valid()) return;
      setSource(after);
      if (read.path !== path || saved.path !== path || read.etag !== saved.etag || read.content !== content ||
          !after.list.files.some(entry => entry.path === path && entry.etag === read.etag)) {
        throw new Error(__('This file changed elsewhere. Copy your draft before reloading.'));
      }
      const effective = layoutPaths(route, locale, after.list.files).effective;
      const current = saved.is_active && after.list.is_active && after.enabled && effective === path;
      if(file.creating && (!saved.created || !current))throw Error(__('File written. Check the current layout before editing.'));
      setBlocked(!current);
      setNotice([__('Saved {{path}}.', { path }), current ? '' : __('This file may not be in use.') + ' ' + (effective ?? ''),
        ...(saved.display_warnings ?? saved.warnings)].filter(Boolean).join(' '));
      setFile({ ...file, creating:undefined, original: content, baseline: JSON.stringify(step.doc), etag: read.etag, past: [], future: [], writable: read.editable });
      store.clearLayout();
      scope.onSavedSettingsOrTheme?.();
    });
  }

  return { styles, available, open, show, ensureLoaded, openRoute, create, target, source, file, busy, error, notice, dirty, canSave, select, edit, history, leave, save,
    readOnly: !!(blocked || !file?.writable || !source || !writable(source, file)),
    pick: (id: string) => { if (file && !busy) setFile({ ...file, step: { ...file.step, selected: id } }); } };
}
