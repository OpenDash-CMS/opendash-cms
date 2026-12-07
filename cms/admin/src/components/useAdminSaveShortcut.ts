import { useEffect, useRef } from 'react';

/** Bind Ctrl+S / Cmd+S to trigger save when enabled and no native modal dialog is open. */
export function useAdminSaveShortcut(enabled: boolean, onSave: () => void): void {
  const onSaveRef = useRef(onSave);
  onSaveRef.current = onSave;

  useEffect(() => {
    if (!enabled || typeof window === 'undefined') return;
    const handleKeyDown = (event: KeyboardEvent) => {
      if (!(event.metaKey || event.ctrlKey) || event.altKey) return;
      if (event.key.toLowerCase() !== 's') return;
      if (typeof document !== 'undefined' && document.querySelector('dialog[open]')) return;
      event.preventDefault();
      onSaveRef.current();
    };
    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [enabled]);
}
