import { useState } from 'react';
import { requestJson } from '../../api/client.ts';
import { useAdminConfirm } from '../../components/AdminConfirmProvider.tsx';
import { useI18n } from '../../i18n/index.tsx';
import type { EntryTableRow } from './types.ts';
export function EntryExtraActions({ typeKey, csrfToken, isAdmin, trash, locale, rows, onChanged, onError }: { typeKey: string; csrfToken: string | null; isAdmin: boolean; trash: boolean; locale?: string; rows: EntryTableRow[]; onChanged: () => void; onError: (error: unknown, fallback: string) => void }) {
  const { __ } = useI18n(); const confirm = useAdminConfirm(); const [busy, setBusy] = useState(false); const [id, setId] = useState(''); const [notice, setNotice] = useState('');
  const run = async () => {
    if (!csrfToken || busy || (!trash && !id)) return;
    if (!(await confirm(trash ? __('Permanently empty this trash? Protected items will be retained.') : __('Duplicate this entry? Immediate content will be publicly visible.')))) return;
    setBusy(true); setNotice('');
    try {
      const path = `/api/admin/content-types/${encodeURIComponent(typeKey)}`;
      if (trash) { const result = await requestJson<{ purged_count: number; skipped: unknown[] }>(`${path}/trash/empty`, { method: 'POST', csrfToken, confirmPurge: true, contentType: 'application/json', body: JSON.stringify({ locale }), defaultErrorMessage: __('Could not empty trash.') }); setNotice(__('Deleted {{count}} entries; {{skipped}} retained.', { count: result.purged_count, skipped: result.skipped.length })); }
      else { await requestJson(`${path}/entries/${id}/duplicate`, { method: 'POST', csrfToken, contentType: 'application/json', body: JSON.stringify({ confirm_immediate_duplicate: true }), defaultErrorMessage: __('Could not duplicate entry.') }); setNotice(__('Entry duplicated.')); }
      onChanged();
    } catch (cause) { onError(cause, __('Could not complete action.')); } finally { setBusy(false); }
  };
  return <div className="flex flex-wrap items-center gap-2.5">{!trash && <label className="inline-flex items-center gap-2 text-sm text-zinc-700"><span className="sr-only">{__('Duplicate')}</span><select className="h-8 rounded-lg border border-zinc-300 bg-white px-2.5 text-sm text-zinc-800" value={id} onChange={event => setId(event.target.value)}><option value="">{__('Choose entry to duplicate')}</option>{rows.map(row => <option key={row.id} value={row.id}>{row.title}</option>)}</select></label>}{(!trash || isAdmin) && <button type="button" className="inline-flex h-8 items-center rounded-lg border border-zinc-300 bg-white px-3 text-sm font-medium text-zinc-800 transition-colors hover:bg-zinc-50 disabled:opacity-50" disabled={busy || !csrfToken || (!trash && !id)} onClick={() => void run()}>{trash ? __('Empty Trash') : __('Duplicate')}</button>}{notice && <p role="status" className="text-sm text-zinc-700">{notice}</p>}</div>;
}
