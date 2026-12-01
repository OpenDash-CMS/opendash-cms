import { useEffect, useRef, useState } from 'react';
/** Histories share exactly the same ownership boundary as retained layout drafts. */
export function useStudioHistory<T>(identity: string) {
  const histories = useRef(new Map<string, { undo: { current: T[] }; redo: { current: T[] } }>());
  let history = histories.current.get(identity);
  if (!history) {
    history = { undo: { current: [] }, redo: { current: [] } };
    histories.current.set(identity, history);
  }
  const [counts, setCounts] = useState({ undo: 0, redo: 0 });
  useEffect(() => { setCounts({ undo: history.undo.current.length, redo: history.redo.current.length }); }, [identity]);
  const reset = () => { history.undo.current = []; history.redo.current = []; setCounts({ undo: 0, redo: 0 }); };
  const clear = () => { histories.current.clear(); reset(); };
  return { undoStackRef: history.undo, redoStackRef: history.redo, historyCounts: counts, setHistoryCounts: setCounts, resetHistory: reset, clearHistory: clear };
}
