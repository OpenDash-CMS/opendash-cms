import { useEffect, useId, useMemo, useRef, useState } from 'react';
import {
  listAllTaxonomyTerms,
  listEffectiveTaxonomies,
  listTaxonomyDefinitions,
  type EntryTermFilters,
  type TaxonomyDefinition,
  type TaxonomyKind,
  type TaxonomyTerm,
} from '../../api/taxonomy.ts';
import { ADMIN_CHECKBOX_CLASS, ADMIN_CONTROL_CLASS, AdminButton } from '../../components/AdminPrimitives.tsx';
import { getEffectiveBcp47, __, _x, useI18n } from '../../i18n/index.tsx';
import { metadataLabel } from '../../i18n/metadata.ts';

export interface TermsProps {
  userId: number | null;
  typeKey?: string;
  locale?: string | null;
  disabled?: boolean;
  onApiError: (error: unknown, fallback: string) => void;
}

interface TermFiltersProps extends TermsProps {
  value: EntryTermFilters;
  onChange: (value: EntryTermFilters) => void;
}

export function sortTerms(a: TaxonomyTerm, b: TaxonomyTerm): number {
  return a.name.localeCompare(b.name, getEffectiveBcp47()) || a.id - b.id;
}

/** Order hierarchical terms by parent without hiding an orphan if the tree changed mid-fetch. */
export function termTree(terms: TaxonomyTerm[]): Array<{ term: TaxonomyTerm; depth: number }> {
  const byParent = new Map<number | null, TaxonomyTerm[]>();
  const known = new Set(terms.map(term => term.id));
  for (const term of terms) {
    const parent = term.parent_id !== null && known.has(term.parent_id) ? term.parent_id : null;
    byParent.set(parent, [...(byParent.get(parent) ?? []), term]);
  }
  for (const siblings of byParent.values()) siblings.sort(sortTerms);
  const result: Array<{ term: TaxonomyTerm; depth: number }> = [];
  const visited = new Set<number>();
  const visit = (parentId: number | null, depth: number) => {
    for (const term of byParent.get(parentId) ?? []) {
      if (visited.has(term.id)) continue;
      visited.add(term.id);
      result.push({ term, depth });
      visit(term.id, depth + 1);
    }
  };
  visit(null, 0);
  for (const term of [...terms].sort(sortTerms)) {
    if (visited.has(term.id)) continue;
    visited.add(term.id);
    result.push({ term, depth: 0 });
    visit(term.id, 1);
  }
  return result;
}

export function useTermOptions(
  userId: number | null,
  typeKey: string | undefined,
  onApiError: TermsProps['onApiError'],
  allowedKinds?: TaxonomyKind[],
  locale?: string | null,
) {
  const [definitions, setDefinitions] = useState<TaxonomyDefinition[]>([]);
  const [byKind, setByKind] = useState<Record<string, TaxonomyTerm[]>>({});
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState('');
  const [revision, setRevision] = useState(0);
  const onErrorRef = useRef(onApiError);
  onErrorRef.current = onApiError;
  const kindsKey = allowedKinds?.join('\u0001') ?? '';

  useEffect(() => {
    if (userId === null) {
      setDefinitions([]);
      setByKind({});
      setLoading(false);
      return;
    }
    const controller = new AbortController();
    setLoading(true);
    setError('');
    setDefinitions([]);
    setByKind({});
    Promise.all([
      listTaxonomyDefinitions(controller.signal),
      typeKey
        ? listEffectiveTaxonomies(typeKey, controller.signal)
        : Promise.resolve(allowedKinds ?? ['category', 'tag']),
    ])
      .then(async ([knownDefinitions, eligible]) => {
        const permitted = [...new Set(eligible)];
        const available = knownDefinitions.filter(
          definition =>
            permitted.includes(definition.key) &&
            definition.provider_status === 'active' &&
            definition.declaration_state === 'declared',
        );
        const pages = await Promise.all(
          available.map(
            async definition =>
              [definition.key, await listAllTaxonomyTerms(definition.key, controller.signal, locale)] as const,
          ),
        );
        return { available, pages };
      })
      .then(({ available, pages }) => {
        if (controller.signal.aborted) return;
        setDefinitions(available);
        setByKind(Object.fromEntries(pages));
      })
      .catch(cause => {
        if (controller.signal.aborted) return;
        setError(cause instanceof Error ? cause.message : __('Could not load applicable taxonomies.'));
        onErrorRef.current(cause, __('Could not load applicable taxonomies.'));
      })
      .finally(() => {
        if (!controller.signal.aborted) setLoading(false);
      });
    return () => controller.abort();
  }, [userId, typeKey, kindsKey, revision, locale]);

  return {
    definitions,
    byKind,
    categories: byKind.category ?? [],
    tags: byKind.tag ?? [],
    loading,
    error,
    reload: () => setRevision(value => value + 1),
  };
}

