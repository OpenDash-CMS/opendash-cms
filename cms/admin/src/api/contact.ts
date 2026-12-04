import { __ } from '../i18n/index.tsx';
import { requestJson, requestJsonWithHeaders, requestBlob } from './client.ts';
import type { NotificationAttemptPublic } from './smtp.ts';
import type { SheetDeliveryAttemptPublic } from './contactSheets.ts';

export type ContactFieldKind = 'text' | 'email' | 'textarea' | 'select' | 'checkbox';

export interface ContactFormField {
  key: string;
  label: string;
  kind: ContactFieldKind;
  required: boolean;
  options?: string[];
  placeholder?: string;
  default_value?: string;
  col_span?: number;
}

export interface ContactFormSchema {
  version: number;
  fields: ContactFormField[];
  reply_to_field: string | null;
}

export interface ContactFormRecord {
  id: number;
  slug: string;
  title: string;
  status: 'active' | 'disabled';
  schema: ContactFormSchema;
  version: number;
  created_at: string;
  updated_at: string;
}

export interface ContactFormUpsertInput {
  slug: string;
  title: string;
  status: 'active' | 'disabled';
  schema: ContactFormSchema;
}

export type ContactTriage = 'unread'|'read'|'spam';
export interface ContactSubmissionSummary {
  form_name: string; reply_to_email: string|null; preview_text:string; triage_status:ContactTriage;
  id: number;
  form_id: number;
  form_version: number;
  notification_state: string;
  sheet_sync_state: string;
  created_at: string;
}

export interface ContactSubmissionDetail {
  triage_status:ContactTriage;
  id: number;
  form_id: number;
  form_version: number;
  schema_snapshot: ContactFormSchema;
  values: Record<string, string | boolean>;
  reply_to_email: string | null;
  notification_state: string;
  notification_attempts: NotificationAttemptPublic[];
  sheet_sync_state: string;
  sheet_delivery_attempts: SheetDeliveryAttemptPublic[];
  created_at: string;
}

export function listContactForms(): Promise<ContactFormRecord[]> {
  return requestJson<ContactFormRecord[]>('/api/admin/contact/forms', {
    defaultErrorMessage: __("Could not load contact forms."),
  });
}

export function createContactForm(
  csrfToken: string | null,
  input: ContactFormUpsertInput,
): Promise<ContactFormRecord> {
  return requestJson<ContactFormRecord>('/api/admin/contact/forms', {
    method: 'POST',
    csrfToken,
    contentType: 'application/json',
    body: JSON.stringify(input),
    defaultErrorMessage: __("Could not create the contact form."),
  });
}

export function updateContactForm(
  csrfToken: string | null,
  id: number,
  version: number,
  input: ContactFormUpsertInput,
): Promise<ContactFormRecord> {
  return requestJson<ContactFormRecord>(`/api/admin/contact/forms/${id}`, {
    method: 'PUT',
    csrfToken,
    contentType: 'application/json',
    ifMatchVersion: version,
    body: JSON.stringify(input),
    defaultErrorMessage: __("Could not update the contact form."),
  });
}

export function deleteContactForm(
  csrfToken: string | null,
  id: number,
  version: number,
): Promise<void> {
  return requestJson<void>(`/api/admin/contact/forms/${id}`, {
    method: 'DELETE',
    csrfToken,
    ifMatchVersion: version,
    defaultErrorMessage: __("Could not delete the contact form."),
  });
}

export function listContactSubmissions(
  formId?: number,
  limit = 20,
  offset = 0,
): Promise<ContactSubmissionSummary[]> {
  const qs = new URLSearchParams({ limit: String(limit), offset: String(offset) });
  if (formId != null) qs.set('form_id', String(formId));
  return requestJson<ContactSubmissionSummary[]>(`/api/admin/contact/submissions?${qs.toString()}`, {
    defaultErrorMessage: __("Could not load the contact inbox."),
  });
}

export function getContactSubmission(id: number): Promise<ContactSubmissionDetail> {
  return requestJson<ContactSubmissionDetail>(`/api/admin/contact/submissions/${id}`, {
    defaultErrorMessage: __("Could not load the contact message."),
  });
}

export function deleteContactSubmission(csrfToken: string | null, id: number): Promise<void> {
  return requestJson<void>(`/api/admin/contact/submissions/${id}`, {
    method: 'DELETE',
    csrfToken,
    defaultErrorMessage: __("Could not delete the contact message."),
  });
}

export interface InboxFilter {q?:string;triage_status?:string;form_id?:string;offset?:number;limit?:number;}
function inboxQuery(filter:InboxFilter):string { const q=new URLSearchParams();for(const [k,v] of Object.entries(filter))if(v!==undefined&&v!=='')q.set(k,String(v));return q.toString(); }
export async function getContactInbox(filter:InboxFilter,signal?:AbortSignal) { const {data,headers}=await requestJsonWithHeaders<ContactSubmissionSummary[]>(`/api/admin/contact/submissions?${inboxQuery(filter)}`,{signal,defaultErrorMessage:__('Could not load the contact inbox.')});return {items:data,total:Number(headers.get('X-Total-Count')??data.length)}; }
export function triageContact(csrfToken:string|null,id:number,status:ContactTriage) {return requestJson(`/api/admin/contact/submissions/${id}`,{method:'PATCH',csrfToken,contentType:'application/json',body:JSON.stringify({triage_status:status}),defaultErrorMessage:__('Could not update the contact message.')});}
export function bulkContact(csrfToken:string|null,ids:number[],action:ContactTriage|'delete') {return requestJson<{updated_count:number;deleted_count:number}>('/api/admin/contact/submissions/bulk',{method:'POST',csrfToken,contentType:'application/json',body:JSON.stringify({ids,action}),defaultErrorMessage:__('Could not update the contact inbox.')});}
export function exportContactInbox(filter:InboxFilter) {return requestBlob(`/api/admin/contact/submissions/export.csv?${inboxQuery(filter)}`,{defaultErrorMessage:__('Could not export the contact inbox.')});}
