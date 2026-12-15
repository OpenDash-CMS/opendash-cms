import { useLayoutEffect, useRef, type KeyboardEvent, type PointerEvent } from 'react';

type Drag = {
  pointer: number;
  from: number;
  x: number;
  y: number;
  startX: number;
  startY: number;
  handle: HTMLButtonElement;
  list: HTMLElement;
  scroller: Element;
  target?: HTMLElement;
  frame?: number;
};

function destination(drag: Drag) {
  const hit = document.elementFromPoint(drag.x, drag.y)?.closest('li');
  return hit?.parentElement === drag.list ? hit : undefined;
}

// Move the preview only. The list stays in place until release, so undo is a single edit.
function draw(drag: Drag) {
  const { handle, scroller, x, y } = drag;
  const root = scroller === document.scrollingElement;
  const bounds = scroller.getBoundingClientRect();
  const top = root ? 0 : Math.max(0, bounds.top);
  const bottom = root ? window.innerHeight : Math.min(window.innerHeight, bounds.bottom);
  if (x >= bounds.left && x <= bounds.right && y >= top && y <= bottom) {
    if (y < top + 30) scroller.scrollTop -= 8;
    else if (y > bottom - 30) scroller.scrollTop += 8;
  }
  const slot = handle.parentElement!.getBoundingClientRect();
  handle.style.transform = 'translate(' + (x - slot.left - slot.width / 2) + 'px,' +
    (y - slot.top - slot.height / 2) + 'px) scale(.9)';
  const next = destination(drag);
  if (next !== drag.target) {
    drag.target?.removeAttribute('data-drop');
    drag.target = next;
    next?.setAttribute('data-drop', '');
  }
  drag.frame = requestAnimationFrame(() => draw(drag));
}

function release(drag: Drag) {
  if (drag.frame !== undefined) cancelAnimationFrame(drag.frame);
  drag.handle.style.removeProperty('transform');
  drag.handle.removeAttribute('data-dragging');
  drag.target?.removeAttribute('data-drop');
  if (drag.handle.hasPointerCapture(drag.pointer)) drag.handle.releasePointerCapture(drag.pointer);
}

export function useGallerySort(ids: string[], disabled: boolean, move: (from: number, to: number) => void) {
  const active = useRef<Drag | null>(null);
  const order = JSON.stringify(ids);
  function cancel() {
    const drag = active.current;
    active.current = null;
    if (drag) release(drag);
  }
  useLayoutEffect(() => {
    window.addEventListener('blur', cancel);
    return () => { window.removeEventListener('blur', cancel); cancel(); };
  }, [order, disabled]);

  return (index: number) => ({
    onPointerDown(event: PointerEvent<HTMLButtonElement>) {
      if (disabled || ids.length < 2 || !event.isPrimary || event.button !== 0 || active.current) return;
      const handle = event.currentTarget;
      const list = handle.closest('ul');
      if (!list) return;
      const scroller = list.closest('[data-studio-field-scroll], .overflow-y-auto, .overflow-auto')
        ?? document.scrollingElement ?? document.documentElement;
      handle.focus({ preventScroll: true });
      handle.setPointerCapture(event.pointerId);
      active.current = { pointer: event.pointerId, from: index, handle, list, scroller,
        startX: event.clientX, startY: event.clientY, x: event.clientX, y: event.clientY };
    },
    onPointerMove(event: PointerEvent<HTMLButtonElement>) {
      const drag = active.current;
      if (!drag || drag.pointer !== event.pointerId) return;
      drag.x = event.clientX;
      drag.y = event.clientY;
      if (drag.frame !== undefined || Math.hypot(drag.x - drag.startX, drag.y - drag.startY) < 5) return;
      drag.handle.setAttribute('data-dragging', '');
      draw(drag);
    },
    onPointerUp(event: PointerEvent<HTMLButtonElement>) {
      const drag = active.current;
      if (!drag || drag.pointer !== event.pointerId) return;
      drag.x = event.clientX;
      drag.y = event.clientY;
      const hit = drag.frame === undefined ? null : destination(drag);
      cancel();
      if (hit) move(drag.from, Array.from(drag.list.children).indexOf(hit));
    },
    onLostPointerCapture(event: PointerEvent<HTMLButtonElement>) {
      if (active.current?.pointer === event.pointerId) cancel();
    },
    onPointerCancel: cancel,
    onKeyDown(event: KeyboardEvent<HTMLButtonElement>) {
      if (active.current && event.key === 'Escape') {
        event.preventDefault();
        event.stopPropagation();
        cancel();
        return;
      }
      if (active.current || disabled || event.metaKey || event.ctrlKey || event.altKey) return;
      const next: Record<string, number> = {
        ArrowLeft: index - 1, ArrowRight: index + 1, ArrowUp: index - 3, ArrowDown: index + 3,
        Home: 0, End: ids.length - 1,
      };
      if (!Object.hasOwn(next, event.key)) return;
      event.preventDefault();
      event.stopPropagation();
      move(index, next[event.key]);
    },
  });
}
