import React, { useEffect, useRef, useState } from 'react';
import { useAdminConfirm } from '../components/AdminConfirmProvider.tsx';
import { AdminButton } from '../components/AdminPrimitives.tsx';
import { useI18n } from '../i18n/index.tsx';
import { useShellDirtyScopes } from './AdminShellContext.tsx';

export const AdminUnsavedPopover: React.FC<{
  visible: boolean;
  pageTitle: string;
  currentHash: string;
  onNavigateHash: (hash: string) => void;
}> = ({ visible, pageTitle, currentHash, onNavigateHash }) => {
  const { __ } = useI18n();
  const confirmAction = useAdminConfirm();
  const dirtyScopes = useShellDirtyScopes();
  const [open, setOpen] = useState(false);
  const [mobileTop, setMobileTop] = useState(64);
  const containerRef = useRef<HTMLDivElement | null>(null);
  const triggerRef = useRef<HTMLButtonElement | null>(null);

  useEffect(() => {
    if (!visible) setOpen(false);
  }, [visible]);

  useEffect(() => {
    if (!open) return;
    const updateAnchor = () => {
      const rect = triggerRef.current?.getBoundingClientRect();
      if (rect) {
        setMobileTop(Math.min(Math.max(Math.round(rect.bottom + 8), 48), window.innerHeight - 180));
      }
    };
    updateAnchor();
    const onPointerDown = (event: PointerEvent) => {
      if (containerRef.current && !containerRef.current.contains(event.target as Node)) {
        setOpen(false);
      }
    };
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'Escape') setOpen(false);
    };
    window.addEventListener('pointerdown', onPointerDown);
    window.addEventListener('keydown', onKeyDown);
    window.addEventListener('resize', updateAnchor);
    return () => {
      window.removeEventListener('pointerdown', onPointerDown);
      window.removeEventListener('keydown', onKeyDown);
      window.removeEventListener('resize', updateAnchor);
    };
  }, [open]);

  if (!visible) return null;

  const focusWorkspace = (targetHash: string) => {
    setOpen(false);
    if (targetHash && targetHash !== currentHash) {
      onNavigateHash(targetHash);
      return;
    }
    const main = document.getElementById('admin-main');
    const firstControl = main?.querySelector<HTMLElement>(
      'input:not([type="hidden"]):not(:disabled), textarea:not(:disabled), select:not(:disabled)',
    );
    firstControl?.focus();
    firstControl?.scrollIntoView({ behavior: 'smooth', block: 'center' });
  };

  return (
    <div ref={containerRef} className="relative">
      <button
        ref={triggerRef}
        type="button"
        data-testid="unsaved-changes-trigger"
        className="od-unsaved-label cursor-pointer transition-colors hover:bg-amber-100"
        aria-expanded={open}
        aria-haspopup="dialog"
        onClick={() => setOpen(prev => !prev)}
      >
        {__("● Unsaved changes")}
      </button>

      {open && (
        <div
          role="dialog"
          data-testid="unsaved-changes-popover"
          aria-label={__("Unsaved changes")}
          style={{ ['--od-popover-top' as string]: `${mobileTop}px` }}
          className="fixed inset-x-3 top-[var(--od-popover-top)] z-50 rounded-xl border border-zinc-200 bg-white p-3 shadow-lg sm:absolute sm:inset-x-auto sm:right-0 sm:top-full sm:z-40 sm:mt-2 sm:w-80"
        >
          <div className="mb-2 flex items-center justify-between gap-2 border-b border-zinc-100 pb-2">
            <span className="text-xs font-semibold text-zinc-950">{__("Active unsaved changes")}</span>
            <AdminButton variant="ghost" size="sm" onClick={() => setOpen(false)} aria-label={__("Close")}>
              <span aria-hidden="true">×</span>
            </AdminButton>
          </div>

          {dirtyScopes.length > 0 ? (
            <ul className="m-0 list-none space-y-2 p-0">
              {dirtyScopes.map(({ key: scopeKey, label: scopeLabel, hash: scopeHash, onDiscard }) => (
                <li key={scopeKey} className="flex items-center justify-between gap-2 rounded-lg border border-zinc-200 bg-zinc-50/70 px-2.5 py-2 text-xs">
                  <div className="min-w-0">
                    <div className="truncate font-medium text-zinc-900">{scopeLabel}</div>
                    <div className="truncate text-[11px] text-zinc-500">{scopeHash}</div>
                  </div>
                  <div className="flex shrink-0 items-center gap-1.5">
                    <AdminButton variant="secondary" size="sm" onClick={() => focusWorkspace(scopeHash)}>
                      {__("Jump to")}
                    </AdminButton>
                    {onDiscard && (
                      <AdminButton
                        variant="danger"
                        size="sm"
                        data-testid={`unsaved-discard-${scopeKey}`}
                        onClick={() => {
                          void confirmAction(__("Discard unsaved changes in {{label}}?", { label: scopeLabel })).then(ok => {
                            if (ok) {
                              onDiscard();
                              setOpen(false);
                            }
                          });
                        }}
                      >
                        {__("Discard")}
                      </AdminButton>
                    )}
                  </div>
                </li>
              ))}
            </ul>
          ) : (
            <div className="space-y-2.5 text-xs">
              <div className="flex items-center justify-between gap-2 rounded-lg border border-zinc-200 bg-zinc-50/70 px-2.5 py-2">
                <div className="min-w-0">
                  <div className="truncate font-medium text-zinc-900">{pageTitle}</div>
                  <div className="truncate text-[11px] text-zinc-500">{currentHash}</div>
                </div>
                <AdminButton variant="secondary" size="sm" onClick={() => focusWorkspace(currentHash)}>
                  {__("Jump to controls")}
                </AdminButton>
              </div>
              <p className="m-0 text-[11px] leading-relaxed text-zinc-500">
                {__("Unsaved editor drafts stay safely in memory if your session expires (401).")}
              </p>
            </div>
          )}
        </div>
      )}
    </div>
  );
};
