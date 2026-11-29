import { useRef } from 'react';

/** UI-only identities: never add metadata to a field schema or saved row. */
export function useRowUids<T extends object>(rows: readonly T[]): string[] {
  const previous = useRef<Array<{ row: T; uid: string }>>([]);
  const sequence = useRef(0);
  const used = new Set<string>();
  const next = rows.map((row, index) => {
    const existing = previous.current.find(item => item.row === row && !used.has(item.uid));
    const replaced = previous.current[index];
    const uid = existing?.uid ?? (replaced && !rows.includes(replaced.row) && !used.has(replaced.uid)
      ? replaced.uid : `row-${++sequence.current}`);
    used.add(uid);
    return { row, uid };
  });
  previous.current = next;
  return next.map(item => item.uid);
}
