import { useEffect, useRef, useState } from 'react';
import { __ } from '../i18n/index.tsx';
import type { StudioTargetItem, StudioTemplateDocument } from '../api/studio.ts';

export function StudioSharedUsage({
  snapshot,
  targets,
  onOpen,
}: {
  snapshot: StudioTemplateDocument | null;
  targets: StudioTargetItem[];
  onOpen: (key: string) => void;
}) {
  const usage = snapshot?.parent_usage;
  const [open, setOpen] = useState(false);
  const containerRef = useRef<HTMLDivElement | null>(null);
  const triggerRef = useRef<HTMLButtonElement | null>(null);

  useEffect(() => {
    setOpen(false);
  }, [snapshot?.canonical_target_key]);

  useEffect(() => {
    if (!open) return;
    const onPointerDown = (event: PointerEvent) => {
      if (!containerRef.current?.contains(event.target as Node)) setOpen(false);
    };
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== 'Escape') return;
      event.preventDefault();
      setOpen(false);
      triggerRef.current?.focus();
    };
    document.addEventListener('pointerdown', onPointerDown);
    document.addEventListener('keydown', onKeyDown);
    return () => {
      document.removeEventListener('pointerdown', onPointerDown);
      document.removeEventListener('keydown', onKeyDown);
    };
  }, [open]);

  const triggerLabel = usage
    ? __('Shared component · {{count}} layouts', { count: usage.total })
    : __('Shared component');

  return (
    <div ref={containerRef} className="relative">
      <button
        ref={triggerRef}
        type="button"
        aria-expanded={open}
        aria-haspopup="dialog"
        data-testid="studio-shared-usage-trigger"
        onClick={() => setOpen(v => !v)}
        className="flex w-full items-center justify-between gap-2 rounded-md border border-zinc-200 bg-white px-2.5 py-1 text-left text-xs font-medium text-zinc-700 hover:bg-zinc-50 focus-visible:outline-2 focus-visible:outline-od-accent"
      >
        <span className="flex min-w-0 items-center gap-1.5">
          <svg
            viewBox="0 0 16 16"
            className="h-3.5 w-3.5 shrink-0 text-zinc-500"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.5"
            aria-hidden="true"
          >
            <rect x="2.5" y="2.5" width="4.5" height="4.5" rx="1" />
            <rect x="9" y="2.5" width="4.5" height="4.5" rx="1" />
            <rect x="2.5" y="9" width="4.5" height="4.5" rx="1" />
            <rect x="9" y="9" width="4.5" height="4.5" rx="1" />
          </svg>
          <span className="truncate">{triggerLabel}</span>
        </span>
        <svg
          viewBox="0 0 16 16"
          className={`h-3.5 w-3.5 shrink-0 text-zinc-400 transition-transform ${open ? 'rotate-180' : ''}`}
          fill="none"
          stroke="currentColor"
          strokeWidth="1.5"
          aria-hidden="true"
        >
          <path d="M4 6l4 4 4-4" strokeLinecap="round" strokeLinejoin="round" />
        </svg>
      </button>

      {open && (
        <div
          role="dialog"
          aria-label={__('Shared component')}
          data-testid="studio-shared-usage-popover"
          className="absolute left-0 right-0 top-full z-30 mt-1 rounded-lg border border-zinc-200 bg-white p-3 text-xs text-zinc-700 shadow-lg ring-1 ring-black/5"
        >
          <p className="text-zinc-600">
            {__('Shared component: saving updates every template that uses this part in the active theme.')}
          </p>
          {usage && usage.total === 0 && (
            <p className="mt-2 text-zinc-500">
              {__('Not directly referenced by any active theme layout.')}
            </p>
          )}
          {usage && usage.total > 0 && (
            <ul className="mt-2 max-h-60 space-y-1 overflow-y-auto">
              {usage.items.map(key => {
                const match = targets.find(target => target.canonical_target_key === key);
                const itemLabel = match?.part_editor?.label ?? match?.label ?? key;
                return (
                  <li key={key}>
                    <button
                      type="button"
                      className="text-left text-od-accent hover:underline"
                      onClick={() => {
                        setOpen(false);
                        onOpen(key);
                      }}
                    >
                      {itemLabel}
                    </button>
                  </li>
                );
              })}
            </ul>
          )}
          {usage && usage.total > usage.items.length && (
            <p className="mt-2 text-zinc-500">{__('Showing the first 50 uses.')}</p>
          )}
        </div>
      )}
    </div>
  );
}
