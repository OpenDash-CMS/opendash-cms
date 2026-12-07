import { useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import { editorDraftStore } from '../editor/EditorDraftStore.ts';
import { ModalDialog, ModalDialogHeader } from '../../components/ModalDialog.tsx';
import { useAdminConfirm } from '../../components/AdminConfirmProvider.tsx';
import { AdminButton } from '../../components/AdminPrimitives.tsx';
import { QuickEditForm, type QuickEditFormProps } from './QuickEditForm.tsx';
import { __, _x, useI18n } from '../../i18n/index.tsx';

export function QuickEditTrashedNotice({
  recoverable,
  onOpenTrash,
  onCancel,
}: {
  recoverable?: string | null;
  onOpenTrash: () => void;
  onCancel: () => void;
}) {
  return (
    <div
      role="alert"
      data-testid="quick-edit-trashed-guard"
      className="space-y-2 rounded-lg border border-amber-300 bg-amber-50 p-3.5 text-xs text-amber-950"
    >
      <p className="font-semibold">{__('Entry moved to Trash (409)')}</p>
      <p>{__('This entry can no longer be saved from Quick Edit. Copy any unsaved text below or restore it from Trash first.')}</p>
      {recoverable !== undefined && recoverable !== null && (
        <label className="block space-y-1">
          <span className="font-medium">{__('Recoverable unsaved edits')}</span>
          <textarea
            readOnly
            rows={5}
            data-testid="quick-edit-recoverable-text"
            value={recoverable}
            className="w-full rounded border border-amber-300 bg-white p-2 font-mono text-xs text-zinc-900"
          />
        </label>
      )}
      <div className="flex flex-wrap gap-2">
        <AdminButton type="button" size="sm" variant="primary" onClick={onOpenTrash}>
          {__('Open Trash')}
        </AdminButton>
        <AdminButton
          type="button"
          size="sm"
          variant="secondary"
          data-testid="quick-edit-cancel-btn"
          onClick={onCancel}
        >
          {_x('Cancel', 'quick_edit.cancel')}
        </AdminButton>
      </div>
    </div>
  );
}

export function QuickEditModal(props: QuickEditFormProps) {
  useI18n();
  const confirm = useAdminConfirm();
  const dirty = useRef(false);
  const [busy, setBusy] = useState(false);

  const close = async () => {
    if (busy) return;
    if (!dirty.current || (await confirm(__('Discard unsaved Quick Edit changes?')))) {
      editorDraftStore.deleteQuickEdit(props.typeKey, props.row.id);
      props.onCancel();
    }
  };

  return createPortal(
    <ModalDialog
      busy={busy}
      testId="quick-edit-modal"
      ariaLabelledBy="quick-edit-modal-title"
      onClose={() => void close()}
    >
      <ModalDialogHeader
        title={__('Quick edit: {{title}}', { title: props.row.title || __('(Untitled)') })}
        titleId="quick-edit-modal-title"
        onClose={() => void close()}
        busy={busy}
      />
      <QuickEditForm
        {...props}
        onBusyChange={setBusy}
        onCancel={() => void close()}
        onDirtyChange={value => {
          dirty.current = value;
          props.onDirtyChange(value);
        }}
      />
    </ModalDialog>,
    document.body,
  );
}
