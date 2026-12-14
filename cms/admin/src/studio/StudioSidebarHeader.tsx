import { metadataLabel } from '../i18n/metadata.ts';
import { useI18n } from '../i18n/index.tsx';
import React, { useEffect, useRef, useState } from 'react';
import { AdminBadge, type AdminBadgeTone } from '../components/AdminPrimitives.tsx';

export interface StudioHeaderMenuItem {
  key: string;
  label: string;
  onSelect: () => void;
  disabled?: boolean;
  danger?: boolean;
  testId?: string;
}

interface Props {
  mode: 'customizer' | 'entry';
  title: string;
  badge?: string;
  metaKey?: string;
  sourceBadge?: { label: string; tone: AdminBadgeTone } | null;
  dirty: boolean;
  saving: boolean;
  onExit: () => void;
  backLabel?: string;
  onBack?: () => void;
  canReset?: boolean;
  resetLabel?: string;
  onReset?: () => void;
  extraMenuItems?: StudioHeaderMenuItem[];
  conflict?: boolean;
  onReloadConflict?: () => void;
  onOpenRevisions?: () => void;
  revisionCount?: number | null;
}

/** Breathable Studio header with optional back arrow (Mode 1 sub-panels) and right-aligned exit button. */
export const StudioSidebarHeader: React.FC<Props> = ({
  mode, title, badge, metaKey, sourceBadge, dirty, saving, onExit, backLabel, onBack,
  canReset = false, resetLabel, onReset, extraMenuItems,
  conflict = false, onReloadConflict,
  onOpenRevisions, revisionCount = null,
}) => {
  const { __ } = useI18n();
  const [menuOpen, setMenuOpen] = useState(false);
  const triggerRef = useRef<HTMLButtonElement | null>(null);
  const menuRef = useRef<HTMLDivElement | null>(null);

  const hasOverflowActions = Boolean(
    (mode === 'entry' && onOpenRevisions) ||
    (canReset && onReset) ||
    (extraMenuItems && extraMenuItems.length > 0) ||
    (conflict && onReloadConflict),
  );

  useEffect(() => {
    if (!hasOverflowActions && menuOpen) setMenuOpen(false);
  }, [hasOverflowActions, menuOpen]);

  useEffect(() => {
    if (!menuOpen) return;
    const onPointerDown = (event: PointerEvent) => {
      if (!menuRef.current?.contains(event.target as Node) && !triggerRef.current?.contains(event.target as Node)) {
        setMenuOpen(false);
      }
    };
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        setMenuOpen(false);
        triggerRef.current?.focus();
      }
    };
    window.document.addEventListener('pointerdown', onPointerDown);
    window.document.addEventListener('keydown', onKeyDown);
    return () => {
      window.document.removeEventListener('pointerdown', onPointerDown);
      window.document.removeEventListener('keydown', onKeyDown);
    };
  }, [menuOpen]);

  return (
    <header
      className="relative flex min-h-14 shrink-0 items-center gap-2.5 border-b border-zinc-200 bg-white px-3.5 py-2.5"
      data-testid="studio-sidebar-header"
    >
      {backLabel && onBack && (
        <button
          type="button"
          onClick={onBack}
          disabled={saving}
          data-testid="studio-back-btn"
          title={backLabel}
          aria-label={backLabel}
          className="flex size-7 shrink-0 items-center justify-center rounded-md text-zinc-600 transition-colors hover:bg-zinc-100 hover:text-zinc-950 disabled:opacity-50"
        >
          <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
            <path d="m15 18-6-6 6-6" />
          </svg>
        </button>
      )}

      <div className="min-w-0 flex-1">
        <div className="flex min-w-0 items-center gap-1.5">
          <h1 className="truncate text-sm font-semibold leading-tight text-zinc-950" title={title}>
            {title}
          </h1>
          {dirty && (
            <span
              data-testid="studio-dirty-badge"
              title={__("Unsaved changes")}
              className="inline-block size-2 shrink-0 rounded-full bg-amber-500"
            />
          )}
        </div>
        {metaKey || sourceBadge ? (
          <div className="mt-0.5 flex min-w-0 items-center gap-1.5">
            {metaKey && <code className="min-w-0 truncate font-mono text-[11px] text-zinc-500">{metaKey}</code>}
            {sourceBadge && <AdminBadge tone={sourceBadge.tone}>{metadataLabel(sourceBadge, 'label', sourceBadge.label)}</AdminBadge>}
          </div>
        ) : (
          <p className="mt-0.5 truncate text-[11px] leading-tight text-zinc-500">
            {mode === 'entry' ? __("Content editor") : __("Appearance customization")}{badge ? ` · ${badge}` : ''}
          </p>
        )}
      </div>

      <div className="flex shrink-0 items-center gap-1.5">
        {hasOverflowActions && (
          <button
            ref={triggerRef}
            type="button"
            disabled={saving}
            onClick={() => setMenuOpen(open => !open)}
            data-testid="studio-more-menu-btn"
            aria-label={__("Advanced options")}
            aria-haspopup="menu"
            aria-expanded={menuOpen}
            title={__("Advanced options")}
            className="flex size-7 shrink-0 items-center justify-center rounded-md text-zinc-500 transition-colors hover:bg-zinc-100 hover:text-zinc-900 disabled:opacity-50"
          >
            <svg width="15" height="15" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
              <circle cx="5" cy="12" r="1.8" />
              <circle cx="12" cy="12" r="1.8" />
              <circle cx="19" cy="12" r="1.8" />
            </svg>
          </button>
        )}

        <button
          type="button"
          onClick={onExit}
          disabled={saving}
          data-testid="studio-exit-btn"
          title={mode === 'entry' ? __("Close Studio (return to editor)") : __("Exit Studio")}
          className="rounded-md border border-zinc-200 bg-white px-2.5 py-1.5 text-xs font-medium text-zinc-700 transition-colors hover:bg-zinc-100 hover:text-zinc-950 disabled:opacity-50"
        >
          {__("Exit")}
        </button>
      </div>

      {menuOpen && hasOverflowActions && (
        <div
          ref={menuRef}
          role="menu"
          aria-label={__("Advanced options")}
          style={{ right: 8, top: 52 }}
          className="absolute z-40 w-56 rounded-lg border border-zinc-200 bg-white p-1 shadow-lg ring-1 ring-black/5"
        >
          {mode === 'entry' && onOpenRevisions && (
            <button
              type="button"
              role="menuitem"
              disabled={saving}
              data-testid="studio-revisions-btn"
              onClick={() => {
                setMenuOpen(false);
                onOpenRevisions();
              }}
              className="flex w-full items-center justify-between gap-2 rounded px-2.5 py-1.5 text-left text-xs font-medium text-zinc-800 hover:bg-zinc-100 disabled:opacity-50"
            >
              <span>{__("Revision History")}</span>
              {revisionCount !== null && revisionCount !== undefined && (
                <span className="rounded bg-zinc-100 px-1.5 py-0.5 text-[10px] font-semibold text-zinc-700">
                  {revisionCount}
                </span>
              )}
            </button>
          )}
          {conflict && onReloadConflict && (
            <button
              type="button"
              role="menuitem"
              disabled={saving}
              onClick={() => {
                setMenuOpen(false);
                onReloadConflict();
              }}
              className="flex w-full items-center rounded px-2.5 py-1.5 text-left text-xs font-medium text-zinc-800 hover:bg-zinc-100 disabled:opacity-50"
            >
              {__("Reload latest server version")}
            </button>
          )}
          {extraMenuItems?.map(item => (
            <button
              key={item.key}
              type="button"
              role="menuitem"
              disabled={saving || item.disabled}
              data-testid={item.testId}
              onClick={() => {
                setMenuOpen(false);
                item.onSelect();
              }}
              className={`flex w-full items-center rounded px-2.5 py-1.5 text-left text-xs font-medium disabled:opacity-50 ${
                item.danger
                  ? 'text-rose-700 hover:bg-rose-50'
                  : 'text-zinc-800 hover:bg-zinc-100'
              }`}
            >
              {metadataLabel(item, 'label', item.label)}
            </button>
          ))}
          {canReset && onReset && (
            <button
              type="button"
              role="menuitem"
              disabled={saving}
              data-testid="studio-reset-btn"
              onClick={() => {
                setMenuOpen(false);
                onReset();
              }}
              className="flex w-full items-center rounded px-2.5 py-1.5 text-left text-xs font-medium text-rose-700 hover:bg-rose-50 disabled:opacity-50"
            >
              {resetLabel ?? __("Restore theme defaults")}
            </button>
          )}
        </div>
      )}
    </header>
  );
};
