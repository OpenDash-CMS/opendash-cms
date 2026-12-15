import { useLayoutEffect, useRef, useState, type KeyboardEvent } from 'react';

// Valid edits reach onChange immediately. Incomplete text stays local to the editing session.
// Never place typed values or credentials in a shared draft, log or storage.
const pending = new Set<HTMLInputElement>();
const resumed = new Set<() => void>();
export function whenFieldsReady(callback: () => void) {
  resumed.add(callback);
  return () => { resumed.delete(callback); };
}

export function prepareFields(intent: 'save' | 'autosave' = 'save', root?: HTMLElement) {
  for (const input of pending) {
    if (!input.isConnected || input.disabled || (root && !root.contains(input))) continue;
    if (intent === 'save') input.focus();
    return false;
  }
  return true;
}

export function usePendingInput(invalid: boolean, revert: () => void) {
  const ref = useRef<HTMLInputElement>(null);
  const [composing, setComposing] = useState(false);
  const editing = composing || invalid;
  useLayoutEffect(() => {
    const input = ref.current;
    if (!editing || !input || input.disabled) return;
    pending.add(input);
    // Navigation may unmount a partially edited control without ever submitting a form.
    const scope = input.closest('[data-testid="studio-workspace"]') ?? input.form ?? input.closest('.od-field-surface');
    const guard = (event: Event) => {
      const target = event.target;
      if (input.disabled || !(target instanceof Element) || !scope?.contains(target)) return;
      if (target === input || target.closest('[data-revert-field]') || target.closest('dialog')) return;
      if (!target.closest('button, a, [role="treeitem"], [role="tab"], [type="submit"], summary, select')) return;
      event.preventDefault();
      event.stopPropagation();
      input.focus();
    };
    const warn = (event: BeforeUnloadEvent) => { event.preventDefault(); event.returnValue = true; };
    scope?.addEventListener('click', guard, true);
    window.addEventListener('beforeunload', warn);
    return () => {
      pending.delete(input);
      scope?.removeEventListener('click', guard, true);
      window.removeEventListener('beforeunload', warn);
      queueMicrotask(() => {
        if (input.isConnected && !pending.size) resumed.forEach(callback => callback());
      });
    };
  }, [editing]);

  return {
    ref,
    onCompositionStart: () => setComposing(true),
    onCompositionEnd: () => setComposing(false),
    onKeyDown: (event: KeyboardEvent<HTMLInputElement>) => {
      if (event.key === 'Escape' && !event.nativeEvent.isComposing) {
        event.stopPropagation();
        event.preventDefault();
        revert();
      }
    },
  };
}
