import { useEffect, useState } from 'react';
import {
  deleteContactSubmission,
  getContactSubmission,
  triageContact,
  type ContactFormRecord,
  type ContactSubmissionDetail,
  type ContactTriage,
} from '../../api/contact.ts';
import { getContactFormSheet, syncContactSubmissionSheet } from '../../api/contactSheets.ts';
import { notifyContactSubmission } from '../../api/smtp.ts';
import { useAdminConfirm } from '../../components/AdminConfirmProvider.tsx';
import {
  ADMIN_CHECKBOX_CLASS,
  AdminAlert,
  AdminBadge,
  AdminButton,
  type AdminBadgeTone,
} from '../../components/AdminPrimitives.tsx';
import { enumLabel } from '../../i18n/enumLabels.ts';
import { formatSiteDateTime } from '../../i18n/format.ts';
import { useI18n } from '../../i18n/index.tsx';
import { metadataLabel } from '../../i18n/metadata.ts';
import { mailProviderDisplayLabel } from './EmailProviderFields.tsx';

export function formatContactFieldValue(
  value: string | boolean | undefined | null,
  __: (msgid: string) => string,
): string {
  if (typeof value === 'boolean') return value ? __('Yes') : __('No');
  return String(value ?? '');
}

export function sheetSyncBadgeTone(state: string): AdminBadgeTone {
  if (state === 'sent') return 'success';
  if (state === 'sending' || state === 'pending') return 'warning';
  if (state === 'failed' || state === 'unknown') return 'danger';
  return 'neutral';
}

