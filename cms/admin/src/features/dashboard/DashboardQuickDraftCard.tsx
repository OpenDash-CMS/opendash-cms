import React, { useEffect, useMemo, useState } from 'react';
import { ApiClientError } from '../../api/client.ts';
import {
  createEntryComposite,
  effectiveContentTypeSettings,
  getEffectiveEditorConfig,
  type OwnedContentTypeWithSettings,
} from '../../api/content.ts';
import { ADMIN_CONTROL_CLASS, AdminAlert, AdminButton } from '../../components/AdminPrimitives.tsx';
import { useI18n } from '../../i18n/index.tsx';
import { metadataLabel } from '../../i18n/metadata.ts';
import type { ContentFieldValue } from '../content/types.ts';
import { singleEditHashForEntry, slugFromTitle } from '../editor/singleEditHelpers.ts';

export interface QuickDraftTypeOption {
  key: string;
  label: string;
}

export function pickQuickDraftTypes(
  cptTypes: OwnedContentTypeWithSettings[],
  __: (msgid: string) => string,
): QuickDraftTypeOption[] {
  const options: QuickDraftTypeOption[] = [];
  const seen = new Set<string>();
  for (const ct of cptTypes) {
    const key = ct.descriptor.key;
    if (key === 'pattern' || key === 'section' || seen.has(key)) continue;
    if (effectiveContentTypeSettings(key, ct.descriptor.settings).publication !== 'draft_publish') continue;
    seen.add(key);
    options.push({
      key,
      label: ct.descriptor.settings?.menu_name?.trim() || metadataLabel(ct.descriptor, 'label', ct.descriptor.label),
    });
  }
  if (!seen.has('post')) options.unshift({ key: 'post', label: __('Post') });
  if (!seen.has('page')) options.splice(1, 0, { key: 'page', label: __('Page') });
  return options;
}

function escapeHtml(raw: string): string {
  return raw.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;').replace(/'/g, '&#39;');
}

export function plainTextToHtmlParagraphs(text: string): string {
  const trimmed = text.trim();
  if (!trimmed) return '';
  return trimmed
    .split(/\r?\n\s*\r?\n+/)
    .map((block) => block.trim())
    .filter(Boolean)
    .map((block) => `<p>${escapeHtml(block).replace(/\r?\n/g, '<br />')}</p>`)
    .join('');
}

function newEntryHashForType(typeKey: string): string {
  if (typeKey === 'post') return '#/posts/new';
  if (typeKey === 'page') return '#/pages/new';
  return `#/cpt/${encodeURIComponent(typeKey)}/new`;
}

