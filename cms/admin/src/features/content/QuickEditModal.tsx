import { editorDraftStore } from '../editor/EditorDraftStore.ts';
import { createPortal } from 'react-dom';
import { ModalDialog } from '../../components/ModalDialog.tsx';
import { QuickEditForm, type QuickEditFormProps } from './QuickEditForm.tsx';
import { useAdminConfirm } from '../../components/AdminConfirmProvider.tsx';
import { useRef } from 'react';
import { useI18n } from '../../i18n/index.tsx';
export function QuickEditModal(props: QuickEditFormProps) {
  const { __ } = useI18n(); const confirm = useAdminConfirm(); const dirty = useRef(false);
  const close = async () => { if (!dirty.current || await confirm(__('Discard unsaved Quick Edit changes?'))) { editorDraftStore.deleteQuickEdit(props.typeKey, props.row.id); props.onCancel(); } };
  return createPortal(<ModalDialog testId="quick-edit-modal" title={__('Quick Edit')} onClose={() => void close()}><QuickEditForm {...props} onCancel={() => void close()} onDirtyChange={value => { dirty.current = value; props.onDirtyChange(value); }} /></ModalDialog>, document.body);
}
