import { metadataLabel } from '../../i18n/metadata.ts';
import React, { useState } from 'react';
import { StudioRichTextLightbox } from '../../builder/StudioRichTextLightbox.tsx';
import { InlineRichTextEditor } from './InlineRichTextEditor.tsx';
import { useI18n } from '../../i18n/index.tsx';
import type { FieldSpec } from '../types.ts';
export const RichTextControl: React.FC<{
  field: FieldSpec;
  value: unknown;
  disabled?: boolean;
  csrfToken?: string | null;
  presentation?: 'inline' | 'studio';
  onChange: (nextHtml: string) => void;
}> = ({ field, value, disabled = false, onChange, csrfToken, presentation = 'inline' }) => {
  const { __ } = useI18n();
  const [open, setOpen] = useState(false);
  const html = typeof value === 'string' ? value : '';
  const toolbarNote = field.toolbar === 'minimal'
    ? __("Toolbar: Minimal formatting")
    : __("Toolbar: Standard formatting");

  if (presentation === 'studio') return <div className="min-w-0 space-y-2">
    <textarea aria-label={metadataLabel(field, 'label', field.label)} value={html} disabled={disabled} onChange={event => onChange(event.target.value)}
      className="min-h-28 w-full rounded border border-zinc-300 p-2 font-mono text-xs" />
    <button type="button" data-testid="studio-open-richtext-btn" disabled={disabled} onClick={() => setOpen(true)}>{__('Edit with Editor')}</button>
    <StudioRichTextLightbox key={field.key} open={open} title={metadataLabel(field, 'label', field.label)} value={html} maxBytes={field.max_bytes}
      disabled={disabled} csrfToken={csrfToken} toolbar={field.toolbar} onChange={onChange} onClose={() => setOpen(false)} />
  </div>;
  return (
    <div className="space-y-1">
      <InlineRichTextEditor
        label={metadataLabel(field, 'label', field.label)}
        toolbar={field.toolbar}
        csrfToken={csrfToken}
        value={html}
        maxBytes={field.max_bytes ?? (field.key === 'body' ? 200 * 1024 : 32_768)}
        disabled={disabled}
        onChange={onChange}
      />
      <p className="text-[11px] text-zinc-500">{toolbarNote}</p>
    </div>
  );
};
