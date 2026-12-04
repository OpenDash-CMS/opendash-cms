import { metadataLabel } from '../../i18n/metadata.ts';
import { ContactInboxPanel } from './ContactInboxPanel.tsx';
import { ContactFormSheetPanel } from './ContactFormSheetPanel.tsx';
import { snakeKeyFromLabel, uniqueFieldKey, moveArrayItem } from '../field-groups/fieldBuilderHelpers.ts';
import { slugFromTitle } from '../editor/singleEditHelpers.ts';
import { useRowUids } from '../../components/useRowUids.ts';
import { __, useI18n } from '../../i18n/index.tsx';
import { useEffect, useState } from 'react';
import {
  createContactForm,
  deleteContactForm,
  listContactForms,
  updateContactForm,
  type ContactFieldKind,
  type ContactFormField,
  type ContactFormRecord,
} from '../../api/contact.ts';
import { AdminAlert, AdminTabPanel, AdminTabs } from '../../components/AdminPrimitives.tsx';
import { ConfirmDialog } from '../../components/ConfirmDialog.tsx';
type ContactTabId = 'forms' | 'inbox';

interface Props {
  onDirtyChange?: (dirty: boolean) => void;
  csrfToken: string | null;
  initialTab?: ContactTabId;
  onApiError: (error: unknown) => void;
}

function defaultFields(): ContactFormField[] {
  return [
  { key: 'name', label: __("Full name"), kind: 'text', required: true },
  { key: 'email', label: __("Email"), kind: 'email', required: true },
  { key: 'message', label: __("Message"), kind: 'textarea', required: true },
  ];
}

