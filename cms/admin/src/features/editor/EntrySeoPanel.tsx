import { seoFindingMessage, seoReasonLabel, seoSourceLabel, seoRuleLabel } from "../seo/seoLabels.ts";
import { useEffect, useState } from 'react';
import { useI18n } from '../../i18n/index.tsx';
import { MediaPicker } from '../media/MediaPicker.tsx';
import { mediaThumbnailUrl } from '../../api/media.ts';
import { emptySeoAuthoring } from '../../api/seoAuthoring.ts';
import { RobotsFields } from '../seo/RobotsFields.tsx';
import { SeoProposalInbox } from './SeoProposalInbox.tsx';
import { useSeoWorkspace } from './useSeoWorkspace.ts';
import type { SeoWorkspace } from './seoDraft.ts';
export function EntrySeoPanel({ title, description, image, canonical, noindex, csrfToken, onChange, onError, workspace }: {
  title: string; description: string; image: string; canonical: string; noindex: boolean; csrfToken: string | null; workspace?: SeoWorkspace;
  onChange: (patch: { title?: string; description?: string; og_image_id?: string; canonical_url?: string; noindex?: boolean }) => void;
  onError: (error: unknown, fallback: string) => void;
}) {
  const { __ } = useI18n(); const [picker, setPicker] = useState(false); const [tab, setTab] = useState('appearance');
  const state = useSeoWorkspace(workspace, csrfToken); const authoring = workspace?.draft?.seo_authoring ?? emptySeoAuthoring();
  const [keywords, setKeywords] = useState(authoring.focus_keywords.join('\n'));
  const parseKeywords = (value: string) => value.split('\n').map(v => v.trim()).filter(Boolean);
  const savedKeywords = JSON.stringify(authoring.focus_keywords);
  useEffect(() => { setKeywords(old => JSON.stringify(parseKeywords(old)) === savedKeywords ? old : authoring.focus_keywords.join('\n')); }, [savedKeywords]);
  const preview = state.analysis?.preview ?? state.context?.resolved;
  const source = (field: string) => seoSourceLabel(state.context?.sources[field] ?? 'fallback');
  const findings = state.analysis?.findings ?? [];
  return <div className="space-y-3" data-testid="entry-seo-workspace">
    <div role="tablist" aria-label={__('SEO tools')} className="flex flex-wrap gap-3 border-b pb-2">{[
      ['appearance', __('Search appearance')], ['checks', __('SEO checklist')], ['proposals', __('Agent proposals')],
    ].map(([key, label]) => <button type="button" role="tab" aria-selected={tab === key} key={key} onClick={() => setTab(key)}>{label}</button>)}</div>
    <button type="button" onClick={state.refresh}>{__("Refresh context")}</button>
    {state.error && <p role="status" className="text-sm text-amber-800">{state.error} <button type="button" onClick={state.refresh}>{__('Refresh context')}</button></p>}
    {tab === 'appearance' && <div className="space-y-3" role="tabpanel">
      <label className="block text-sm">{__('SEO title')}<input aria-label={__("SEO title")} id="seo-title" maxLength={120} className="mt-1 w-full rounded border p-2" value={title} placeholder={preview?.title} onChange={event => onChange({ title: event.target.value })} /><span>{Array.from(title).length}/120 · {__('Source')}: {title ? __('Manual') : source('title')}</span></label>
      <label className="block text-sm">{__('SEO description')}<textarea aria-label={__("SEO description")} id="seo-description" maxLength={320} className="mt-1 w-full rounded border p-2" value={description} placeholder={preview?.description ?? ''} onChange={event => onChange({ description: event.target.value })} /><span>{Array.from(description).length}/320 · {__('Source')}: {description ? __('Manual') : source('description')}</span></label>
      <button type="button" onClick={() => onChange({ title: '', description: '' })}>{__('Use default title and description')}</button>
      <div>{image && <img src={mediaThumbnailUrl(image)} alt="" className="mb-2 max-h-24" />}<button type="button" onClick={() => setPicker(true)}>{__('Choose social image')}</button>{image && <button type="button" onClick={() => onChange({ og_image_id: '' })}>{__('Remove image')}</button>}</div>
      <details><summary>{__('Advanced SEO')}</summary><div className="mt-3 space-y-3"><label className="block text-sm">{__('Canonical URL')}<input id="seo-canonical_url" type="url" className="mt-1 w-full rounded border p-2" value={canonical} placeholder={preview?.canonical_url ?? ''} onChange={event => onChange({ canonical_url: event.target.value })} /></label><button type="button" onClick={() => onChange({ canonical_url: '' })}>{__('Use default canonical')}</button>
        <label className="flex items-center gap-2"><input id="seo-noindex" type="checkbox" checked={noindex} onChange={event => onChange({ noindex: event.target.checked })} />{__('Prevent indexing (noindex)')}</label>
        {workspace && <RobotsFields value={authoring.robots} onChange={robots => workspace.onPatch({ seo_authoring: { ...authoring, robots } })} />}
      </div></details>
      <div className="rounded border bg-zinc-50 p-3" aria-label={__('Search result preview')} aria-live="polite"><p className="break-all text-sm text-green-800">{canonical || preview?.canonical_url || __('URL available after saving')}</p><p className="break-words text-lg text-blue-700">{title || preview?.title || workspace?.draft?.title || __('SEO title')}</p><p className="break-words text-sm text-zinc-600">{description || preview?.description}</p><p className="mt-2 text-xs text-zinc-500">{__('Illustrative preview. Search engines may display a different title or description.')}</p></div>
      {state.context && <details><summary>{__('Sitemap decision')}</summary><p>{state.context.route.sitemap_included ? __('Included in sitemap') : __('Excluded from sitemap')}</p><ul>{state.context.route.reasons.map(reason => <li key={reason}>{seoReasonLabel(reason)}</li>)}</ul><p className="text-xs">{__('Saved snapshot only. Unsaved edits may change this decision.')}</p></details>}
    </div>}
    {tab === 'checks' && <div className="space-y-3" role="tabpanel">
      {workspace && <label className="block text-sm">{__('Focus keywords (one per line, up to five)')}<textarea aria-label={__("Focus keywords (one per line, up to five)")} id="seo-focus_keywords" className="mt-1 w-full rounded border p-2" value={keywords} onChange={e => { setKeywords(e.target.value); workspace.onPatch({ seo_authoring: { ...authoring, focus_keywords: parseKeywords(e.target.value) } }); }} /><small>{__('Editorial keywords stay private and do not guarantee rankings.')}</small></label>}
      <p className="text-xs text-zinc-500">{__('Deterministic advice, without scores or keyword density targets.')}</p>
      {state.loading && <p role="status">{__('Analyzing current draft…')}</p>}
      {state.analysis && <p className="text-xs">{Object.values(state.analysis.coverage).every(Boolean) ? __('Supported content was analyzed.') : __('Coverage is partial. Dynamic or unavailable content requires preview review.')}</p>}
      <ul className="space-y-2">{findings.map(f => <li key={`${f.rule_id}:${f.path}`} className="rounded border p-2 text-sm"><strong>{f.status === 'pass' ? __('Pass') : f.status === 'warning' ? __('Review') : __('Unknown')}</strong> · {seoRuleLabel(f.rule_id)}<p>{seoFindingMessage(f.rule_id, f.message_key)}</p>{f.path?.startsWith('/seo/') && <button type="button" className="underline" onClick={() => { setTab('appearance'); window.setTimeout(() => document.getElementById(`seo-${f.path?.split('/').pop()}`)?.focus(), 0); }}>{__('Edit field')}</button>}</li>)}</ul>
    </div>}
    {tab === 'proposals' && workspace && <SeoProposalInbox workspace={workspace} context={state.context} csrfToken={csrfToken} onChange={onChange} onError={onError} />}
    {picker && <MediaPicker mode="image" selectedIds={image ? [image] : []} csrfToken={csrfToken} onError={onError} onClose={() => setPicker(false)} onApply={ids => { onChange({ og_image_id: ids[0] ?? '' }); setPicker(false); }} />}
  </div>;
}
