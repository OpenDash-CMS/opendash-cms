export interface MenuMoveableItem {
  localKey: string;
  parentLocalKey: string | null;
}

export function normalizeMenuHierarchy<T extends MenuMoveableItem>(items: T[]): T[] {
  const indexByKey = new Map<string, number>();
  items.forEach((it, idx) => indexByKey.set(it.localKey, idx));
  return items.map((item, idx) => {
    if (!item.parentLocalKey) return item;
    const pIdx = indexByKey.get(item.parentLocalKey);
    if (pIdx === undefined || pIdx >= idx) {
      return { ...item, parentLocalKey: null };
    }
    return item;
  });
}

function subtreeEndIndex<T extends MenuMoveableItem>(items: readonly T[], rootIndex: number): number {
  const subtreeKeys = new Set<string>([items[rootIndex].localKey]);
  let end = rootIndex + 1;
  while (end < items.length) {
    const parentKey = items[end].parentLocalKey;
    if (!parentKey || !subtreeKeys.has(parentKey)) break;
    subtreeKeys.add(items[end].localKey);
    end += 1;
  }
  return end;
}

function findPrevSiblingIndex<T extends MenuMoveableItem>(items: readonly T[], index: number): number {
  const targetParent = items[index].parentLocalKey ?? null;
  for (let i = index - 1; i >= 0; i -= 1) {
    const curParent = items[i].parentLocalKey ?? null;
    if (curParent === targetParent) return i;
    if (targetParent !== null && items[i].localKey === targetParent) return -1;
  }
  return -1;
}

export function canMoveMenuSubtree<T extends MenuMoveableItem>(
  items: readonly T[],
  index: number,
  delta: -1 | 1,
): boolean {
  if (index < 0 || index >= items.length) return false;
  if (delta === -1) return findPrevSiblingIndex(items, index) >= 0;
  const end = subtreeEndIndex(items, index);
  if (end >= items.length) return false;
  return (items[end].parentLocalKey ?? null) === (items[index].parentLocalKey ?? null);
}

/**
 * Move an item together with all of its nested descendants (`subtree`), swapping
 * across its immediate sibling subtree so child relationships stay intact.
 */
export function moveMenuSubtree<T extends MenuMoveableItem>(
  items: T[],
  index: number,
  delta: -1 | 1,
): T[] {
  if (index < 0 || index >= items.length) return items;
  const end = subtreeEndIndex(items, index);
  const subtree = items.slice(index, end);

  if (delta === -1) {
    const prevStart = findPrevSiblingIndex(items, index);
    if (prevStart < 0) return items;
    const next = [
      ...items.slice(0, prevStart),
      ...subtree,
      ...items.slice(prevStart, index),
      ...items.slice(end),
    ];
    return normalizeMenuHierarchy(next);
  }

  if (end >= items.length) return items;
  if ((items[end].parentLocalKey ?? null) !== (items[index].parentLocalKey ?? null)) {
    return items;
  }
  const nextEnd = subtreeEndIndex(items, end);
  const next = [
    ...items.slice(0, index),
    ...items.slice(end, nextEnd),
    ...subtree,
    ...items.slice(nextEnd),
  ];
  return normalizeMenuHierarchy(next);
}
