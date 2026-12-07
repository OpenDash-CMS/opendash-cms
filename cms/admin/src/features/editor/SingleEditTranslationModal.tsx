import React from 'react';
import { __, _x } from '../../i18n/index.tsx';
import { ADMIN_CONTROL_CLASS, AdminAlert, AdminButton } from '../../components/AdminPrimitives.tsx';
import { ModalDialog, ModalDialogHeader } from '../../components/ModalDialog.tsx';

export interface SingleEditTranslationModalProps {
  targetLocale: string | null;
  sourceTitle: string;
  translationTitle: string;
  translationSlug: string;
  creating: boolean;
  error: string | null;
  canCreate: boolean;
  onTitleChange: (next: string) => void;
  onSlugChange: (next: string) => void;
  onCancel: () => void;
  onConfirm: () => void;
}

export const SingleEditTranslationModal: React.FC<SingleEditTranslationModalProps> = ({
  targetLocale,
  sourceTitle,
  translationTitle,
  translationSlug,
  creating,
  error,
  canCreate,
  onTitleChange,
  onSlugChange,
  onCancel,
  onConfirm,
}) => {
  if (!targetLocale) return null;

  return (
    <ModalDialog
      testId="create-translation-modal"
      ariaLabelledBy="create-translation-modal-title"
      onClose={onCancel}
      busy={creating}
      maxWidthClass="max-w-md w-full"
    >
      <div className="space-y-4">
        <ModalDialogHeader
          title={__('Create translation ({{locale}})', { locale: targetLocale })}
          titleId="create-translation-modal-title"
          onClose={onCancel}
          busy={creating}
        />
        <p className="text-xs text-zinc-600">
          {__(
            'The system copies content, custom fields, matching-language taxonomy terms and referenced media to a new draft translation.',
          )}
        </p>
        <div className="space-y-3">
          <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
            <span>{__('Title (optional)')}</span>
            <input
              type="text"
              value={translationTitle}
              onChange={e => onTitleChange(e.target.value)}
              placeholder={sourceTitle || __('Leave empty to copy the original title')}
              className={ADMIN_CONTROL_CLASS}
            />
          </label>
          <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
            <span>{__('Slug (optional)')}</span>
            <input
              type="text"
              value={translationSlug}
              onChange={e => onSlugChange(e.target.value)}
              placeholder={__('Leave empty to generate from title')}
              className={ADMIN_CONTROL_CLASS}
            />
          </label>
          {error && <AdminAlert tone="error">{error}</AdminAlert>}
        </div>
        <div className="flex justify-end gap-2">
          <AdminButton
            variant="secondary"
            size="md"
            autoFocus
            disabled={creating}
            onClick={onCancel}
          >
            {_x('Cancel', 'multilingual.cancel')}
          </AdminButton>
          <AdminButton
            variant="primary"
            size="md"
            loading={creating}
            disabled={!canCreate}
            onClick={onConfirm}
            data-testid="confirm-create-translation"
          >
            {creating ? __('Creating…') : __('Create translation')}
          </AdminButton>
        </div>
      </div>
    </ModalDialog>
  );
};
