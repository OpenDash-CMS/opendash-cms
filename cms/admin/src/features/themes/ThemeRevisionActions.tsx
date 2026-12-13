import { PackageUpdateButton } from '../shared/PackageUpdateButton.tsx';
import { PackageUpdateNoticePill } from '../updates/UpdatesNoticeBanners.tsx';
import React, { useEffect, useRef, useState } from 'react';
import { useI18n } from '../../i18n/index.tsx';
import {
  deleteThemeRevision,
  type ThemeRevisionSummary,
} from '../../api/themes.ts';
import { reloadThemeFromDisk } from '../../api/themeEditor.ts';
import { ADMIN_CHECKBOX_CLASS, AdminAlert, AdminButton } from '../../components/AdminPrimitives.tsx';
import { ConfirmDialog } from '../../components/ConfirmDialog.tsx';

interface ThemeRevisionActionsProps {
  revision: ThemeRevisionSummary;
  isActive: boolean;
  isDevTheme: boolean;
  selectionVersion: number;
  csrfToken: string | null;
  busy: boolean;
  primaryAction?: React.ReactNode;
  onDeleted: (revisionId: string) => void;
  onError: (err: unknown) => void;
}

export const ThemeRevisionActions: React.FC<ThemeRevisionActionsProps> = ({
  revision,
  isActive,
  isDevTheme,
  selectionVersion,
  csrfToken,
  busy,
  primaryAction,
  onDeleted,
  onError,
}) => {
  const { __ } = useI18n();
  const [confirmOpen, setConfirmOpen] = useState(false);
  const [deleteFiles, setDeleteFiles] = useState(false);
  const [deleting, setDeleting] = useState(false);
  const [reloading, setReloading] = useState(false);
  const [menuOpen, setMenuOpen] = useState(false);
  const menuRef = useRef<HTMLDivElement | null>(null);

  const blocked =
    isActive || isDevTheme || revision.theme_id === 'opendash-starter' || !csrfToken || busy;
  const isFolderTheme = revision.source_kind === 'folder';
  const canDelete = !isActive && revision.theme_id !== 'opendash-starter' && !isDevTheme;
  const canDeleteFolderFromDisk =
    revision.install_generation === undefined && isFolderTheme && !isActive;
  const hasMenuActions = isFolderTheme || revision.install_generation !== undefined || canDelete;

  useEffect(() => {
    if (!menuOpen) return;
    const onPointerDown = (event: MouseEvent) => {
      if (menuRef.current && !menuRef.current.contains(event.target as Node)) {
        setMenuOpen(false);
      }
    };
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'Escape') setMenuOpen(false);
    };
    document.addEventListener('mousedown', onPointerDown);
    document.addEventListener('keydown', onKeyDown);
    return () => {
      document.removeEventListener('mousedown', onPointerDown);
      document.removeEventListener('keydown', onKeyDown);
    };
  }, [menuOpen]);

  const handleReload = async () => {
    if (!csrfToken || reloading) return;
    setMenuOpen(false);
    setReloading(true);
    try {
      await reloadThemeFromDisk(revision.theme_id, csrfToken);
      onDeleted(revision.revision_id);
    } catch (err) {
      onError(err);
    } finally {
      setReloading(false);
    }
  };

  const handleConfirmDelete = async () => {
    if (!csrfToken || deleting) return;
    setDeleting(true);
    try {
      await deleteThemeRevision(revision.theme_id, revision.revision_id, selectionVersion, csrfToken, deleteFiles);
      setDeleteFiles(false);
      setConfirmOpen(false);
      onDeleted(revision.revision_id);
    } catch (err) {
      setDeleteFiles(false);
      setConfirmOpen(false);
      onError(err);
    } finally {
      setDeleting(false);
    }
  };

  return (
    <div className="flex items-center justify-between gap-2 border-t border-zinc-200/80 pt-2.5">
      <div className="flex min-w-0 flex-wrap items-center gap-2">
        {primaryAction ?? (
          isActive ? (
            <span className="text-xs font-medium text-zinc-500">{__('Currently active')}</span>
          ) : null
        )}
        {revision.theme_id !== 'opendash-starter' && revision.theme_id !== 'opendash-storefront' && (
          <PackageUpdateNoticePill kind="theme" packageId={revision.theme_id} />
        )}
      </div>

      {hasMenuActions && (
        <div className="relative shrink-0" ref={menuRef}>
          <AdminButton
            variant="secondary"
            size="sm"
            aria-haspopup="menu"
            aria-expanded={menuOpen}
            aria-label={__('More actions')}
            data-testid={`theme-more-actions-${revision.theme_id}`}
            disabled={deleting || reloading}
            onClick={() => setMenuOpen(open => !open)}
          >
            ⋯
          </AdminButton>
          <div
            role="menu"
            className={
              menuOpen
                ? 'absolute right-0 bottom-full z-30 mb-1.5 w-48 rounded-lg border border-zinc-200 bg-white py-1 drop-shadow-md'
                : 'hidden'
            }
          >
            {isFolderTheme && (
              <a
                role="menuitem"
                href={`#/appearance/themes/editor/${encodeURIComponent(revision.theme_id)}`}
                onClick={() => setMenuOpen(false)}
                className="block w-full px-3 py-1.5 text-left text-xs text-zinc-700 no-underline transition-colors hover:bg-zinc-50 hover:text-zinc-950 focus-visible:bg-zinc-50 focus-visible:outline-none"
                data-testid={`edit-theme-code-${revision.theme_id}`}
              >
                {__('Theme Code')}
              </a>
            )}
            {isFolderTheme && !isDevTheme && csrfToken && (
              <button
                type="button"
                role="menuitem"
                disabled={busy || deleting || reloading}
                onClick={() => void handleReload()}
                className="block w-full px-3 py-1.5 text-left text-xs text-zinc-700 transition-colors hover:bg-zinc-50 hover:text-zinc-950 disabled:cursor-not-allowed disabled:opacity-50"
                data-testid={`reload-theme-disk-${revision.theme_id}`}
              >
                {reloading ? __('Reloading…') : __('Reload from Disk')}
              </button>
            )}
            {revision.install_generation !== undefined && (
              <div
                role="none"
                className="[&_button]:h-auto [&_button]:w-full [&_button]:justify-start [&_button]:rounded-none [&_button]:px-3 [&_button]:py-1.5 [&_button]:text-xs [&_button]:font-normal [&_button]:text-zinc-700 [&_button:hover]:bg-zinc-50"
              >
                <PackageUpdateButton
                  kind="theme"
                  id={revision.theme_id}
                  generation={revision.install_generation}
                  csrfToken={csrfToken}
                  variant="ghost"
                  disabled={busy || isDevTheme}
                  onUpdated={() => {
                    setMenuOpen(false);
                    onDeleted(revision.revision_id);
                  }}
                  onError={(err) => {
                    setMenuOpen(false);
                    onError(err);
                  }}
                />
              </div>
            )}
            {canDelete && (
              <button
                type="button"
                role="menuitem"
                disabled={blocked || deleting}
                onClick={() => {
                  setMenuOpen(false);
                  setDeleteFiles(false);
                  setConfirmOpen(true);
                }}
                className="block w-full px-3 py-1.5 text-left text-xs text-rose-700 transition-colors hover:bg-rose-50 disabled:cursor-not-allowed disabled:opacity-50"
                data-testid={`delete-theme-rev-${revision.revision_id}`}
              >
                {__('Delete')}
              </button>
            )}
          </div>
        </div>
      )}

      <ConfirmDialog
        open={confirmOpen}
        title={__('Delete')}
        description={__('Delete {{theme}} ({{version}})? Entries and media will be preserved.', {
          theme: revision.theme_id,
          version: revision.display_version ?? revision.version,
        })}
        confirmLabel={__('Delete')}
        tone="danger"
        busy={deleting}
        testId={`confirm-delete-theme-${revision.revision_id}`}
        onCancel={() => {
          setDeleteFiles(false);
          setConfirmOpen(false);
        }}
        onConfirm={() => void handleConfirmDelete()}
      >
        {canDeleteFolderFromDisk && (
          <div className="space-y-2.5">
            <label className="flex items-start gap-2 text-xs font-medium text-zinc-800">
              <input
                type="checkbox"
                className={`${ADMIN_CHECKBOX_CLASS} mt-0.5`}
                data-testid="theme-delete-files-checkbox"
                checked={deleteFiles}
                disabled={deleting}
                onChange={e => setDeleteFiles(e.target.checked)}
              />
              <span>{__('Also permanently delete theme folder from disk')}</span>
            </label>
            {deleteFiles ? (
              <AdminAlert tone="error" data-testid="theme-delete-files-warning">
                {__('Warning: permanently removes the theme folder and all edited template/asset files on disk. This cannot be undone.')}
              </AdminAlert>
            ) : (
              <p className="text-xs text-zinc-500">
                {__('Only the database revision is removed; files on disk and site content remain preserved.')}
              </p>
            )}
          </div>
        )}
      </ConfirmDialog>
    </div>
  );
};
