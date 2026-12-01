import { useState, useRef } from 'react';
import { __ } from '../i18n/index.tsx';
const clamp = (width: number) => Math.max(280, Math.min(480, Math.round(width)));
export function useStudioSidebarWidth() {
  const [width, setWidth] = useState(() => { try { const saved = Number(localStorage.getItem('opendash.studio.sidebar-width')); return saved ? clamp(saved) : 320; } catch { return 320; } });
  return { width, setWidth: (next: number) => { const value = clamp(next); setWidth(value); try { localStorage.setItem('opendash.studio.sidebar-width', String(value)); } catch { /* preference only */ } } };
}
export function StudioSidebarResize({ width, onChange, onResizingChange }: { width: number; onChange: (width: number) => void; onResizingChange?: (resizing: boolean) => void }) {
  const start = useRef<{ x: number; width: number } | null>(null);
  return <div role="separator" aria-label={__('Resize Studio sidebar')} aria-orientation="vertical" aria-valuemin={280} aria-valuemax={480} aria-valuenow={width}
    tabIndex={0} data-testid="studio-sidebar-resizer" className="hidden w-1 shrink-0 cursor-col-resize touch-none bg-zinc-200 hover:bg-sky-400 focus:bg-sky-400 md:block"
    onPointerDown={event => { start.current = { x: event.clientX, width }; event.currentTarget.setPointerCapture(event.pointerId); onResizingChange?.(true); event.preventDefault(); }}
    onPointerMove={event => { if (start.current) onChange(start.current.width + event.clientX - start.current.x); }}
    onPointerUp={() => { start.current = null; onResizingChange?.(false); }} onPointerCancel={() => { start.current = null; onResizingChange?.(false); }}
    onKeyDown={event => { if (event.key === 'ArrowLeft' || event.key === 'ArrowRight') { event.preventDefault(); onChange(width + (event.key === 'ArrowLeft' ? -10 : 10)); } }} />;
}
