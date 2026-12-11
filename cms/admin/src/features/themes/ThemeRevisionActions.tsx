import { PackageUpdateButton } from '../shared/PackageUpdateButton.tsx';
import { PackageUpdateNoticePill } from '../updates/UpdatesNoticeBanners.tsx';
import React, { useState } from 'react';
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

  const blocked =
    isActive || isDevTheme || revision.theme_id === 'opendash-starter' || !csrfToken || busy;
  const isFolderTheme = revision.source_kind === 'folder';
  const canDeleteFolderFromDisk =
    revision.install_generation === undefined && revision.source_kind === 'folder' && !isActive;

  const handleReload = async () => {
    if (!csrfToken || reloading) return;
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
    <div className="flex flex-wrap items-center gap-2 border-t border-zinc-200/80 pt-3">
      {primaryAction}
      {isFolderTheme && (
        <a
          href={`#/appearance/themes/editor/${encodeURIComponent(revision.theme_id)}`}
          className="inline-flex h-8 items-center justify-center rounded-md border border-zinc-300 bg-white px-2.5 text-xs font-medium text-zinc-800 no-underline transition-colors hover:border-zinc-400 hover:bg-zinc-50 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent"
          data-testid={`edit-theme-code-${revision.theme_id}`}
        >
          {__("Theme Code")}
        </a>
      )}
      {isFolderTheme && !isDevTheme && csrfToken && (
        <AdminButton
          variant="secondary"
          size="sm"
          loading={reloading}
          disabled={busy || deleting}
          onClick={() => void handleReload()}
          data-testid={`reload-theme-disk-${revision.theme_id}`}
        >
          {__("Reload from Disk")}
        </AdminButton>
      )}
      {revision.theme_id !== 'opendash-starter' && revision.theme_id !== 'opendash-storefront' && <PackageUpdateNoticePill kind="theme" packageId={revision.theme_id} />}
      {revision.install_generation !== undefined && <PackageUpdateButton kind="theme" id={revision.theme_id} generation={revision.install_generation} csrfToken={csrfToken} disabled={busy || isDevTheme} onUpdated={() => onDeleted(revision.revision_id)} onError={onError} />}
      {!isActive && revision.theme_id !== 'opendash-starter' && !isDevTheme && (
        <AdminButton
          variant="danger"
          size="sm"
          disabled={blocked || deleting}
          onClick={() => {
            setDeleteFiles(false);
            setConfirmOpen(true);
          }}
          data-testid={`delete-theme-rev-${revision.revision_id}`}
        >
          {__("Delete")}
        </AdminButton>
      )}
      <ConfirmDialog
        open={confirmOpen}
        title={__("Delete")}
        description={__("Delete {{theme}} ({{version}})? Entries and media will be preserved.", {
          theme: revision.theme_id,
          version: revision.display_version ?? revision.version,
        })}
        confirmLabel={__("Delete")}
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
              <span>{__("Also permanently delete theme folder from disk")}</span>
            </label>
            {deleteFiles ? (
              <AdminAlert tone="error" data-testid="theme-delete-files-warning">
                {__("Warning: permanently removes the theme folder and all edited template/asset files on disk. This cannot be undone.")}
              </AdminAlert>
            ) : (
              <p className="text-xs text-zinc-500">
                {__("Only the database revision is removed; files on disk and site content remain preserved.")}
              </p>
            )}
          </div>
        )}
      </ConfirmDialog>
    </div>
  );
};
