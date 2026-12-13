import { useEffect, useRef, useState } from 'react';
import type { Editor } from 'tinymce';
import { AdminButton } from '../../components/AdminPrimitives.tsx';
import { getBlockSchemas } from '../../api/builder.ts';
import { useI18n } from '../../i18n/index.tsx';
import { TinyMceEditor } from '../../fields/controls/TinyMceEditor.tsx';
import { registerRichTextFlush } from '../../fields/controls/richTextHtml.ts';
import { blockIds, inspectBody } from './bodyPreview.ts';
import { createBodyCanvas } from './bodyCanvas.ts';
import { editorDraftStore } from './EditorDraftStore.ts';
import type { MixedBodyEditorProps } from './MixedBodyEditor.tsx';

type Canvas = Awaited<ReturnType<typeof createBodyCanvas>>;

export function BodyTabs({ site, user, version, value, scopeKey, disabled, csrfToken, onChange, onSourceDirtyChange, onOpenBuilder }: MixedBodyEditorProps & { site: string; user: number; version: number | null }) {
  const { __, uiLocale } = useI18n();
  const [epoch] = useState(() => editorDraftStore.getSessionEpoch());
  const [pending] = useState(() => disabled ? undefined : editorDraftStore.readBody(scopeKey, site, user));
  const [copy, setCopy] = useState(() => {
    if (pending?.copyOnly || (pending && pending.canonical !== value)) return pending.raw;
    const legacy = disabled ? null : editorDraftStore.getPendingRichText(scopeKey);
    if (legacy) {
      try {
        const saved = JSON.parse(legacy);
        if (saved.canonical === value && Array.isArray(saved.edits)) return String(saved.edits.join('\n'));
      } catch { /* Invalid recovery data never replaces the source. */ }
    }
    return undefined;
  });
  const [initial] = useState(() => inspectBody(value));
  const [source, setSource] = useState(value);
  const [html, setHtml] = useState(Boolean(initial.issue));
  const [issue, setIssue] = useState(initial.issue);
  const [removed, setRemoved] = useState<string[]>([]);
  const [damaged, setDamaged] = useState(false);
  const [notice, setNotice] = useState('');
  const [canvas, setCanvas] = useState<Canvas>();
  const [revision, setRevision] = useState(0);
  const current = useRef(value);
  const canonical = useRef(value);
  const ids = useRef(blockIds(initial.spans));
  const blocked = useRef(Boolean(initial.issue));
  const area = useRef<HTMLTextAreaElement>(null);
  const selection = useRef<[number, number]>();
  const editor = useRef<Editor>();
  const catalog = useRef<{ locale: string; request: ReturnType<typeof getBlockSchemas> }>();
  const dirty = useRef(onSourceDirtyChange);
  dirty.current = onSourceDirtyChange;
  const latest = useRef({ showSource, commit });
  latest.current = { showSource, commit };

  function retain(raw: string, copyOnly = false) {
    blocked.current = true;
    dirty.current?.(true);
    editorDraftStore.retainBody(scopeKey, { site, user, version, canonical: canonical.current, raw, copyOnly }, epoch);
  }
  function accept(raw: string) {
    blocked.current = false;
    setRemoved([]);
    setIssue(undefined);
    setDamaged(false);
    setCopy(undefined);
    editorDraftStore.clearBody(scopeKey);
    editorDraftStore.deletePendingRichText(scopeKey);
    dirty.current?.(false);
    if (canonical.current === raw) return;
    canonical.current = raw;
    onChange(raw);
  }
  function changeSource(raw: string, confirmed = false) {
    current.current = raw;
    setSource(raw);
    setNotice('');
    const parsed = inspectBody(raw);
    const next = blockIds(parsed.spans);
    const missing = parsed.issue ? [] : [...ids.current].filter(id => !next.has(id));
    setIssue(parsed.issue);
    setRemoved(missing);
    if (parsed.issue || (missing.length && !confirmed)) {
      retain(raw);
      return;
    }
    ids.current = next;
    accept(raw);
  }
  function reset(raw: string) {
    canonical.current = current.current = raw;
    const parsed = inspectBody(raw);
    ids.current = blockIds(parsed.spans);
    setSource(raw);
    setNotice('');
    accept(raw);
    setIssue(parsed.issue);
    blocked.current = Boolean(parsed.issue);
    if (parsed.issue) setHtml(true);
    setRevision(n => n + 1);
  }
  useEffect(() => {
    if (copy !== undefined) {
      blocked.current = true;
      dirty.current?.(true);
      setDamaged(true);
      setHtml(true);
    } else if (pending) {
      setHtml(true);
      changeSource(pending.raw);
    }
  }, []);
  useEffect(() => {
    if (canonical.current !== value) reset(value);
  }, [value]);
  function focusProblem() {
    const field = area.current;
    if (!field) return;
    field.focus();
    if (!issue) return;
    const offset = source.slice(0, issue.offset).replaceAll('\r\n', '\n').length;
    const end = field.value.indexOf('-->', offset);
    field.setSelectionRange(offset, end < 0 ? offset : end + 3);
  }
  useEffect(() => registerRichTextFlush(() => {
    if (blocked.current) focusProblem();
    return !blocked.current;
  }), [issue, source]);

  useEffect(() => {
    if (html) {
      if (selection.current && area.current) {
        area.current.focus();
        area.current.setSelectionRange(...selection.current);
        selection.current = undefined;
      }
      return;
    }
    let live = true;
    setCanvas(undefined);
    editor.current = undefined;
    const raw = current.current;
    // Loading schemas publishes metadata. Subscribing this fetch to metadata changes
    // would repeatedly remount TinyMCE and lose its current selection.
    if (raw.includes('<!-- od:') && catalog.current?.locale !== uiLocale) {
      catalog.current = { locale: uiLocale, request: getBlockSchemas() };
    }
    const schemas = catalog.current?.request.catch(() => {
      if (live) catalog.current = undefined;
      return [];
    }) ?? Promise.resolve([]);
    void schemas.then(items => createBodyCanvas(raw, items, __('View HTML'))).then(result => {
      if (live) setCanvas(result);
    }).catch(error => {
      if (!live) return;
      setNotice(error.message === 'boundary' ? __('HTML crosses a Studio block boundary. Edit this content in HTML.') :
        __('Could not resolve an image. Original content is retained.'));
      setHtml(true);
    });
    return () => { live = false; };
  }, [html, revision, uiLocale]);

  function commit(instance: Editor) {
    if (!canvas || disabled || instance.removed || instance !== editor.current) return;
    const root = instance.getBody();
    try {
      const raw = canvas.read(root);
      if (raw === current.current && !blocked.current) return;
      if (inspectBody(raw).issue) throw new Error('invalid');
      current.current = raw;
      setSource(raw);
      accept(raw);
    } catch {
      setDamaged(true);
      retain(Array.from(root.querySelectorAll('[data-od-slot]'), node => node.innerHTML).join('\n'), true);
    }
  }
  function showSource(index?: number) {
    if (editor.current) commit(editor.current);
    if (blocked.current) return;
    if (index !== undefined) {
      const raw = current.current.replaceAll('\r\n', '\n');
      const block = inspectBody(raw).spans.filter(s => s.kind === 'block')[index];
      if (block) selection.current = [block.start, block.end];
    }
    setHtml(true);
  }
  function bind(instance: Editor, projection: Canvas) {
    editor.current = instance;
    try { projection.bind(instance.getBody()); }
    catch { setDamaged(true); retain(current.current, true); return; }
    const root = instance.getBody();
    const jump = (event: Event) => {
      const target = (event.target as Element).closest('.od-source');
      const key = target?.closest('[data-od-shell]')?.getAttribute('data-od-shell');
      if (!key) return;
      event.preventDefault();
      latest.current.showSource(projection.index(key));
    };
    root.addEventListener('click', jump);
    root.addEventListener('keydown', event => {
      if (event.key === 'Enter' || event.key === ' ') jump(event);
    });
    const guard = (event: Event) => {
      const range = instance.selection.getRng();
      const start = range.startContainer;
      const slot = (start.nodeType === 1 ? start as Element : start.parentElement)?.closest('[data-od-slot]');
      if (!slot || !slot.contains(range.endContainer)) event.preventDefault();
    };
    for (const name of ['beforeinput', 'paste', 'cut']) root.addEventListener(name, guard, true);
    root.addEventListener('drop', event => event.preventDefault());
    root.addEventListener('dragstart', event => event.preventDefault());
    instance.on('Undo Redo', () => latest.current.commit(instance));
  }

  const issueLabel = () => {
    switch (issue?.code) {
      case 'Invalid block JSON.': return __('Invalid block JSON.');
      case 'Invalid or duplicate Builder identity.': return __('Invalid or duplicate block ID.');
      case 'Body exceeds 8 MiB.': return __('Body exceeds 8 MiB.');
      case 'Builder exceeds 512 nodes.': return __('Builder exceeds 512 nodes.');
      case 'Builder nesting exceeds 8.': return __('Builder nesting exceeds 8.');
      default: return __('Check the opening and closing Studio comments.');
    }
  };
  const tab = 'rounded-b-none border border-b-0 px-2.5 py-1.5 text-xs font-medium focus-visible:outline-2 focus-visible:outline-od-accent ';
  const active = 'bg-white border-zinc-300 text-zinc-950';
  const inactive = 'bg-zinc-50 border-zinc-200 text-zinc-600 hover:bg-zinc-100';
  return <div data-testid="inline-richtext-editor" className="min-w-0">
    <div role="group" aria-label={__('Editor mode')} className="relative z-10 -mb-px flex flex-wrap justify-end"
      onKeyDown={event => {
        if (!['ArrowLeft', 'ArrowRight'].includes(event.key)) return;
        const tabs = event.currentTarget.querySelectorAll<HTMLButtonElement>('button[aria-pressed]');
        if (!Array.from(tabs).includes(event.target as HTMLButtonElement)) return;
        event.preventDefault();
        const next = tabs[html ? 1 : 0];
        next.focus(); next.click();
      }}>
      <AdminButton variant="ghost" size="sm" aria-pressed={html} className={tab + 'rounded-tl-md ' + (html ? active : inactive)}
        onClick={() => { if (!html) showSource(); }}>{__('HTML')}</AdminButton>
      <AdminButton variant="ghost" size="sm" aria-pressed={!html} className={tab + '-ml-px ' + (!html ? active : inactive)}
        onClick={() => { if (!blocked.current) { setHtml(false); setNotice(''); } else focusProblem(); }}>{__('Preview')}</AdminButton>
      <AdminButton variant="ghost" size="sm" disabled={disabled} data-testid="open-ux-builder-toolbar" onClick={onOpenBuilder}
        className={tab + '-ml-px rounded-tr-md border-zinc-200 bg-zinc-50 text-od-accent hover:bg-zinc-100 disabled:opacity-50'}>
        {__('Edit with Studio')} <span aria-hidden>↗</span>
      </AdminButton>
    </div>
    {html ? <textarea ref={area} value={source} readOnly={disabled || copy !== undefined} aria-label={__('HTML source')} spellCheck={false}
      aria-invalid={!!issue} onChange={event => changeSource(event.target.value)}
      className="min-h-96 w-full rounded-b-lg rounded-tl-lg border border-zinc-300 bg-white p-3 font-mono text-sm leading-relaxed focus-visible:outline-od-accent" />
      : canvas ? <TinyMceEditor key={revision} projected hideLabel unfilteredHtml={false} value={canvas.html}
        disabled={disabled} csrfToken={csrfToken} label={__('Content')} onReady={instance => bind(instance, canvas)}
        onChange={(_, instance) => { if (instance) commit(instance); }} validate={() => !blocked.current} />
        : <div role="status">{__('Loading text editor…')}</div>}
    {!html && canvas?.onlyBlocks && <p className="mt-2 text-xs text-zinc-600">{__('Edit layout in Studio or open HTML to edit the source.')}</p>}
    {notice && <p role="alert" className="mt-2 text-xs text-amber-800">{notice}</p>}
    {issue && <p role="alert" className="mt-2 text-xs text-rose-700">
      {issueLabel()} {__('Line {{line}}', { line: source.slice(0, issue.offset).split('\n').length })}
    </p>}
    {removed.length > 0 && <div role="alert" className="mt-2 break-words text-xs text-amber-800">
      {__('Removed blocks')} {removed.join(', ')}{' '}
      <AdminButton variant="ghost" size="sm" disabled={disabled} className="underline" onClick={() => changeSource(source, true)}>{__('Confirm removal')}</AdminButton>
    </div>}
    {copy !== undefined && <textarea aria-label={__('Recovered edits for copying')} value={copy} readOnly
      className="mt-2 min-h-32 w-full rounded border border-amber-300 p-2 font-mono text-xs" />}
    {damaged && <div role="alert" className="mt-2 text-xs text-rose-700">
      {__('The last edit could not be saved. Undo it or restore the last valid content.')} {' '}
      <AdminButton variant="ghost" size="sm" className="underline" onClick={() => reset(canonical.current)}>{__('Restore last valid content')}</AdminButton>
    </div>}
  </div>;
}
