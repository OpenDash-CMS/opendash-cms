import './inline-richtext.css';
import { useEffect, useId, useRef, useState } from 'react';
import { sanitizeRichHtmlForVisual, serializeCleanRichHtml, stripRichHtmlToPreview } from '../../builder/StudioRichTextLightbox.tsx';
import { MediaPicker } from '../../features/media/MediaPicker.tsx';
import { getMedia } from '../../api/media.ts';
import { useI18n } from '../../i18n/index.tsx';

export interface InlineRichTextEditorProps {
  value: string;
  onChange: (html: string) => void;
  label: string;
  disabled?: boolean;
  maxBytes?: number;
  csrfToken?: string | null;
}

export function InlineRichTextEditor({ value, onChange, label, disabled, maxBytes = 32768, csrfToken = null }: InlineRichTextEditorProps) {
  const { __ } = useI18n();
  const id = useId();
  const editor = useRef<HTMLDivElement>(null);
  const selection = useRef<Range | null>(null);
  const [source, setSource] = useState(false);
  const [picker, setPicker] = useState(false);
  const [link, setLink] = useState<string | null>(null);
  const [error, setError] = useState('');
  const [rows, setRows] = useState(2);
  const [columns, setColumns] = useState(2);
  const [table, setTable] = useState(false);
  useEffect(() => {
    if (!source && editor.current && document.activeElement !== editor.current) editor.current.innerHTML = sanitizeRichHtmlForVisual(value);
  }, [value, source]);
  const remember = () => {
    const current = window.getSelection();
    if (current?.rangeCount && editor.current?.contains(current.anchorNode)) selection.current = current.getRangeAt(0).cloneRange();
  };
  const restore = () => {
    editor.current?.focus();
    if (selection.current && editor.current?.contains(selection.current.commonAncestorContainer)) {
      const current = window.getSelection(); current?.removeAllRanges(); current?.addRange(selection.current);
    }
  };
  const sync = () => { if (editor.current && !disabled) onChange(serializeCleanRichHtml(editor.current)); remember(); };
  const command = (name: string, argument?: string) => {
    if (disabled) return;
    restore(); document.execCommand(name, false, argument); sync();
  };
  const insert = (node: Node) => {
    restore();
    const current = window.getSelection();
    if (!current?.rangeCount) return;
    const range = current.getRangeAt(0);
    if (!editor.current?.contains(range.commonAncestorContainer)) return;
    if (!(node instanceof Element) || disabled) return;
    document.execCommand('insertHTML', false, node.outerHTML); sync();
  };
  const tool = (text: string, action: () => void) => <button key={text} type="button" disabled={disabled || source} onMouseDown={event => { event.preventDefault(); remember(); }} onClick={action} className="rounded border border-zinc-200 bg-white px-2 py-1 text-xs hover:bg-zinc-100 disabled:opacity-40">{text}</button>;
  const bytes = new TextEncoder().encode(value).length;
  return <div className="space-y-2 rounded-lg border border-zinc-300 bg-white p-3" data-testid="inline-richtext-editor">
    <div className="flex items-center justify-between gap-2"><label htmlFor={id} className="text-sm font-semibold">{label}</label><button type="button" disabled={disabled} aria-pressed={source} onClick={() => setSource(!source)}>{source ? __('Visual') : __('HTML source')}</button></div>
    <div role="toolbar" aria-label={__('Text formatting tools')} className="flex flex-wrap gap-1">
      {['p', 'h2', 'h3', 'h4', 'blockquote', 'pre'].map(tag => tool(tag.toUpperCase(), () => command('formatBlock', tag)))}
      {[[__('Bold'), 'bold'], [__('Italic'), 'italic'], [__('Underline'), 'underline'], [__('Strikethrough'), 'strikeThrough'], [__('Bulleted list'), 'insertUnorderedList'], [__('Numbered list'), 'insertOrderedList'], [__('Undo'), 'undo'], [__('Redo'), 'redo']].map(([text, name]) => tool(text, () => command(name)))}
      {tool(__('Inline code'), () => { const code = document.createElement('code'); code.textContent = window.getSelection()?.toString() || 'code'; insert(code); })}
      {tool(__('Horizontal rule'), () => insert(document.createElement('hr')))}
      {tool(__('Insert link'), () => setLink('https://'))}
      {tool(__('Image'), () => setPicker(true))}
      {tool(__('Table'), () => setTable(!table))}
    </div>
    {link !== null && <div className="flex flex-wrap gap-2"><input aria-label={__('Link URL')} value={link} onChange={event => setLink(event.target.value)} /><button type="button" onClick={() => {
      if (!/^(https?:\/\/[^\s]+|\/(?!\/)[^\s\\]*|#[\w-]*|mailto:[^\s]+|tel:[^\s]+)$/.test(link) || link.includes('..')) { setError(__('Invalid URL.')); return; }
      command('createLink', link); setLink(null); setError('');
    }}>{__('Apply')}</button><button type="button" onClick={() => setLink(null)}>{__('Cancel')}</button></div>}
    {table && <div className="flex flex-wrap gap-2"><label>{__('Rows')}<input type="number" min={1} max={20} value={rows} onChange={e => setRows(Number(e.target.value))} /></label><label>{__('Columns')}<input type="number" min={1} max={10} value={columns} onChange={e => setColumns(Number(e.target.value))} /></label><button type="button" onClick={() => {
      if (!Number.isInteger(rows) || rows < 1 || rows > 20 || !Number.isInteger(columns) || columns < 1 || columns > 10) return;
      const node = document.createElement('table'); const body = node.createTBody();
      for (let r = 0; r < rows; r++) { const row = body.insertRow(); for (let c = 0; c < columns; c++) row.insertCell().append(document.createElement('br')); }
      insert(node); setTable(false);
    }}>{__('Insert table')}</button></div>}
    {source ? <textarea id={id} aria-label={label} disabled={disabled} value={value} onChange={event => onChange(event.target.value)} className="min-h-64 w-full font-mono text-sm" /> : <div id={id} ref={editor} role="textbox" aria-label={label} aria-multiline="true" contentEditable={!disabled} suppressContentEditableWarning onInput={sync} onKeyUp={remember} onMouseUp={remember} onBlur={remember} className="prose min-h-64 max-w-none overflow-auto rounded border border-zinc-200 p-3 focus:outline-od-accent [&_table]:border-collapse [&_td]:border [&_td]:p-2 [&_img]:max-w-full" />}
    <p className={bytes > maxBytes ? 'text-xs text-red-700' : 'text-xs text-zinc-500'}>{__('Words')}: {stripRichHtmlToPreview(value).split(/\s+/).filter(Boolean).length} · {bytes}/{maxBytes} bytes</p>
    {error && <p role="alert" className="text-sm text-red-700">{error}</p>}
    {picker && <MediaPicker mode="image" selectedIds={[]} csrfToken={csrfToken} onClose={() => setPicker(false)} onError={cause => setError(cause instanceof Error ? cause.message : __('Could not load media.'))} onApply={ids => { setPicker(false); const id = ids[0]; if (!id) return; void getMedia(id).then(asset => { const image = document.createElement('img'); image.src = `/api/admin/media/${id}/file`; image.dataset.odMediaId = id; image.alt = asset.alt_text || ''; insert(image); }).catch(cause => setError(String(cause))); }} />}
  </div>;
}
