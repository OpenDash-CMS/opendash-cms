import { saveAfterComposition } from '../../fields/usePendingInput.ts';
import { useEffect, useRef } from 'react';

export function useEditorSaveShortcut(saving: boolean, onSave: () => void) {
  const latest = useRef({ saving, onSave });
  latest.current = { saving, onSave };
  useEffect(() => {
    const listener = (event: KeyboardEvent) => {
      if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === 's') {
        event.preventDefault();
        if (document.querySelector('dialog[open], [role="dialog"][aria-modal="true"]') !== null) {
          return;
        }
        saveAfterComposition(event.target, () => {
          if (!latest.current.saving) latest.current.onSave();
        });
      }
    };
    window.addEventListener('keydown', listener);
    return () => window.removeEventListener('keydown', listener);
  }, []);
}
