import { useEffect, useRef, useState, type SetStateAction } from 'react';
import { putTemplateOverride } from '../api/builder.ts';
import { getStudioTemplateDocument, type StudioTemplateDocument } from '../api/studio.ts';
import { EMPTY_DOCUMENT, createStarterTemplateDocument, visibleNodesInTree, type BuilderDocument } from '../builder/document.ts';
import { __ } from '../i18n/index.tsx';
import { templateDocumentDirty, templateDraftIdentity, type TemplateDraftOwner } from './studioTemplateDraft.ts';

interface Draft {
  identity: string;
  snapshot: StudioTemplateDocument;
  document: BuilderDocument;
  saved: BuilderDocument;
  selected: string | null;
  replacement: boolean;
  remote?: StudioTemplateDocument;
}
interface Params {
  enabled: boolean;
  authenticated: boolean;
  owner: TemplateDraftOwner;
  theme: string | null;
  target: string | null;
  region: string | null;
  locale: string;
  revision: number;
  reload: number;
  onError: (error: unknown, fallback: string) => void;
}
const resolve = <T,>(value: SetStateAction<T>, current: T): T =>
  typeof value === 'function' ? (value as (previous: T) => T)(current) : value;

/** Selected-document reads are zero-write. Local drafts are fenced by exact theme identity. */
export function useStudioTemplateDocument(p: Params) {
  const identity = templateDraftIdentity(p.owner, p.theme, p.target, p.region, p.locale);
  const [state, setState] = useState<Draft | null>(null);
  const [pending, setPending] = useState(false);
  const [failed, setFailed] = useState(false);
  const [reload, setReload] = useState(0);
  const drafts = useRef(new Map<string, Draft>());
  const mutations = useRef(new Map<string, number>());
  const current = useRef(state);
  current.current = state;
  if (state) drafts.current.set(state.identity, state);
  const errorRef = useRef(p.onError);
  errorRef.current = p.onError;
  const identityRef = useRef(identity);
  identityRef.current = identity;
  const ownerKey = JSON.stringify(p.owner);
  const previousOwner = useRef(ownerKey);
  if (p.owner.user !== null && previousOwner.current !== ownerKey) {
    previousOwner.current = ownerKey;
    drafts.current.clear();
  }

  useEffect(() => {
    if (!p.enabled || !p.authenticated || !identity || !p.target) return;
    const abort = new AbortController();
    setPending(true);
    setFailed(false);
    const retained = drafts.current.get(identity);
    const mutation = mutations.current.get(identity) ?? 0;
    if (retained) setState(retained);
    getStudioTemplateDocument(p.target, p.locale, abort.signal).then(snapshot => {
      if (abort.signal.aborted || snapshot.active_theme_id !== p.theme || identityRef.current !== identity) return;
      // The GET snapshot predates any edits/Save made after this request started.
      if ((mutations.current.get(identity) ?? 0) !== mutation) return;
      const latest = current.current?.identity === identity ? current.current : drafts.current.get(identity);
      if (latest && templateDocumentDirty(latest.document, latest.saved, latest.replacement)) {
        setState({ ...latest, remote: snapshot.source_token !== latest.snapshot.source_token ? snapshot : undefined });
        return;
      }
      const document = snapshot.document ?? EMPTY_DOCUMENT;
      setState({ identity, snapshot, document, saved: document, replacement: false,
        selected: visibleNodesInTree(document)[0]?.node.id ?? null });
    }).catch(error => {
      if (!abort.signal.aborted) {
        setFailed(true);
        errorRef.current(error, __("Could not load the effective template document."));
      }
    }).finally(() => { if (!abort.signal.aborted) setPending(false); });
    return () => abort.abort();
  }, [identity, p.enabled, p.authenticated, p.revision, p.reload, reload]);

  const visible = state?.identity === identity ? state : null;
  const update = (fn: (draft: Draft) => Draft) => {
    if (identity) mutations.current.set(identity, (mutations.current.get(identity) ?? 0) + 1);
    setState(previous => previous?.identity === identity ? fn(previous) : previous);
  };
  const editing = Boolean(visible && (visible.snapshot.editable || visible.replacement));
  const dirty = Boolean(visible && editing && templateDocumentDirty(visible.document, visible.saved, visible.replacement));
  return {
    snapshot: visible?.snapshot ?? null,
    loading: pending || Boolean(p.enabled && p.authenticated && identity && !visible && !failed),
    document: visible?.document ?? EMPTY_DOCUMENT,
    selected: visible?.selected ?? null,
    editing, dirty,
    sourceChanged: Boolean(visible?.remote),
    canRefreshComponentBaseline: Boolean(visible?.remote && visible.snapshot.own_source_token
      && visible.remote.own_source_token === visible.snapshot.own_source_token),
    refreshComponentBaseline: () => update(draft => draft.remote && draft.snapshot.own_source_token
      && draft.remote.own_source_token === draft.snapshot.own_source_token
      ? { ...draft, snapshot: draft.remote, saved: draft.remote.document ?? draft.saved, remote: undefined } : draft),
    setDocument: (document: SetStateAction<BuilderDocument>) => update(draft => ({ ...draft, document: resolve(document, draft.document) })),
    setSelected: (selected: SetStateAction<string | null>) => update(draft => ({ ...draft, selected: resolve(selected, draft.selected) })),
    replaceHtml: () => update(draft => {
      if (draft.snapshot.editable || draft.snapshot.document || draft.snapshot.region_key !== null || draft.snapshot.effective_source.kind !== 'active_theme') return draft;
      const document = createStarterTemplateDocument({ includeContentSlot: false });
      return { ...draft, document, replacement: true, selected: visibleNodesInTree(document)[0]?.node.id ?? null };
    }),
    discard: () => update(draft => ({ ...draft, document: draft.saved, replacement: false })),
    clear: () => { drafts.current.clear(); mutations.current.clear(); setState(null); },
    checkSource: async () => {
      if (!p.target || !identity) return;
      const snapshot = await getStudioTemplateDocument(p.target, p.locale);
      if (identityRef.current !== identity || snapshot.active_theme_id !== p.theme) return;
      update(draft => ({ ...draft, remote: snapshot.source_token !== draft.snapshot.source_token ? snapshot : undefined }));
    },
    reload: () => {
      if (identity) drafts.current.delete(identity);
      setState(null);
      setReload(value => value + 1);
    },
    save: async (csrf: string, candidateToken?: string, policyDocument?: BuilderDocument) => {
      const draft = current.current;
      if (!draft || draft.identity !== identityRef.current) throw new Error('Template identity changed');
      const saved = await putTemplateOverride(draft.snapshot.target, policyDocument ?? draft.document, csrf,
        draft.snapshot.version ?? undefined, draft.snapshot.source_token, draft.snapshot.region_key, candidateToken, Boolean(policyDocument));
      const latest = current.current?.identity === draft.identity ? current.current : drafts.current.get(draft.identity);
      const editedWhileSaving = latest && JSON.stringify(latest.document) !== JSON.stringify(draft.document);
      const next: Draft = { ...(latest ?? draft), remote: undefined, document: editedWhileSaving ? latest.document : saved.ast_json, saved: saved.ast_json, replacement: false,
        snapshot: { ...draft.snapshot, document: saved.ast_json, editable: true, override_id: saved.id,
          version: saved.version, source_token: saved.source_token, own_source_token: saved.own_source_token,
          effective_source: saved.effective_source ?? { kind: 'db_override', label: __('Site customization'), target_key: saved.canonical_target_key } } };
      mutations.current.set(draft.identity, (mutations.current.get(draft.identity) ?? 0) + 1);
      drafts.current.set(draft.identity, next);
      if (identityRef.current === draft.identity) setState(next);
      return saved;
    },
  };
}
