import React from 'react';
import { __, _x } from '../../i18n/index.tsx';
import { AdminAlert, AdminButton } from '../../components/AdminPrimitives.tsx';
import { ModalDialog, ModalDialogHeader } from '../../components/ModalDialog.tsx';

export interface SingleEditBuilderPromptDialogProps {
  open: boolean;
  published?: boolean;
  entryId: number | null;
  saving: boolean;
  dirtySections?: string[];
  errorMessage?: string | null;
  onClose: () => void;
  onDiscardAndOpen: () => void;
  onSaveAndOpen: () => Promise<boolean> | void;
}

export const SingleEditBuilderPromptDialog: React.FC<SingleEditBuilderPromptDialogProps> = ({
  open, published,
  entryId,
  saving,
  dirtySections = [],
  errorMessage = null,
  onClose,
  onDiscardAndOpen,
  onSaveAndOpen,
}) => {
  if (!open) return null;

  return (
    <ModalDialog
      testId="builder-prompt-dialog"
      ariaLabelledBy="builder-unsaved-title"
      onClose={onClose}
      busy={saving}
      maxWidthClass="max-w-md w-full"
    >
      <div className="space-y-4">
        <ModalDialogHeader
          title={__('Open Visual Studio')}
          titleId="builder-unsaved-title"
          onClose={onClose}
          busy={saving}
        />
        <p className="text-sm text-zinc-600">
          {__('Visual Studio edits the full visual layout of this entry using live page blocks.')}
        </p>
        {published && <p className="text-sm text-amber-800">{__('Saving updates the published page immediately.')}</p>}
        {dirtySections.length > 0 && (
          <div
            className="rounded-lg border border-zinc-200 bg-zinc-50 p-3 text-xs text-zinc-700"
            data-testid="builder-prompt-dirty-sections"
          >
            <p className="font-semibold text-zinc-900">
              {__('Unsaved sections before opening Visual Studio:')}
            </p>
            <ul className="mt-1.5 list-disc space-y-0.5 pl-4">
              {dirtySections.map(section => (
                <li key={section}>{section}</li>
              ))}
            </ul>
          </div>
        )}
        {errorMessage && (
          <AdminAlert tone="error" data-testid="builder-prompt-error">
            {errorMessage}
          </AdminAlert>
        )}
        <div className="flex flex-wrap justify-end gap-2">
          {entryId !== null && (
            <AdminButton
              variant="danger"
              size="sm"
              disabled={saving}
              onClick={onDiscardAndOpen}
              data-testid="builder-prompt-discard"
            >
              {__('Discard changes & open')}
            </AdminButton>
          )}
          <AdminButton
            variant="secondary"
            size="sm"
            autoFocus
            disabled={saving}
            onClick={onClose}
            data-testid="builder-prompt-cancel"
          >
            {_x('Cancel', 'multilingual.cancel')}
          </AdminButton>
          <AdminButton
            variant="primary"
            size="sm"
            loading={saving}
            onClick={() => void onSaveAndOpen()}
            data-testid="builder-prompt-save"
          >
            {saving ? __('Saving…') : __('Save & open Studio')}
          </AdminButton>
        </div>
      </div>
    </ModalDialog>
  );
};
