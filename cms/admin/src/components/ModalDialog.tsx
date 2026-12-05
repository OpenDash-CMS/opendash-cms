import React, { useEffect, useRef } from 'react';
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
