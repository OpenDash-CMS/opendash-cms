import { useState } from 'react';
import { ApiClientError } from '../api/client.ts';
import { readThemeFile, saveThemeFile, type ThemeEditorListResponse } from '../api/themeEditor.ts';
import { useAdminConfirm } from '../components/AdminConfirmProvider.tsx';
import { editorDraftStore as store } from '../features/editor/EditorDraftStore.ts';
import { __ } from '../i18n/index.tsx';
import { changeKey, normalized, patchStyleTokens, readStyleTokens, styleKeys, type Changes, type StyleKey } from './commerceStyleTokens.ts';

type Source = {list: ThemeEditorListResponse; enabled: boolean};
type Scope = {
  owner: string | null | undefined;
  theme: string | null;
  csrfToken: string | null;
  run: (task: (valid: () => boolean, epoch: number) => Promise<void>) => Promise<void>;
  busy: boolean;
  source?: Source;
  inspect: (theme: string) => Promise<Source>;
  allowed: (source: Source, path: string) => boolean;
  setSource: (source: Source) => void;
  setNotice: (text: string) => void;
  onSaved?: () => void;
};
type FileState = {
  original: string;
  etag: string;
  changes: Changes;
  tokens: ReturnType<typeof readStyleTokens>['tokens'];
  blocked?: boolean;
  saved?: boolean;
  pending?: { content: string; etag?: string; active?: boolean; warnings?: string[] };
};

const path = 'theme.json';
const conflict = () => new Error(__('This file changed elsewhere. Copy your draft before reloading.'));
function decode(content: string, theme: string) {
  try {
    const data = readStyleTokens(content);
    if (data.theme === theme) return data.tokens;
  } catch { /* No partial edits on malformed files. */ }
  throw new Error(__('Cannot safely edit this theme.json. Check its theme ID, JSON structure and duplicate keys.'));
}

export function useCommerceStyles(scope: Scope) {
  const {owner, theme, csrfToken, busy, source, run, setSource, setNotice} = scope;
  const confirm = useAdminConfirm();
  const key = JSON.stringify([owner, theme, path]);
  const [file, setFile] = useState<FileState>();
  const dirty = !!file && Object.keys(file.changes).length > 0;
  const available = !!(owner && theme && csrfToken && source && scope.allowed(source, path));
  const locked = !available || busy || !!file?.blocked;
  const invalid = styleKeys.some(k => {
    const value = file?.changes[k];
    return typeof value === 'string' && !normalized(k, value);
  });
  const canSave = dirty && !invalid && !locked;

  function discard() {
    store.clearStyles(key);
    setFile(undefined);
  }

  function load() {
    if (!theme || !owner || !csrfToken || (!file && !available)) return;
    void run(async (valid, epoch) => {
      if (dirty && !await confirm(__('Discard unsaved store styles?'))) return;
      if (!valid()) return;
      const before = await scope.inspect(theme);
      if (!valid()) return;
      setSource(before);
      if (!scope.allowed(before, path)) throw new Error(__('Store styles are no longer editable.'));
      const read = await readThemeFile(theme, path);
      if (!valid()) return;
      if (!read.editable || read.path !== path || !read.etag ||
          !before.list.files.some(f => f.path === path && f.etag === read.etag)) throw conflict();
      const recovery = file ? undefined : store.restoreStyles(key, epoch);
      const original = recovery?.original ?? read.content;
      const tokens = decode(original, theme);
      const etag = recovery?.etag ?? read.etag;
      const changes: Changes = recovery ? JSON.parse(recovery.draft) : {};
      if (file) store.clearStyles(key);
      const blocked = etag !== read.etag || original !== read.content;
      setFile({original, tokens, etag, changes, blocked});
      if (blocked) throw conflict();
      if (recovery) setNotice(__('Recovered your unsaved store styles.'));
    });
  }

  function edit(field: StyleKey, value?: string | null) {
    if (!file || locked) return;
    const changes = changeKey(file.tokens, file.changes, field, value);
    if (Object.keys(changes).length) {
      store.retainStyles(key, {original: file.original, etag: file.etag, draft: JSON.stringify(changes)}, store.getSessionEpoch());
    } else store.clearStyles(key);
    setFile({...file, changes, saved: false});
    setNotice('');
  }

  async function reconcile(current: FileState, valid: () => boolean) {
    const pending = current.pending;
    if (!pending || !theme) return;
    const read = await readThemeFile(theme, path);
    if (!valid()) return;
    const after = await scope.inspect(theme);
    if (!valid()) return;
    setSource(after);
    if (read.path !== path || !read.etag || read.content !== pending.content ||
        (pending.etag && pending.etag !== read.etag) ||
        !after.list.files.some(f => f.path === path && f.etag === read.etag)) throw conflict();
    const tokens = decode(read.content, theme);
    const active = pending.active !== false && after.list.is_active && after.enabled;
    const keys = Object.keys(current.changes).join(', ');
    setNotice([__('Saved store styles.'), keys, active ? '' : __('Saved, but the store is inactive.'),
      ...(pending.warnings ?? [])].filter(Boolean).join(' '));
    setFile({original: read.content, tokens, etag: read.etag, changes: {}, saved: active,
      blocked: !active || !read.editable || !scope.allowed(after, path)});
    store.clearStyles(key);
    scope.onSaved?.();
  }

  function save() {
    if (!file || !canSave || !theme || !csrfToken) return;
    void run(async valid => {
      let content: string;
      try { content = patchStyleTokens(file.original, file.changes); }
      catch (err) {
        throw new Error(err instanceof RangeError ? __('A theme can have at most 1,000 design tokens.') : __('Check the store style values.'));
      }
      if (content === file.original || !await confirm(__('Save this theme file? Changes can appear on the live store immediately.') + ' ' + theme + '/theme.json') || !valid()) return;
      const before = await scope.inspect(theme);
      if (!valid()) return;
      setSource(before);
      if (!scope.allowed(before, path)) throw new Error(__('Store styles are no longer editable.'));
      if (!before.list.files.some(f => f.path === path && f.etag === file.etag)) {
        setFile({...file, blocked: true});
        throw conflict();
      }
      const pending: FileState = {...file, blocked: true, pending: {content}};
      try {
        const saved = await saveThemeFile(theme, path, content, csrfToken, {ifMatch: file.etag});
        if (!valid()) return;
        if (saved.path !== path || !saved.etag || saved.created) throw conflict();
        pending.pending = {content, etag: saved.etag, active: saved.is_active, warnings: saved.display_warnings ?? saved.warnings};
      } catch (err) {
        if (!valid()) return;
        if (err instanceof ApiClientError && err.status === 422) {
          if (err.diagnostic?.code === 'merged_token_limit') throw new Error(__('Theme and site together exceed 1,000 design tokens.'));
          throw err;
        }
        const rejected = err instanceof ApiClientError && [401,409,412,423].includes(err.status);
        setFile(rejected ? {...file, blocked:true} : pending);
        throw err;
      }
      setFile(pending);
      await reconcile(pending, valid);
    });
  }

  return {file, locked, busy, available, dirty, canSave, invalid, load, edit, save, discard,
    detach: () => setFile(undefined),
    check: () => { if (file?.pending) void run(valid => reconcile(file, valid)); }};
}
