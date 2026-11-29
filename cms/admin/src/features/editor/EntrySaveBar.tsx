import { useEffect, useRef } from 'react';
import { useI18n } from '../../i18n/index.tsx';
export function EntrySaveBar({ saving, dirty, onSave }: { saving: boolean; dirty: boolean; onSave: () => void }) {
  const { __ } = useI18n();
  const latest = useRef({ saving, onSave }); latest.current = { saving, onSave };
  useEffect(() => {
    const listener = (event: KeyboardEvent) => { if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === 's') { event.preventDefault(); if (!latest.current.saving) latest.current.onSave(); } };
    window.addEventListener('keydown', listener); return () => window.removeEventListener('keydown', listener);
  }, []);
  return <div className="sticky top-0 z-30 flex items-center justify-between gap-3 rounded-lg border border-zinc-200 bg-white/95 p-3 shadow-sm" data-testid="entry-save-bar"><span className="text-sm">{dirty ? __('Unsaved changes') : __('Saved')} · ⌘/Ctrl+S</span><button type="button" className="rounded bg-od-accent px-4 py-2 text-white disabled:opacity-50" disabled={saving} onClick={onSave}>{saving ? __('Saving…') : __('Save')}</button></div>;
}
