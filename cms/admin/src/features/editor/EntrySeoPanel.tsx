import { seoFindingMessage, seoReasonLabel, seoRuleLabel, seoRulePassLabel, seoSourceLabel } from "../seo/seoLabels.ts";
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
  const previewUrl =
    canonical ||
    preview?.canonical_url ||
    (workspace?.entryId != null && workspace.baseline?.publication_status !== 'published'
      ? __('Public URL available after publishing')
      : __('URL available after saving'));
  const secondaryBtn = 'inline-flex h-8 items-center rounded-md border border-zinc-300 bg-white px-2.5 text-xs font-medium text-zinc-700 transition-colors hover:bg-zinc-50 focus-visible:outline-2 focus-visible:outline-od-accent';
  const inputCls = 'mt-1 w-full rounded-lg border border-zinc-300 bg-white px-3 py-2 text-sm text-zinc-900 placeholder:text-zinc-400 focus-visible:outline-2 focus-visible:outline-od-accent';
  return <div className="space-y-4" data-testid="entry-seo-workspace">
    <div className="flex flex-wrap items-center justify-between gap-2 border-b border-zinc-200">
      <div role="tablist" aria-label={__('SEO tools')} className="-mb-px flex flex-wrap items-center gap-1">{[
        ['appearance', __('Search appearance')], ['checks', __('SEO checklist')], ['proposals', __('Agent proposals')],
      ].map(([key, label]) => (
        <button
          type="button"
          role="tab"
          aria-selected={tab === key}
          key={key}
          onClick={() => setTab(key)}
          className={`border-b-2 px-3 py-2 text-xs transition-colors focus-visible:outline-2 focus-visible:outline-od-accent ${tab === key ? 'border-od-accent font-semibold text-od-accent' : 'border-transparent font-medium text-zinc-600 hover:border-zinc-300 hover:text-zinc-900'}`}
        >
          {label}
        </button>
      ))}</div>
      <button type="button" onClick={state.refresh} className={`${secondaryBtn} mb-1.5`}>{__("Refresh context")}</button>
    </div>
    {state.error && <p role="status" className="rounded-lg border border-amber-200 bg-amber-50 px-3 py-2 text-xs text-amber-900">{state.error} <button type="button" onClick={state.refresh} className="ml-2 font-medium text-od-accent hover:underline">{__('Refresh context')}</button></p>}
    {tab === 'appearance' && <div className="space-y-3.5" role="tabpanel">
      <label className="block text-xs font-medium text-zinc-700">{__('SEO title')}<input aria-label={__("SEO title")} id="seo-title" maxLength={120} className={inputCls} value={title} placeholder={preview?.title} onChange={event => onChange({ title: event.target.value })} /><span className="mt-1 block text-xs font-normal text-zinc-500">{Array.from(title).length}/120 · {__('Source')}: {title ? __('Manual') : source('title')}</span></label>
      <label className="block text-xs font-medium text-zinc-700">{__('SEO description')}<textarea aria-label={__("SEO description")} id="seo-description" maxLength={320} rows={3} className={inputCls} value={description} placeholder={preview?.description ?? ''} onChange={event => onChange({ description: event.target.value })} /><span className="mt-1 block text-xs font-normal text-zinc-500">{Array.from(description).length}/320 · {__('Source')}: {description ? __('Manual') : source('description')}</span></label>
      <div className="flex flex-wrap items-center gap-2">
        <button type="button" className={secondaryBtn} onClick={() => onChange({ title: '', description: '' })}>{__('Use default title and description')}</button>
      </div>
      <div className="space-y-2">{image && <img src={mediaThumbnailUrl(image)} alt="" className="max-h-24 rounded-lg border border-zinc-200 object-cover" />}<div className="flex flex-wrap items-center gap-2"><button type="button" className={secondaryBtn} onClick={() => setPicker(true)}>{__('Choose social image')}</button>{image && <button type="button" className="inline-flex h-8 items-center rounded-md border border-rose-200 bg-white px-2.5 text-xs font-medium text-rose-700 transition-colors hover:bg-rose-50 focus-visible:outline-2 focus-visible:outline-od-accent" onClick={() => onChange({ og_image_id: '' })}>{__('Remove image')}</button>}</div></div>
      <details className="group rounded-lg border border-zinc-200 bg-zinc-50/70">
        <summary className="flex cursor-pointer list-none items-center justify-between gap-2 px-3 py-2.5 text-xs font-semibold text-zinc-800 select-none focus-visible:outline-2 focus-visible:outline-od-accent [&::-webkit-details-marker]:hidden">
          <span>{__('Advanced SEO')}</span>
          <svg aria-hidden="true" viewBox="0 0 20 20" fill="currentColor" className="h-4 w-4 shrink-0 text-zinc-500 transition-transform group-open:rotate-180"><path fillRule="evenodd" d="M5.23 7.21a.75.75 0 0 1 1.06.02L10 11.168l3.71-3.938a.75.75 0 1 1 1.08 1.04l-4.25 4.5a.75.75 0 0 1-1.08 0l-4.25-4.5a.75.75 0 0 1 .02-1.06Z" clipRule="evenodd" /></svg>
        </summary>
        <div className="space-y-3 rounded-b-lg border-t border-zinc-200 bg-white p-3">
          <label className="block text-xs font-medium text-zinc-700">{__('Canonical URL')}<input id="seo-canonical_url" type="url" className={inputCls} value={canonical} placeholder={preview?.canonical_url ?? ''} onChange={event => onChange({ canonical_url: event.target.value })} /></label>
          <button type="button" className={secondaryBtn} onClick={() => onChange({ canonical_url: '' })}>{__('Use default canonical')}</button>
          <label className="flex items-center gap-2 text-xs text-zinc-700"><input id="seo-noindex" type="checkbox" className="h-4 w-4 rounded border-zinc-300 accent-od-accent" checked={noindex} onChange={event => onChange({ noindex: event.target.checked })} />{__('Prevent indexing (noindex)')}</label>
          {workspace && <RobotsFields value={authoring.robots} onChange={robots => workspace.onPatch({ seo_authoring: { ...authoring, robots } })} />}
        </div>
      </details>
      <div className="rounded-lg border border-zinc-200 bg-zinc-50/80 p-3.5" aria-label={__('Search result preview')} aria-live="polite">
        <p className="break-all text-xs font-medium text-emerald-700">{previewUrl}</p>
        <p className="mt-0.5 break-words text-base font-medium text-blue-700">{title || preview?.title || workspace?.draft?.title || __('SEO title')}</p>
        <p className="mt-0.5 break-words text-xs leading-relaxed text-zinc-600">{description || preview?.description}</p>
        <p className="mt-2 text-[11px] text-zinc-500">{__('Illustrative preview. Search engines may display a different title or description.')}</p>
      </div>
      {state.context && (
        <details className="group rounded-lg border border-zinc-200 bg-zinc-50/70">
          <summary className="flex cursor-pointer list-none items-center justify-between gap-2 px-3 py-2.5 text-xs font-semibold text-zinc-800 select-none focus-visible:outline-2 focus-visible:outline-od-accent [&::-webkit-details-marker]:hidden">
            <span>{__('Sitemap decision')}</span>
            <svg aria-hidden="true" viewBox="0 0 20 20" fill="currentColor" className="h-4 w-4 shrink-0 text-zinc-500 transition-transform group-open:rotate-180"><path fillRule="evenodd" d="M5.23 7.21a.75.75 0 0 1 1.06.02L10 11.168l3.71-3.938a.75.75 0 1 1 1.08 1.04l-4.25 4.5a.75.75 0 0 1-1.08 0l-4.25-4.5a.75.75 0 0 1 .02-1.06Z" clipRule="evenodd" /></svg>
          </summary>
          <div className="space-y-1.5 rounded-b-lg border-t border-zinc-200 bg-white p-3 text-xs text-zinc-700">
            <p className="font-medium text-zinc-900">{state.context.route.sitemap_included ? __('Included in sitemap') : __('Excluded from sitemap')}</p>
            <ul className="list-disc space-y-1 pl-5 text-zinc-600">{state.context.route.reasons.map(reason => <li key={reason}>{seoReasonLabel(reason)}</li>)}</ul>
            <p className="pt-1 text-[11px] text-zinc-500">{__('Saved snapshot only. Unsaved edits may change this decision.')}</p>
          </div>
        </details>
      )}
    </div>}
    {tab === 'checks' && <div className="space-y-3" role="tabpanel">
      {workspace && <label className="block text-xs font-medium text-zinc-700">{__('Focus keywords (one per line, up to five)')}<textarea aria-label={__("Focus keywords (one per line, up to five)")} id="seo-focus_keywords" rows={3} className={inputCls} value={keywords} onChange={e => { setKeywords(e.target.value); workspace.onPatch({ seo_authoring: { ...authoring, focus_keywords: parseKeywords(e.target.value) } }); }} /><small className="mt-1 block font-normal text-zinc-500">{__('Editorial keywords stay private and do not guarantee rankings.')}</small></label>}
      <p className="text-xs text-zinc-500">{__('Deterministic advice, without scores or keyword density targets.')}</p>
      {state.loading && <p role="status" className="text-xs text-zinc-600">{__('Analyzing current draft…')}</p>}
      {state.analysis && <p className="text-xs text-zinc-600">{Object.values(state.analysis.coverage).every(Boolean) ? __('Supported content was analyzed.') : __('Coverage is partial. Dynamic or unavailable content requires preview review.')}</p>}
      <ul className="m-0 list-none space-y-2 p-0">{findings.map(f => {
        const badgeCls = f.status === 'pass'
          ? 'border-emerald-200 bg-emerald-50 text-emerald-700'
          : f.status === 'warning'
            ? 'border-amber-200 bg-amber-50 text-amber-800'
            : 'border-zinc-200 bg-zinc-100 text-zinc-700';
        const statusText = f.status === 'pass' ? __('Pass') : f.status === 'warning' ? __('Review') : __('Unknown');
        return (
          <li key={`${f.rule_id}:${f.path}`} className="rounded-lg border border-zinc-200 bg-white p-3 text-sm">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="flex flex-wrap items-center gap-2">
                <span className={`inline-flex items-center rounded-full border px-2 py-0.5 text-[11px] font-semibold ${badgeCls}`}>{statusText}</span>
                <span className="text-xs font-semibold text-zinc-900">{seoRuleLabel(f.rule_id)}</span>
              </div>
              {f.path?.startsWith('/seo/') && (
                <button
                  type="button"
                  className="text-xs font-medium text-od-accent hover:underline focus-visible:outline-2 focus-visible:outline-od-accent"
                  onClick={() => { setTab('appearance'); window.setTimeout(() => document.getElementById(`seo-${f.path?.split('/').pop()}`)?.focus(), 0); }}
                >
                  {__('Edit field')}
                </button>
              )}
            </div>
            <p className="mt-1.5 text-xs leading-relaxed text-zinc-600">{f.status === 'pass' ? seoRulePassLabel(f.rule_id) : seoFindingMessage(f.rule_id, f.message_key)}</p>
          </li>
        );
      })}</ul>
    </div>}
    {tab === 'proposals' && workspace && <SeoProposalInbox workspace={workspace} context={state.context} csrfToken={csrfToken} onChange={onChange} onError={onError} />}
    {picker && <MediaPicker mode="image" selectedIds={image ? [image] : []} csrfToken={csrfToken} onError={onError} onClose={() => setPicker(false)} onApply={ids => { onChange({ og_image_id: ids[0] ?? '' }); setPicker(false); }} />}
  </div>;
}
