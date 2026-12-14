import { useCallback, useEffect, useMemo, useState } from 'react';
import {
  getAdminDesignTokens,
  saveAdminDesignTokens,
  type AdminDesignTokensSnapshot,
  type DesignTokenGroup,
  type ThemeDesignTokens,
} from '../api/designTokens.ts';
import { readThemeFile, saveThemeFile } from '../api/themeEditor.ts';
import { __ } from '../i18n/index.tsx';

export const DESIGN_TOKEN_GROUPS: readonly DesignTokenGroup[] = [
  'colors',
  'fonts',
  'radii',
  'spacing',
  'shadows',
];

export const COMMERCE_FOCUS_TOKEN_KEYS: Array<{ group: DesignTokenGroup; key: string }> = [
  { group: 'colors', key: 'primary' },
  { group: 'colors', key: 'primary-text' },
  { group: 'colors', key: 'surface' },
  { group: 'colors', key: 'text' },
  { group: 'radii', key: 'button' },
  { group: 'radii', key: 'card' },
];

export function compactDesignTokens(tokens: ThemeDesignTokens): ThemeDesignTokens {
  const out: ThemeDesignTokens = {};
  for (const group of DESIGN_TOKEN_GROUPS) {
    const entries = Object.entries(tokens[group] ?? {}).filter(
      ([k, v]) => k.trim().length > 0 && typeof v === 'string' && v.trim().length > 0,
    );
    if (entries.length > 0) {
      out[group] = Object.fromEntries(entries);
    }
  }
  return out;
}

export function mergeDesignTokens(
  base: ThemeDesignTokens | undefined,
  overrideTokens: ThemeDesignTokens | undefined,
): ThemeDesignTokens {
  const merged: ThemeDesignTokens = {};
  for (const group of DESIGN_TOKEN_GROUPS) {
    const nextGroup = {
      ...(base?.[group] ?? {}),
      ...(overrideTokens?.[group] ?? {}),
    };
    if (Object.keys(nextGroup).length > 0) {
      merged[group] = nextGroup;
    }
  }
  return merged;
}

function stableTokensJson(tokens: ThemeDesignTokens): string {
  const normalized: Record<string, Record<string, string>> = {};
  for (const group of DESIGN_TOKEN_GROUPS) {
    const map = tokens[group];
    if (!map) continue;
    const keys = Object.keys(map).filter(k => map[k]?.trim()).sort();
    if (keys.length === 0) continue;
    normalized[group] = {};
    for (const k of keys) normalized[group][k] = map[k];
  }
  return JSON.stringify(normalized);
}

export function countDesignTokenEntries(tokens: ThemeDesignTokens): number {
  let count = 0;
  for (const group of DESIGN_TOKEN_GROUPS) {
    count += Object.keys(tokens[group] ?? {}).length;
  }
  return count;
}

