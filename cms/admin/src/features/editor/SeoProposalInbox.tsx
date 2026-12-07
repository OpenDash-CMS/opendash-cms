import { useEffect, useState } from 'react';
import { enumLabel, seoFieldLabel } from '../../i18n/enumLabels.ts';
import { seoSourceLabel } from '../seo/seoLabels.ts';
import { __ } from '../../i18n/index.tsx';
import {
  AdminAlert,
  AdminBadge,
  AdminButton,
  AdminEmptyState,
  ADMIN_CHECKBOX_CLASS,
} from '../../components/AdminPrimitives.tsx';
import {
  dismissSeoProposal,
  getSeoProposals,
  type SeoContext,
  type SeoProposal,
  emptySeoAuthoring,
} from '../../api/seoAuthoring.ts';
import type { SeoWorkspace } from './seoDraft.ts';

type LegacyPatch = {
  title?: string;
  description?: string;
  og_image_id?: string;
  canonical_url?: string;
  noindex?: boolean;
};

function formatProposalValue(value: unknown, emptyLabel: string, yesLabel: string, noLabel: string): string {
  if (value === null || value === undefined || value === '') return emptyLabel;
  if (typeof value === 'boolean') return value ? yesLabel : noLabel;
  if (typeof value === 'string' || typeof value === 'number') return String(value);
  if (Array.isArray(value)) return value.length ? value.map(item => String(item)).join(', ') : emptyLabel;
  if (typeof value === 'object') {
    const entries = Object.entries(value as Record<string, unknown>).filter(
      ([, v]) => v !== undefined && v !== null && v !== false && v !== '',
    );
    return entries.length ? entries.map(([k, v]) => (v === true ? k : `${k}: ${String(v)}`)).join(', ') : emptyLabel;
  }
  return String(value);
}

