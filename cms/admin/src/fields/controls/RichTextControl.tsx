import { metadataLabel } from '../../i18n/metadata.ts';
import { AdminButton } from '../../components/AdminPrimitives.tsx';
import { FieldLabelHeader } from './BasicControls.tsx';
import React, { useId, useState } from 'react';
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
  hideLabel?: boolean;
  trailingTabAction?: React.ReactNode;
  onChange: (nextHtml: string) => void;
}> = ({ field, value, disabled = false, onChange, csrfToken, presentation = 'inline', hideLabel = false, trailingTabAction }) => {
  const { __ } = useI18n();
  const [open, setOpen] = useState(false);
  const id = useId();
  const html = typeof value === 'string' ? value : '';

  if (presentation === 'studio') return <div className="min-w-0 space-y-2">
    <div className="flex flex-wrap items-center justify-between gap-1.5">
      <FieldLabelHeader htmlFor={id} label={metadataLabel(field, 'label', field.label)} required={field.required} />
      <AdminButton type="button" variant="secondary" size="sm" data-testid="studio-open-richtext-btn"
        aria-haspopup="dialog" disabled={disabled} onClick={() => setOpen(true)}>
        <svg aria-hidden="true" width="14" height="14" viewBox="0 0 24 24" fill="none"
          stroke="currentColor" strokeWidth="1.8" strokeLinejoin="round">
          <path d="M14 5 19 10M4 20l5-1L21 7a2 2 0 0 0 0-3l-1-1a2 2 0 0 0-3 0L5 15z" />
        </svg>
        {__('Edit with Editor')}
      </AdminButton>
    </div>
    <textarea id={id} aria-label={metadataLabel(field, 'label', field.label)} value={html} disabled={disabled} onChange={event => onChange(event.target.value)}
      className="block min-h-28 w-full resize-y rounded-md border border-zinc-300 p-2 font-mono text-xs leading-relaxed focus-visible:outline-2 focus-visible:outline-od-accent" />
    <StudioRichTextLightbox key={field.key} open={open} title={metadataLabel(field, 'label', field.label)} value={html} maxBytes={field.max_bytes}
      disabled={disabled} csrfToken={csrfToken} toolbar={field.toolbar} onChange={onChange} onClose={() => setOpen(false)} />
  </div>;
  return (
    <InlineRichTextEditor
      label={metadataLabel(field, 'label', field.label)}
      toolbar={field.toolbar}
      csrfToken={csrfToken}
      value={html}
      maxBytes={field.max_bytes ?? 4_194_304}
      disabled={disabled}
      hideLabel={hideLabel}
      trailingTabAction={trailingTabAction}
      onChange={onChange}
    />
  );
};
