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