export function SeoProposalInbox({
  workspace,
  context,
  csrfToken,
  onChange,
  onError,
  onPendingCountChange,
}: {
  workspace: SeoWorkspace;
  context: SeoContext | null;
  csrfToken: string | null;
  onChange: (patch: LegacyPatch) => void;
  onError: (error: unknown, fallback: string) => void;
  onPendingCountChange?: (count: number) => void;
}) {
  const [items, setItems] = useState<SeoProposal[]>([]);
  const [offset, setOffset] = useState(0);
  const [more, setMore] = useState(false);
  const [busy, setBusy] = useState(false);
  const [selected, setSelected] = useState<Record<string, string[]>>({});
  const [notice, setNotice] = useState('');
  const { typeKey, entryId } = workspace;

  useEffect(() => {
    setItems([]);
    setSelected({});
    setOffset(0);
    setNotice('');
    void refresh();
  }, [typeKey, entryId]);

  async function refresh(next = 0) {
    if (entryId === null) return;
    setBusy(true);
    try {
      const page = await getSeoProposals(typeKey, entryId, next);
      setItems(page.items);
      setMore(page.has_more);
      setOffset(next);
      setSelected({});
      onPendingCountChange?.(page.items.filter(item => item.status === 'pending').length);
    } catch (e) {
      onError(e, __('Could not load SEO proposals.'));
    } finally {
      setBusy(false);
    }
  }

  function stage(proposal: SeoProposal) {
    const fields = selected[proposal.id] ?? [];
    const draft = workspace.draft;
    if (
      !draft ||
      !context ||
      !fields.length ||
      proposal.status !== 'pending' ||
      !proposal.creator_available ||
      context.context_digest !== proposal.base_context_digest ||
      draft.version !== proposal.base_entry_version
    ) {
      setNotice(__('This proposal is stale. Refresh context or request a new proposal.'));
      return;
    }
    const authoring = draft.seo_authoring ?? emptySeoAuthoring();
    const current: Record<string, unknown> = {
      title: draft.seo?.title?.trim() || null,
      description: draft.seo?.description?.trim() || null,
      canonical_url: draft.seo?.canonical_url?.trim() || null,
      og_image_id: draft.seo?.og_image_id?.trim() || null,
      noindex: Boolean(draft.seo?.noindex),
      ...authoring,
    };
    if (fields.some(field => JSON.stringify(current[field]) !== JSON.stringify(proposal.before[field]))) {
      setNotice(__('A selected field has local edits. Copy suggested text or keep your changes.'));
      return;
    }
    const metadata: LegacyPatch = {};
    const nextAuthoring = { ...authoring };
    for (const field of fields) {
      const value = proposal.patch[field as keyof typeof proposal.patch];
      if (field === 'robots') nextAuthoring.robots = (value ?? {}) as typeof nextAuthoring.robots;
      else if (field === 'focus_keywords') nextAuthoring.focus_keywords = (value ?? []) as string[];
      else if (field === 'noindex') metadata.noindex = Boolean(value);
      else metadata[field as 'title' | 'description' | 'canonical_url' | 'og_image_id'] = String(value ?? '');
    }
    onChange(metadata);
    workspace.onPatch({
      seo: { ...draft.seo, ...metadata },
      seo_authoring: nextAuthoring,
      seo_proposal_acceptance: {
        id: proposal.id,
        version: proposal.version,
        selected_fields: fields,
        base_context_digest: proposal.base_context_digest,
      },
    });
    setNotice(__('Proposal staged locally. Use Save to apply it.'));
  }

  if (entryId === null) {
    return (
      <AdminAlert tone="info" className="text-xs">
        {__('Save this entry before requesting an agent proposal.')}
      </AdminAlert>
    );
  }

  return (
    <section className="space-y-3" aria-label={__('Agent proposals')}>
      <div className="flex items-center justify-between gap-2">
        <h3 className="text-sm font-semibold text-zinc-900">{__('Agent proposals')}</h3>
        <AdminButton variant="secondary" size="sm" loading={busy} onClick={() => void refresh()}>
          {__('Refresh')}
        </AdminButton>
      </div>
      <p className="text-xs text-zinc-500">
        {__('Agents read saved content. Proposals never publish automatically.')}
      </p>
      {workspace.draft?.seo_proposal_acceptance && (
        <AdminAlert tone="success" className="text-xs">
          {__('A proposal is staged in this draft.')}
        </AdminAlert>
      )}
      {notice && (
        <AdminAlert tone="info" className="text-xs">
          {notice}
        </AdminAlert>
      )}
      {!busy && items.length === 0 && (
        <AdminEmptyState data-testid="seo-proposals-empty">
          {__('No agent proposals yet.')}
        </AdminEmptyState>
      )}
      {items.map(p => (
        <article key={p.id} className="space-y-3 rounded-lg border border-zinc-200 bg-white p-3.5">
          <div className="flex flex-wrap items-center gap-2 text-xs">
            <AdminBadge tone={p.status === 'pending' ? 'warning' : p.status === 'accepted' ? 'success' : 'neutral'}>
              {enumLabel(p.status)}
            </AdminBadge>
            {!p.creator_available && (
              <span className="text-zinc-500">{__('Creator access is unavailable.')}</span>
            )}
          </div>
          <p className="whitespace-pre-wrap text-sm text-zinc-700">{p.rationale}</p>
          <div className="overflow-x-auto rounded-lg border border-zinc-200">
            <table className="w-full border-collapse text-left text-xs">
              <thead className="bg-zinc-50 text-zinc-600">
                <tr className="border-b border-zinc-200">
                  <th className="px-2.5 py-2 font-medium">{__('Select')}</th>
                  <th className="px-2.5 py-2 font-medium">{__('Field')}</th>
                  <th className="px-2.5 py-2 font-medium">{__('Before')}</th>
                  <th className="px-2.5 py-2 font-medium">{__('Proposed')}</th>
                </tr>
              </thead>
              <tbody>
                {Object.entries(p.patch).map(([field, value]) => (
                  <tr key={field} className="border-b border-zinc-100 last:border-b-0">
                    <td className="px-2.5 py-2 align-top">
                      <input
                        aria-label={__('Select {{field}}', { field: seoFieldLabel(field) })}
                        type="checkbox"
                        className={ADMIN_CHECKBOX_CLASS}
                        disabled={p.status !== 'pending' || !p.creator_available}
                        checked={selected[p.id]?.includes(field) ?? false}
                        onChange={e =>
                          setSelected(old => ({
                            ...old,
                            [p.id]: e.target.checked
                              ? [...(old[p.id] ?? []), field]
                              : (old[p.id] ?? []).filter(k => k !== field),
                          }))
                        }
                      />
                    </td>
                    <td className="px-2.5 py-2 align-top font-medium text-zinc-800">
                      {seoFieldLabel(field)}
                      <small className="block font-normal text-zinc-500">
                        {seoSourceLabel(context?.sources[field] ?? 'fallback')}
                      </small>
                    </td>
                    <td className="max-w-48 break-words whitespace-pre-wrap px-2.5 py-2 align-top text-zinc-600">
                      {formatProposalValue(p.before[field], __('Empty'), __('Yes'), __('No'))}
                    </td>
                    <td className="max-w-48 break-words whitespace-pre-wrap px-2.5 py-2 align-top text-zinc-900">
                      {formatProposalValue(value, __('Empty'), __('Yes'), __('No'))}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
          <div className="flex flex-wrap gap-2">
            <AdminButton
              variant="primary"
              size="sm"
              disabled={busy || p.status !== 'pending' || !p.creator_available || !(selected[p.id]?.length)}
              onClick={() => stage(p)}
            >
              {__('Stage selected fields')}
            </AdminButton>
            <AdminButton
              variant="secondary"
              size="sm"
              disabled={busy || !csrfToken || p.status !== 'pending'}
              onClick={async () => {
                if (!csrfToken) return;
                setBusy(true);
                try {
                  await dismissSeoProposal(p.id, p.version, csrfToken);
                  await refresh(offset);
                } catch (e) {
                  onError(e, __('Could not dismiss SEO proposal.'));
                } finally {
                  setBusy(false);
                }
              }}
            >
              {__('Dismiss')}
            </AdminButton>
          </div>
        </article>
      ))}
      {(offset > 0 || more) && (
        <div className="flex gap-2">
          {offset > 0 && (
            <AdminButton variant="secondary" size="sm" disabled={busy} onClick={() => void refresh(Math.max(0, offset - 20))}>
              {__('Previous')}
            </AdminButton>
          )}
          {more && (
            <AdminButton variant="secondary" size="sm" disabled={busy} onClick={() => void refresh(offset + 20)}>
              {__('Next')}
            </AdminButton>
          )}
        </div>
      )}
    </section>
  );
}
