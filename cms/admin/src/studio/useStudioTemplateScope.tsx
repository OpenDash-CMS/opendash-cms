import { useEffect, useRef, useState, type ReactNode } from 'react';
import { getStudioTemplateDocument, type PartReference, type StudioTemplateDocument, type TemplatePreviewContext } from '../api/studio.ts';
import { __ } from '../i18n/index.tsx';

interface Params {
  identity: string; target: string | null; locale: string; dirty: boolean;
  snapshot: StudioTemplateDocument | null; canSave: boolean;
  save: () => Promise<unknown>;
  navigate: (target: string | null, preserveSample: boolean) => void;
  onError: (error: unknown, fallback: string) => void;
}
interface Scope { target: string; context: TemplatePreviewContext | null }
/** Server-issued references identify saved/default composition, never a browser-authored path. */
export function useStudioTemplateScope(p: Params) {
  const generation = useRef(0);
  const owner = useRef({ identity: p.identity, target: p.target });
  owner.current = { identity: p.identity, target: p.target };
  const [stack, setStack] = useState<Scope[]>([]);
  const [context, setContext] = useState<TemplatePreviewContext | null>(null);
  const [pending, setPending] = useState<(() => Promise<void> | void) | null>(null);
  const [busy, setBusy] = useState(false);
  const expectedTargetRef = useRef<string | null>(p.target);
  useEffect(() => { setStack([]); setContext(null); setPending(null); expectedTargetRef.current = p.target; }, [p.identity]);
  useEffect(() => {
    if (p.target !== expectedTargetRef.current) {
      expectedTargetRef.current = p.target;
      setStack([]);
      setContext(null);
      setPending(null);
    }
  }, [p.target]);
  const guard = (action: () => Promise<void> | void) => {
    generation.current++;
    if (p.dirty) setPending(() => action);
    else void Promise.resolve(action()).catch(error => p.onError(error, __('Could not open this layout.')));
  };
  const navigate = (target: string | null) => guard(() => {
    setStack([]); setContext(null); p.navigate(target, false);
  });
  const open = (reference: PartReference) => guard(async () => {
    if (!p.target || stack.length >= 3) return;
    // Save changes the source fingerprint. Re-read the reference rather than reuse its old ID.
    const request = generation.current;
    const fresh = await getStudioTemplateDocument(p.target, p.locale);
    if (request !== generation.current || owner.current.identity !== p.identity || owner.current.target !== p.target) return;
    const actual = fresh.references.find(ref => ref.kind === reference.kind
      && ref.target_key === reference.target_key && ref.node_id === reference.node_id);
    if (!actual) throw new Error(__('This component reference changed. Reload the template.'));
    setStack(previous => [...previous, { target: p.target!, context }]);
    setContext({ parent_target_key: context?.parent_target_key ?? p.target,
      part_path: [...(context?.part_path ?? []), { kind: actual.kind, reference_id: actual.reference_id }] });
    expectedTargetRef.current = actual.target_key;
    p.navigate(actual.target_key, true);
  });
  const back = () => guard(() => {
    const previous = stack.at(-1);
    if (!previous) return;
    setStack(items => items.slice(0, -1)); setContext(previous.context); expectedTargetRef.current = previous.target; p.navigate(previous.target, true);
  });
  const resolve = async (choice: 'save' | 'keep') => {
    if (!pending || busy) return;
    setBusy(true);
    try {
      if (choice === 'save') await p.save();
      await pending(); setPending(null);
    } catch (error) { p.onError(error, __('Changes are retained. Could not leave this layout.')); }
    finally { setBusy(false); }
  };
  const dialog: ReactNode = pending ? <div className="fixed inset-0 z-[100] flex items-center justify-center bg-black/40 p-4">
    <div role="dialog" aria-modal="true" aria-labelledby="studio-scope-title" className="max-w-md space-y-4 rounded-xl bg-white p-5 shadow-xl">
      <h2 id="studio-scope-title" className="font-semibold">{__('Unsaved layout changes')}</h2>
      <p className="text-sm">{__('Save this layout before leaving, keep its draft for later, or stay here.')}</p>
      <div className="flex flex-wrap gap-2">
        <button type="button" disabled={busy || !p.canSave} onClick={() => void resolve('save')}>{__('Save and continue')}</button>
        <button type="button" disabled={busy} onClick={() => void resolve('keep')}>{__('Keep draft and continue')}</button>
        <button type="button" disabled={busy} autoFocus onClick={() => setPending(null)}>{__('Stay here')}</button>
      </div>
    </div>
  </div> : null;
  return { context, open, navigate, back, parent: stack.at(-1)?.target ?? null, dialog };
}
