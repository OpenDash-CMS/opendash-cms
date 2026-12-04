import { metadataLabel } from '../../i18n/metadata.ts';
import { useEffect, useRef, useState } from 'react';
import { useI18n } from '../../i18n/index.tsx';
import { TinyMceEditor, type TinyMceEditorProps } from './TinyMceEditor.tsx';
import { cleanRichText, flushRichTextEditors, registerRichTextFlush } from './richTextHtml.ts';
import { resolveRichTextMedia } from './richTextMedia.ts';
export type InlineRichTextEditorProps = TinyMceEditorProps;
export function InlineRichTextEditor(props: InlineRichTextEditorProps) {
  const { __ } = useI18n();
  const [source, setSource] = useState(false);
  const [error, setError] = useState('');
  const pending = useRef(false);
  const sequence = useRef(0);
  const ownEcho = useRef(props.value);
  const observed = useRef(props.value);
  if (observed.current !== props.value) {
    observed.current = props.value;
    if (props.value !== ownEcho.current) { sequence.current++; pending.current = false; }
  }
  useEffect(() => registerRichTextFlush(() => !pending.current), []);
  useEffect(() => () => { sequence.current++; }, []);
  const bytes = new TextEncoder().encode(props.value).length;
  const over = bytes > (props.maxBytes ?? 32768);
  return <div className="min-w-0 space-y-2" data-testid="inline-richtext-editor">
    <button type="button" disabled={props.disabled} aria-pressed={source} onClick={() => {
      if (flushRichTextEditors()) setSource(!source);
    }}>{source ? __('Visual') : __('HTML source')}</button>
    {source ? <textarea aria-label={metadataLabel(props, 'label', props.label)} disabled={props.disabled} value={props.value}
      onChange={event => {
        const html = event.target.value; const current = ++sequence.current;
        pending.current = true; ownEcho.current = html; props.onChange(html);
        const ownerChange = props.onChange;
        void resolveRichTextMedia(html).then(() => {
          if (current !== sequence.current) return;
          const canonical = cleanRichText(html); ownEcho.current = canonical;
          ownerChange(canonical); pending.current = false; setError('');
        }).catch(() => { if (current === sequence.current) setError(__('Could not resolve an image. Your original content is retained.')); });
      }} className="min-h-64 w-full rounded border p-2 font-mono text-sm" />
      : <TinyMceEditor {...props} />}
    {error && <p role="alert">{error}</p>}
    <p className={over ? 'text-xs text-red-700' : 'text-xs text-zinc-500'}>{__('{{used}}/{{limit}} bytes', { used: bytes, limit: props.maxBytes ?? 32768 })}</p>
  </div>;
}
