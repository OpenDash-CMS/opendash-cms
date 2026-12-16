import { metadataLabel } from '../../i18n/metadata.ts';
import { useEffect, useId, useRef, useState } from 'react';
import type { Editor } from 'tinymce';
import { useUnfilteredHtmlEnabled } from '../../auth/unfilteredHtmlContext.tsx';
import { useI18n } from '../../i18n/index.tsx';
import { MediaPicker } from '../../features/media/MediaPicker.tsx';
import { getMedia } from '../../api/media.ts';
import { resolveRichTextMedia } from './richTextMedia.ts';
import { cleanRichText, registerRichTextFlush, sanitizeRichHtmlForVisual } from './richTextHtml.ts';
export interface TinyMceEditorProps {
  value: string;
  label: string;
  disabled?: boolean;
  maxBytes?: number;
  toolbar?: 'minimal' | 'standard';
  csrfToken?: string | null;
  projected?: boolean;
  hideLabel?: boolean;
  unfilteredHtml?: boolean;
  onChange: (html: string, editor?: Editor) => void;
  onReady?: (editor: Editor) => void;
  onSaveShortcut?: () => void;
  validate?: () => boolean;
}

export function isDynamicImportError(cause: unknown): boolean {
  const message = cause instanceof Error ? `${cause.name}: ${cause.message}` : String(cause ?? '');
  return /Failed to fetch dynamically imported module|Importing a module script failed|error loading dynamically imported module|ChunkLoadError|Unable to preload CSS/i.test(message);
}

