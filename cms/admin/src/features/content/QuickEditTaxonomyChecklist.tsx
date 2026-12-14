import { useEffect, useState } from 'react';
import {
  listAllTaxonomyTerms,
  type TaxonomyDefinition,
  type TaxonomyTerm,
} from '../../api/taxonomy.ts';
import {
  ADMIN_CHECKBOX_CLASS,
  ADMIN_CONTROL_CLASS,
  AdminBadge,
  AdminSubPanel,
} from '../../components/AdminPrimitives.tsx';
import { __ } from '../../i18n/index.tsx';
import { metadataLabel } from '../../i18n/metadata.ts';
import type { MetadataTaxonomyPatch } from './types.ts';

export function computeQuickEditTaxonomyPatch(
  initialByKind: Record<string, number[]>,
  checkedByKind: Record<string, number[]>,
): { taxonomy?: MetadataTaxonomyPatch; taxonomies?: MetadataTaxonomyPatch[] } {
  const kinds = new Set([...Object.keys(initialByKind), ...Object.keys(checkedByKind)]);
  const changed: MetadataTaxonomyPatch[] = [];
  for (const kind of Array.from(kinds).sort()) {
    const initialIds = [...new Set(initialByKind[kind] ?? [])].sort((a, b) => a - b);
    const nextIds = [...new Set(checkedByKind[kind] ?? [])].sort((a, b) => a - b);
    if (
      initialIds.length !== nextIds.length ||
      initialIds.some((id, idx) => id !== nextIds[idx])
    ) {
      changed.push({ key: kind, operation: 'replace', term_ids: nextIds });
    }
  }
  if (changed.length === 0) return {};
  if (changed.length === 1) return { taxonomy: changed[0] };
  return { taxonomies: changed };
}

export interface QuickEditTaxonomyChecklistProps {
  taxonomies: TaxonomyDefinition[];
  locale?: string | null;
  authGeneration: number;
  disabled: boolean;
  checkedByKind: Record<string, number[]>;
  termsByKind: Record<string, TaxonomyTerm[]>;
  onTermsLoaded: (loaded: Record<string, TaxonomyTerm[]>) => void;
  onToggleTerm: (kind: string, termId: number, checked: boolean, singleSelect: boolean) => void;
  onApiError: (error: unknown, fallback: string) => void;
}

export function QuickEditTaxonomyChecklist({
  taxonomies,
  locale,
  authGeneration,
  disabled,
  checkedByKind,
  termsByKind,
  onTermsLoaded,
  onToggleTerm,
  onApiError,
}: QuickEditTaxonomyChecklistProps) {
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState('');
  const [searchByKind, setSearchByKind] = useState<Record<string, string>>({});

  useEffect(() => {
    if (!taxonomies.length) return;
    const controller = new AbortController();
    setLoading(true);
    setError('');
    void Promise.all(
      taxonomies.map(async def => {
        const list = await listAllTaxonomyTerms(def.key, controller.signal, locale ?? null);
        return [def.key, list] as const;
      }),
    )
      .then(entries => {
        if (controller.signal.aborted) return;
        onTermsLoaded(Object.fromEntries(entries));
        setLoading(false);
      })
      .catch(cause => {
        if (controller.signal.aborted) return;
        setLoading(false);
        const msg = cause instanceof Error ? cause.message : __('Could not load terms.');
        setError(msg);
        onApiError(cause, __('Could not load terms.'));
      });
    return () => controller.abort();
  }, [taxonomies.map(t => t.key).join('\u0001'), locale, authGeneration]);

  if (!taxonomies.length) return null;

  return (
    <AdminSubPanel
      divider={false}
      data-testid="quick-edit-taxonomy-checklists"
      className="space-y-3"
    >
      <div className="flex flex-wrap items-center justify-between gap-2">
        <span className="text-xs font-semibold text-zinc-800">{__('Taxonomies')}</span>
        <span className="text-[11px] text-zinc-500">
          {__('Language: {{value1}}', { value1: locale || 'default' })}
        </span>
      </div>
      {loading && <p className="text-xs text-zinc-500">{__('Loading terms for this language...')}</p>}
      {error && <p className="text-xs text-rose-700" role="alert">{error}</p>}
      <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
        {taxonomies.map(def => {
          const allTerms = termsByKind[def.key] ?? [];
          const selectedSet = new Set(checkedByKind[def.key] ?? []);
          const query = (searchByKind[def.key] ?? '').trim().toLowerCase();
          const visibleTerms = query
            ? allTerms.filter(t => t.name.toLowerCase().includes(query) || t.slug.toLowerCase().includes(query))
            : allTerms;
          const singleSelect = def.settings?.selection_mode === 'single';
          return (
            <div
              key={def.key}
              data-testid={`quick-edit-taxonomy-group-${def.key}`}
              className="space-y-2 rounded-lg border border-zinc-200 bg-white p-2.5"
            >
              <div className="flex items-center justify-between gap-2">
                <span className="text-xs font-semibold text-zinc-800">
                  {metadataLabel(def, 'label', def.label)}
                </span>
                <AdminBadge tone="neutral">{selectedSet.size}</AdminBadge>
              </div>
              {allTerms.length > 8 && (
                <input
                  type="search"
                  aria-label={__('Search {{value1}}', { value1: metadataLabel(def, 'label', def.label) })}
                  value={searchByKind[def.key] ?? ''}
                  disabled={disabled}
                  placeholder={__('Filter terms...')}
                  onChange={e => setSearchByKind(prev => ({ ...prev, [def.key]: e.target.value }))}
                  className={`${ADMIN_CONTROL_CLASS} !h-8 text-xs`}
                />
              )}
              {allTerms.length === 0 ? (
                <p className="text-xs text-zinc-500">
                  {loading
                    ? __('Loading…')
                    : __('No terms exist for this taxonomy in language {{value1}}.', {
                        value1: locale || 'default',
                      })}
                </p>
              ) : visibleTerms.length === 0 ? (
                <p className="text-xs text-zinc-500">{__('No matching terms.')}</p>
              ) : (
                <div
                  className="max-h-36 space-y-1 overflow-y-auto pr-1"
                  data-testid={`quick-edit-taxonomy-terms-${def.key}`}
                >
                  {visibleTerms.map(term => (
                    <label
                      key={term.id}
                      className="flex cursor-pointer items-center gap-2 rounded px-1.5 py-1 text-xs text-zinc-800 hover:bg-zinc-50"
                    >
                      <input
                        type={singleSelect ? 'radio' : 'checkbox'}
                        name={singleSelect ? `quick-edit-tax-${def.key}` : undefined}
                        className={ADMIN_CHECKBOX_CLASS}
                        data-testid={`quick-edit-term-${term.id}`}
                        checked={selectedSet.has(term.id)}
                        disabled={disabled}
                        onChange={e => onToggleTerm(def.key, term.id, e.target.checked, singleSelect)}
                      />
                      <span className="min-w-0 break-words">{term.name}</span>
                    </label>
                  ))}
                </div>
              )}
            </div>
          );
        })}
      </div>
    </AdminSubPanel>
  );
}
