import { ContentTypeEntryBlockers } from './ContentTypeEntryBlockers.tsx';
import React from 'react';
import { AdminAlert, AdminButton } from '../../components/AdminPrimitives.tsx';
import { ModalDialog, ModalDialogHeader } from '../../components/ModalDialog.tsx';
import { __, useI18n } from '../../i18n/index.tsx';

interface ContentTypeDeleteModalProps {
  open: boolean;
  typeKey: string;
  label: string;
  busy: boolean;
  error: string;
  onConfirm: () => void;
  onCancel: () => void;
}

/** Native modal `<dialog>` for deleting a user-owned CPT safely. */
export const ContentTypeDeleteModal: React.FC<ContentTypeDeleteModalProps> = ({
  open,
  typeKey,
  label,
  busy,
  error,
  onConfirm,
  onCancel,
}) => {
  useI18n();
  if (!open) return null;

  return (
    <ModalDialog
      testId="delete-cpt-dialog"
      ariaLabelledBy="delete-cpt-dialog-title"
      maxWidthClass="w-[min(28rem,calc(100vw-2rem))]"
      busy={busy}
      onClose={onCancel}
    >
      <div className="space-y-4">
        <ModalDialogHeader
          title={__("Delete content type {{value1}}?", { value1: label })}
          titleId="delete-cpt-dialog-title"
          busy={busy}
          onClose={onCancel}
        />
        <p className="text-sm text-zinc-600">
          {__("You are deleting CPT")} <code className="rounded bg-zinc-100 px-1 py-0.5 font-mono text-xs text-zinc-800">{typeKey}</code>.{' '}
          {__("Content types that still have active or trashed entries cannot be deleted until all entries are purged.")}
        </p>

        <ContentTypeEntryBlockers key={typeKey} typeKey={typeKey} />

        {error && <AdminAlert tone="error">{error}</AdminAlert>}

        <div className="flex flex-wrap justify-end gap-2 pt-1">
          <AdminButton
            type="button"
            variant="secondary"
            size="md"
            autoFocus
            disabled={busy}
            onClick={onCancel}
          >
            {__("Cancel")}
          </AdminButton>
          <AdminButton
            type="button"
            variant="danger"
            size="md"
            disabled={busy}
            data-testid="confirm-delete-cpt-btn"
            onClick={onConfirm}
          >
            {busy ? __("Deleting…") : __("Delete permanently")}
          </AdminButton>
        </div>
      </div>
    </ModalDialog>
  );
};