export const DashboardQuickDraftCard: React.FC<{
  csrfToken?: string | null;
  cptTypes: OwnedContentTypeWithSettings[];
  onCreated: () => void;
  onApiError: (error: unknown, fallback: string) => void;
}> = ({ csrfToken, cptTypes, onCreated, onApiError }) => {
  const { __ } = useI18n();
  const typeOptions = useMemo(() => pickQuickDraftTypes(cptTypes, __), [cptTypes, __]);
  const [typeKey, setTypeKey] = useState<string>('post');
  const [title, setTitle] = useState('');
  const [notes, setNotes] = useState('');
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState('');
  const [errorNeedsFullEditor, setErrorNeedsFullEditor] = useState(false);
  const [created, setCreated] = useState<{ id: number; content_type_key: string; title: string } | null>(null);

  useEffect(() => {
    if (!typeOptions.some((opt) => opt.key === typeKey)) setTypeKey(typeOptions[0]?.key ?? 'post');
  }, [typeOptions, typeKey]);

  const handleSubmit = async (event: React.FormEvent) => {
    event.preventDefault();
    const cleanTitle = title.trim();
    if (!csrfToken || !cleanTitle || saving) return;
    setSaving(true);
    setError('');
    setErrorNeedsFullEditor(false);
    setCreated(null);
    try {
      const cfg = await getEffectiveEditorConfig(typeKey);
      const settings = effectiveContentTypeSettings(typeKey, cfg.settings);
      const values: Record<string, ContentFieldValue> = {};
      if (notes.trim()) {
        if (cfg.effective_fields.body?.editable && settings.supports.includes('editor')) {
          values.body = plainTextToHtmlParagraphs(notes);
        } else {
          const fallbackField = Object.values(cfg.effective_fields).find(
            (f) => f.editable && f.effective_status === 'active' && f.definition.key !== 'body'
              && (f.definition.type === 'textarea' || f.definition.type === 'text'),
          );
          if (fallbackField) values[fallbackField.definition.key] = notes.trim();
        }
      }
      const res = await createEntryComposite(
        typeKey,
        {
          expected_schema_token: cfg.schema_token,
          title: cleanTitle,
          slug: slugFromTitle(cleanTitle) || 'quick-draft',
          auto_unique_slug: true,
          publication_status: 'draft',
          values,
        },
        csrfToken,
      );
      setTitle('');
      setNotes('');
      setCreated({ id: res.entry.id, content_type_key: res.entry.content_type_key, title: res.entry.title });
      onCreated();
    } catch (cause) {
      if (cause instanceof ApiClientError && cause.status === 401) {
        onApiError(cause, __('Your session expired. Your draft input is kept here.'));
      } else {
        setErrorNeedsFullEditor(cause instanceof ApiClientError && cause.status === 422);
        setError(cause instanceof Error ? cause.message : __('Could not save quick draft.'));
      }
    } finally {
      setSaving(false);
    }
  };

  return (
    <section className="min-w-0 rounded-xl border border-zinc-200 bg-white p-4" aria-labelledby="dashboard-quick-draft-heading" data-testid="dashboard-quick-draft">
      <div className="pb-3">
        <h3 id="dashboard-quick-draft-heading" className="text-sm font-semibold text-zinc-950">{__('Quick Draft')}</h3>
        <p className="text-xs text-zinc-500">{__('Capture an idea right away as a private draft.')}</p>
      </div>

      <form className="space-y-3" onSubmit={(event) => void handleSubmit(event)}>
        {created && (
          <AdminAlert tone="success" className="flex flex-wrap items-center justify-between gap-2 text-xs">
            <span>{__('Saved draft “{{title}}”.', { title: created.title })}</span>
            <a href={singleEditHashForEntry(created.content_type_key, created.id)} className="font-semibold underline hover:text-emerald-950">
              {__('Continue editing')}
            </a>
          </AdminAlert>
        )}
        {error && (
          <AdminAlert tone="error" className="flex flex-wrap items-center justify-between gap-2 text-xs">
            <span>{error}</span>
            {errorNeedsFullEditor && (
              <a href={newEntryHashForType(typeKey)} className="font-semibold underline hover:text-rose-950">
                {__('Open full editor')}
              </a>
            )}
          </AdminAlert>
        )}

        <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
          <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700 sm:col-span-1">
            <span>{__('Content type')}</span>
            <select id="quick-draft-type" className={ADMIN_CONTROL_CLASS} value={typeKey} disabled={saving} onChange={(e) => setTypeKey(e.target.value)}>
              {typeOptions.map((opt) => <option key={opt.key} value={opt.key}>{opt.label}</option>)}
            </select>
          </label>
          <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700 sm:col-span-2">
            <span>{__('Title')}</span>
            <input id="quick-draft-title" type="text" required maxLength={200} className={ADMIN_CONTROL_CLASS}
              placeholder={__('Draft title…')} value={title} disabled={saving} onChange={(e) => setTitle(e.target.value)} />
          </label>
        </div>

        <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
          <span>{__('Notes / Content')}</span>
          <textarea id="quick-draft-notes" rows={3} className={`${ADMIN_CONTROL_CLASS} min-h-20 resize-y py-2`}
            placeholder={__('Optional draft notes or opening paragraph…')} value={notes} disabled={saving} onChange={(e) => setNotes(e.target.value)} />
        </label>

        <div className="flex justify-end">
          <AdminButton type="submit" variant="primary" size="sm" data-testid="quick-draft-submit" loading={saving} disabled={!csrfToken || !title.trim() || saving}>
            {__('Save draft')}
          </AdminButton>
        </div>
      </form>
    </section>
  );
};
