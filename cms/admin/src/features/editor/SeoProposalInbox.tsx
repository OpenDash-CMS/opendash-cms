import { enumLabel, seoFieldLabel } from '../../i18n/enumLabels.ts';
import { seoSourceLabel } from "../seo/seoLabels.ts";
import { useEffect, useState } from 'react';
import { __ } from '../../i18n/index.tsx';
import { dismissSeoProposal, getSeoProposals, type SeoContext, type SeoProposal, emptySeoAuthoring } from '../../api/seoAuthoring.ts';
import type { SeoWorkspace } from './seoDraft.ts';

type LegacyPatch = { title?: string; description?: string; og_image_id?: string; canonical_url?: string; noindex?: boolean };
export function SeoProposalInbox({ workspace, context, csrfToken, onChange, onError }: { workspace: SeoWorkspace; context: SeoContext | null; csrfToken: string | null; onChange: (patch: LegacyPatch) => void; onError: (error: unknown, fallback: string) => void }) {
  const [items, setItems] = useState<SeoProposal[]>([]); const [offset, setOffset] = useState(0); const [more, setMore] = useState(false); const [busy, setBusy] = useState(false); const [selected, setSelected] = useState<Record<string, string[]>>({}); const [notice, setNotice] = useState('');
  const { typeKey, entryId } = workspace;
  useEffect(() => { setItems([]); setSelected({}); setOffset(0); setNotice(''); void refresh(); }, [typeKey, entryId]);
  async function refresh(next = 0) {
    if (entryId === null) return; setBusy(true);
    try { const page = await getSeoProposals(typeKey, entryId, next); setItems(page.items); setMore(page.has_more); setOffset(next); setSelected({}); }
    catch (e) { onError(e, __('Could not load SEO proposals.')); } finally { setBusy(false); }
  }
  function stage(proposal: SeoProposal) {
    const fields = selected[proposal.id] ?? []; const draft = workspace.draft;
    if (!draft || !context || !fields.length || proposal.status !== 'pending' || !proposal.creator_available || context.context_digest !== proposal.base_context_digest || draft.version !== proposal.base_entry_version) { setNotice(__('This proposal is stale. Refresh context or request a new proposal.')); return; }
    const authoring = draft.seo_authoring ?? emptySeoAuthoring();
    const current: Record<string, unknown> = { title: draft.seo?.title?.trim() || null, description: draft.seo?.description?.trim() || null, canonical_url: draft.seo?.canonical_url?.trim() || null, og_image_id: draft.seo?.og_image_id?.trim() || null, noindex: Boolean(draft.seo?.noindex), ...authoring };
    if (fields.some(field => JSON.stringify(current[field]) !== JSON.stringify(proposal.before[field]))) { setNotice(__('A selected field has local edits. Copy suggested text or keep your changes.')); return; }
    const metadata: LegacyPatch = {}; const nextAuthoring = { ...authoring };
    for (const field of fields) {
      const value = proposal.patch[field as keyof typeof proposal.patch];
      if (field === 'robots') nextAuthoring.robots = (value ?? {}) as typeof nextAuthoring.robots;
      else if (field === 'focus_keywords') nextAuthoring.focus_keywords = (value ?? []) as string[];
      else if (field === 'noindex') metadata.noindex = Boolean(value);
      else metadata[field as 'title' | 'description' | 'canonical_url' | 'og_image_id'] = String(value ?? '');
    }
    onChange(metadata);
    workspace.onPatch({ seo: { ...draft.seo, ...metadata }, seo_authoring: nextAuthoring, seo_proposal_acceptance: { id: proposal.id, version: proposal.version, selected_fields: fields, base_context_digest: proposal.base_context_digest } });
    setNotice(__('Proposal staged locally. Use Save to apply it.'));
  }
  if (entryId === null) return <p className="text-sm">{__('Save this entry before requesting an agent proposal.')}</p>;
  return <section className="space-y-3" aria-label={__('Agent proposals')}>
    <div className="flex items-center justify-between"><h3 className="font-medium">{__('Agent proposals')}</h3><button type="button" disabled={busy} onClick={() => void refresh()}>{__('Refresh')}</button></div>
    <p className="text-xs text-zinc-500">{__('Agents read saved content. Proposals never publish automatically.')}</p>
    {workspace.draft?.seo_proposal_acceptance && <p role="status">{__('A proposal is staged in this draft.')}</p>}
    {notice && <p role="status" className="text-sm">{notice}</p>}
    {items.map(p => <article key={p.id} className="space-y-2 rounded border p-3">
      <p className="text-sm">{enumLabel(p.status)}{!p.creator_available ? ` · ${__('Creator access is unavailable.')}` : ''}</p><p className="text-sm whitespace-pre-wrap">{p.rationale}</p>
      <div className="overflow-x-auto"><table className="w-full text-left text-xs"><thead><tr><th>{__('Select')}</th><th>{__('Field')}</th><th>{__('Before')}</th><th>{__('Proposed')}</th></tr></thead><tbody>{Object.entries(p.patch).map(([field, value]) => <tr key={field}><td><input aria-label={__('Select {{field}}', { field: seoFieldLabel(field) })} type="checkbox" disabled={p.status !== 'pending' || !p.creator_available} checked={selected[p.id]?.includes(field) ?? false} onChange={e => setSelected(old => ({ ...old, [p.id]: e.target.checked ? [...(old[p.id] ?? []), field] : (old[p.id] ?? []).filter(k => k !== field) }))} /></td><td>{seoFieldLabel(field)}<small className="block">{seoSourceLabel(context?.sources[field] ?? 'fallback')}</small></td><td className="max-w-48 whitespace-pre-wrap break-words">{JSON.stringify(p.before[field])}</td><td className="max-w-48 whitespace-pre-wrap break-words">{JSON.stringify(value)}</td></tr>)}</tbody></table></div>
      <div className="flex gap-3"><button type="button" disabled={busy || p.status !== 'pending' || !p.creator_available || !(selected[p.id]?.length)} onClick={() => stage(p)}>{__('Stage selected fields')}</button><button type="button" disabled={busy || !csrfToken || p.status !== 'pending'} onClick={async () => { if (!csrfToken) return; setBusy(true); try { await dismissSeoProposal(p.id, p.version, csrfToken); await refresh(offset); } catch (e) { onError(e, __('Could not dismiss SEO proposal.')); } finally { setBusy(false); } }}>{__('Dismiss')}</button></div>
    </article>)}
    <div className="flex gap-3">{offset > 0 && <button type="button" disabled={busy} onClick={() => void refresh(Math.max(0, offset - 20))}>{__('Previous')}</button>}{more && <button type="button" disabled={busy} onClick={() => void refresh(offset + 20)}>{__('Next')}</button>}</div>
  </section>;
}
