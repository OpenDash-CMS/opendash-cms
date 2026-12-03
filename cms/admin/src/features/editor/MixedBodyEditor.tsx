import { useEffect, useMemo, useRef, useState } from 'react';
import type { Editor } from 'tinymce';
import type { BlockCatalogItemDto } from '../../types.ts';
import { getBlockSchemas } from '../../api/builder.ts';
import { useI18n } from '../../i18n/index.tsx';
import { TinyMceEditor } from '../../fields/controls/TinyMceEditor.tsx';
import { cleanRichText, sanitizeRichHtmlForVisual, registerRichTextFlush } from '../../fields/controls/richTextHtml.ts';
import { bindProjection, extractMixedBody, projectMixedBody } from './mixedBodyProjection.ts';

export function MixedBodyEditor({ value, onChange, disabled, csrfToken, scopeKey }: {
  value: string; onChange: (body: string) => void; disabled: boolean;
  csrfToken: string | null; scopeKey: string;
}) {
  const { __ } = useI18n();
  const [catalog, setCatalog] = useState<BlockCatalogItemDto[]>([]);
  const [catalogError, setCatalogError] = useState(false);
  const [base, setBase] = useState(value);
  const [revision, setRevision] = useState(0);
  const [error, setError] = useState('');
  const [sourceToken, setSourceToken] = useState('');
  const [sourceValue, setSourceValue] = useState('');
  const editor = useRef<Editor | null>(null);
  const lastEmitted = useRef(value);
  const invalid = useRef(false);
  const sourceDirty = useRef(false);
  const latestChange = useRef(onChange); latestChange.current = onChange;
  const projection = useMemo(() => projectMixedBody(base, catalog), [base, catalog, revision]);
  const recoveryKey = `opendash.mixed-body.${scopeKey}`;
  useEffect(() => {
    let live = true;
    void getBlockSchemas().then(items => { if (live) setCatalog(items); }).catch(() => { if (live) setCatalogError(true); });
    return () => { live = false; };
  }, []);
  useEffect(() => {
    if (value !== lastEmitted.current) {
      setBase(value); lastEmitted.current = value; invalid.current = false; setError(''); setSourceToken(''); sourceDirty.current = false;
    }
  }, [value]);
  useEffect(() => registerRichTextFlush(() => {
    if (sourceDirty.current) { setError('Apply the HTML edit before saving.'); return false; }
    return !invalid.current;
  }), []);
  const retainPending = () => {
    const root = editor.current?.getBody(); if (!root) return;
    // Tokens are ephemeral. Only plain slot edits and exact canonical source survive a reload.
    const edits = projection.slots.map(slot => root.querySelector(`[data-od-slot="${slot.token}"]`)?.innerHTML ?? slot.value);
    try { sessionStorage.setItem(recoveryKey, JSON.stringify({ source: projection.source, edits })); } catch { /* Live editor remains available. */ }
  };
  const commit = () => {
    const root = editor.current?.getBody(); if (!root || disabled) return;
    try {
      const next = extractMixedBody(projection, root);
      invalid.current = false; setError('');
      lastEmitted.current = next;
      latestChange.current(next);
      try { sessionStorage.removeItem(recoveryKey); } catch { /* optional recovery storage */ }
    } catch (cause) {
      invalid.current = true; setError(String(cause)); retainPending(); throw cause;
    }
  };
  const selected = projection.slots.find(slot => slot.token === sourceToken);
  return <div data-testid="mixed-body-editor" className="min-w-0 space-y-2">
    {(projection.diagnostic || catalogError) && <p role="status" className="text-xs text-amber-800">
      {projection.diagnostic ? __('A damaged Builder region is preserved. Repair it in Studio before editing that region.') : __('Block details could not be loaded. Existing blocks are retained.')}
    </p>}
    <TinyMceEditor key={`${revision}-${catalog.length}`} projected label={__('Content')}
      value={projection.html} disabled={disabled} csrfToken={csrfToken} onChange={commit} validate={() => !invalid.current}
      onReady={instance => {
        editor.current = instance; bindProjection(projection, instance.getBody());
        try {
          const saved = JSON.parse(sessionStorage.getItem(recoveryKey) ?? 'null');
          if (saved?.source === projection.source && Array.isArray(saved.edits) && saved.edits.length === projection.slots.length) {
            saved.edits.forEach((html: unknown, i: number) => {
              if (typeof html === 'string') {
                const slot = projection.slots[i];
                const node = instance.getBody().querySelector(`[data-od-slot="${slot.token}"]`);
                if (node) node.innerHTML = sanitizeRichHtmlForVisual(cleanRichText(html));
              }
            });
            commit();
          }
        } catch { /* A mismatched recovery cannot replace the canonical body. */ }
      }} />
    <div className="flex flex-wrap gap-2 text-xs">
      <select aria-label={__('HTML source')} disabled={disabled} value={sourceToken} onChange={event => {
        setSourceToken(event.target.value);
        const slot = projection.slots.find(item => item.token === event.target.value);
        setSourceValue(slot ? editor.current?.getBody().querySelector(`[data-od-slot="${slot.token}"]`)?.innerHTML ?? slot.value : '');
      }}><option value="">{__('HTML source')}</option>{projection.slots.map((slot, index) => <option key={slot.token} value={slot.token}>{index + 1}. {slot.insertion ? __('Add text') : slot.label}</option>)}</select>
    </div>
    {selected && <div className="space-y-2">
      <textarea aria-label={__('Selected text HTML')} value={sourceValue} disabled={disabled} onChange={event => { sourceDirty.current = true; setSourceValue(event.target.value); }} className="min-h-28 w-full rounded border p-2 font-mono text-xs" />
      <button type="button" disabled={disabled} onClick={() => {
        const node = editor.current?.getBody().querySelector(`[data-od-slot="${selected.token}"]`);
        if (!node) return;
        // Shared sanitizer is applied by extraction before any canonical draft update.
        const parsed = new DOMParser().parseFromString(sanitizeRichHtmlForVisual(cleanRichText(sourceValue)), 'text/html');
        node.replaceChildren(...Array.from(parsed.body.childNodes));
        try { commit(); sourceDirty.current = false; editor.current?.undoManager.add(); } catch { /* preserve invalid pending edits */ }
      }}>{__('Apply')}</button>
    </div>}
    {error && <div role="alert" className="text-sm text-red-700">{__('The last edit could not be saved. Undo it or restore the last valid content.')}
      <button type="button" onClick={() => editor.current?.undoManager.undo()}>{__('Undo')}</button>
      <button type="button" onClick={() => { setBase(lastEmitted.current); setRevision(n => n + 1); invalid.current = false; sourceDirty.current = false; setSourceToken(''); setError(''); try { sessionStorage.removeItem(recoveryKey); } catch { /* optional */ } }}>{__('Restore last valid content')}</button>
    </div>}
  </div>;
}
