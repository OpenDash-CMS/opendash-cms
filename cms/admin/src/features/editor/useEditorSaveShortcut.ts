import { useEffect, useRef } from 'react';

export function useEditorSaveShortcut(saving: boolean, onSave: () => void) {
  const latest = useRef({ saving, onSave });
  latest.current = { saving, onSave };
  useEffect(() => {
    const listener = (event: KeyboardEvent) => {
      if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === 's') {
        event.preventDefault();
        if (!latest.current.saving) latest.current.onSave();
      }
    };
    window.addEventListener('keydown', listener);
    return () => window.removeEventListener('keydown', listener);
  }, []);
}
