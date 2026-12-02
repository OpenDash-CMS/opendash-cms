import type { EditorDraftPayload } from './EditorDraftStore.ts';
import type { SeoAuthoring, SeoProposalAcceptance } from '../../api/seoAuthoring.ts';
export interface SeoWorkspace {
  typeKey: string; entryId: number | null; schemaToken: string; draft: EditorDraftPayload | null; baseline: EditorDraftPayload | null;
  onPatch: (patch: Partial<EditorDraftPayload>) => void;
}
export function reconcileSeoAcceptance(previous: EditorDraftPayload, patch: Partial<EditorDraftPayload>): SeoProposalAcceptance | undefined {
  if ('seo_proposal_acceptance' in patch) return patch.seo_proposal_acceptance;
  const acceptance = previous.seo_proposal_acceptance;
  if (!acceptance) return undefined;
  const fields = acceptance.selected_fields.filter(key => {
    if (key === 'robots' || key === 'focus_keywords') return !patch.seo_authoring || JSON.stringify(previous.seo_authoring?.[key]) === JSON.stringify(patch.seo_authoring[key]);
    return !patch.seo || JSON.stringify(previous.seo?.[key as keyof NonNullable<EditorDraftPayload['seo']>]) === JSON.stringify(patch.seo[key as keyof NonNullable<EditorDraftPayload['seo']>]);
  });
  return fields.length ? { ...acceptance, selected_fields: fields } : undefined;
}
export function seoAuthoringForSave(draft: EditorDraftPayload): { seo_authoring?: SeoAuthoring; seo_proposal_acceptance?: SeoProposalAcceptance } {
  return { ...(draft.seo_authoring ? { seo_authoring: draft.seo_authoring } : {}), ...(draft.seo_proposal_acceptance ? { seo_proposal_acceptance: draft.seo_proposal_acceptance } : {}) };
}
