import React, { createContext, useContext } from 'react';
import { __ } from '../i18n/index.tsx';
import { useConfirmDialog } from './useConfirmDialog.ts';

const ConfirmContext = createContext<((message: string) => Promise<boolean>) | null>(null);

/** A persistent host keeps confirmations alive across panel renders. */
export function AdminConfirmProvider({ children }: { children: React.ReactNode }) {
  const { confirm, confirmDialogNode } = useConfirmDialog();
  return <ConfirmContext.Provider value={message => confirm({
    title: __("Confirm action"), description: message,
    confirmLabel: __("Confirm"), cancelLabel: __("Cancel"),
  })}>{children}{confirmDialogNode}</ConfirmContext.Provider>;
}

export function useAdminConfirm() {
  const confirm = useContext(ConfirmContext);
  if (!confirm) throw new Error('AdminConfirmProvider is required');
  return confirm;
}
