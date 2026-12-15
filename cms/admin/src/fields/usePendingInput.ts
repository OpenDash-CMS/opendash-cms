import { FieldPath, FieldScope, IncompleteFields } from './fieldUiState.ts';
import { useContext, useLayoutEffect, useRef, useState, type KeyboardEvent } from 'react';

// Valid edits reach onChange immediately. Incomplete text stays local to the editing session.
// Never place typed values or credentials in a shared draft, log or storage.
type TextInput = HTMLInputElement | HTMLTextAreaElement;
const pending = new Set<TextInput>();
// Keep at most one shortcut per IME composition. Never replay a click or a publish action.
const compositions = new WeakMap<TextInput, { save?: () => void }>();
export function saveAfterComposition(target: EventTarget | null, save: () => void) {
  const session = (target instanceof HTMLInputElement || target instanceof HTMLTextAreaElement) && compositions.get(target);
  if (session) session.save = save;
  else save();
}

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

export function usePendingInput<T extends TextInput = HTMLInputElement>(invalid: boolean, revert: () => void) {
  const ref = useRef<T>(null);
  const [composing, setComposing] = useState(false);
  const session = useContext(IncompleteFields);
  const scopeKey = useContext(FieldScope);
  const path = useContext(FieldPath);
  const editing = composing || invalid;
  useLayoutEffect(() => {
    const input = ref.current;
    if (!input) return;
    setComposing(false);
    return () => { compositions.delete(input); };
  }, [session, scopeKey, path]);
  function endComposition() {
    setComposing(false);
    const input = ref.current;
    if (!input) return;
    const queued = compositions.get(input);
    if (!queued) return;
    // Wait until the browser's final input event has propagated to the owning form.
    window.setTimeout(() => {
      if (compositions.get(input) !== queued) return;
      compositions.delete(input);
      if (queued.save && input.isConnected && !input.disabled && document.activeElement === input &&
          !document.querySelector('dialog[open], [aria-modal="true"]') && prepareFields()) queued.save();
    }, 0);
  }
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
    onCompositionStart: () => {
      if (ref.current) compositions.set(ref.current, {});
      setComposing(true);
    },
    onCompositionEnd: endComposition,
    onKeyDown: (event: KeyboardEvent<T>) => {
      if (event.key === 'Escape' && !event.nativeEvent.isComposing) {
        event.stopPropagation();
        event.preventDefault();
        revert();
      }
    },
  };
}
