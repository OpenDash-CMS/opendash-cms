import { useLayoutEffect, useRef, useState } from 'react';
import { getCommerceSettings } from '../../api/commerce.ts';
import { ApiClientError } from '../../api/client.ts';
import { listThemeFiles, type ThemeEditorListResponse } from '../../api/themeEditor.ts';
import { editorDraftStore as store } from '../editor/EditorDraftStore.ts';
import { __ } from '../../i18n/index.tsx';
import type { ThemeGuard } from '../../shell/useAdminDirtyNavigation.ts';
import { useCommerceStyles } from './useCommerceStyles.ts';

export interface Scope {
  owner: string;
  admin: boolean;
  guard: ThemeGuard;
  theme: string;
  csrfToken: string | null;
  onApiError: (error: unknown, fallback: string) => void;
}
interface Source { list: ThemeEditorListResponse; enabled: boolean }

async function inspect(theme: string): Promise<Source> {
  const [list, settings] = await Promise.all([listThemeFiles(theme), getCommerceSettings()]);
  if (list.theme_id !== theme) throw new Error(__('The active theme changed.'));
  return { list, enabled: settings.enabled === true };
}

function allowed(s: Source, path: string) {
  return s.enabled && s.list.is_active && s.list.editable &&
    s.list.files.some(f => f.path === path && f.editable && !f.binary);
}

export function useStoreStyleScope(scope: Scope) {
  const { owner, theme, admin, csrfToken, guard } = scope;
  const available = admin && !!csrfToken;
  const [source, setSource] = useState<Source>();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const [notice, setNotice] = useState('');
  const seq = useRef(0);
  const pending = useRef(false);
  const model = useCommerceStyles({
    owner, theme, csrfToken, run, busy, source, inspect, allowed, setSource, setNotice,
  });
  useLayoutEffect(() => {
    if (available) model.load();
    return () => { ++seq.current; pending.current = false; };
  }, [theme, owner, available]);
  useLayoutEffect(() => {
    if (model.dirty) return guard.register('storeStyles', model.discard);
  }, [model.dirty, guard, owner, theme]);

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
      const message = err instanceof Error ? err.message : __('Could not load store styles.');
      setError(message);
      if (err instanceof ApiClientError && err.status === 401) scope.onApiError(err, message);
    } finally {
      if (serial === seq.current) { pending.current = false; setBusy(false); }
    }
  }

  return { model, error, notice, busy, source };
}
