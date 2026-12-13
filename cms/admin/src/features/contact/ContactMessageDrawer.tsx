import React, { useEffect, useState } from 'react';
import type { ContactFormRecord, ContactSubmissionDetail } from '../../api/contact.ts';
import { AdminButton, AdminSubPanel } from '../../components/AdminPrimitives.tsx';
import { ModalDialog, ModalDialogHeader } from '../../components/ModalDialog.tsx';
import { useI18n } from '../../i18n/index.tsx';
import { ContactMessageDetails } from './ContactMessageDetails.tsx';

function useMediaQuery(query: string): boolean {
  const [matches, setMatches] = useState(() =>
    typeof window !== 'undefined' && typeof window.matchMedia === 'function'
      ? window.matchMedia(query).matches
      : true,
  );
  useEffect(() => {
    if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') return;
    const mql = window.matchMedia(query);
    setMatches(mql.matches);
    const onChange = (event: MediaQueryListEvent) => setMatches(event.matches);
    mql.addEventListener('change', onChange);
    return () => mql.removeEventListener('change', onChange);
  }, [query]);
  return matches;
}

interface ContactMessageDrawerProps {
  detail: ContactSubmissionDetail;
  forms: ContactFormRecord[];
  csrfToken: string | null;
  onUpdate: (next: ContactSubmissionDetail) => void;
  onDeleted: (id: number) => void;
  onChanged: () => Promise<void>;
  onClose: () => void;
  onApiError: (error: unknown) => void;
}

export const ContactMessageDrawer: React.FC<ContactMessageDrawerProps> = ({
  detail,
  forms,
  csrfToken,
  onUpdate,
  onDeleted,
  onChanged,
  onClose,
  onApiError,
}) => {
  const { __ } = useI18n();
  const isDesktop = useMediaQuery('(min-width: 1024px)');
  const title = __('Message #{{id}}', { id: detail.id });

  const body = (
    <ContactMessageDetails
      key={detail.id}
      selectedSub={detail}
      forms={forms}
      csrfToken={csrfToken}
      onUpdate={onUpdate}
      onDeleted={onDeleted}
      onChanged={onChanged}
      onClose={onClose}
      onApiError={onApiError}
    />
  );

  if (isDesktop) {
    return (
      <aside
        className="min-w-0 lg:col-span-5 lg:sticky lg:top-20 lg:self-start"
        data-testid="contact-message-split-pane"
        aria-label={title}
      >
        <AdminSubPanel divider={false} className="space-y-3 border-t border-zinc-200 pt-5 lg:border-l lg:border-t-0 lg:pl-5 lg:pt-0">
          <div className="flex items-center justify-between gap-2 border-b border-zinc-200 pb-2.5">
            <h3 className="m-0 text-sm font-semibold text-zinc-950">{title}</h3>
            <AdminButton variant="ghost" size="sm" onClick={onClose} aria-label={__('Close')}>
              <span aria-hidden="true">×</span>
            </AdminButton>
          </div>
          {body}
        </AdminSubPanel>
      </aside>
    );
  }

  return (
    <ModalDialog
      testId="contact-message-modal"
      onClose={onClose}
      ariaLabelledBy="contact-message-modal-title"
      maxWidthClass="w-[min(42rem,calc(100vw-2rem))]"
    >
      <ModalDialogHeader title={title} titleId="contact-message-modal-title" onClose={onClose} />
      {body}
    </ModalDialog>
  );
};
