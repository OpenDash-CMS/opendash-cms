import { metadataLabel } from '../../i18n/metadata.ts';
import { useEffect, useRef, useState } from 'react';
import { useUnfilteredHtmlEnabled } from '../../auth/unfilteredHtmlContext.tsx';
import { useI18n } from '../../i18n/index.tsx';
import { TinyMceEditor, type TinyMceEditorProps } from './TinyMceEditor.tsx';
import { cleanRichText, flushRichTextEditors, registerRichTextFlush } from './richTextHtml.ts';
import { resolveRichTextMedia } from './richTextMedia.ts';
export interface InlineRichTextEditorProps extends TinyMceEditorProps {
  trailingTabAction?: React.ReactNode;
}
export function InlineRichTextEditor(props: InlineRichTextEditorProps) {
  const { __ } = useI18n();
  const contextUnfiltered = useUnfilteredHtmlEnabled();
  const unfiltered = props.unfilteredHtml ?? contextUnfiltered;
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
  const maxBytes = props.maxBytes ?? 4_194_304;
  const bytes = new TextEncoder().encode(props.value).length;
  const over = bytes > maxBytes;
  const showCounter = over || bytes >= maxBytes * 0.75;
  const baseTab = 'border border-b-0 px-3 py-1.5 text-xs transition-colors focus-visible:outline-2 focus-visible:outline-od-accent disabled:opacity-50';
  const activeTab = 'border-zinc-300 bg-white font-semibold text-zinc-950 shadow-[0_1px_0_0_#ffffff]';
  const inactiveTab = 'border-zinc-200 bg-zinc-50 font-medium text-zinc-600 hover:bg-zinc-100 hover:text-zinc-900';
  return <div className="min-w-0" data-testid="inline-richtext-editor">
    <div className="flex flex-wrap items-end justify-between gap-2">
      {!props.hideLabel ? <span className="pb-1.5 text-xs font-semibold text-zinc-700">{metadataLabel(props, 'label', props.label)}</span> : <span />}
      <div role="group" aria-label={__('Editor mode')} className="relative z-10 -mb-px inline-flex items-end">
        <button
          type="button"
          disabled={props.disabled}
          aria-pressed={source}
          onClick={() => { if (!source && flushRichTextEditors()) setSource(true); }}
          className={`rounded-tl-md ${baseTab} ${source ? activeTab : inactiveTab}`}
        >
          {__('HTML')}
        </button>
        <button
          type="button"
          disabled={props.disabled}
          aria-pressed={!source}
          onClick={() => { if (source && flushRichTextEditors()) setSource(false); }}
          className={`-ml-px ${props.trailingTabAction ? '' : 'rounded-tr-md'} ${baseTab} ${!source ? activeTab : inactiveTab}`}
        >
          {__('Preview')}
        </button>
        {props.trailingTabAction}
      </div>
    </div>
    {source ? <textarea aria-label={metadataLabel(props, 'label', props.label)} disabled={props.disabled} value={props.value}
      onChange={event => {
        const html = event.target.value; const current = ++sequence.current;
        pending.current = true; ownEcho.current = html; props.onChange(html);
        const ownerChange = props.onChange;
        void resolveRichTextMedia(html).then(() => {
          if (current !== sequence.current) return;
          const canonical = cleanRichText(html, { unfiltered }); ownEcho.current = canonical;
          ownerChange(canonical); pending.current = false; setError('');
        }).catch(() => { if (current === sequence.current) setError(__('Could not resolve an image. Your original content is retained.')); });
      }} className="min-h-64 w-full rounded-b-lg rounded-tl-lg border border-zinc-300 bg-zinc-50/40 p-3 font-mono text-xs leading-relaxed text-zinc-900 focus-visible:outline-2 focus-visible:outline-od-accent" />
      : <TinyMceEditor {...props} hideLabel />}
    {error && <p role="alert" className="mt-2 text-xs text-rose-700">{error}</p>}
    {showCounter && <p className={over ? 'mt-1.5 text-xs font-medium text-rose-700' : 'mt-1.5 text-xs text-amber-700'}>{__('{{used}}/{{limit}} bytes', { used: bytes, limit: maxBytes })}</p>}
  </div>;
}
