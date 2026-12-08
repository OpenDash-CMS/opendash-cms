import {
  createTaxonomyTerm,
  getEffectiveTermConfig,
  getTaxonomyTerm,
  updateTaxonomyTerm,
  type EffectiveTermEditorConfig,
  type TaxonomyKind,
  type TaxonomyTerm,
  type TermSeoInput,
} from '../../api/taxonomy.ts';
import {
  buildCreateTermPayload,
  buildPatchTermChanges,
  fromTerm,
  type FormValues,
} from './termEditHelpers.ts';

export async function loadLatestTermAndConfig(termId: number) {
  return Promise.all([getTaxonomyTerm(termId), getEffectiveTermConfig(termId)]);
}

export function diffAndMergeTermConflict(
  latest: TaxonomyTerm,
  form: FormValues,
  baseline: FormValues,
): { currentServer: FormValues; merged: FormValues; overlaps: Array<keyof FormValues> } {
  const currentServer = fromTerm(latest);
  const changed = (Object.keys(form) as Array<keyof FormValues>).filter(f => form[f] !== baseline[f]);
  const overlaps = changed.filter(f => currentServer[f] !== baseline[f]);
  const merged: FormValues = { ...currentServer };
  for (const f of changed) Object.assign(merged, { [f]: form[f] });
  return { currentServer, merged, overlaps };
}

export function hasAnyTermSeoValue(seo: TermSeoInput): boolean {
  return Boolean(
    seo.title ||
      seo.description ||
      seo.og_image_id ||
      seo.canonical_url ||
      seo.noindex ||
      Object.values(seo.robots ?? {}).some(Boolean),
  );
}

export async function saveTaxonomyTermMutation(params: {
  mode: 'new' | 'edit';
  kind: TaxonomyKind;
  name: string;
  slug: string;
  hierarchical: boolean;
  parentId: number | null;
  form: FormValues;
  baseline: FormValues;
  current: TaxonomyTerm | null;
  version: number | null;
  isAdmin: boolean;
  hasMultipleLocales: boolean;
  selectedLocale: string;
  editorConfig: EffectiveTermEditorConfig | null;
  values: Record<string, unknown>;
  valuesBaseline: Record<string, unknown>;
  seo: TermSeoInput;
  seoBaseline: TermSeoInput;
  csrfToken: string;
}): Promise<{ kind: 'saved'; term: TaxonomyTerm } | { kind: 'noop' }> {
  if (params.mode === 'new') {
    const term = await createTaxonomyTerm(
      buildCreateTermPayload({
        kind: params.kind,
        name: params.name,
        slug: params.slug,
        hierarchical: params.hierarchical,
        parentId: params.parentId,
        form: params.form,
        isAdmin: params.isAdmin,
        hasMultipleLocales: params.hasMultipleLocales,
        selectedLocale: params.selectedLocale,
        editorConfig: params.editorConfig,
        values: params.values,
        seo: params.seo,
      }),
      params.csrfToken,
    );
    return { kind: 'saved', term };
  }
  if (!params.current || params.version === null) {
    return { kind: 'noop' };
  }
  const changes = buildPatchTermChanges({
    isAdmin: params.isAdmin,
    hierarchical: params.hierarchical,
    name: params.name,
    slug: params.slug,
    parentId: params.parentId,
    form: params.form,
    baseline: params.baseline,
    editorConfig: params.editorConfig,
    values: params.values,
    valuesBaseline: params.valuesBaseline,
    seo: params.seo,
    seoBaseline: params.seoBaseline,
  });
  if (!Object.keys(changes).length) {
    return { kind: 'noop' };
  }
  const term = await updateTaxonomyTerm(params.current.id, params.version, changes, params.csrfToken);
  return { kind: 'saved', term };
}
