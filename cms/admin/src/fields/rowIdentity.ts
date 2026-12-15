// Use immutable array versions as weak keys so undo restores identities without changing payloads.
const lists = new WeakMap<readonly unknown[], readonly string[]>();
let serial = 0;
export const newRowId = () => 'row-' + ++serial;

export function rowIds(rows: readonly unknown[]): readonly string[] {
  let ids = lists.get(rows);
  if (!ids) {
    ids = rows.map(newRowId);
    lists.set(rows, ids);
  }
  return ids;
}

export function identifyRows<T>(rows: T[], ids: readonly string[]): T[] {
  lists.set(rows, ids);
  return rows;
}

// Builder snapshots are defensive JSON copies. Only propagate IDs through exact copies,
// never compare row values (two adjacent items may be identical).
export function inheritRowIds(source: unknown, copy: unknown): void {
  if (!source || !copy || typeof source !== 'object' || typeof copy !== 'object') return;
  if (Array.isArray(source) && Array.isArray(copy)) {
    const ids = lists.get(source);
    if (ids) lists.set(copy, ids);
  }
  for (const key of Object.keys(copy)) {
    const child = (copy as Record<string, unknown>)[key];
    if (child && typeof child === 'object') inheritRowIds((source as Record<string, unknown>)[key], child);
  }
}
