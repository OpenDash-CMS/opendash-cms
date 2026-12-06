import React, { useEffect, useRef } from 'react';
import { __ } from '../i18n/index.tsx';
import { AdminButton } from './AdminPrimitives.tsx';

export interface ModalDialogHeaderProps {
  title: React.ReactNode;
  onClose: () => void;
  busy?: boolean;
  actions?: React.ReactNode;
}

export const ModalDialogHeader: React.FC<ModalDialogHeaderProps> = ({
  title,
  onClose,
  busy = false,
  actions,
}) => (
  <div className="mb-4 flex items-start justify-between gap-2">
    <h3 className="text-base font-semibold text-zinc-950">{title}</h3>
    <div className="flex shrink-0 items-center gap-1.5">
      {actions}
      <AdminButton
        variant="ghost"
        size="sm"
        disabled={busy}
        onClick={onClose}
        aria-label={__("Close")}
      >
        <span aria-hidden="true">×</span>
      </AdminButton>
    </div>
  </div>
);

export function ModalDialog({
  children,
  onClose,
  busy = false,
  testId,
  title,
  maxWidthClass = 'w-[min(48rem,calc(100vw-2rem))]',
}: {
  children: React.ReactNode;
  onClose: () => void;
  busy?: boolean;
  testId: string;
  title: string;
  maxWidthClass?: string;
}) {
  const ref = useRef<HTMLDialogElement>(null);
  useEffect(() => { const dialog = ref.current; dialog?.showModal(); return () => dialog?.close(); }, []);
  return <dialog ref={ref} data-testid={testId} aria-label={title}
    className={`od-modal-dialog m-auto max-h-[90vh] ${maxWidthClass} overflow-y-auto rounded-xl border border-zinc-200 bg-white p-5 shadow-xl backdrop:bg-black/40`}
    onCancel={event => { event.preventDefault(); if (!busy) onClose(); }}
    onClick={event => { if (event.target === event.currentTarget && !busy) {
      const rect = event.currentTarget.getBoundingClientRect();
      if (event.clientX < rect.left || event.clientX > rect.right || event.clientY < rect.top || event.clientY > rect.bottom) onClose();
    } }}>{children}</dialog>;
}
