import { PackageUpdateButton } from '../shared/PackageUpdateButton.tsx';
import React, { useState } from 'react';
import { useI18n } from '../../i18n/index.tsx';
import {
  deleteThemeRevision,
  type ThemeRevisionSummary,
} from '../../api/themes.ts';
import { reloadThemeFromDisk } from '../../api/themeEditor.ts';
import { AdminButton } from '../../components/AdminPrimitives.tsx';
import { ConfirmDialog } from '../../components/ConfirmDialog.tsx';

interface ThemeRevisionActionsProps {
  revision: ThemeRevisionSummary;
  isActive: boolean;
  isDevTheme: boolean;
  selectionVersion: number;
  csrfToken: string | null;
  busy: boolean;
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
  onDeleted,
  onError,
}) => {
  const { __ } = useI18n();
  const [confirmOpen, setConfirmOpen] = useState(false);
  const [deleteFiles, setDeleteFiles] = useState(revision.source_kind === 'folder');
  const [deleting, setDeleting] = useState(false);
  const [reloading, setReloading] = useState(false);

  const blocked =
    isActive || isDevTheme || revision.theme_id === 'opendash-starter' || !csrfToken || busy;
  const isFolderTheme = revision.source_kind === 'folder';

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
      setConfirmOpen(false);
      onDeleted(revision.revision_id);
    } catch (err) {
      setConfirmOpen(false);
      onError(err);
    } finally {
      setDeleting(false);
    }
  };

  return (
    <div className="flex flex-wrap items-center gap-2 pt-1">
      {isFolderTheme && (
        <a
          href={`#/appearance/themes/editor/${encodeURIComponent(revision.theme_id)}`}
          className="inline-flex h-8 items-center justify-center rounded-md border border-zinc-300 bg-white px-2.5 text-xs font-medium text-zinc-800 hover:border-zinc-400 hover:bg-zinc-50"
          data-testid={`edit-theme-code-${revision.theme_id}`}
        >
          {__("Edit Code")}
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
      {revision.install_generation !== undefined && <PackageUpdateButton kind="theme" id={revision.theme_id} generation={revision.install_generation} csrfToken={csrfToken} disabled={busy || isDevTheme} onUpdated={() => onDeleted(revision.revision_id)} onError={onError} />}
      {!isActive && revision.theme_id !== 'opendash-starter' && !isDevTheme && (
        <AdminButton
          variant="secondary"
          size="sm"
          disabled={blocked || deleting}
          onClick={() => setConfirmOpen(true)}
          data-testid={`delete-theme-rev-${revision.revision_id}`}
        >
          {__("Delete")}
        </AdminButton>
      )}
      {revision.install_generation === undefined && revision.source_kind === 'folder' && !isActive && (
        <label className="inline-flex items-center gap-1 text-xs text-zinc-600">
          <input
            type="checkbox"
            checked={deleteFiles}
            onChange={e => setDeleteFiles(e.target.checked)}
          />
          {__("Also delete folder on disk")}
        </label>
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
        onCancel={() => setConfirmOpen(false)}
        onConfirm={() => void handleConfirmDelete()}
      />
    </div>
  );
};