export function ContactPanel({ csrfToken, initialTab = 'forms', onDirtyChange, onApiError }: Props) {
  const { __, _x } = useI18n();
  const [optionBuffers, setOptionBuffers] = useState<Record<string, string>>({});
  const [forms, setForms] = useState<ContactFormRecord[]>([]);
  const [selectedId, setSelectedId] = useState<number | null>(null);
  const [slug, setSlug] = useState(() => __("contact"));
  const [title, setTitle] = useState(__("Contact"));
  const [status, setStatus] = useState<'active' | 'disabled'>('active');
  const [fields, setFields] = useState<ContactFormField[]>(defaultFields);
  const [replyToField, setReplyToField] = useState<string>('email');
  const [inboxCount,setInboxCount]=useState(0);
  const [slugEdited,setSlugEdited]=useState(false);
  const [manualKeys,setManualKeys]=useState<Set<string>>(new Set());
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState('');
  const [errorMessage, setErrorMessage] = useState('');
  const [activeTab, setActiveTab] = useState<ContactTabId>(initialTab);
  const [confirmDeleteFormOpen, setConfirmDeleteFormOpen] = useState(false);
  const [sheetDirty, setSheetDirty] = useState(false);

  const fieldUids = useRowUids(fields);
  const formDirty = Boolean(selectedId ? (() => { const saved = forms.find(f => f.id === selectedId); return saved && (slug !== saved.slug || title !== saved.title || status !== saved.status || JSON.stringify(fields) !== JSON.stringify(saved.schema.fields) || replyToField !== (saved.schema.reply_to_field ?? '')); })() : slug !== __('contact') || title !== __('Contact') || status !== 'active' || replyToField !== 'email' || JSON.stringify(fields) !== JSON.stringify(defaultFields()));
  useEffect(() => { onDirtyChange?.(formDirty || sheetDirty); }, [formDirty, sheetDirty, onDirtyChange]);
  useEffect(() => () => onDirtyChange?.(false), [onDirtyChange]);

  const reportError = (err: unknown, fallback: string) => {
    setErrorMessage(err instanceof Error ? err.message : fallback);
    onApiError(err);
  };

  useEffect(() => {
    setActiveTab(initialTab);
  }, [initialTab]);

  const selectForm = (form: ContactFormRecord | null) => {
    setOptionBuffers({});
    setSlugEdited(false); setManualKeys(new Set());
    setErrorMessage('');
    if (!form) {
      setSelectedId(null);
      setSheetDirty(false);
      setSlug(__("contact"));
      setTitle(__("Contact"));
      setStatus('active');
      setFields(defaultFields());
      setReplyToField('email');
      return;
    }
    setSelectedId(form.id);
    setSlug(form.slug);
    setTitle(form.title);
    setStatus(form.status);
    setFields(form.schema.fields); setOptionBuffers({});
    setReplyToField(form.schema.reply_to_field ?? '');
  };

  const loadAll = async (_filterFormId?: number, autoSelectFirst = false) => {
    try {
      setErrorMessage('');
      const formList=await listContactForms();
      setForms(formList);
      if (autoSelectFirst && formList.length > 0) {
        selectForm(formList[0]);
      }
    } catch (err) {
      reportError(err, __("Could not load contact forms."));
    }
  };

  useEffect(() => {
    void loadAll(undefined, true);
  }, []);

  const handleSaveForm = async (e: React.FormEvent) => {
    e.preventDefault();
    setBusy(true);
    setNotice('');
    try {
      const payload = {
        slug: slug.trim(),
        title: title.trim(),
        status,
        schema: {
          version: 1,
          fields,
          reply_to_field: replyToField.trim() || null,
        },
      };
      if (selectedId == null) {
        const created = await createContactForm(csrfToken, payload);
        selectForm(created);
        setNotice(__("Contact form created."));
      } else {
        const current = forms.find((f) => f.id === selectedId);
        if (!current) return;
        const updated = await updateContactForm(csrfToken, selectedId, current.version, payload);
        selectForm(updated);
        setNotice(__("Contact form updated."));
      }
      await loadAll();
    } catch (err) {
      reportError(err, __("Could not save contact form."));
    } finally {
      setBusy(false);
    }
  };

  const handleDeleteForm = async () => {
    if (selectedId == null) return;
    const current = forms.find((f) => f.id === selectedId);
    if (!current) return;
    setBusy(true);
    setNotice('');
    setErrorMessage('');
    try {
      await deleteContactForm(csrfToken, current.id, current.version);
      selectForm(null);
      setNotice(__("Contact form deleted."));
      await loadAll(undefined, true);
    } catch (err) {
      reportError(err, __("Could not delete contact form."));
    } finally {
      setBusy(false);
    }
  };

  const handleAddField = () => {
    if (fields.length >= 20) return;
    setFields([
      ...fields,
      { key: `field_${fields.length + 1}`, label: __("Field {{value1}}", { value1: fields.length + 1 }), kind: 'text', required: false },
    ]);
  };

  return (
    <section id="contact-forms-panel" className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-base font-semibold text-zinc-950">{__("Contact forms & inbox")}</h2>
          <p className="mt-0.5 text-sm text-zinc-600">{__("Design safe contact forms (no public JavaScript) and view incoming messages.")}</p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <a
            href="#/settings/smtp"
            data-testid="contact-smtp-link"
            className="inline-flex h-8 items-center rounded-md border border-zinc-300 bg-white px-2.5 text-xs font-medium text-zinc-800 no-underline hover:bg-zinc-50"
          >{__("Email notifications")}</a>
          <button
            type="button"
            className="inline-flex h-8 items-center rounded-md border border-zinc-300 bg-white px-2.5 text-xs font-medium text-zinc-800 hover:bg-zinc-50"
            onClick={() => {
              selectForm(null);
              setActiveTab('forms');
            }}
          >{__("+ New form")}</button>
        </div>
      </div>

      {errorMessage && <AdminAlert tone="error">{errorMessage}</AdminAlert>}
      {notice && <AdminAlert tone="success">{notice}</AdminAlert>}

      <AdminTabs
        tabs={[
          { id: 'forms', label: __("Forms"), badge: forms.length },
          { id: 'inbox', label: __("Inbox"), badge: inboxCount },
        ]}
        activeId={activeTab}
        onChange={setActiveTab}
        ariaLabel={__("Contact forms and inbox sections")}
        testId="contact-tabs"
        idPrefix="contact"
      />

      <AdminTabPanel
        active={activeTab === 'forms'}
        id="contact-panel-forms"
        labelledBy="contact-tab-forms"
      >
        <div className="max-w-3xl space-y-4 rounded-lg border border-zinc-200 bg-white p-4">
          <div className="flex flex-wrap gap-2">
            {forms.map((f) => (
              <button
                key={f.id}
                type="button"
                onClick={() => selectForm(f)}
                className={`rounded px-2.5 py-1 text-xs font-medium ${
                  selectedId === f.id ? 'bg-zinc-900 text-white' : 'bg-zinc-100 text-zinc-700 hover:bg-zinc-200'
                }`}
              >
                {metadataLabel(f, 'title', f.title)} (#{f.id})
              </button>
            ))}
          </div>

          <form onSubmit={handleSaveForm} className="space-y-3">
            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
              <label className="block text-xs font-medium text-zinc-700">{__("Slug")}<input
                  type="text"
                  value={slug}
                  onChange={(e) => {setSlug(e.target.value);setSlugEdited(true);}}
                  className="mt-1 w-full rounded border border-zinc-300 px-2.5 py-1.5 text-sm"
                  required
                />
              </label>
              <label className="block text-xs font-medium text-zinc-700">{__("Title")}<input
                  type="text"
                  value={title}
                  onChange={(e) => {setTitle(e.target.value);if(selectedId===null&&!slugEdited)setSlug(slugFromTitle(e.target.value));}}
                  className="mt-1 w-full rounded border border-zinc-300 px-2.5 py-1.5 text-sm"
                  required
                />
              </label>
            </div>

            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
              <label className="block text-xs font-medium text-zinc-700">{__("Status")}<select
                  value={status}
                  onChange={(e) => setStatus(e.target.value as 'active' | 'disabled')}
                  className="mt-1 w-full rounded border border-zinc-300 px-2.5 py-1.5 text-sm"
                >
                  <option value="active">{_x("Active", "feature.contact")}</option>
                  <option value="disabled">{_x("Disabled", "feature.contact")}</option>
                </select>
              </label>
              <label className="block text-xs font-medium text-zinc-700">{__("Reply-To field (optional)")}
                <select value={replyToField} onChange={e=>setReplyToField(e.target.value)} className="mt-1 w-full rounded border border-zinc-300 px-2.5 py-1.5 text-sm">
                  <option value="">{__("None")}</option>{fields.filter(f=>f.kind==='email').map(f=><option key={f.key} value={f.key}>{metadataLabel(f, 'label', f.label)}</option>)}
                </select>
              </label>
            </div>

            <div className="space-y-2">
              <div className="flex items-center justify-between">
                <span className="text-xs font-medium text-zinc-700">{__("Fields ({{count}}/20)", { count: fields.length })}</span>
                <button
                  type="button"
                  onClick={handleAddField}
                  disabled={fields.length >= 20}
                  className="text-xs font-medium text-indigo-600 hover:underline disabled:opacity-50"
                >{_x("+ Add field", "feature.contact")}</button>
              </div>
              <div className="hidden grid-cols-12 items-center gap-2 px-2 text-[11px] font-semibold uppercase tracking-wide text-zinc-500 sm:grid">
                <span className="col-span-3">{__("Key")}</span>
                <span className="col-span-4">{__("Label")}</span>
                <span className="col-span-3">{__("Type")}</span>
                <span className="col-span-1 text-center">{__("Required")}</span>
                <span className="col-span-1 text-right sr-only">{__("Remove")}</span>
              </div>
              {fields.map((f, idx) => (
                <div key={fieldUids[idx]} className="grid grid-cols-1 items-center gap-2 rounded border border-zinc-100 bg-zinc-50 p-2 sm:grid-cols-12">
                  <input
                    type="text"
                    value={f.key}
                    aria-label={__("Field key {{value1}}", { value1: idx + 1 })}
                    onChange={(e) => {
                      const next = [...fields];
                      setManualKeys(prev=>new Set(prev).add(fieldUids[idx]));
                      next[idx] = { ...f, key: e.target.value };
                      setFields(next);
                    }}
                    className="w-full min-w-0 rounded border border-zinc-300 bg-white px-2 py-1 text-xs sm:col-span-3"
                  />
                  <input
                    type="text"
                    value={f.label}
                    aria-label={__("Field label {{value1}}", { value1: idx + 1 })}
                    onChange={(e) => {
                      const next = [...fields];
                      const key=selectedId===null&&!manualKeys.has(fieldUids[idx]) ? uniqueFieldKey(snakeKeyFromLabel(e.target.value), fields.filter((_,i)=>i!==idx)) : f.key;
                      next[idx] = { ...f, label: e.target.value, key };
                      if(replyToField===f.key)setReplyToField(key);
                      setFields(next);
                    }}
                    className="w-full min-w-0 rounded border border-zinc-300 bg-white px-2 py-1 text-xs sm:col-span-4"
                  />
                  <select
                    value={f.kind}
                    aria-label={__("Field type {{value1}}", { value1: idx + 1 })}
                    onChange={(e) => {
                      const kind = e.target.value as ContactFieldKind;
                      const next = [...fields];
                      next[idx] = {
                        ...f,
                        kind,
                        options: kind === 'select' ? f.options ?? [__("Option 1")] : undefined,
                      };
                      setFields(next);
                    }}
                    className="w-full min-w-0 rounded border border-zinc-300 bg-white px-1.5 py-1 text-xs sm:col-span-3"
                  >
                    <option value="text">{_x("Text", "feature.contact")}</option>
                    <option value="email">{__("Email")}</option>
                    <option value="textarea">{__("Text area")}</option>
                    <option value="select">{__("Select")}</option>
                    <option value="checkbox">{__("Checkbox")}</option>
                  </select>
                  <div className="flex items-center justify-between gap-2 sm:col-span-2 sm:grid sm:grid-cols-2">
                    <label className="flex items-center gap-1.5 text-xs text-zinc-700 sm:justify-center" title={__("Required")}>
                      <input
                        type="checkbox"
                        checked={f.required}
                        aria-label={__("Required field {{value1}}", { value1: idx + 1 })}
                        onChange={(e) => {
                          const next = [...fields];
                          next[idx] = { ...f, required: e.target.checked };
                          setFields(next);
                        }}
                      />
                      <span className="sm:hidden">{__("Required")}</span>
                    </label>
                    <button
                      type="button"
                      onClick={() => {setFields(fields.filter((_, i) => i !== idx));if(replyToField===f.key)setReplyToField('');}}
                      disabled={fields.length <= 1}
                      className="inline-flex h-6 w-6 items-center justify-center rounded text-xs text-rose-600 hover:bg-rose-50 disabled:opacity-30 sm:mx-auto"
                      title={_x("Remove field", "feature.contact")}
                      aria-label={__("Remove field {{value1}}", { value1: idx + 1 })}
                    >
                      ×
                    </button>
                  </div>
                  <div className="col-span-full flex gap-2"><button type="button" disabled={idx===0} onClick={()=>setFields(moveArrayItem(fields,idx,idx-1))}>{__("Move up")}</button><button type="button" disabled={idx===fields.length-1} onClick={()=>setFields(moveArrayItem(fields,idx,idx+1))}>{__("Move down")}</button></div>
                  {f.kind === 'select' && (
                    <input
                      type="text"
                      value={optionBuffers[fieldUids[idx]] ?? (f.options ?? []).join(', ')}
                      aria-label={__("Field options {{value1}}", { value1: idx + 1 })}
                      onChange={(e) => {
                        setOptionBuffers(prev => ({ ...prev, [fieldUids[idx]]: e.target.value }));
                        const next = [...fields];
                        next[idx] = {
                          ...f,
                          options: e.target.value.split(',').map((s) => s.trim()).filter(Boolean),
                        };
                        setFields(next);
                      }}
                      placeholder={__("Option 1, Option 2")}
                      className="col-span-12 rounded border border-zinc-300 px-2 py-1 text-xs"
                    />
                  )}
                </div>
              ))}
            </div>

            <div className="flex items-center gap-2 pt-2">
              <button
                type="submit"
                disabled={busy}
                className="rounded bg-zinc-900 px-3 py-1.5 text-sm font-medium text-white hover:bg-zinc-800 disabled:opacity-50"
              >
                {selectedId == null ? __("Create form") : __("Save form")}
              </button>
              {selectedId != null && (
                <button
                  type="button"
                  disabled={busy}
                  onClick={() => setConfirmDeleteFormOpen(true)}
                  className="rounded border border-rose-300 px-3 py-1.5 text-sm font-medium text-rose-700 hover:bg-rose-50 disabled:opacity-50"
                >{__("Delete form")}</button>
              )}
            </div>
          </form>
        </div>

        {selectedId != null ? (
          <ContactFormSheetPanel
            key={selectedId}
            formId={selectedId}
            csrfToken={csrfToken}
            onDirtyChange={setSheetDirty}
            onApiError={onApiError}
          />
        ) : (
          <div className="max-w-3xl rounded-lg border border-dashed border-zinc-300 bg-zinc-50 p-4 text-xs text-zinc-600">
            {__("Save this contact form first to connect Google Sheets sync.")}
          </div>
        )}
      </AdminTabPanel>

      <AdminTabPanel
        active={activeTab === 'inbox'}
        id="contact-panel-inbox"
        labelledBy="contact-tab-inbox"
      >
        {activeTab === 'inbox' && <ContactInboxPanel forms={forms} csrfToken={csrfToken} onApiError={onApiError} onCountChange={setInboxCount} />}
      </AdminTabPanel>

      <ConfirmDialog
        open={confirmDeleteFormOpen}
        title={__("Delete contact form?")}
        description={__("Delete contact form “{{title}}” (#{{id}})? Existing public submissions using this slug will stop working.", { title, id: selectedId ?? '' })}
        confirmLabel={busy ? __("Deleting…") : __("Delete form")}
        busy={busy}
        testId="confirm-delete-contact-form-dialog"
        onCancel={() => setConfirmDeleteFormOpen(false)}
        onConfirm={() => {
          setConfirmDeleteFormOpen(false);
          void handleDeleteForm();
        }}
      />


    </section>
  );
}
