import React from 'react';
import { InlineRichTextEditor } from './InlineRichTextEditor.tsx';
import { useI18n } from '../../i18n/index.tsx';
import type { FieldSpec } from '../types.ts';

export const RichTextControl: React.FC<{
  field: FieldSpec;
  value: unknown;
  disabled?: boolean;
  csrfToken?: string | null;
  onChange: (nextHtml: string) => void;
}> = ({ field, value, disabled = false, onChange, csrfToken }) => {
  const { __ } = useI18n();
  const html = typeof value === 'string' ? value : '';
  const toolbarNote = field.toolbar === 'minimal'
    ? __("Toolbar: Minimal formatting")
    : __("Toolbar: Standard formatting");

  return (
    <div className="space-y-1">
      <InlineRichTextEditor
        label={field.label}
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