export function TinyMceEditor(props: TinyMceEditorProps) {
  const { __, uiLocale, bootstrap } = useI18n();
  const contextUnfiltered = useUnfilteredHtmlEnabled();
  const unfiltered = props.unfilteredHtml ?? contextUnfiltered;
  const id = useId();
  const wrapperRef = useRef<HTMLDivElement>(null);
  const target = useRef<HTMLTextAreaElement>(null);
  const instance = useRef<Editor | null>(null);
  const latest = useRef(props); latest.current = props;
  const onSaveShortcutRef = useRef(props.onSaveShortcut);
  onSaveShortcutRef.current = props.onSaveShortcut;
  const emitted = useRef(props.value);
  const serialized = useRef('');
  const replacement = useRef(false); replacement.current = props.value !== emitted.current;
  const [ready, setReady] = useState(false);
  const [error, setError] = useState('');
  const [chunkError, setChunkError] = useState(false);
  const [retry, setRetry] = useState(0);
  const [picker, setPicker] = useState(false);
  const languageToken = `${uiLocale}:${bootstrap.catalog_etag}`;
  const desiredLanguage = useRef(languageToken); desiredLanguage.current = languageToken;
  const languageDraft = useRef<{ html: string; value: string; projected: boolean; bookmark: ReturnType<Editor['selection']['getBookmark']> } | null>(null);
  const bookmark = useRef<ReturnType<Editor['selection']['getBookmark']>>();
  const emit = () => {
    const editor = instance.current;
    if (replacement.current) return false;
    if (!editor || editor.mode.isReadOnly()) return true;
    try {
      const html = editor.getContent();
      if (html !== serialized.current) {
        const canonical = latest.current.projected ? html : cleanRichText(html, { unfiltered: latest.current.unfilteredHtml ?? contextUnfiltered });
        latest.current.onChange(canonical, editor);
        if (!latest.current.projected) emitted.current = canonical;
        serialized.current = html;
      }
      return latest.current.validate?.() ?? true;
    } catch (cause) { setError(String(cause)); return false; }
  };
  useEffect(() => {
    let cancelled = false;
    let created: Editor | null = null;
    setReady(false);
    setError('');
    setChunkError(false);
    void Promise.all([import('./tinyMceBundle.ts'), latest.current.projected ? Promise.resolve() : resolveRichTextMedia(latest.current.value)]).then(async ([{ default: tiny, registerTinyMceLanguage }]) => {
      if (cancelled || !target.current) return;
      const editors = await tiny.init({
        target: target.current, license_key: 'gpl', promotion: false,
        language: registerTinyMceLanguage(tiny, uiLocale),
        skin_url: 'default', content_css: 'default',
        height: 440, min_height: 240, menubar: false, plugins: 'lists link table',
        toolbar: latest.current.toolbar === 'minimal'
          ? 'undo redo | bold italic | bullist numlist | link'
          : 'undo redo | blocks | bold italic underline strikethrough | bullist numlist | link odimage table | removeformat',
        block_formats: `${__('Paragraph')}=p; ${__('Heading 2')}=h2; ${__('Heading 3')}=h3; ${__('Heading 4')}=h4; ${__('Blockquote')}=blockquote; ${__('Preformatted')}=pre`,
        convert_urls: false, relative_urls: false, statusbar: true,
        object_resizing: false, paste_data_images: false,
        editable_root: !latest.current.projected,
        noneditable_class: 'od-builder-protected', editable_class: 'od-builder-editable',
        ...(unfiltered
          ? {
              valid_elements: '*[*]',
              extended_valid_elements: '*[*]',
              valid_children: '+body[style|link|meta|script]',
              verify_html: false,
            }
          : {
              extended_valid_elements: 'div[class|contenteditable|data-od-shell|data-od-slot],button[type|class],img[src|alt|data-od-media-id]',
            }),
        content_style: '.od-builder-protected{border:1px solid #d4d4d8;border-radius:6px;padding:10px;margin:8px 0;background:#fafafa}.od-builder-label{font:12px sans-serif;color:#52525b}.od-builder-editable{background:white;min-height:28px;padding:8px;border:1px dashed #a1a1aa;border-radius:4px}.od-builder-editable p{margin:.25em 0}.od-builder-insertion{min-height:10px;padding:3px;margin:4px 0}.od-builder-insertion p{margin:0;line-height:16px}img{max-width:100%;height:auto}' +
          '.od-gap{border:0;min-height:1em;padding:0;cursor:text}.od-gap:focus{outline:none}.od-summary{background:#f7f8fa;border:1px solid #e1e4ea;border-left:3px solid #4778e6;padding:12px 16px;margin:12px 0;user-select:text;overflow-wrap:anywhere}' +
          '.od-summary .od-builder-label{display:flex;flex-wrap:wrap;justify-content:space-between;align-items:center;gap:6px;font:600 13px system-ui;color:#52525b}.od-summary-text{font:14px/1.6 system-ui;white-space:pre-wrap;margin-top:8px}.od-source{font:500 13px system-ui;color:#2354be;background:none;border:0;cursor:pointer;padding:3px}.od-source:hover{text-decoration:underline}',
        setup(editor) {
          editor.ui.registry.addButton('odimage', {
            icon: 'image', tooltip: __('Image'), onAction() {
              bookmark.current = editor.selection.getBookmark(2, true); setPicker(true);
            },
          });
          editor.on('init', () => {
            if (cancelled) { editor.remove(); return; }
            created = editor; instance.current = editor;
            editor.setContent(latest.current.projected ? latest.current.value : sanitizeRichHtmlForVisual(latest.current.value, { unfiltered }));
            serialized.current = editor.getContent(); emitted.current = latest.current.value; replacement.current = false;
            editor.mode.set(latest.current.disabled ? 'readonly' : 'design');
            setReady(true);
            latest.current.onReady?.(editor);
            const draft = languageDraft.current;
            languageDraft.current = null;
            if (draft && draft.value === latest.current.value && draft.projected === Boolean(latest.current.projected)) {
              editor.setContent(draft.html);
              serialized.current = editor.getContent();
              try { editor.selection.moveToBookmark(draft.bookmark); } catch { /* Preserve text even when selection paths changed. */ }
            }
          });
          editor.on('input change Undo Redo', emit);
          editor.on('BeforeExecCommand', event => {
            if (latest.current.disabled) event.preventDefault();
          });
          editor.on('PastePreProcess', event => {
            // Clipboard content never carries projection identity or block source.
            event.content = cleanRichText(event.content, { unfiltered });
          });
          editor.on('copy cut', event => {
            if (!latest.current.projected) return;
            const range = editor.selection.getRng();
            const slot = editor.selection.getStart().closest('[data-od-slot]');
            if (slot && slot.contains(range.endContainer) && slot.classList.contains('od-gap')) return;
            const clipboard = (event as ClipboardEvent).clipboardData;
            if (!clipboard) { event.preventDefault(); return; }
            const selection = editor.selection.getContent();
            clipboard.setData('text/html', cleanRichText(selection, { unfiltered }));
            clipboard.setData('text/plain', editor.selection.getContent({ format: 'text' }));
            event.preventDefault();
          });
          let shortcutQueued = false;
          const handleEditorSaveShortcut = () => {
            if (shortcutQueued) return;
            shortcutQueued = true;
            emit();
            queueMicrotask(() => {
              shortcutQueued = false;
              if (onSaveShortcutRef.current) {
                onSaveShortcutRef.current();
              } else {
                (wrapperRef.current ?? window).dispatchEvent(
                  new KeyboardEvent('keydown', {
                    key: 's',
                    code: 'KeyS',
                    ctrlKey: true,
                    bubbles: true,
                    cancelable: true,
                  }),
                );
              }
            });
          };
          editor.addShortcut('meta+s', 'Save entry', handleEditorSaveShortcut);
          editor.on('keydown', event => {
            if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === 's') {
              event.preventDefault();
              event.stopPropagation();
              handleEditorSaveShortcut();
            }
          });
        },
      });
      if (cancelled) editors.forEach(editor => editor.remove());
      else if (!editors.length) setError(__('Could not load the text editor. Your content is retained.'));
    }).catch(cause => {
      if (cancelled) return;
      const staleChunk = isDynamicImportError(cause);
      setChunkError(staleChunk);
      setError(
        staleChunk
          ? __('The editor assets were updated. Reload the page to load the latest editor. Your content is retained.')
          : __('Could not load the text editor. Your content is retained.'),
      );
    });
    const unregister = registerRichTextFlush(() => !target.current?.isConnected || emit());
    return () => {
      if (created && !created.removed && languageToken !== desiredLanguage.current && !replacement.current) {
        try {
          languageDraft.current = { html: created.getContent(), value: latest.current.value, projected: Boolean(latest.current.projected), bookmark: created.selection.getBookmark(2, true) };
          if (latest.current.validate?.() !== false) {
            const emitted = emit();
            if (emitted && languageDraft.current && !latest.current.projected) languageDraft.current.value = cleanRichText(languageDraft.current.html, { unfiltered });
          }
        } catch { /* Existing draft ownership remains with the parent. */ }
      }
      cancelled = true; unregister(); created?.remove(); instance.current = null;
    };
  }, [retry, props.projected, uiLocale, bootstrap.catalog_etag, unfiltered]);
  useEffect(() => {
    const editor = instance.current;
    if (!editor || props.value === emitted.current) return;
    // Parent echo equals the canonical value produced by this editor.
    let live = true;
    const update = () => {
      if (!live || editor.removed) return;
      const canonical = props.projected ? editor.getContent() : cleanRichText(editor.getContent(), { unfiltered });
      if (props.value !== canonical) {
        editor.setContent(props.projected ? props.value : sanitizeRichHtmlForVisual(props.value, { unfiltered }));
        editor.undoManager.clear(); serialized.current = editor.getContent();
        latest.current.onReady?.(editor);
      }
      emitted.current = props.value; replacement.current = false;
      editor.mode.set(latest.current.disabled ? 'readonly' : 'design');
    };
    if (props.projected) update();
    else void resolveRichTextMedia(props.value).then(update).catch(() => { if (live) setError(__('Could not resolve an image. Your original content is retained.')); });
    return () => { live = false; };
  }, [props.value, props.projected, unfiltered]);
  useEffect(() => { instance.current?.mode.set(props.disabled || replacement.current ? 'readonly' : 'design'); }, [props.disabled, props.value]);
  return <div ref={wrapperRef} data-testid="tinymce-editor" className={props.hideLabel ? 'min-w-0' : 'min-w-0 space-y-2'}>
    {!props.hideLabel && <label htmlFor={id} className="text-xs font-semibold text-zinc-700">{metadataLabel(props, 'label', props.label)}</label>}
    <textarea
      readOnly
      ref={target}
      id={id}
      aria-label={metadataLabel(props, 'label', props.label)}
      defaultValue={props.projected ? '' : props.value}
      className="sr-only"
      tabIndex={-1}
      aria-hidden="true"
    />
    {!ready && !error && (
      <div role="status" data-testid="tinymce-editor-loading" className="flex min-h-[240px] items-center justify-center rounded-lg border border-zinc-200 bg-zinc-50/60 px-3 py-6 text-xs text-zinc-500">
        {__('Loading text editor…')}
      </div>
    )}
    {error && (
      <div role="alert" data-testid="tinymce-editor-error" className="mt-2 flex flex-wrap items-center gap-2 rounded-lg border border-rose-200 bg-rose-50 px-3 py-2 text-xs text-rose-700">
        <span>{error}</span>
        <button type="button" className="font-medium underline" onClick={() => setRetry(n => n + 1)}>{__('Retry')}</button>
        {chunkError && (
          <button type="button" data-testid="tinymce-editor-reload" className="font-medium underline" onClick={() => window.location.reload()}>
            {__('Reload page')}
          </button>
        )}
      </div>
    )}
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
