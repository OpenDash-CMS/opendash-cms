import { useEffect, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import { useI18n } from '../i18n/index.tsx';
import { useAdminConfirm } from '../components/AdminConfirmProvider.tsx';
import { InlineRichTextEditor } from '../fields/controls/InlineRichTextEditor.tsx';
import { flushRichTextEditors } from '../fields/controls/richTextHtml.ts';
export { serializeCleanRichHtml, sanitizeRichHtmlForVisual, stripRichHtmlToPreview } from '../fields/controls/richTextHtml.ts';
interface Props {
  open: boolean; title: string; value: string; maxBytes?: number | null; disabled?: boolean;
  csrfToken?: string | null; toolbar?: 'minimal' | 'standard';
  onChange: (html: string) => void; onClose: () => void;
}
export function StudioRichTextLightbox(props: Props) {
  return props.open ? <RichTextDialog {...props} /> : null;
}
function RichTextDialog({ title, value, maxBytes, disabled, csrfToken, toolbar, onChange, onClose }: Props) {
  const { __ } = useI18n();
  const confirm = useAdminConfirm();
  const [draft, setDraft] = useState(value);
  const latest = useRef(value);
  const opener = useRef(document.activeElement as HTMLElement | null);
  const panel = useRef<HTMLDivElement>(null);
  const confirming = useRef(false);
  const closeRef = useRef<() => void>(() => {});
  useEffect(() => () => opener.current?.focus(), []);
  const close = async () => {
    if (!flushRichTextEditors()) return;
    if (latest.current !== value) {
      confirming.current = true;
      const discard = await confirm(__('Discard unsaved text changes?'));
      confirming.current = false;
      if (!discard) return;
    }
    onClose();
  };
  closeRef.current = () => { void close(); };
  useEffect(() => {
    panel.current?.focus();
    const key = (event: KeyboardEvent) => {
      if (confirming.current || document.querySelector('.tox-dialog-wrap')) return;
      if (event.key === 'Escape') { event.preventDefault(); closeRef.current(); }
      if (event.key === 'Tab') {
        const items = panel.current?.querySelectorAll<HTMLElement>('button:not(:disabled),textarea:not(:disabled),iframe,[tabindex="0"]');
        if (!items?.length) return;
        const first = items[0], last = items[items.length - 1];
        if (event.shiftKey && (document.activeElement === first || document.activeElement === panel.current)) { event.preventDefault(); last.focus(); }
        else if (!event.shiftKey && document.activeElement === last) { event.preventDefault(); first.focus(); }
      }
    };
    const focus = (event: FocusEvent) => {
      if (confirming.current) return;
      const node = event.target as Element;
      if (!panel.current?.contains(node) && !node.closest?.('.tox-tinymce-aux')) panel.current?.focus();
    };
    window.addEventListener('keydown', key); document.addEventListener('focusin', focus);
    return () => { window.removeEventListener('keydown', key); document.removeEventListener('focusin', focus); };
  }, []);
  return createPortal(<div className="fixed inset-0 z-[80] flex items-center justify-center bg-black/40 p-4"
    onMouseDown={event => { if (event.target === event.currentTarget) void close(); }}>
    <div ref={panel} role="dialog" aria-modal="true" aria-label={title} tabIndex={-1} data-testid="studio-richtext-lightbox"
      className="max-h-[90vh] w-full max-w-3xl overflow-auto rounded-xl bg-white p-5 shadow-xl">
    <h2 className="mb-3 text-base font-semibold">{title}</h2>
    <InlineRichTextEditor label={title} value={draft} maxBytes={maxBytes ?? 4_194_304} disabled={disabled}
      csrfToken={csrfToken} toolbar={toolbar} onChange={html => { latest.current = html; setDraft(html); }} />
    <div className="mt-4 flex justify-end gap-3">
      <button type="button" onClick={() => void close()}>{__('Cancel')}</button>
      <button type="button" data-testid="studio-richtext-apply" disabled={disabled || new TextEncoder().encode(draft).length > (maxBytes ?? 4_194_304)}
        onClick={() => { if (flushRichTextEditors()) { onChange(latest.current); onClose(); } }}>{__('Apply')}</button>
    </div>
  </div></div>, document.body);
}
