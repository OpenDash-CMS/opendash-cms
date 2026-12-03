import { useState } from 'react';
import { useI18n } from '../../i18n/index.tsx';
import { TinyMceEditor, type TinyMceEditorProps } from './TinyMceEditor.tsx';
import { flushRichTextEditors } from './richTextHtml.ts';
export type InlineRichTextEditorProps = TinyMceEditorProps;
export function InlineRichTextEditor(props: InlineRichTextEditorProps) {
  const { __ } = useI18n();
  const [source, setSource] = useState(false);
  const bytes = new TextEncoder().encode(props.value).length;
  const over = bytes > (props.maxBytes ?? 32768);
  return <div className="min-w-0 space-y-2" data-testid="inline-richtext-editor">
    <button type="button" disabled={props.disabled} aria-pressed={source} onClick={() => {
      if (flushRichTextEditors()) setSource(!source);
    }}>{source ? __('Visual') : __('HTML source')}</button>
    {source ? <textarea aria-label={props.label} disabled={props.disabled} value={props.value}
      onChange={event => props.onChange(event.target.value)} className="min-h-64 w-full rounded border p-2 font-mono text-sm" />
      : <TinyMceEditor {...props} />}
    <p className={over ? 'text-xs text-red-700' : 'text-xs text-zinc-500'}>{bytes}/{props.maxBytes ?? 32768} bytes</p>
  </div>;
}
