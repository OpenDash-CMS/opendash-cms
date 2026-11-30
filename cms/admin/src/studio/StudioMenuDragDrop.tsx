import { useId, type DragEvent } from 'react';
import { moveMenuSubtree, type MenuMoveableItem } from './StudioMenuMoveHelpers.ts';

/** Reorder sibling subtrees without changing parentage or losing descendants. */
export function dropMenuSubtree<T extends MenuMoveableItem>(items: T[], source: string, target: string): T[] {
  let next = items;
  const from = next.findIndex(item => item.localKey === source);
  const to = next.findIndex(item => item.localKey === target);
  if (from < 0 || to < 0 || from === to || next[from].parentLocalKey !== next[to].parentLocalKey) return items;
  const delta = from < to ? 1 : -1;
  for (let step = 0; step < items.length; step++) {
    const index = next.findIndex(item => item.localKey === source);
    const targetIndex = next.findIndex(item => item.localKey === target);
    if ((delta === 1 && index > targetIndex) || (delta === -1 && index < targetIndex)) break;
    const moved = moveMenuSubtree(next, index, delta);
    if (moved === next) break;
    next = moved;
  }
  return next;
}
export function useStudioMenuDragDrop<T extends MenuMoveableItem>(items: T[], onChange: (items: T[]) => void, disabled: boolean) {
  const scope = useId();
  const mime = 'application/x-opendash-menu';
  return (key: string) => ({
    draggable: !disabled,
    onDragStart: (event: DragEvent) => {
      if (disabled || (event.target instanceof HTMLElement && event.target.closest('input,select,textarea'))) { event.preventDefault(); return; }
      event.dataTransfer.effectAllowed = 'move'; event.dataTransfer.setData(mime, JSON.stringify({ scope, key }));
    },
    onDragOver: (event: DragEvent) => { if (!disabled && event.dataTransfer.types.includes(mime)) { event.preventDefault(); event.dataTransfer.dropEffect = 'move'; } },
    onDrop: (event: DragEvent) => {
      if (disabled) return; event.preventDefault(); event.stopPropagation();
      try { const value = JSON.parse(event.dataTransfer.getData(mime)); if (value.scope === scope && typeof value.key === 'string') onChange(dropMenuSubtree(items, value.key, key)); } catch { /* unrelated external drop */ }
    },
  });
}
