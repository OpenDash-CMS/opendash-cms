import { useCallback, useEffect, useRef, useState } from 'react';
import { ApiClientError } from '../../api/client.ts';
import {
  createContactForm,
  deleteContactForm,
  getContactInbox,
  listContactForms,
  updateContactForm,
  type ContactFormField,
  type ContactFormRecord,
} from '../../api/contact.ts';
import { useAdminConfirm } from '../../components/AdminConfirmProvider.tsx';
import {
  ADMIN_CONTROL_CLASS,
  AdminAlert,
  AdminButton,
  AdminPageHeader,
  AdminTabPanel,
  AdminTabs,
} from '../../components/AdminPrimitives.tsx';
import { ConfirmDialog } from '../../components/ConfirmDialog.tsx';
import { useAdminSaveShortcut } from '../../components/useAdminSaveShortcut.ts';
import { useRowUids } from '../../components/useRowUids.ts';
import { useI18n } from '../../i18n/index.tsx';
import { metadataLabel } from '../../i18n/metadata.ts';
import { useShellDirtyScope } from '../../shell/AdminShellContext.tsx';
import { slugFromTitle } from '../editor/singleEditHelpers.ts';
import { moveArrayItem, snakeKeyFromLabel, uniqueFieldKey } from '../field-groups/fieldBuilderHelpers.ts';
import { ContactFieldRowEditor } from './ContactFieldRowEditor.tsx';
import { ContactFormSheetPanel } from './ContactFormSheetPanel.tsx';
import { ContactInboxPanel } from './ContactInboxPanel.tsx';

type ContactTabId = 'forms' | 'inbox';

interface Props {
  onDirtyChange?: (dirty: boolean) => void;
  csrfToken: string | null;
  initialTab?: ContactTabId;
  onApiError: (error: unknown) => void;
}

function normalizeContactField(f: ContactFormField): ContactFormField {
  const placeholder = f.kind !== 'checkbox' && f.placeholder?.trim() ? f.placeholder.trim() : undefined;
  const default_value = f.default_value?.trim() ? f.default_value.trim() : undefined;
  const col_span = f.col_span != null && f.col_span >= 1 && f.col_span < 12 ? f.col_span : undefined;
  return {
    key: f.key, label: f.label, kind: f.kind, required: f.required,
    ...(f.options !== undefined ? { options: f.options } : {}),
    ...(placeholder !== undefined ? { placeholder } : {}),
    ...(default_value !== undefined ? { default_value } : {}),
    ...(col_span !== undefined ? { col_span } : {}),
  };
}

