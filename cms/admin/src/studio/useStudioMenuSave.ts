import { createContext, useCallback, useContext, useEffect, useMemo, useRef } from 'react';

type Save = () => Promise<boolean>;
export interface StudioMenuSaveController { register: (save: Save) => () => void; save: Save }
export const StudioMenuSaveContext = createContext<StudioMenuSaveController | null>(null);
export function useStudioMenuSave(): StudioMenuSaveController {
  const current = useRef<Save | null>(null);
  const register = useCallback((save: Save) => { current.current = save; return () => { if (current.current === save) current.current = null; }; }, []);
  const save = useCallback(async () => current.current ? current.current() : false, []);
  return useMemo(() => ({ register, save }), [register, save]);
}
export function useRegisteredStudioMenuSave(save: Save) {
  const controller = useContext(StudioMenuSaveContext);
  const latest = useRef(save); latest.current = save;
  useEffect(() => controller?.register(() => latest.current()), [controller]);
}
