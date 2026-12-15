import { createContext, useContext, useLayoutEffect, useRef, useState } from 'react';

type Groups = Record<string, boolean>;
type Position = { groups: Groups; scrollTop: number };
export const FieldUiSession = createContext<Map<string, Position> | null>(null);

/** The provider owns the document, auth scope and locale. Preview width is deliberately not a key. */
export function useFieldUiState(key?: string) {
  const cache = useContext(FieldUiSession);
  const surface = useRef<HTMLDivElement>(null);
  const [openAccordions, setOpenAccordions] = useState<Groups>(() =>
    (key && cache?.get(key)?.groups) || {});
  const groups = useRef(openAccordions);
  useLayoutEffect(() => { groups.current = openAccordions; }, [openAccordions]);
  useLayoutEffect(() => {
    const scroll = surface.current?.closest<HTMLElement>('[data-studio-field-scroll]');
    if (!key || !cache || !scroll) return;
    const position = cache.get(key);
    if (position) scroll.scrollTop = position.scrollTop;
    return () => {
      cache.delete(key);
      cache.set(key, { groups: groups.current, scrollTop: scroll.scrollTop });
      const oldest = cache.keys().next();
      if (cache.size > 100 && !oldest.done) cache.delete(oldest.value);
    };
  }, [key, cache]);
  return { surface, openAccordions, setOpenAccordions };
}

type Incomplete = { baseline: string | number; text: string };
export const IncompleteFields = createContext<Map<string, Incomplete> | null>(null);
export const FieldScope = createContext('');
export const FieldPath = createContext('');

/** Only used by spacing and color. Keep partial text out of the document and undo stack. */
export function useFieldText(baseline: string | number, slot: string, disabled: boolean) {
  const store = useContext(IncompleteFields);
  const scope = useContext(FieldScope);
  const path = useContext(FieldPath);
  const key = JSON.stringify([scope, path, slot]);
  const cache = scope && path ? store : null;
  const [local, setLocal] = useState<{ key: string; record: Incomplete | null } | null>(null);
  const record = cache ? cache.get(key) : local?.key === key ? local.record : undefined;
  const text = !disabled && record?.baseline === baseline ? record.text : null;
  useLayoutEffect(() => {
    if (record && text === null) {
      cache?.delete(key);
      setLocal(null);
    }
  }, [cache, key, record, text]);
  function update(next: string | null) {
    if (next === null) {
      cache?.delete(key);
      // A restored draft can exist before this instance has any local state.
      setLocal({ key, record: null });
    } else {
      const record = { baseline, text: next };
      cache?.set(key, record);
      setLocal({ key, record });
    }
  }
  return [text, update] as const;
}
