import React, { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState } from 'react';
import type { OwnedContentTypeWithSettings } from '../api/content.ts';

export interface DirtyScopeEntry {
  key: string;
  label: string;
  hash: string;
  dirty: boolean;
  onDiscard?: () => void;
}

interface AdminShellCptContextValue {
  cptTypes: OwnedContentTypeWithSettings[];
  onNavigateHash: (hash: string) => void;
  authenticated?: boolean;
}

interface AdminShellDirtyRegistryValue {
  scopes: DirtyScopeEntry[];
  registerDirtyScope: (entry: DirtyScopeEntry) => void;
  unregisterDirtyScope: (key: string) => void;
}

const AdminShellCptContext = createContext<AdminShellCptContextValue>({
  cptTypes: [],
  onNavigateHash: (hash: string) => {
    window.location.hash = hash;
  },
});

const AdminShellDirtyRegistryContext = createContext<AdminShellDirtyRegistryValue | null>(null);

export const AdminShellProvider: React.FC<{
  cptTypes: OwnedContentTypeWithSettings[];
  onNavigateHash: (hash: string) => void;
  authenticated?: boolean;
  children: React.ReactNode;
}> = ({ cptTypes, onNavigateHash, authenticated, children }) => {
  const [scopeMap, setScopeMap] = useState<Record<string, DirtyScopeEntry>>({});

  const registerDirtyScope = useCallback((entry: DirtyScopeEntry) => {
    setScopeMap(prev => {
      const existing = prev[entry.key];
      if (
        existing &&
        existing.label === entry.label &&
        existing.hash === entry.hash &&
        existing.dirty === entry.dirty &&
        Boolean(existing.onDiscard) === Boolean(entry.onDiscard)
      ) {
        return prev;
      }
      return { ...prev, [entry.key]: entry };
    });
  }, []);

  const unregisterDirtyScope = useCallback((key: string) => {
    setScopeMap(prev => {
      if (!(key in prev)) return prev;
      const next = { ...prev };
      delete next[key];
      return next;
    });
  }, []);

  const cptValue = useMemo<AdminShellCptContextValue>(
    () => ({ cptTypes, onNavigateHash, authenticated }),
    [cptTypes, onNavigateHash, authenticated],
  );

  const scopes = useMemo(() => Object.values(scopeMap), [scopeMap]);
  const dirtyValue = useMemo<AdminShellDirtyRegistryValue>(
    () => ({ scopes, registerDirtyScope, unregisterDirtyScope }),
    [scopes, registerDirtyScope, unregisterDirtyScope],
  );

  return (
    <AdminShellCptContext.Provider value={cptValue}>
      <AdminShellDirtyRegistryContext.Provider value={dirtyValue}>
        {children}
      </AdminShellDirtyRegistryContext.Provider>
    </AdminShellCptContext.Provider>
  );
};

export function useShellCptTypes(): AdminShellCptContextValue {
  return useContext(AdminShellCptContext);
}

export function useShellAuthenticated(): boolean | undefined {
  return useContext(AdminShellCptContext).authenticated;
}

export function useShellDirtyScopes(): DirtyScopeEntry[] {
  const ctx = useContext(AdminShellDirtyRegistryContext);
  return useMemo(() => (ctx ? ctx.scopes.filter(scope => scope.dirty) : []), [ctx]);
}

export function useShellDirtyScope(entry: DirtyScopeEntry): void {
  const ctx = useContext(AdminShellDirtyRegistryContext);
  const latestOnDiscardRef = useRef(entry.onDiscard);
  latestOnDiscardRef.current = entry.onDiscard;
  const hasDiscard = Boolean(entry.onDiscard);

  useEffect(() => {
    if (!ctx) return;
    ctx.registerDirtyScope({
      key: entry.key,
      label: entry.label,
      hash: entry.hash,
      dirty: entry.dirty,
      onDiscard: hasDiscard ? () => latestOnDiscardRef.current?.() : undefined,
    });
  }, [ctx, entry.key, entry.label, entry.hash, entry.dirty, hasDiscard]);

  useEffect(() => {
    if (!ctx) return;
    return () => ctx.unregisterDirtyScope(entry.key);
  }, [ctx, entry.key]);
}
