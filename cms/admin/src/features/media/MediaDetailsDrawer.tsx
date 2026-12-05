import { useCallback, useEffect, useRef, useState, type ComponentProps } from 'react';
import { useI18n } from '../../i18n/index.tsx';
import { AdminButton } from '../../components/AdminPrimitives.tsx';
import { useAdminConfirm } from '../../components/AdminConfirmProvider.tsx';
import { MediaDetailsPanel } from './MediaDetailsPanel.tsx';

type Props = ComponentProps<typeof MediaDetailsPanel> & { onClose: () => void };

export function MediaDetailsDrawer({ onClose, ...panel }: Props) {
  const { __ } = useI18n();
  const confirm = useAdminConfirm();
  const dialog = useRef<HTMLDialogElement>(null);
  const closeButton = useRef<HTMLButtonElement>(null);
  const closing = useRef(false);
  const [state, setState] = useState({ dirty: false, busy: false });
  const updateState = useCallback((next: typeof state) => setState(next), []);
  useEffect(() => {
    const previous = document.querySelector<HTMLButtonElement>(`[data-media-id="${panel.selected.id}"]`);
    dialog.current?.showModal(); closeButton.current?.focus();
    return () => {
      let attempts = 0;
      const restore = () => {
        if (document.querySelector('dialog[open]')) return;
        const active = document.activeElement;
        if (active && active !== document.body && active !== document.documentElement && active !== previous) return;
        const target = previous?.isConnected ? previous : document.querySelector<HTMLButtonElement>('[data-testid="media-upload"]');
        if (target && !target.disabled) target.focus();
        else if (++attempts < 20) window.setTimeout(restore, 50);
      };
      window.setTimeout(restore, 0);
    };
  }, []);
  const requestClose = async (destination?: string) => {
    if (state.busy || panel.busy || closing.current) return;
    closing.current = true;
    try {
      if (!state.dirty || await confirm(__('Discard unsaved media details?'))) {
        onClose();
        if (destination?.startsWith('#/')) window.location.hash = destination;
      }
    } finally { closing.current = false; }
  };
  return <dialog ref={dialog} className="od-modal-dialog od-media-details od-media-details-drawer"
    aria-label={__('File details')} onCancel={event => { event.preventDefault(); void requestClose(); }}
    onClick={event => {
      if (event.target !== event.currentTarget) return;
      const rect = event.currentTarget.getBoundingClientRect();
      if (event.clientX < rect.left || event.clientX > rect.right || event.clientY < rect.top || event.clientY > rect.bottom) void requestClose();
    }}>
    <div className="mb-4 flex shrink-0 items-center justify-between gap-2 border-b border-zinc-200 pb-3">
      <h3 className="m-0 text-base font-semibold text-zinc-950">{__('File details')}</h3>
      <AdminButton ref={closeButton} variant="ghost" size="sm"
        disabled={state.busy || panel.busy} onClick={() => void requestClose()}>{__('Close')}</AdminButton>
    </div>
    <div className="min-h-0 flex-1 space-y-4 overflow-y-auto pr-0.5">
      <MediaDetailsPanel {...panel} onStateChange={updateState} onNavigate={hash => void requestClose(hash)} />
    </div>
  </dialog>;
}