export function ContactMessageDetails({
  selectedSub,
  forms,
  csrfToken,
  onUpdate,
  onDeleted,
  onChanged,
  onClose,
  onApiError,
}: {
  selectedSub: ContactSubmissionDetail;
  forms: ContactFormRecord[];
  csrfToken: string | null;
  onUpdate: (v: ContactSubmissionDetail) => void;
  onDeleted: (id: number) => void;
  onChanged: () => Promise<void>;
  onClose: () => void;
  onApiError: (e: unknown) => void;
}) {
  const { __ } = useI18n();
  const confirmAction = useAdminConfirm();
  const [busy, setBusy] = useState(false);
  const [ackDupRisk, setAckDupRisk] = useState(false);
  const [error, setError] = useState('');
  const [sheetBusy, setSheetBusy] = useState(false);
  const [ackSheetDupRisk, setAckSheetDupRisk] = useState(false);
  const [sheetError, setSheetError] = useState('');
  const [formHasSheetUrl, setFormHasSheetUrl] = useState(false);

  useEffect(() => {
    if (selectedSub.sheet_delivery_attempts.length > 0) return;
    const controller = new AbortController();
    void getContactFormSheet(selectedSub.form_id, controller.signal)
      .then((cfg) => { if (!controller.signal.aborted) setFormHasSheetUrl(Boolean(cfg.webhook_url.trim())); })
      .catch(() => { if (!controller.signal.aborted) setFormHasSheetUrl(false); });
    return () => controller.abort();
  }, [selectedSub.form_id, selectedSub.sheet_delivery_attempts.length]);

  const reportError = (e: unknown, fallback: string) => { setError(e instanceof Error ? e.message : fallback); onApiError(e); };
  const reportSheetError = (e: unknown, fallback: string) => { setSheetError(e instanceof Error ? e.message : fallback); onApiError(e); };

  const formTitle = forms.find((f) => f.id === selectedSub.form_id)?.title ?? `#${selectedSub.form_id}`;
  const reply = selectedSub.reply_to_email;
  const validReply = Boolean(reply && /^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(reply));
  const latestEmail = selectedSub.notification_attempts[selectedSub.notification_attempts.length - 1];
  const canRetryEmail = Boolean(latestEmail && latestEmail.state !== 'sent' && latestEmail.state !== 'sending' && latestEmail.attempt_number < 3);
  const latestSheet = selectedSub.sheet_delivery_attempts[selectedSub.sheet_delivery_attempts.length - 1];
  const canRetrySheet = latestSheet
    ? latestSheet.state !== 'sent' && latestSheet.state !== 'sending' && latestSheet.attempt_number < 3
    : formHasSheetUrl;

  const setTriage = async (nextStatus: ContactTriage) => {
    setBusy(true); setError('');
    try {
      await triageContact(csrfToken, selectedSub.id, nextStatus);
      onUpdate({ ...selectedSub, triage_status: nextStatus });
      await onChanged();
    } catch (err) { reportError(err, __('Could not update the contact message.')); }
    finally { setBusy(false); }
  };

  const handleDelete = async () => {
    if (!(await confirmAction(__('Permanently delete contact message #{{id}}?', { id: selectedSub.id })))) return;
    setBusy(true); setError('');
    try { await deleteContactSubmission(csrfToken, selectedSub.id); onDeleted(selectedSub.id); }
    catch (err) { reportError(err, __('Could not delete the contact message.')); }
    finally { setBusy(false); }
  };

  return (
    <div className="space-y-3 text-sm" data-testid="contact-message-details">
      {error && <AdminAlert tone="error">{error}</AdminAlert>}
      {sheetError && <AdminAlert tone="error">{sheetError}</AdminAlert>}

      <div className="flex flex-wrap items-center justify-between gap-2 text-xs text-zinc-600">
        <span>{formTitle} · {formatSiteDateTime(selectedSub.created_at)}</span>
        <div className="flex flex-wrap items-center gap-1.5">
          <AdminBadge tone={selectedSub.triage_status === 'unread' ? 'warning' : selectedSub.triage_status === 'spam' ? 'danger' : 'neutral'}>
            {enumLabel(selectedSub.triage_status)}
          </AdminBadge>
          <AdminBadge tone={sheetSyncBadgeTone(selectedSub.sheet_sync_state)}>
            {__('Sheets: {{state}}', { state: enumLabel(selectedSub.sheet_sync_state) })}
          </AdminBadge>
        </div>
      </div>

      <div className="flex flex-wrap items-center gap-2">
        {validReply && reply && (
          <a
            data-testid="contact-reply-link"
            href={`mailto:${encodeURIComponent(reply).replace('%40', '@')}`}
            className="inline-flex h-8 items-center rounded-md border border-zinc-300 bg-white px-2.5 text-xs font-medium text-zinc-800 no-underline transition-colors hover:bg-zinc-50 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent"
          >
            {__('Reply by email')}
          </a>
        )}
        <AdminButton size="sm" variant="secondary" disabled={busy || !csrfToken}
          onClick={() => void setTriage(selectedSub.triage_status === 'unread' ? 'read' : 'unread')}>
          {selectedSub.triage_status === 'unread' ? __('Mark read') : __('Mark unread')}
        </AdminButton>
        {selectedSub.triage_status !== 'spam' && (
          <AdminButton size="sm" variant="secondary" disabled={busy || !csrfToken} onClick={() => void setTriage('spam')}>
            {__('Mark spam')}
          </AdminButton>
        )}
        <AdminButton size="sm" variant="danger" disabled={busy || !csrfToken} onClick={() => void handleDelete()}>
          {__('Delete')}
        </AdminButton>
        <AdminButton size="sm" variant="ghost" onClick={onClose}>{__('Close')}</AdminButton>
      </div>

      <dl className="divide-y divide-zinc-100 rounded-lg border border-zinc-200 bg-zinc-50/50 px-3 py-1">
        {selectedSub.schema_snapshot.fields.map((field) => (
          <div key={field.key} className="grid grid-cols-1 gap-1 py-2 sm:grid-cols-3 sm:gap-2">
            <dt className="text-xs font-medium text-zinc-600">{metadataLabel(field, 'label', field.label)}</dt>
            <dd className="m-0 whitespace-pre-wrap break-words text-xs text-zinc-900 sm:col-span-2">
              {formatContactFieldValue(selectedSub.values[field.key], __)}
            </dd>
          </div>
        ))}
      </dl>

      {selectedSub.notification_attempts.length > 0 && (
        <div className="border-t border-zinc-200 pt-2.5">
          <p className="text-xs font-semibold text-zinc-700">
            {__('Email notification history')} · {enumLabel(selectedSub.notification_state)}
          </p>
          <ul className="mt-1 list-none space-y-1 pl-0 text-xs text-zinc-600">
            {selectedSub.notification_attempts.map((att) => (
              <li key={att.id}>
                <span>{__('Attempt #{{attempt}} ({{provider}}): {{state}}', {
                  attempt: att.attempt_number, provider: mailProviderDisplayLabel(att.provider), state: enumLabel(att.state),
                })}</span>
                {att.diagnostic_code && (
                  <details className="mt-0.5 text-[11px] text-zinc-500">
                    <summary className="cursor-pointer">{__('Technical details')}</summary>
                    <code className="block break-all pt-0.5">{att.diagnostic_code}</code>
                  </details>
                )}
              </li>
            ))}
          </ul>
          {canRetryEmail && latestEmail && (
            <div className="mt-2 flex flex-wrap items-center gap-2">
              {latestEmail.state === 'unknown' && (
                <label className="flex items-center gap-1.5 text-xs text-amber-800">
                  <input type="checkbox" className={ADMIN_CHECKBOX_CLASS} checked={ackDupRisk} onChange={(e) => setAckDupRisk(e.target.checked)} />
                  {__('Acknowledge duplicate delivery risk (unknown)')}
                </label>
              )}
              <AdminButton type="button" variant="secondary" size="sm" disabled={busy || (latestEmail.state === 'unknown' && !ackDupRisk)}
                onClick={async () => {
                  setBusy(true); setError('');
                  try {
                    await notifyContactSubmission(csrfToken, selectedSub.id, latestEmail.version, ackDupRisk);
                    onUpdate(await getContactSubmission(selectedSub.id));
                    setAckDupRisk(false);
                    await onChanged();
                  } catch (err) { reportError(err, __('Could not resend email notification.')); }
                  finally { setBusy(false); }
                }}>
                {__('Resend email notification')}
              </AdminButton>
            </div>
          )}
        </div>
      )}

      <div className="border-t border-zinc-200 pt-2.5" data-testid="contact-sheet-history">
        <p className="text-xs font-semibold text-zinc-700">{__('Google Sheets sync history')}</p>
        {selectedSub.sheet_delivery_attempts.length > 0 ? (
          <ul className="mt-1 list-none space-y-1 pl-0 text-xs text-zinc-600">
            {selectedSub.sheet_delivery_attempts.map((att) => (
              <li key={att.id}>
                <span>{__('Attempt #{{attempt}}: {{state}}', { attempt: att.attempt_number, state: enumLabel(att.state) })}</span>
                {att.diagnostic_code && (
                  <details className="mt-0.5 text-[11px] text-zinc-500">
                    <summary className="cursor-pointer">{__('Technical details')}</summary>
                    <code className="block break-all pt-0.5">{att.diagnostic_code}</code>
                  </details>
                )}
              </li>
            ))}
          </ul>
        ) : (
          <p className="mt-1 text-xs text-zinc-500">
            {formHasSheetUrl ? __('Not synced yet.') : __('Google Sheets sync is not configured for this form.')}
          </p>
        )}
        {canRetrySheet && (
          <div className="mt-2 flex flex-wrap items-center gap-2">
            {latestSheet?.state === 'unknown' && (
              <label className="flex items-center gap-1.5 text-xs text-amber-800">
                <input type="checkbox" className={ADMIN_CHECKBOX_CLASS} checked={ackSheetDupRisk} onChange={(e) => setAckSheetDupRisk(e.target.checked)} />
                {__('Acknowledge duplicate Google Sheets row risk (unknown)')}
              </label>
            )}
            <AdminButton type="button" variant="secondary" size="sm" data-testid="contact-sync-sheet-btn"
              disabled={sheetBusy || (latestSheet?.state === 'unknown' && !ackSheetDupRisk)}
              onClick={async () => {
                setSheetBusy(true); setSheetError('');
                try {
                  await syncContactSubmissionSheet(csrfToken, selectedSub.id, latestSheet?.version ?? 0, ackSheetDupRisk);
                  onUpdate(await getContactSubmission(selectedSub.id));
                  setAckSheetDupRisk(false);
                  await onChanged();
                } catch (err) { reportSheetError(err, __('Could not sync submission to Google Sheets.')); }
                finally { setSheetBusy(false); }
              }}>
              {latestSheet ? __('Retry Google Sheets sync') : __('Sync to Google Sheets')}
            </AdminButton>
          </div>
        )}
      </div>
    </div>
  );
}
