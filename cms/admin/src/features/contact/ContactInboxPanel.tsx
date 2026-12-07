import { useEffect, useState } from 'react';
import {
  bulkContact, exportContactInbox, getContactInbox, getContactSubmission, triageContact,
  type ContactFormRecord, type ContactSubmissionDetail, type ContactSubmissionSummary, type ContactTriage,
} from '../../api/contact.ts';
import {
  ADMIN_CHECKBOX_CLASS, ADMIN_TOOLBAR_INPUT_CLASS, ADMIN_TOOLBAR_SELECT_CLASS,
  AdminAlert, AdminBadge, AdminButton, AdminEmptyState, AdminSubPanel,
} from '../../components/AdminPrimitives.tsx';
import { ConfirmDialog } from '../../components/ConfirmDialog.tsx';
import { enumLabel } from '../../i18n/enumLabels.ts';
import { formatNumber, formatSiteDateTime } from '../../i18n/format.ts';
import { useI18n } from '../../i18n/index.tsx';
import { metadataLabel } from '../../i18n/metadata.ts';
import { ContactMessageDrawer } from './ContactMessageDrawer.tsx';
import { sheetSyncBadgeTone } from './ContactMessageDetails.tsx';

export function ContactInboxPanel({ forms, csrfToken, onApiError, onInboxMutated }: {
  forms: ContactFormRecord[];
  csrfToken: string | null;
  onApiError: (e: unknown) => void;
  onInboxMutated: () => void;
}) {
  const { __ } = useI18n();
  const [q, setQ] = useState('');
  const [status, setStatus] = useState('');
  const [form, setForm] = useState('');
  const [offset, setOffset] = useState(0);
  const [items, setItems] = useState<ContactSubmissionSummary[]>([]);
  const [total, setTotal] = useState(0);
  const [selected, setSelected] = useState<number[]>([]);
  const [detail, setDetail] = useState<ContactSubmissionDetail | null>(null);
  const [action, setAction] = useState<ContactTriage | 'delete'>('read');
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);
  const [loading, setLoading] = useState(false);
  const [confirm, setConfirm] = useState(false);
  const [revision, setRevision] = useState(0);

  const filter = { q, triage_status: status, form_id: form, offset, limit: 20 };
  const labels: Record<ContactTriage | 'delete', string> = {
    unread: __('Unread'), read: __('Read'), spam: __('Spam'), delete: __('Delete'),
  };
  const report = (e: unknown) => { setError(e instanceof Error ? e.message : __('Could not load the contact inbox.')); onApiError(e); };
  const reload = async () => { setRevision((n) => n + 1); };

  useEffect(() => {
    const controller = new AbortController();
    setLoading(true);
    setSelected([]);
    const timer = window.setTimeout(() => {
      void getContactInbox({ q, triage_status: status, form_id: form, offset, limit: 20 }, controller.signal)
        .then((data) => { setItems(data.items); setTotal(data.total); setError(''); })
        .catch((e) => { if (!controller.signal.aborted) report(e); })
        .finally(() => { if (!controller.signal.aborted) setLoading(false); });
    }, 200);
    return () => { controller.abort(); window.clearTimeout(timer); };
  }, [q, status, form, offset, revision]);

  async function openMessage(item: ContactSubmissionSummary) {
    setBusy(true); setError('');
    try {
      let data = await getContactSubmission(item.id);
      setDetail(data);
      if (data.triage_status === 'unread') {
        await triageContact(csrfToken, item.id, 'read');
        data = { ...data, triage_status: 'read' };
        setDetail(data);
        setItems((prev) => prev.map((row) => (row.id === item.id ? { ...row, triage_status: 'read' } : row)));
        onInboxMutated();
      }
    } catch (e) { report(e); }
    finally { setBusy(false); }
  }

  async function applyBulk() {
    setConfirm(false); setBusy(true); setError('');
    try {
      await bulkContact(csrfToken, selected, action);
      if (detail && selected.includes(detail.id)) setDetail(action === 'delete' ? null : { ...detail, triage_status: action });
      setSelected([]);
      if (offset > 0 && selected.length === items.length) setOffset(Math.max(0, offset - 20));
      await reload();
      onInboxMutated();
    } catch (e) { report(e); }
    finally { setBusy(false); }
  }

  async function exportCsv() {
    setBusy(true); setError('');
    try {
      const blob = await exportContactInbox(filter);
      const url = URL.createObjectURL(blob);
      const a = document.createElement('a');
      a.href = url; a.download = 'contact-submissions.csv'; a.click();
      window.setTimeout(() => URL.revokeObjectURL(url), 1000);
    } catch (e) { report(e); }
    finally { setBusy(false); }
  }

  const hasFilters = Boolean(q || status || form);
  const pageCount = Math.max(1, Math.ceil(total / 20));
  const currentPage = Math.floor(offset / 20) + 1;

  return (
    <div className="space-y-4 pt-1" data-testid="contact-inbox">
      {error && (
        <AdminAlert tone="error" className="flex flex-wrap items-center justify-between gap-2">
          <span>{error}</span>
          <AdminButton variant="secondary" size="sm" onClick={() => void reload()}>{__('Retry')}</AdminButton>
        </AdminAlert>
      )}

      <AdminSubPanel as="fieldset" disabled={busy} className="flex flex-wrap items-end gap-3">
        <label className="flex min-w-[200px] flex-1 flex-col gap-1 text-xs font-medium text-zinc-700">
          <span>{__('Search messages')}</span>
          <input type="search" className={`${ADMIN_TOOLBAR_INPUT_CLASS} sm:w-full`} aria-label={__('Search messages')}
            maxLength={100} value={q} onChange={(e) => { setQ(e.target.value); setOffset(0); }} />
        </label>
        <label className="flex min-w-[150px] flex-col gap-1 text-xs font-medium text-zinc-700">
          <span>{__('Status')}</span>
          <select className={ADMIN_TOOLBAR_SELECT_CLASS} aria-label={__('Message status')} value={status}
            onChange={(e) => { setStatus(e.target.value); setOffset(0); }}>
            <option value="">{__('All statuses')}</option>
            {(['unread', 'read', 'spam'] as const).map((s) => <option key={s} value={s}>{labels[s]}</option>)}
          </select>
        </label>
        <label className="flex min-w-[160px] flex-col gap-1 text-xs font-medium text-zinc-700">
          <span>{__('Form')}</span>
          <select className={ADMIN_TOOLBAR_SELECT_CLASS} aria-label={__('Contact form filter')} value={form}
            onChange={(e) => { setForm(e.target.value); setOffset(0); }}>
            <option value="">{__('All forms')}</option>
            {forms.map((f) => <option key={f.id} value={f.id}>{metadataLabel(f, 'title', f.title)}</option>)}
          </select>
        </label>
        <AdminButton variant="secondary" size="md" onClick={() => void exportCsv()}>{__('Export CSV')}</AdminButton>
      </AdminSubPanel>

      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex items-center gap-2">
          <strong className="text-sm font-semibold text-zinc-950" data-testid="contact-inbox-total">
            {__('Contact inbox ({{count}})', { count: total })}
          </strong>
          {loading && <span role="status" className="text-xs text-zinc-500">{__('Loading…')}</span>}
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <label className="flex items-center gap-2 text-xs font-medium text-zinc-700">
            <span>{__('Bulk action')}</span>
            <select aria-label={__('Bulk action')} className={`${ADMIN_TOOLBAR_SELECT_CLASS} min-w-[130px]`} value={action}
              disabled={busy} onChange={(e) => setAction(e.target.value as typeof action)}>
              {(['read', 'unread', 'spam', 'delete'] as const).map((s) => <option key={s} value={s}>{labels[s]}</option>)}
            </select>
          </label>
          <AdminButton variant="secondary" size="md" disabled={busy || loading || !selected.length}
            onClick={() => (action === 'delete' ? setConfirm(true) : void applyBulk())}>{__('Apply')}</AdminButton>
        </div>
      </div>

      <div className={detail ? 'grid min-w-0 grid-cols-1 gap-4 lg:grid-cols-12' : 'space-y-4'}>
        <div className={detail ? 'min-w-0 space-y-3 lg:col-span-7' : 'min-w-0 space-y-3'}>
          {items.length > 0 ? (
            <div className="w-full min-w-0 overflow-x-auto [scrollbar-width:thin] rounded-xl border border-zinc-200 bg-white">
              <table className="w-full min-w-[600px] text-left text-sm">
                <thead className="border-b border-zinc-200 bg-zinc-50 text-xs font-semibold uppercase tracking-wide text-zinc-500">
                  <tr>
                    <th className="w-10 px-3 py-2.5">
                      <input type="checkbox" className={ADMIN_CHECKBOX_CLASS} aria-label={__('Select all messages on this page')}
                        disabled={busy || loading || !items.length} checked={items.length > 0 && selected.length === items.length}
                        onChange={(e) => setSelected(e.target.checked ? items.map((i) => i.id) : [])} />
                    </th>
                    <th className="px-3 py-2.5">{__('Message')}</th>
                    <th className="px-3 py-2.5">{__('Form')}</th>
                    <th className="px-3 py-2.5">{__('Status')}</th>
                    <th className="px-3 py-2.5">{__('Google Sheets')}</th>
                    <th className="px-3 py-2.5">{__('Date')}</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-zinc-100">
                  {items.map((item) => (
                    <tr key={item.id} className={detail?.id === item.id ? 'bg-od-accent-soft/50' : 'hover:bg-zinc-50/70'}>
                      <td className="px-3 py-2.5">
                        <input type="checkbox" className={ADMIN_CHECKBOX_CLASS} aria-label={__('Select message {{id}}', { id: item.id })}
                          disabled={busy || loading} checked={selected.includes(item.id)}
                          onChange={(e) => setSelected((prev) => (e.target.checked ? [...prev, item.id] : prev.filter((id) => id !== item.id)))} />
                      </td>
                      <td className="max-w-xs px-3 py-2.5">
                        <AdminButton variant="ghost" size="sm" data-testid="contact-open-message"
                          className="!h-auto !justify-start !whitespace-normal !px-1.5 !py-1 !text-left font-medium text-od-accent"
                          disabled={busy || loading} onClick={() => void openMessage(item)}>
                          {item.preview_text || item.reply_to_email || `#${item.id}`}
                        </AdminButton>
                      </td>
                      <td className="px-3 py-2.5 text-zinc-700">{item.form_name}</td>
                      <td className="px-3 py-2.5 text-zinc-700">{labels[item.triage_status]}</td>
                      <td className="px-3 py-2.5">
                        <AdminBadge tone={sheetSyncBadgeTone(item.sheet_sync_state)} data-testid="inbox-sheet-state">{enumLabel(item.sheet_sync_state)}</AdminBadge>
                      </td>
                      <td className="px-3 py-2.5 text-xs text-zinc-600">{formatSiteDateTime(item.created_at)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          ) : !loading ? (
            <AdminEmptyState action={hasFilters ? (
              <AdminButton variant="secondary" size="sm" onClick={() => { setQ(''); setStatus(''); setForm(''); setOffset(0); }}>
                {__('Clear filters')}
              </AdminButton>
            ) : undefined}>
              {hasFilters ? __('No contact messages match the current filters.') : __('No contact messages yet.')}
            </AdminEmptyState>
          ) : null}

          {total > 0 && (
            <div className="flex flex-wrap items-center justify-between gap-2 text-xs text-zinc-600">
              <span className="tabular-nums">
                {__('Showing {{start}}–{{end}} / {{total}} · Page {{page}} / {{pages}}', {
                  start: formatNumber(items.length ? offset + 1 : 0), end: formatNumber(Math.min(offset + items.length, total)),
                  total: formatNumber(total), page: formatNumber(currentPage), pages: formatNumber(pageCount),
                })}
              </span>
              <div className="flex items-center gap-2">
                <AdminButton variant="secondary" size="sm" disabled={busy || loading || offset === 0} onClick={() => setOffset(Math.max(0, offset - 20))}>{__('Previous')}</AdminButton>
                <AdminButton variant="secondary" size="sm" disabled={busy || loading || offset + 20 >= total} onClick={() => setOffset(offset + 20)}>{__('Next')}</AdminButton>
              </div>
            </div>
          )}
        </div>

        {detail && (
          <ContactMessageDrawer detail={detail} forms={forms} csrfToken={csrfToken}
            onUpdate={(next) => {
              setDetail(next);
              setItems((prev) => prev.map((row) => (row.id === next.id
                ? { ...row, triage_status: next.triage_status, notification_state: next.notification_state, sheet_sync_state: next.sheet_sync_state } : row)));
            }}
            onDeleted={(id) => { setDetail(null); setSelected((prev) => prev.filter((item) => item !== id)); void reload(); onInboxMutated(); }}
            onChanged={async () => { onInboxMutated(); }}
            onClose={() => setDetail(null)} onApiError={onApiError} />
        )}
      </div>

      <ConfirmDialog open={confirm} title={__('Delete selected messages?')} description={__('Selected contact messages will be permanently deleted.')}
        confirmLabel={__('Delete')} busy={busy} onCancel={() => setConfirm(false)} onConfirm={() => void applyBulk()} testId="confirm-delete-contact-messages" />
    </div>
  );
}
