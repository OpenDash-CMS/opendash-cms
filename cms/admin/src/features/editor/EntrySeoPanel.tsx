import { useEffect, useState } from 'react';
import {
  seoFindingMessage,
  seoReasonLabel,
  seoRuleLabel,
  seoRulePassLabel,
  seoSourceLabel,
} from '../seo/seoLabels.ts';
import { useI18n } from '../../i18n/index.tsx';
import {
  ADMIN_CONTROL_CLASS,
  AdminAlert,
  AdminBadge,
  AdminButton,
  AdminTabs,
} from '../../components/AdminPrimitives.tsx';
import { MediaPicker } from '../media/MediaPicker.tsx';
import { mediaThumbnailUrl } from '../../api/media.ts';
import { emptySeoAuthoring, getSeoProposals } from '../../api/seoAuthoring.ts';
import { RobotsFields } from '../seo/RobotsFields.tsx';
import { SeoProposalInbox } from './SeoProposalInbox.tsx';
import { useSeoWorkspace } from './useSeoWorkspace.ts';
import type { SeoWorkspace } from './seoDraft.ts';

type EntrySeoTabId = 'appearance' | 'checks' | 'proposals';
type IndexingMode = 'default' | 'allow' | 'noindex';

export function EntrySeoPanel({
  title,
  description,
  image,
  canonical,
  noindex,
  csrfToken,
  onChange,
  onError,
  workspace,
}: {
  title: string;
  description: string;
  image: string;
  canonical: string;
  noindex: boolean;
  csrfToken: string | null;
  workspace?: SeoWorkspace;
  onChange: (patch: {
    title?: string;
    description?: string;
    og_image_id?: string;
    canonical_url?: string;
    noindex?: boolean;
  }) => void;
  onError: (error: unknown, fallback: string) => void;
}) {
  const { __ } = useI18n();
  const [picker, setPicker] = useState(false);
  const [tab, setTab] = useState<EntrySeoTabId>('appearance');
  const [pendingProposalsCount, setPendingProposalsCount] = useState(0);
  const state = useSeoWorkspace(workspace, csrfToken);
  const authoring = workspace?.draft?.seo_authoring ?? emptySeoAuthoring();
  const [keywords, setKeywords] = useState(authoring.focus_keywords.join('\n'));
  const parseKeywords = (value: string) => value.split('\n').map(v => v.trim()).filter(Boolean);
  const savedKeywords = JSON.stringify(authoring.focus_keywords);

  useEffect(() => {
    setKeywords(old => (JSON.stringify(parseKeywords(old)) === savedKeywords ? old : authoring.focus_keywords.join('\n')));
  }, [savedKeywords]);

  useEffect(() => {
    let active = true;
    if (!workspace?.typeKey || workspace.entryId == null) {
      setPendingProposalsCount(0);
      return;
    }
    void getSeoProposals(workspace.typeKey, workspace.entryId, 0)
      .then(page => {
        if (active) setPendingProposalsCount(page.items.filter(p => p.status === 'pending').length);
      })
      .catch(() => {});
    return () => {
      active = false;
    };
  }, [workspace?.typeKey, workspace?.entryId, workspace?.draft?.version]);

  const preview = state.analysis?.preview ?? state.context?.resolved;
  const source = (field: string) => seoSourceLabel(state.context?.sources[field] ?? 'fallback');
  const findings = state.analysis?.findings ?? [];
  const failingChecksCount = findings.filter(f => f.status !== 'pass').length;
  const previewUrl =
    canonical ||
    preview?.canonical_url ||
    (workspace?.entryId != null && workspace.baseline?.publication_status !== 'published'
      ? __('Public URL available after publishing')
      : __('URL available after saving'));

  const indexingMode: IndexingMode =
    noindex || authoring.robots?.noindex === true
      ? 'noindex'
      : authoring.robots?.noindex === false
        ? 'allow'
        : 'default';

  const handleIndexingChange = (nextMode: IndexingMode) => {
    const nextNoindex = nextMode === 'noindex';
    onChange({ noindex: nextNoindex });
    if (!workspace) return;
    const nextRobots = { ...authoring.robots };
    if (nextMode === 'allow') {
      nextRobots.noindex = false;
    } else {
      delete nextRobots.noindex;
    }
    workspace.onPatch({ seo_authoring: { ...authoring, robots: nextRobots } });
  };

  const textareaCls = `${ADMIN_CONTROL_CLASS} mt-1 !h-auto py-2`;
  const inputCls = `${ADMIN_CONTROL_CLASS} mt-1`;

  return (
    <div className="space-y-4" data-testid="entry-seo-workspace">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <AdminTabs<EntrySeoTabId>
          testId="entry-seo-tab"
          ariaLabel={__('SEO tools')}
          wrap
          activeId={tab}
          onChange={setTab}
          className="min-w-0 flex-1"
          tabs={[
            { id: 'appearance', label: __('Search appearance') },
            {
              id: 'checks',
              label: __('SEO checklist'),
              badge: failingChecksCount > 0 ? failingChecksCount : undefined,
              badgeTone: failingChecksCount > 0 ? 'warning' : 'neutral',
            },
            {
              id: 'proposals',
              label: __('Agent proposals'),
              badge: pendingProposalsCount > 0 ? pendingProposalsCount : undefined,
              badgeTone: 'neutral',
            },
          ]}
        />
        <AdminButton variant="secondary" size="sm" onClick={state.refresh}>
          {__('Refresh context')}
        </AdminButton>
      </div>

      {state.error && (
        <AdminAlert tone="warning" role="status" className="flex flex-wrap items-center justify-between gap-2 text-xs">
          <span>{state.error}</span>
          <AdminButton variant="secondary" size="sm" onClick={state.refresh}>
            {__('Refresh context')}
          </AdminButton>
        </AdminAlert>
      )}

      {tab === 'appearance' && (
        <div className="grid grid-cols-1 gap-5 lg:grid-cols-12 lg:items-start" role="tabpanel">
          <div className="order-first lg:order-last lg:col-span-5 lg:sticky lg:top-20 lg:self-start">
            <div
              className="space-y-1.5 rounded-xl border border-zinc-200 bg-zinc-50/50 p-4"
              aria-label={__('Search result preview')}
              aria-live="polite"
              data-testid="entry-seo-serp-preview"
            >
              <h3 className="text-xs font-semibold uppercase tracking-wide text-zinc-500">
                {__('Search result preview')}
              </h3>
              <p className="break-all text-xs font-medium text-emerald-700">{previewUrl}</p>
              <p className="mt-0.5 break-words text-lg font-medium text-od-accent">
                {title || preview?.title || workspace?.draft?.title || __('SEO title')}
              </p>
              <p className="mt-0.5 break-words text-xs leading-relaxed text-zinc-600">
                {description || preview?.description}
              </p>
              <p className="pt-1 text-[11px] text-zinc-500">
                {__('Illustrative preview. Search engines may display a different title or description.')}
              </p>
            </div>
          </div>

          <div className="min-w-0 space-y-3.5 lg:col-span-7">
            <label className="block text-xs font-medium text-zinc-700">
              {__('SEO title')}
              <input
                aria-label={__('SEO title')}
                id="seo-title"
                maxLength={120}
                className={inputCls}
                value={title}
                placeholder={preview?.title}
                onChange={event => onChange({ title: event.target.value })}
              />
              <span className="mt-1 block text-xs font-normal text-zinc-500">
                {Array.from(title).length}/120 · {__('Source')}: {title ? __('Manual') : source('title')}
              </span>
            </label>

            <label className="block text-xs font-medium text-zinc-700">
              {__('SEO description')}
              <textarea
                aria-label={__('SEO description')}
                id="seo-description"
                maxLength={320}
                rows={3}
                className={textareaCls}
                value={description}
                placeholder={preview?.description ?? ''}
                onChange={event => onChange({ description: event.target.value })}
              />
              <span className="mt-1 block text-xs font-normal text-zinc-500">
                {Array.from(description).length}/320 · {__('Source')}: {description ? __('Manual') : source('description')}
              </span>
            </label>

            <div className="flex flex-wrap items-center gap-2">
              <AdminButton
                variant="secondary"
                size="sm"
                onClick={() => onChange({ title: '', description: '' })}
              >
                {__('Use default title and description')}
              </AdminButton>
            </div>

            <div className="space-y-2">
              {image && (
                <img
                  src={mediaThumbnailUrl(image)}
                  alt=""
                  className="max-h-24 rounded-lg border border-zinc-200 object-cover"
                />
              )}
              <div className="flex flex-wrap items-center gap-2">
                <AdminButton variant="secondary" size="sm" onClick={() => setPicker(true)}>
                  {__('Choose social image')}
                </AdminButton>
                {image && (
                  <AdminButton
                    variant="danger"
                    size="sm"
                    onClick={() => onChange({ og_image_id: '' })}
                  >
                    {__('Remove image')}
                  </AdminButton>
                )}
              </div>
            </div>

            <label className="block text-xs font-medium text-zinc-700" htmlFor="seo-noindex">
              <span>{__('Search engine indexing')}</span>
              <select
                id="seo-noindex"
                data-testid="entry-seo-indexing-select"
                className={inputCls}
                value={indexingMode}
                onChange={event => handleIndexingChange(event.target.value as IndexingMode)}
              >
                <option value="default">{__('Use default')}</option>
                <option value="allow">{__('Allow indexing')}</option>
                <option value="noindex">{__('Block search indexing (noindex)')}</option>
              </select>
            </label>

            <details className="group rounded-lg border border-zinc-200 bg-zinc-50/70">
              <summary className="flex cursor-pointer list-none items-center justify-between gap-2 px-3 py-2.5 text-xs font-semibold text-zinc-800 select-none focus-visible:outline-2 focus-visible:outline-od-accent [&::-webkit-details-marker]:hidden">
                <span>{__('Advanced SEO')}</span>
                <svg
                  aria-hidden="true"
                  viewBox="0 0 20 20"
                  fill="currentColor"
                  className="h-4 w-4 shrink-0 text-zinc-500 transition-transform group-open:rotate-180"
                >
                  <path
                    fillRule="evenodd"
                    d="M5.23 7.21a.75.75 0 0 1 1.06.02L10 11.168l3.71-3.938a.75.75 0 1 1 1.08 1.04l-4.25 4.5a.75.75 0 0 1-1.08 0l-4.25-4.5a.75.75 0 0 1 .02-1.06Z"
                    clipRule="evenodd"
                  />
                </svg>
              </summary>
              <div className="space-y-3 rounded-b-lg border-t border-zinc-200 bg-white p-3">
                <label className="block text-xs font-medium text-zinc-700">
                  {__('Canonical URL')}
                  <input
                    id="seo-canonical_url"
                    type="url"
                    className={inputCls}
                    value={canonical}
                    placeholder={preview?.canonical_url ?? ''}
                    onChange={event => onChange({ canonical_url: event.target.value })}
                  />
                </label>
                <AdminButton
                  variant="secondary"
                  size="sm"
                  onClick={() => onChange({ canonical_url: '' })}
                >
                  {__('Use default canonical')}
                </AdminButton>
                {workspace && (
                  <RobotsFields
                    value={authoring.robots}
                    onChange={robots => workspace.onPatch({ seo_authoring: { ...authoring, robots } })}
                  />
                )}
              </div>
            </details>

            {state.context && (
              <details className="group rounded-lg border border-zinc-200 bg-zinc-50/70">
                <summary className="flex cursor-pointer list-none items-center justify-between gap-2 px-3 py-2.5 text-xs font-semibold text-zinc-800 select-none focus-visible:outline-2 focus-visible:outline-od-accent [&::-webkit-details-marker]:hidden">
                  <span>{__('Sitemap decision')}</span>
                  <svg
                    aria-hidden="true"
                    viewBox="0 0 20 20"
                    fill="currentColor"
                    className="h-4 w-4 shrink-0 text-zinc-500 transition-transform group-open:rotate-180"
                  >
                    <path
                      fillRule="evenodd"
                      d="M5.23 7.21a.75.75 0 0 1 1.06.02L10 11.168l3.71-3.938a.75.75 0 1 1 1.08 1.04l-4.25 4.5a.75.75 0 0 1-1.08 0l-4.25-4.5a.75.75 0 0 1 .02-1.06Z"
                      clipRule="evenodd"
                    />
                  </svg>
                </summary>
                <div className="space-y-1.5 rounded-b-lg border-t border-zinc-200 bg-white p-3 text-xs text-zinc-700">
                  <p className="font-medium text-zinc-900">
                    {state.context.route.sitemap_included
                      ? __('Included in sitemap')
                      : __('Excluded from sitemap')}
                  </p>
                  <ul className="list-disc space-y-1 pl-5 text-zinc-600">
                    {state.context.route.reasons.map(reason => (
                      <li key={reason}>{seoReasonLabel(reason)}</li>
                    ))}
                  </ul>
                  <p className="pt-1 text-[11px] text-zinc-500">
                    {__('Saved snapshot only. Unsaved edits may change this decision.')}
                  </p>
                </div>
              </details>
            )}
          </div>
        </div>
      )}

      {tab === 'checks' && (
        <div className="space-y-3" role="tabpanel">
          {workspace && (
            <label className="block text-xs font-medium text-zinc-700">
              {__('Focus keywords (one per line, up to five)')}
              <textarea
                aria-label={__('Focus keywords (one per line, up to five)')}
                id="seo-focus_keywords"
                rows={3}
                className={textareaCls}
                value={keywords}
                onChange={e => {
                  setKeywords(e.target.value);
                  workspace.onPatch({
                    seo_authoring: { ...authoring, focus_keywords: parseKeywords(e.target.value) },
                  });
                }}
              />
              <small className="mt-1 block font-normal text-zinc-500">
                {__('Editorial keywords stay private and do not guarantee rankings.')}
              </small>
            </label>
          )}
          <p className="text-xs text-zinc-500">
            {__('Deterministic advice, without scores or keyword density targets.')}
          </p>
          {state.loading && (
            <p role="status" className="text-xs text-zinc-600">
              {__('Analyzing current draft…')}
            </p>
          )}
          {state.analysis && (
            <p className="text-xs text-zinc-600">
              {Object.values(state.analysis.coverage).every(Boolean)
                ? __('Supported content was analyzed.')
                : __('Coverage is partial. Dynamic or unavailable content requires preview review.')}
            </p>
          )}
          <ul className="m-0 list-none space-y-2 p-0">
            {findings.map(f => {
              const badgeTone =
                f.status === 'pass' ? 'success' : f.status === 'warning' ? 'warning' : 'neutral';
              const statusText =
                f.status === 'pass' ? __('Pass') : f.status === 'warning' ? __('Review') : __('Unknown');
              return (
                <li
                  key={`${f.rule_id}:${f.path}`}
                  className="rounded-lg border border-zinc-200 bg-white p-3 text-sm"
                >
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <div className="flex flex-wrap items-center gap-2">
                      <AdminBadge tone={badgeTone}>{statusText}</AdminBadge>
                      <span className="text-xs font-semibold text-zinc-900">
                        {seoRuleLabel(f.rule_id)}
                      </span>
                    </div>
                    {f.path?.startsWith('/seo/') && (
                      <AdminButton
                        variant="ghost"
                        size="sm"
                        className="h-6 px-1.5 text-xs text-od-accent hover:bg-od-accent-soft/40 hover:text-od-accent"
                        onClick={() => {
                          setTab('appearance');
                          window.setTimeout(
                            () => document.getElementById(`seo-${f.path?.split('/').pop()}`)?.focus(),
                            0,
                          );
                        }}
                      >
                        {__('Edit field')}
                      </AdminButton>
                    )}
                  </div>
                  <p className="mt-1.5 text-xs leading-relaxed text-zinc-600">
                    {f.status === 'pass'
                      ? seoRulePassLabel(f.rule_id)
                      : seoFindingMessage(f.rule_id, f.message_key)}
                  </p>
                </li>
              );
            })}
          </ul>
        </div>
      )}

      {tab === 'proposals' && workspace && (
        <div role="tabpanel">
          <SeoProposalInbox
            workspace={workspace}
            context={state.context}
            csrfToken={csrfToken}
            onChange={onChange}
            onError={onError}
            onPendingCountChange={setPendingProposalsCount}
          />
        </div>
      )}

      {picker && (
        <MediaPicker
          mode="image"
          selectedIds={image ? [image] : []}
          csrfToken={csrfToken}
          onError={onError}
          onClose={() => setPicker(false)}
          onApply={ids => {
            onChange({ og_image_id: ids[0] ?? '' });
            setPicker(false);
          }}
        />
      )}
    </div>
  );
}