export function ContactPanel({ csrfToken, initialTab = 'forms', onDirtyChange, onApiError }: Props) {
  const { __, _x } = useI18n();
  const confirmAction = useAdminConfirm();
  const makeDefaultFields = (): ContactFormField[] => [
    { key: 'name', label: __('Full name'), kind: 'text', required: true },
    { key: 'email', label: __('Email'), kind: 'email', required: true },
    { key: 'message', label: __('Message'), kind: 'textarea', required: true },
  ];

  const [optionBuffers, setOptionBuffers] = useState<Record<string, string>>({});
  const [forms, setForms] = useState<ContactFormRecord[]>([]);
  const [selectedId, setSelectedId] = useState<number | null>(null);
  const [slug, setSlug] = useState(() => __('contact'));
  const [title, setTitle] = useState(__('Contact'));
  const [status, setStatus] = useState<'active' | 'disabled'>('active');
  const [fields, setFields] = useState<ContactFormField[]>(makeDefaultFields);
  const [replyToField, setReplyToField] = useState<string>('email');
  const [inboxUnreadCount, setInboxUnreadCount] = useState(0);
  const [slugEdited, setSlugEdited] = useState(false);
  const [manualKeys, setManualKeys] = useState<Set<string>>(new Set());
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState('');
  const [errorMessage, setErrorMessage] = useState('');
  const [formConflict, setFormConflict] = useState(false);
  const [activeTab, setActiveTab] = useState<ContactTabId>(initialTab);
  const [confirmDeleteFormOpen, setConfirmDeleteFormOpen] = useState(false);
  const [sheetDirty, setSheetDirty] = useState(false);
  const [sheetResetEpoch, setSheetResetEpoch] = useState(0);

  const autoRowsRef = useRef(new WeakSet<ContactFormField>());
  const fieldUids = useRowUids(fields);
  const normFieldsJson = JSON.stringify(fields.map(normalizeContactField));
  const savedForm = selectedId != null ? forms.find((f) => f.id === selectedId) : undefined;
  const formDirty = Boolean(
    savedForm
      ? slug !== savedForm.slug || title !== savedForm.title || status !== savedForm.status
        || normFieldsJson !== JSON.stringify(savedForm.schema.fields.map(normalizeContactField))
        || replyToField !== (savedForm.schema.reply_to_field ?? '')
      : slug !== __('contact') || title !== __('Contact') || status !== 'active'
        || replyToField !== 'email' || normFieldsJson !== JSON.stringify(makeDefaultFields().map(normalizeContactField)),
  );
  const anyDirty = formDirty || sheetDirty;

  useEffect(() => { onDirtyChange?.(anyDirty); }, [anyDirty, onDirtyChange]);
  useEffect(() => () => onDirtyChange?.(false), [onDirtyChange]);

  const refreshUnreadCount = useCallback(async () => {
    try {
      const res = await getContactInbox({ triage_status: 'unread', limit: 1 });
      setInboxUnreadCount(res.total);
    } catch { /* Best-effort badge refresh; Inbox tab surfaces full fetch errors. */ }
  }, []);

  const reportError = (err: unknown, fallback: string) => { setErrorMessage(err instanceof Error ? err.message : fallback); onApiError(err); };

  useEffect(() => { setActiveTab(initialTab); }, [initialTab]);

  const selectForm = useCallback((form: ContactFormRecord | null) => {
    setOptionBuffers({});
    setSlugEdited(false);
    setManualKeys(new Set());
    setErrorMessage('');
    setFormConflict(false);
    autoRowsRef.current = new WeakSet<ContactFormField>();
    if (!form) {
      setSelectedId(null); setSheetDirty(false); setSlug(__('contact')); setTitle(__('Contact'));
      setStatus('active'); setFields(makeDefaultFields()); setReplyToField('email');
      return;
    }
    setSelectedId(form.id); setSlug(form.slug); setTitle(form.title); setStatus(form.status);
    setFields(form.schema.fields); setReplyToField(form.schema.reply_to_field ?? '');
  }, []);

  const discardAllContactChanges = useCallback(() => {
    selectForm(selectedId != null ? forms.find((f) => f.id === selectedId) ?? null : null);
    setSheetDirty(false);
    setSheetResetEpoch((v) => v + 1);
  }, [forms, selectedId, selectForm]);

  useShellDirtyScope({
    key: 'contact',
    label: __('Contact forms'),
    hash: '#/contact',
    dirty: anyDirty,
    onDiscard: discardAllContactChanges,
  });

  const requestDiscardOrSwitch = async (nextAction: () => void) => {
    if (!anyDirty || (await confirmAction(__('Discard unsaved form or Google Sheets changes?')))) {
      nextAction();
    }
  };

  const loadAll = async (autoSelectFirst = false) => {
    try {
      setErrorMessage('');
      const [formList] = await Promise.all([listContactForms(), refreshUnreadCount()]);
      setForms(formList);
      if (autoSelectFirst && formList.length > 0) selectForm(formList[0]);
      return formList;
    } catch (err) { reportError(err, __('Could not load contact forms.')); return []; }
  };

  useEffect(() => { void loadAll(true); }, []);

  const saveForm = async () => {
    if (busy) return;
    setBusy(true); setNotice(''); setErrorMessage(''); setFormConflict(false);
    try {
      const payload = {
        slug: slug.trim(), title: title.trim(), status,
        schema: { version: 1, fields: fields.map(normalizeContactField), reply_to_field: replyToField.trim() || null },
      };
      if (selectedId == null) {
        selectForm(await createContactForm(csrfToken, payload));
        setNotice(__('Contact form created.'));
      } else {
        const current = forms.find((f) => f.id === selectedId);
        if (!current) return;
        selectForm(await updateContactForm(csrfToken, selectedId, current.version, payload));
        setNotice(__('Contact form updated.'));
      }
      await loadAll();
    } catch (err) {
      setFormConflict(err instanceof ApiClientError && (err.status === 409 || err.status === 412));
      reportError(err, __('Could not save contact form.'));
    } finally { setBusy(false); }
  };

  useAdminSaveShortcut(activeTab === 'forms' && !busy && formDirty, () => void saveForm());

  const handleDeleteForm = async () => {
    if (selectedId == null) return;
    const current = forms.find((f) => f.id === selectedId);
    if (!current) return;
    setBusy(true); setNotice(''); setErrorMessage(''); setFormConflict(false);
    try {
      await deleteContactForm(csrfToken, current.id, current.version);
      selectForm(null);
      setNotice(__('Contact form deleted.'));
      await loadAll(true);
    } catch (err) { reportError(err, __('Could not delete contact form.')); }
    finally { setBusy(false); }
  };

  const handleAddField = () => {
    if (fields.length >= 20) return;
    const added: ContactFormField = {
      key: uniqueFieldKey('field', fields),
      label: __('Field {{value1}}', { value1: fields.length + 1 }),
      kind: 'text',
      required: false,
    };
    autoRowsRef.current.add(added);
    setFields([...fields, added]);
  };

  return (
    <section id="contact-forms-panel" className="space-y-4">
      <AdminPageHeader
        eyebrow={__('Content')}
        title={__('Contact forms & inbox')}
        description={__('Design safe contact forms (no public JavaScript) and view incoming messages.')}
        actions={
          <>
            <a href="#/settings/smtp" data-testid="contact-smtp-link"
              className="inline-flex h-8 items-center rounded-md border border-zinc-300 bg-white px-2.5 text-xs font-medium text-zinc-800 no-underline transition-colors hover:border-zinc-400 hover:bg-zinc-50 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent">
              {__('Email notifications')}
            </a>
            <AdminButton type="button" variant="secondary" size="sm"
              onClick={() => void requestDiscardOrSwitch(() => { selectForm(null); setActiveTab('forms'); })}>
              {__('+ New form')}
            </AdminButton>
          </>
        }
      />

      {errorMessage && (
        <AdminAlert tone="error" className="flex flex-wrap items-center justify-between gap-2">
          <span>{errorMessage}</span>
          {formConflict && selectedId != null && (
            <AdminButton variant="secondary" size="sm" disabled={busy}
              onClick={async () => {
                const latestList = await loadAll();
                const latest = latestList.find((f) => f.id === selectedId) ?? null;
                selectForm(latest);
              }}>
              {__('Reload latest form')}
            </AdminButton>
          )}
        </AdminAlert>
      )}
      {notice && <AdminAlert tone="success">{notice}</AdminAlert>}

      <AdminTabs
        wrap
        tabs={[
          { id: 'forms', label: __('Forms'), badge: forms.length, dirty: anyDirty },
          { id: 'inbox', label: __('Inbox'), badge: inboxUnreadCount, badgeTone: inboxUnreadCount > 0 ? 'warning' : 'neutral' },
        ]}
        activeId={activeTab}
        onChange={(next) => {
          setActiveTab(next);
          if (!anyDirty) window.location.hash = next === 'inbox' ? '#/contact/inbox' : '#/contact';
        }}
        ariaLabel={__('Contact forms and inbox sections')}
        testId="contact-tabs"
        idPrefix="contact"
      />

      <AdminTabPanel active={activeTab === 'forms'} id="contact-panel-forms" labelledBy="contact-tab-forms" className="space-y-6">
        <div className="space-y-4 pt-1">
          {forms.length > 0 && (
            <div className="flex flex-wrap gap-2">
              {forms.map((f) => (
                <AdminButton key={f.id} type="button" size="sm" variant={selectedId === f.id ? 'primary' : 'secondary'}
                  onClick={() => void requestDiscardOrSwitch(() => selectForm(f))}>
                  {metadataLabel(f, 'title', f.title)} (#{f.id})
                </AdminButton>
              ))}
            </div>
          )}

          <div>
            <h3 className="m-0 text-sm font-semibold text-zinc-950">{__('Form fields & settings')}</h3>
            <p className="mt-0.5 text-xs text-zinc-500">{__('Configure form fields, slug, and reply-to address.')}</p>
          </div>

          <form onSubmit={(e) => { e.preventDefault(); void saveForm(); }} className="space-y-4">
            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
              <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
                <span>{__('Slug')}</span>
                <input type="text" className={ADMIN_CONTROL_CLASS} value={slug} required
                  onChange={(e) => { setSlug(e.target.value); setSlugEdited(true); }} />
              </label>
              <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
                <span>{__('Title')}</span>
                <input type="text" className={ADMIN_CONTROL_CLASS} value={title} required
                  onChange={(e) => { setTitle(e.target.value); if (selectedId === null && !slugEdited) setSlug(slugFromTitle(e.target.value)); }} />
              </label>
            </div>

            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
              <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
                <span>{__('Status')}</span>
                <select className={ADMIN_CONTROL_CLASS} value={status} onChange={(e) => setStatus(e.target.value as 'active' | 'disabled')}>
                  <option value="active">{_x('Active', 'feature.contact')}</option>
                  <option value="disabled">{_x('Disabled', 'feature.contact')}</option>
                </select>
              </label>
              <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
                <span>{__('Reply-To field (optional)')}</span>
                <select className={ADMIN_CONTROL_CLASS} value={replyToField} onChange={(e) => setReplyToField(e.target.value)}>
                  <option value="">{__('None')}</option>
                  {fields.filter((f) => f.kind === 'email').map((f) => <option key={f.key} value={f.key}>{metadataLabel(f, 'label', f.label)}</option>)}
                </select>
              </label>
            </div>

            <div className="space-y-2.5">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <span className="text-xs font-medium text-zinc-700">{__('Fields ({{count}}/20)', { count: fields.length })}</span>
                <AdminButton type="button" variant="secondary" size="sm" onClick={handleAddField} disabled={fields.length >= 20}>
                  {_x('+ Add field', 'feature.contact')}
                </AdminButton>
              </div>
              <div className="hidden grid-cols-12 items-center gap-2 px-2 text-[11px] font-semibold uppercase tracking-wide text-zinc-500 sm:grid">
                <span className="col-span-4">{__('Label')}</span>
                <span className="col-span-3">{__('Key')}</span>
                <span className="col-span-3">{__('Type')}</span>
                <span className="col-span-1 text-center">{__('Required')}</span>
                <span className="col-span-1 text-right sr-only">{__('Remove')}</span>
              </div>
              {fields.map((f, idx) => (
                <ContactFieldRowEditor
                  key={fieldUids[idx]} field={f} idx={idx} uid={fieldUids[idx]} totalFields={fields.length}
                  allowAutoKey={(selectedId === null || autoRowsRef.current.has(f)) && !manualKeys.has(fieldUids[idx])}
                  optionBuffer={optionBuffers[fieldUids[idx]]}
                  onUpdateField={(rowIdx, nextField) => {
                    const prevField = fields[rowIdx];
                    if (prevField && autoRowsRef.current.has(prevField)) autoRowsRef.current.add(nextField);
                    const next = [...fields]; next[rowIdx] = nextField;
                    if (prevField?.key && replyToField === prevField.key && nextField.key !== prevField.key) setReplyToField(nextField.key);
                    setFields(next);
                  }}
                  onMarkManualKey={(uid) => setManualKeys((prev) => new Set(prev).add(uid))}
                  onRemoveField={(rowIdx) => {
                    const removedKey = fields[rowIdx]?.key;
                    setFields(fields.filter((_, i) => i !== rowIdx));
                    if (removedKey && replyToField === removedKey) setReplyToField('');
                  }}
                  onMoveField={(from, to) => setFields(moveArrayItem(fields, from, to))}
                  onOptionBufferChange={(uid, rawVal, opts) => {
                    setOptionBuffers((prev) => ({ ...prev, [uid]: rawVal }));
                    const next = [...fields]; const cur = next[idx];
                    const nextDef = cur.default_value && opts.includes(cur.default_value) ? cur.default_value : undefined;
                    const updated = { ...cur, options: opts, default_value: nextDef };
                    if (autoRowsRef.current.has(cur)) autoRowsRef.current.add(updated);
                    next[idx] = updated;
                    setFields(next);
                  }}
                  deriveAutoKey={(labelVal, rowIdx) => uniqueFieldKey(snakeKeyFromLabel(labelVal), fields.filter((_, i) => i !== rowIdx))}
                />
              ))}
            </div>

            <div className="flex flex-wrap items-center gap-2 pt-2">
              <AdminButton type="submit" variant="primary" size="md" loading={busy} disabled={busy}>
                {selectedId == null ? __('Create form') : __('Save form')}
              </AdminButton>
              <AdminButton type="button" variant="secondary" size="md" disabled={!formDirty || busy}
                onClick={() => selectForm(savedForm ?? null)}>
                {__('Discard changes')}
              </AdminButton>
              {selectedId != null && (
                <AdminButton type="button" variant="danger" size="md" disabled={busy} onClick={() => setConfirmDeleteFormOpen(true)}>
                  {__('Delete form')}
                </AdminButton>
              )}
            </div>
          </form>
        </div>

        <div className="border-t border-zinc-200 pt-6">
          {selectedId != null ? (
            <ContactFormSheetPanel
              key={`${selectedId}:${sheetResetEpoch}`}
              formId={selectedId}
              csrfToken={csrfToken}
              onDirtyChange={setSheetDirty}
              onApiError={onApiError}
            />
          ) : (
            <div className="rounded-xl border border-dashed border-zinc-300 bg-zinc-50/60 p-4 text-xs text-zinc-600">
              {__('Save this contact form first to connect Google Sheets sync.')}
            </div>
          )}
        </div>
      </AdminTabPanel>

      <AdminTabPanel active={activeTab === 'inbox'} id="contact-panel-inbox" labelledBy="contact-tab-inbox">
        {activeTab === 'inbox' && (
          <ContactInboxPanel forms={forms} csrfToken={csrfToken} onApiError={onApiError} onInboxMutated={() => void refreshUnreadCount()} />
        )}
      </AdminTabPanel>

      <ConfirmDialog open={confirmDeleteFormOpen} title={__('Delete contact form?')}
        description={__('Delete contact form “{{title}}” (#{{id}})? Existing public submissions using this slug will stop working.', { title, id: selectedId ?? '' })}
        confirmLabel={busy ? __('Deleting…') : __('Delete form')} busy={busy} testId="confirm-delete-contact-form-dialog"
        onCancel={() => setConfirmDeleteFormOpen(false)} onConfirm={() => { setConfirmDeleteFormOpen(false); void handleDeleteForm(); }} />
    </section>
  );
}
