import { PackageUpdateButton } from '../shared/PackageUpdateButton.tsx';
import React, { useState } from 'react';
import { useI18n } from '../../i18n/index.tsx';
import {
  deleteThemeRevision,
  type ThemeRevisionSummary,
} from '../../api/themes.ts';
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

  const blocked =
    isActive || isDevTheme || revision.theme_id === 'opendash-starter' || !csrfToken || busy;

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
