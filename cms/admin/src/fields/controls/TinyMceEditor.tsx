import { useEffect, useId, useRef, useState } from 'react';
import type { Editor } from 'tinymce';
import { useI18n } from '../../i18n/index.tsx';
import { MediaPicker } from '../../features/media/MediaPicker.tsx';
import { getMedia } from '../../api/media.ts';
import { cleanRichText, registerRichTextFlush, sanitizeRichHtmlForVisual } from './richTextHtml.ts';

export interface TinyMceEditorProps {
  value: string;
  label: string;
  disabled?: boolean;
  maxBytes?: number;
  toolbar?: 'minimal' | 'standard';
  csrfToken?: string | null;
  projected?: boolean;
  onChange: (html: string, editor?: Editor) => void;
  onReady?: (editor: Editor) => void;
  validate?: () => boolean;
}

export function TinyMceEditor(props: TinyMceEditorProps) {
  const { __ } = useI18n();
  const id = useId();
  const target = useRef<HTMLTextAreaElement>(null);
  const instance = useRef<Editor | null>(null);
  const latest = useRef(props); latest.current = props;
  const emitted = useRef(props.value);
  const serialized = useRef('');
  const [error, setError] = useState('');
  const [retry, setRetry] = useState(0);
  const [picker, setPicker] = useState(false);
  const bookmark = useRef<ReturnType<Editor['selection']['getBookmark']>>();
  const emit = () => {
    const editor = instance.current;
    if (!editor || editor.mode.isReadOnly()) return true;
    try {
      const html = editor.getContent();
      if (html !== serialized.current) {
        latest.current.onChange(latest.current.projected ? html : cleanRichText(html), editor);
        serialized.current = html;
      }
      return latest.current.validate?.() ?? true;
    } catch (cause) { setError(String(cause)); return false; }
  };
  useEffect(() => {
    let cancelled = false;
    let created: Editor | null = null;
    setError('');
    void import('./tinyMceBundle.ts').then(async ({ default: tiny }) => {
      if (cancelled || !target.current) return;
      const editors = await tiny.init({
        target: target.current, license_key: 'gpl', promotion: false,
        skin_url: 'default', content_css: 'default',
        height: 360, min_height: 240, menubar: false, plugins: 'lists link table',
        toolbar: latest.current.toolbar === 'minimal'
          ? 'undo redo | bold italic | bullist numlist | link'
          : 'undo redo | blocks | bold italic underline strikethrough | bullist numlist | link odimage table | removeformat',
        block_formats: 'Paragraph=p; Heading 2=h2; Heading 3=h3; Heading 4=h4; Quote=blockquote; Preformatted=pre',
        convert_urls: false, relative_urls: false, statusbar: true,
        object_resizing: false, paste_data_images: false,
        editable_root: !latest.current.projected,
        noneditable_class: 'od-builder-protected', editable_class: 'od-builder-editable',
        extended_valid_elements: 'div[class|contenteditable|data-od-shell|data-od-slot],img[src|alt|data-od-media-id]',
        content_style: '.od-builder-protected{border:1px solid #d4d4d8;border-radius:6px;padding:10px;margin:8px 0;background:#fafafa}.od-builder-label{font:12px sans-serif;color:#52525b}.od-builder-editable{background:white;min-height:28px;padding:8px;border:1px dashed #a1a1aa;border-radius:4px}img{max-width:100%;height:auto}',
        setup(editor) {
          editor.ui.registry.addButton('odimage', {
            icon: 'image', tooltip: __('Image'), onAction() {
              bookmark.current = editor.selection.getBookmark(2, true); setPicker(true);
            },
          });
          editor.on('init', () => {
            if (cancelled) { editor.remove(); return; }
            created = editor; instance.current = editor;
            editor.setContent(latest.current.projected ? latest.current.value : sanitizeRichHtmlForVisual(latest.current.value));
            serialized.current = editor.getContent(); emitted.current = latest.current.value;
            editor.mode.set(latest.current.disabled ? 'readonly' : 'design');
            latest.current.onReady?.(editor);
          });
          editor.on('input change Undo Redo', emit);
          editor.on('BeforeExecCommand', event => {
            if (latest.current.disabled) event.preventDefault();
          });
          editor.on('PastePreProcess', event => {
            // Clipboard content never carries projection identity or block source.
            event.content = cleanRichText(event.content);
          });
          editor.on('copy cut', event => {
            if (!latest.current.projected) return;
            const clipboard = (event as ClipboardEvent).clipboardData;
            if (!clipboard) { event.preventDefault(); return; }
            const selection = editor.selection.getContent();
            clipboard.setData('text/html', cleanRichText(selection));
            clipboard.setData('text/plain', editor.selection.getContent({ format: 'text' }));
            event.preventDefault();
          });
        },
      });
      if (cancelled) editors.forEach(editor => editor.remove());
    }).catch(() => { if (!cancelled) setError(__('Could not load the text editor. Your content is retained.')); });
    const unregister = registerRichTextFlush(() => !target.current?.isConnected || emit());
    return () => { cancelled = true; unregister(); created?.remove(); instance.current = null; };
  }, [retry, props.projected]);
  useEffect(() => {
    const editor = instance.current;
    if (!editor || props.value === emitted.current) return;
    // Parent echo equals the canonical value produced by this editor.
    const canonical = props.projected ? editor.getContent() : cleanRichText(editor.getContent());
    if (props.value !== canonical) {
      editor.setContent(props.projected ? props.value : sanitizeRichHtmlForVisual(props.value));
      editor.undoManager.clear(); serialized.current = editor.getContent();
      latest.current.onReady?.(editor);
    }
    emitted.current = props.value;
  }, [props.value, props.projected]);
  useEffect(() => { instance.current?.mode.set(props.disabled ? 'readonly' : 'design'); }, [props.disabled]);
  return <div data-testid="tinymce-editor" className="min-w-0 space-y-2">
    <label htmlFor={id} className="text-xs font-semibold">{props.label}</label>
    <textarea readOnly ref={target} id={id} aria-label={props.label} defaultValue={props.value} />
    {error && <div role="alert">{error} <button type="button" onClick={() => setRetry(n => n + 1)}>{__('Retry')}</button></div>}
    {picker && <MediaPicker mode="image" selectedIds={[]} csrfToken={props.csrfToken ?? null}
      onClose={() => setPicker(false)} onError={cause => setError(String(cause))}
      onApply={ids => { setPicker(false); const mediaId = ids[0]; if (!mediaId) return;
        void getMedia(mediaId).then(asset => {
          const editor = instance.current; if (!editor || latest.current.disabled) return;
          editor.focus(); if (bookmark.current) editor.selection.moveToBookmark(bookmark.current);
          const image = document.createElement('img'); image.src = `/api/admin/media/${mediaId}/file`;
          image.dataset.odMediaId = mediaId; image.alt = asset.alt_text || '';
          editor.insertContent(image.outerHTML); emit();
        }).catch(cause => setError(String(cause)));
      }} />}
  </div>;
}
