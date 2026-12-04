import { metadataLabel } from '../../i18n/metadata.ts';
import { useEffect, useState } from 'react';
import { useI18n } from '../../i18n/index.tsx';
import { AdminAlert, AdminButton } from '../../components/AdminPrimitives.tsx';
import { ConfirmDialog } from '../../components/ConfirmDialog.tsx';
import { formatMediaDate } from '../media/library/format.ts';
import { ContactMessageDetails } from './ContactMessageDetails.tsx';
import { bulkContact, exportContactInbox, getContactInbox, getContactSubmission, triageContact, type ContactFormRecord, type ContactSubmissionDetail, type ContactSubmissionSummary, type ContactTriage } from '../../api/contact.ts';
export function ContactInboxPanel({forms,csrfToken,onApiError,onCountChange}:{forms:ContactFormRecord[];csrfToken:string|null;onApiError:(e:unknown)=>void;onCountChange:(n:number)=>void}) {
  const {__}=useI18n();
  const [q,setQ]=useState(''),[status,setStatus]=useState(''),[form,setForm]=useState(''),[offset,setOffset]=useState(0);
  const [items,setItems]=useState<ContactSubmissionSummary[]>([]),[total,setTotal]=useState(0),[selected,setSelected]=useState<number[]>([]);
  const [detail,setDetail]=useState<ContactSubmissionDetail|null>(null),[action,setAction]=useState<ContactTriage|'delete'>('read');
  const [error,setError]=useState(''),[busy,setBusy]=useState(false),[loading,setLoading]=useState(false),[confirm,setConfirm]=useState(false),[revision,setRevision]=useState(0);
  const filter={q,triage_status:status,form_id:form,offset,limit:20};
  const labels={unread:__('Unread'),read:__('Read'),spam:__('Spam'),delete:__('Delete')};
  const report=(e:unknown)=>{setError(e instanceof Error?e.message:__('Could not load the contact inbox.'));onApiError(e);};
  const reload=async()=>{setRevision(n=>n+1);};
  useEffect(()=>{
    const controller=new AbortController();
    setLoading(true);setSelected([]);
    const timer=window.setTimeout(()=>{
      void getContactInbox({q,triage_status:status,form_id:form,offset,limit:20},controller.signal).then(data=>{setItems(data.items);setTotal(data.total);onCountChange(data.total);setError('');}).catch(e=>{if(!controller.signal.aborted)report(e);}).finally(()=>{if(!controller.signal.aborted)setLoading(false);});
    },200);
    return ()=>{controller.abort();window.clearTimeout(timer);};
  },[q,status,form,offset,revision,onCountChange]);
  async function open(item:ContactSubmissionSummary) {
    setBusy(true);setError('');
    try {let data=await getContactSubmission(item.id);setDetail(data);if(data.triage_status==='unread'){await triageContact(csrfToken,item.id,'read');data={...data,triage_status:'read'};setDetail(data);await reload();}}
    catch(e){report(e);}finally{setBusy(false);}
  }
  async function apply() {
    setConfirm(false);setBusy(true);setError('');
    try {await bulkContact(csrfToken,selected,action);if(detail&&selected.includes(detail.id))setDetail(action==='delete'?null:{...detail,triage_status:action});setSelected([]);if(offset>0&&selected.length===items.length)setOffset(Math.max(0,offset-20));await reload();}
    catch(e){report(e);}finally{setBusy(false);}
  }
  async function exportCsv() {
    setBusy(true);setError('');
    try {const blob=await exportContactInbox(filter);const url=URL.createObjectURL(blob);const a=document.createElement('a');a.href=url;a.download='contact-submissions.csv';a.click();window.setTimeout(()=>URL.revokeObjectURL(url),1000);}
    catch(e){report(e);}finally{setBusy(false);}
  }
  const reply=detail?.reply_to_email;
  return <div className="space-y-4 rounded-lg border border-zinc-200 bg-white p-4" data-testid="contact-inbox">
    {error&&<AdminAlert tone="error">{error}<AdminButton onClick={()=>void reload()}>{__('Retry')}</AdminButton></AdminAlert>}
    <fieldset disabled={busy} className="flex flex-wrap items-end gap-3">
      <label>{__('Search messages')}<input className="od-input block" aria-label={__('Search messages')} maxLength={100} value={q} onChange={e=>{setQ(e.target.value);setOffset(0);}} /></label>
      <label>{__('Status')}<select className="od-input block" aria-label={__('Message status')} value={status} onChange={e=>{setStatus(e.target.value);setOffset(0);}}><option value="">{__('All statuses')}</option>{(['unread','read','spam'] as const).map(s=><option key={s} value={s}>{labels[s]}</option>)}</select></label>
      <label>{__('Form')}<select className="od-input block" aria-label={__('Contact form filter')} value={form} onChange={e=>{setForm(e.target.value);setOffset(0);}}><option value="">{__('All forms')}</option>{forms.map(f=><option key={f.id} value={f.id}>{metadataLabel(f, 'title', f.title)}</option>)}</select></label>
      <AdminButton onClick={()=>void exportCsv()}>{__('Export CSV')}</AdminButton>
    </fieldset>
    <div className="flex flex-wrap items-center gap-3"><strong data-testid="contact-inbox-total">{__('Contact inbox ({{count}})',{count:total})}</strong>{loading&&<span role="status">{__('Loading…')}</span>}
      <label>{__('Bulk action')}<select aria-label={__('Bulk action')} value={action} disabled={busy} onChange={e=>setAction(e.target.value as typeof action)}>{(['read','unread','spam','delete'] as const).map(s=><option key={s} value={s}>{labels[s]}</option>)}</select></label>
      <AdminButton disabled={busy||loading||!selected.length} onClick={()=>action==='delete'?setConfirm(true):void apply()}>{__('Apply')}</AdminButton>
    </div>
    <div className="overflow-x-auto"><table className="w-full text-left text-sm"><thead><tr><th><input type="checkbox" aria-label={__('Select all messages on this page')} disabled={busy||loading||!items.length} checked={items.length>0&&selected.length===items.length} onChange={e=>setSelected(e.target.checked?items.map(i=>i.id):[])} /></th><th>{__('Message')}</th><th>{__('Form')}</th><th>{__('Status')}</th><th>{__('Google Sheets')}</th><th>{__('Date')}</th></tr></thead><tbody>{items.map(item=><tr key={item.id} className="border-t border-zinc-100"><td><input type="checkbox" aria-label={__('Select message {{id}}',{id:item.id})} disabled={busy||loading} checked={selected.includes(item.id)} onChange={e=>setSelected(prev=>e.target.checked?[...prev,item.id]:prev.filter(id=>id!==item.id))} /></td><td className="max-w-md py-3"><button type="button" data-testid="contact-open-message" className="text-left hover:underline" disabled={busy||loading} onClick={()=>void open(item)}>{item.preview_text||item.reply_to_email||`#${item.id}`}</button></td><td>{item.form_name}</td><td>{labels[item.triage_status]}</td><td><span className="rounded bg-zinc-100 px-1.5 py-0.5 text-xs text-zinc-700" data-testid="inbox-sheet-state">{item.sheet_sync_state}</span></td><td>{formatMediaDate(item.created_at)}</td></tr>)}</tbody></table></div>
    {!loading&&!items.length&&<p>{__('No contact messages yet.')}</p>}
    <div className="flex gap-3"><AdminButton disabled={busy||loading||offset===0} onClick={()=>setOffset(Math.max(0,offset-20))}>{__('Previous')}</AdminButton><AdminButton disabled={busy||loading||offset+20>=total} onClick={()=>setOffset(offset+20)}>{__('Next')}</AdminButton></div>
    {detail&&<div>{reply&&/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(reply)&&<a data-testid="contact-reply-link" href={`mailto:${encodeURIComponent(reply).replace('%40','@')}`}>{__('Reply by email')}</a>}<ContactMessageDetails key={detail.id} selectedSub={detail} csrfToken={csrfToken} onUpdate={setDetail} onChanged={reload} onApiError={onApiError}/></div>}
    <ConfirmDialog open={confirm} title={__('Delete selected messages?')} description={__('Selected contact messages will be permanently deleted.')} confirmLabel={__('Delete')} busy={busy} onCancel={()=>setConfirm(false)} onConfirm={()=>void apply()} testId="confirm-delete-contact-messages" />
  </div>;
}