export function useStudioDesignTokens(input: {
  csrfToken: string | null;
  themeRevision: number;
  onApiError: (err: unknown, fallback: string) => void;
  onSavedThemeFile?: () => void;
}) {
  const { csrfToken, themeRevision, onApiError, onSavedThemeFile } = input;
  const [saved, setSaved] = useState<AdminDesignTokensSnapshot | null>(null);
  const [overrideDraft, setOverrideDraft] = useState<ThemeDesignTokens>({});
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const reload = useCallback(async (signal?: AbortSignal) => {
    setLoading(true);
    setError(null);
    try {
      const snap = await getAdminDesignTokens(signal);
      if (signal?.aborted) return;
      setSaved(snap);
      setOverrideDraft(compactDesignTokens(snap.override_tokens));
    } catch (err) {
      if (signal?.aborted) return;
      const fallback = __('Could not load design tokens.');
      setError(err instanceof Error ? err.message : fallback);
      onApiError(err, fallback);
    } finally {
      if (!signal?.aborted) setLoading(false);
    }
  }, [onApiError]);

  useEffect(() => {
    const controller = new AbortController();
    void reload(controller.signal);
    return () => controller.abort();
  }, [reload, themeRevision]);

  const effectiveDraft = useMemo(
    () => mergeDesignTokens(saved?.base_tokens, overrideDraft),
    [saved?.base_tokens, overrideDraft],
  );

  const dirty = useMemo(
    () => stableTokensJson(overrideDraft) !== stableTokensJson(saved?.override_tokens ?? {}),
    [overrideDraft, saved?.override_tokens],
  );

  const hasAnyOverrides = useMemo(
    () => countDesignTokenEntries(overrideDraft) > 0,
    [overrideDraft],
  );

  const setToken = useCallback((group: DesignTokenGroup, key: string, value: string | null) => {
    setOverrideDraft(prev => {
      const next: ThemeDesignTokens = { ...prev };
      const groupMap = { ...(next[group] ?? {}) };
      if (value === null || value.trim() === '') {
        delete groupMap[key];
      } else {
        groupMap[key] = value;
      }
      if (Object.keys(groupMap).length === 0) {
        delete next[group];
      } else {
        next[group] = groupMap;
      }
      return next;
    });
  }, []);

  const patchTokens = useCallback((patch: ThemeDesignTokens) => {
    setOverrideDraft(prev => {
      const next: ThemeDesignTokens = { ...prev };
      for (const group of DESIGN_TOKEN_GROUPS) {
        const additions = patch[group];
        if (!additions) continue;
        next[group] = { ...(next[group] ?? {}), ...additions };
      }
      return compactDesignTokens(next);
    });
  }, []);

  const resetAllOverrides = useCallback(() => {
    setOverrideDraft({});
  }, []);

  const resetCommerceOverrides = useCallback(() => {
    setOverrideDraft(prev => {
      const next: ThemeDesignTokens = { ...prev };
      for (const { group, key } of COMMERCE_FOCUS_TOKEN_KEYS) {
        if (!next[group]) continue;
        const copy = { ...next[group] };
        delete copy[key];
        if (Object.keys(copy).length === 0) {
          delete next[group];
        } else {
          next[group] = copy;
        }
      }
      return next;
    });
  }, []);

  const discard = useCallback(() => {
    setOverrideDraft(compactDesignTokens(saved?.override_tokens ?? {}));
  }, [saved?.override_tokens]);

  const syncVersion = useCallback((version: number) => {
    setSaved(prev => (prev ? { ...prev, version } : prev));
  }, []);

  const saveIfDirty = useCallback(async (versionOverride?: number): Promise<AdminDesignTokensSnapshot | null> => {
    if (!dirty || !csrfToken || !saved) return saved;
    const version = versionOverride ?? saved.version;
    const nextSnap = await saveAdminDesignTokens(compactDesignTokens(overrideDraft), version, csrfToken);
    setSaved(nextSnap);
    setOverrideDraft(compactDesignTokens(nextSnap.override_tokens));
    return nextSnap;
  }, [csrfToken, dirty, overrideDraft, saved]);

  const applyToThemeJson = useCallback(async (): Promise<void> => {
    if (!csrfToken || !saved?.theme_id || !saved.theme_file_writable) {
      throw new Error(__('Active theme files are read-only on disk.'));
    }
    const mergedCount = countDesignTokenEntries(effectiveDraft);
    if (mergedCount > 1000) {
      throw new Error(__('Merged design tokens exceed the maximum limit of 1000 entries.'));
    }
    const currentFile = await readThemeFile(saved.theme_id, 'theme.json');
    let parsed: Record<string, unknown>;
    try {
      parsed = JSON.parse(currentFile.content) as Record<string, unknown>;
    } catch {
      throw new Error(__('Could not parse active theme.json.'));
    }
    if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) {
      throw new Error(__('Invalid theme.json structure.'));
    }
    const nextObj = { ...parsed, design_tokens: compactDesignTokens(effectiveDraft) };
    await saveThemeFile(
      saved.theme_id,
      'theme.json',
      `${JSON.stringify(nextObj, null, 2)}\n`,
      csrfToken,
      { ifMatch: currentFile.etag },
    );
    const clearedSnap = await saveAdminDesignTokens({}, saved.version, csrfToken);
    setSaved(clearedSnap);
    setOverrideDraft({});
    onSavedThemeFile?.();
  }, [csrfToken, effectiveDraft, onSavedThemeFile, saved]);

  return {
    saved,
    overrideDraft,
    effectiveDraft,
    loading,
    error,
    dirty,
    hasAnyOverrides,
    reload,
    setToken,
    patchTokens,
    resetAllOverrides,
    resetCommerceOverrides,
    discard,
    syncVersion,
    saveIfDirty,
    applyToThemeJson,
  };
}