/** Same filter controls for Post, Page and CPT; the API applies them before LIMIT/OFFSET. */
export function TermFilters({ userId, typeKey, disabled, value, onChange, onApiError }: TermFiltersProps) {
  useI18n();
  const { categories, tags, definitions, byKind, loading, error, reload } = useTermOptions(
    userId,
    typeKey,
    onApiError,
  );
  const categoryId = useId();
  const tagId = useId();
  const descendantId = useId();
  const genericTaxonomyId = useId();
  const genericTermId = useId();
  const ordered = useMemo(() => termTree(categories), [categories]);
  const missingCategory = value.categoryId != null && !categories.some(term => term.id === value.categoryId);
  const missingTag = value.tagId != null && !tags.some(term => term.id === value.tagId);
  const genericDefinition = definitions.find(item => item.key === value.taxonomyKey);
  const genericTerms = value.taxonomyKey ? byKind[value.taxonomyKey] ?? [] : [];
  const genericRows = genericDefinition?.hierarchical
    ? termTree(genericTerms)
    : [...genericTerms].sort(sortTerms).map(term => ({ term, depth: 0 }));
  return (
    <div className="min-w-0 space-y-2" aria-label={__('Category and tag filters')}>
      <div className="flex flex-wrap items-center justify-between gap-2">
        <span className="text-xs text-zinc-600">
          {__('Filter results on the server before pagination.')}
        </span>
        <AdminButton variant="secondary" size="sm" onClick={reload} disabled={disabled || loading}>
          {__('Reload taxonomies')}
        </AdminButton>
      </div>
      <div className="grid min-w-0 grid-cols-1 gap-3 sm:grid-cols-2">
        <label htmlFor={categoryId} className="block min-w-0 text-sm font-medium text-zinc-700">
          {_x('Category', 'feature.content')}
          <select
            id={categoryId}
            className={`${ADMIN_CONTROL_CLASS} mt-1`}
            value={value.categoryId ?? ''}
            disabled={disabled || loading}
            onChange={event =>
              onChange({
                ...value,
                taxonomyKey: null,
                termId: null,
                categoryId: event.target.value ? Number(event.target.value) : null,
                includeDescendants: event.target.value ? value.includeDescendants : false,
              })
            }
          >
            <option value="">{_x('All categories', 'feature.taxonomy')}</option>
            {missingCategory && (
              <option value={value.categoryId!}>
                ID #{value.categoryId} {__('(no longer in list)')}
              </option>
            )}
            {ordered.map(({ term, depth }) => (
              <option key={term.id} value={term.id}>
                {'— '.repeat(Math.min(depth, 8))}
                {term.name} ({term.slug})
              </option>
            ))}
          </select>
        </label>
        <label htmlFor={tagId} className="block min-w-0 text-sm font-medium text-zinc-700">
          {__('Tags')}
          <select
            id={tagId}
            className={`${ADMIN_CONTROL_CLASS} mt-1`}
            value={value.tagId ?? ''}
            disabled={disabled || loading}
            onChange={event =>
              onChange({
                ...value,
                taxonomyKey: null,
                termId: null,
                tagId: event.target.value ? Number(event.target.value) : null,
              })
            }
          >
            <option value="">{_x('All tags', 'feature.taxonomy')}</option>
            {missingTag && (
              <option value={value.tagId!}>
                ID #{value.tagId} {__('(no longer in list)')}
              </option>
            )}
            {[...tags].sort(sortTerms).map(term => (
              <option key={term.id} value={term.id}>
                {term.name} ({term.slug})
              </option>
            ))}
          </select>
        </label>
      </div>
      <div className="grid min-w-0 grid-cols-1 gap-3 sm:grid-cols-2">
        <label htmlFor={genericTaxonomyId} className="block min-w-0 text-sm font-medium text-zinc-700">
          {__('Custom taxonomies')}
          <select
            id={genericTaxonomyId}
            className={`${ADMIN_CONTROL_CLASS} mt-1`}
            value={value.taxonomyKey ?? ''}
            disabled={disabled || loading}
            onChange={event =>
              onChange({
                taxonomyKey: event.target.value || null,
                termId: null,
                includeDescendants: false,
              })
            }
          >
            <option value="">{__('No custom filter')}</option>
            {definitions
              .filter(item => item.key !== 'category' && item.key !== 'tag')
              .map(item => (
                <option key={item.key} value={item.key}>
                  {metadataLabel(item, 'label', item.label)} ({item.key})
                </option>
              ))}
            {value.taxonomyKey && !genericDefinition && (
              <option value={value.taxonomyKey}>
                {__('Taxonomy no longer active (')}
                {value.taxonomyKey})
              </option>
            )}
          </select>
        </label>
        {value.taxonomyKey && (
          <label htmlFor={genericTermId} className="block min-w-0 text-sm font-medium text-zinc-700">
            {__('Term')}
            <select
              id={genericTermId}
              className={`${ADMIN_CONTROL_CLASS} mt-1`}
              value={value.termId ?? ''}
              disabled={disabled || loading || !genericDefinition}
              onChange={event =>
                onChange({ ...value, termId: event.target.value ? Number(event.target.value) : null })
              }
            >
              <option value="">{__('Choose term')}</option>
              {value.termId != null && !genericTerms.some(term => term.id === value.termId) && (
                <option value={value.termId}>
                  ID #{value.termId} {__('(no longer available)')}
                </option>
              )}
              {genericRows.map(({ term, depth }) => (
                <option key={term.id} value={term.id}>
                  {'— '.repeat(Math.min(depth, 8))}
                  {term.name} ({term.slug})
                </option>
              ))}
            </select>
          </label>
        )}
      </div>
      <label htmlFor={descendantId} className="flex cursor-pointer items-center gap-2 text-sm text-zinc-700">
        <input
          id={descendantId}
          type="checkbox"
          className={ADMIN_CHECKBOX_CLASS}
          checked={Boolean(
            value.includeDescendants &&
              (value.categoryId != null || (value.termId != null && genericDefinition?.hierarchical)),
          )}
          disabled={
            disabled || (value.categoryId == null && !(value.termId != null && genericDefinition?.hierarchical))
          }
          onChange={event => onChange({ ...value, includeDescendants: event.target.checked })}
        />
        {__('Include child terms (hierarchical taxonomy)')}
      </label>
      {loading && (
        <p role="status" className="text-xs text-zinc-500">
          {__('Loading filters…')}
        </p>
      )}
      {error && (
        <div role="alert" className="flex flex-wrap items-center gap-2 text-xs text-rose-700">
          {error}{' '}
          <AdminButton variant="secondary" size="sm" onClick={reload} disabled={disabled}>
            {__('Try reloading')}
          </AdminButton>
        </div>
      )}
    </div>
  );
}
