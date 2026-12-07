import { metadataLabel } from '../../i18n/metadata.ts';
import { getEffectiveBcp47, __, _x, useI18n } from '../../i18n/index.tsx';
import { useId, useMemo, useState } from 'react';
import type { TaxonomyDefinition, TaxonomyKind } from '../../api/taxonomy.ts';
import {
  ADMIN_CHECKBOX_CLASS,
  ADMIN_CONTROL_CLASS,
  AdminAlert,
  AdminBadge,
  AdminButton,
  AdminSubPanel,
} from '../../components/AdminPrimitives.tsx';
import { TermFilters, sortTerms, termTree, useTermOptions, type TermsProps } from './TermFilters.tsx';
import { TermInlineCreateModal } from './TermInlineCreateModal.tsx';
import { TermPickerGroupBody } from './TermPickerGroupBody.tsx';

export { TermFilters };

interface TermPickerProps extends TermsProps {
  selectedIds: number[];
  onChange: (ids: number[]) => void;
  primaryCategoryTermId?: number | null;
  onPrimaryCategoryChange?: (id: number | null) => void;
  allowedKinds?: TaxonomyKind[];
  variant?: 'default' | 'cards';
  userRole?: 'admin' | 'editor';
  csrfToken?: string | null;
}

const maxTerms = (kind: TaxonomyKind): number => (kind === 'category' ? 32 : 64);

/** Native checkboxes preserve keyboard navigation and leave unknown saved IDs removable. */
export function TermPicker({
  userId,
  typeKey,
  locale,
  disabled,
  selectedIds,
  onChange,
  primaryCategoryTermId = null,
  onPrimaryCategoryChange,
  onApiError,
  allowedKinds,
  variant = 'default',
  userRole = 'editor',
  csrfToken = null,
}: TermPickerProps) {
  useI18n();
  const { definitions, byKind, loading, error, reload } = useTermOptions(
    userId,
    typeKey,
    onApiError,
    allowedKinds,
    locale,
  );
  const searchId = useId();
  const [search, setSearch] = useState('');
  const [searchByKind, setSearchByKind] = useState<Record<string, string>>({});
  const [collapsedKinds, setCollapsedKinds] = useState<Record<string, boolean>>({});
  const [selectionError, setSelectionError] = useState('');
  const [inlineCreateKind, setInlineCreateKind] = useState<string | null>(null);
  const allTerms = useMemo(() => Object.values(byKind).flat(), [byKind]);
  const known = useMemo(() => new Map(allTerms.map(term => [term.id, term])), [allTerms]);
  const selected = useMemo(() => new Set(selectedIds), [selectedIds]);
  const counts = useMemo(() => {
    const result: Record<string, number> = {};
    for (const id of selectedIds) {
      const kind = known.get(id)?.kind;
      if (kind) result[kind] = (result[kind] ?? 0) + 1;
    }
    return result;
  }, [selectedIds, known]);
  const unknownIds = selectedIds.filter(id => !known.has(id));
  const bcp47 = getEffectiveBcp47();
  const normalizedSearch = search.trim().toLocaleLowerCase(bcp47);

  const toggle = (id: number, checked: boolean) => {
    const term = known.get(id);
    if (checked && term) {
      if (unknownIds.length > 0) {
        setSelectionError(__('Some saved terms are unavailable. Remove those IDs before selecting additional terms.'));
        return;
      }
      if (selected.size >= 96) {
        setSelectionError(__('Content supports up to 96 terms in total.'));
        return;
      }
      const count = counts[term.kind] ?? 0;
      if (count >= maxTerms(term.kind)) {
        setSelectionError(
          __('Up to {{value1}} terms of taxonomy {{value2}} per content item.', {
            value1: maxTerms(term.kind),
            value2: term.kind,
          }),
        );
        return;
      }
    }
    setSelectionError('');
    if (!checked && id === primaryCategoryTermId) onPrimaryCategoryChange?.(null);
    onChange([...new Set(checked ? [...selectedIds, id] : selectedIds.filter(value => value !== id))].sort((a, b) => a - b));
  };

  const selectExclusiveTerm = (kind: string, termId: number | null) => {
    const kindIds = new Set((byKind[kind] ?? []).map(t => t.id));
    const withoutKind = selectedIds.filter(id => !kindIds.has(id));
    if (
      kind === 'category' &&
      primaryCategoryTermId &&
      kindIds.has(primaryCategoryTermId) &&
      primaryCategoryTermId !== termId
    ) {
      onPrimaryCategoryChange?.(null);
    }
    setSelectionError('');
    onChange([...new Set(termId !== null ? [...withoutKind, termId] : withoutKind)].sort((a, b) => a - b));
  };

  const groups = definitions.map(definition => ({
    kind: definition.key,
    title: definition.label,
    hierarchical: definition.hierarchical,
    definition,
    terms: definition.hierarchical
      ? termTree(byKind[definition.key] ?? [])
      : [...(byKind[definition.key] ?? [])].sort(sortTerms).map(term => ({ term, depth: 0 })),
    count: counts[definition.key] ?? 0,
  }));
  const inlineCreateDef = definitions.find(d => d.key === inlineCreateKind) ?? null;
  const canInlineCreate = (def: TaxonomyDefinition) =>
    Boolean(csrfToken) && (userRole === 'admin' || Boolean(def.settings?.editor_can_create_terms));
  const selectedTags = (byKind.tag ?? []).filter(term => selected.has(term.id));

  const inlineCreateModal = (
    <TermInlineCreateModal
      open={inlineCreateDef !== null}
      definition={inlineCreateDef}
      existingTerms={inlineCreateDef ? (byKind[inlineCreateDef.key] ?? []) : []}
      locale={locale}
      csrfToken={csrfToken}
      onClose={() => setInlineCreateKind(null)}
      onApiError={onApiError}
      onCreated={created => {
        setInlineCreateKind(null);
        reload();
        if (inlineCreateDef?.settings?.selection_mode === 'single') {
          selectExclusiveTerm(created.kind, created.id);
        } else {
          onChange([...new Set([...selectedIds, created.id])].sort((a, b) => a - b));
        }
      }}
    />
  );

  if (variant === 'cards') {
    return (
      <div className="min-w-0 space-y-4" aria-label={__('Assign taxonomies to content')}>
        {loading && (
          <div className="rounded-xl border border-zinc-200 bg-white p-4">
            <p role="status" className="text-xs text-zinc-500">
              {__('Loading classifications…')}
            </p>
          </div>
        )}
        {error && (
          <AdminAlert tone="error" role="alert" className="space-y-2 text-xs">
            <p>
              {error} {__('Selected IDs are retained in the draft.')}
            </p>
            <AdminButton variant="secondary" size="sm" onClick={reload} disabled={disabled}>
              {__('Try reloading')}
            </AdminButton>
          </AdminAlert>
        )}
        {selectionError && (
          <AdminAlert tone="error" role="alert" className="text-xs">
            {selectionError}
          </AdminAlert>
        )}
        {groups.map(group => {
          const isCollapsed = Boolean(collapsedKinds[group.kind]);
          const q = (searchByKind[group.kind] ?? '').trim().toLocaleLowerCase(bcp47);
          const visible = group.terms.filter(
            ({ term }) =>
              !q ||
              term.name.toLocaleLowerCase(bcp47).includes(q) ||
              term.slug.toLocaleLowerCase(bcp47).includes(q),
          );
          const pickedInGroup = group.terms.filter(({ term }) => selected.has(term.id));
          return (
            <section
              key={group.kind}
              data-taxonomy-box={group.kind}
              className="rounded-xl border border-zinc-200 bg-white p-4"
            >
              <div className="flex items-center justify-between gap-2">
                <div className="flex items-center gap-1.5">
                  <h3 className="text-sm font-semibold text-zinc-900">
                    {metadataLabel(group, 'title', group.title)}
                    {group.definition.settings?.required_on_publish && (
                      <span className="ml-0.5 text-rose-600" title={__('Required before publish')}>
                        *
                      </span>
                    )}
                  </h3>
                  <AdminBadge tone="neutral">
                    {group.definition.settings?.selection_mode === 'single'
                      ? `${group.count}/1`
                      : `${group.count}/${maxTerms(group.kind)}`}
                  </AdminBadge>
                </div>
                <AdminButton
                  variant="ghost"
                  size="sm"
                  aria-expanded={!isCollapsed}
                  onClick={() => setCollapsedKinds(prev => ({ ...prev, [group.kind]: !prev[group.kind] }))}
                  className="text-zinc-500 hover:text-zinc-900"
                >
                  {isCollapsed ? __('Expand') : __('Collapse')}
                </AdminButton>
              </div>
              {!isCollapsed && (
                <TermPickerGroupBody
                  group={group}
                  visible={visible}
                  pickedInGroup={pickedInGroup}
                  selected={selected}
                  maxForKind={maxTerms(group.kind)}
                  totalSelectedCount={selected.size}
                  searchQuery={searchByKind[group.kind] ?? ''}
                  loading={loading}
                  disabled={disabled}
                  hasError={Boolean(error)}
                  primaryCategoryTermId={typeKey === 'post' ? primaryCategoryTermId : null}
                  onSearchChange={val => setSearchByKind(prev => ({ ...prev, [group.kind]: val }))}
                  onToggleTerm={toggle}
                  onSelectExclusiveTerm={selectExclusiveTerm}
                  onPrimaryCategoryChange={typeKey === 'post' ? onPrimaryCategoryChange : undefined}
                  canInlineCreate={canInlineCreate(group.definition)}
                  onOpenInlineCreate={() => setInlineCreateKind(group.kind)}
                />
              )}
            </section>
          );
        })}
        {unknownIds.length > 0 && (
          <section className="rounded-xl border border-amber-300 bg-amber-50/70 p-4 text-xs text-amber-950">
            <h3 className="font-semibold">
              {loading ? __('Selected ID (loading list)') : __('Classification ID not found')}
            </h3>
            <p className="mt-1">
              {loading
                ? __('Your selection is retained while loading.')
                : __('The item may have been deleted or become inaccessible. Clear selection to remove it.')}
            </p>
            <div className="mt-2 flex flex-wrap gap-2">
              {unknownIds.map(id => (
                <label key={id} className="inline-flex items-center gap-1.5">
                  <input
                    type="checkbox"
                    className={ADMIN_CHECKBOX_CLASS}
                    checked
                    onChange={() => toggle(id, false)}
                    disabled={disabled}
                  />
                  ID #{id}
                </label>
              ))}
            </div>
          </section>
        )}
        {inlineCreateModal}
      </div>
    );
  }

  return (
    <section className="min-w-0 space-y-3" aria-label={__('Assign taxonomies to content')}>
      <div className="flex flex-wrap items-center justify-between gap-2">
        <p className="text-xs text-zinc-600">
          {__('Select up to 32 categories or 64 terms for each other permitted taxonomy.')}
        </p>
        <AdminButton variant="secondary" size="sm" onClick={reload} disabled={disabled || loading}>
          {__('Reload taxonomies')}
        </AdminButton>
      </div>
      <div>
        <label htmlFor={searchId} className="mb-1 block text-sm font-medium text-zinc-700">
          {__('Search terms')}
        </label>
        <input
          id={searchId}
          type="search"
          value={search}
          onChange={event => setSearch(event.target.value)}
          placeholder={__('Search by name or slug')}
          disabled={disabled}
          className={ADMIN_CONTROL_CLASS}
        />
      </div>
      {loading && (
        <p role="status" className="text-sm text-zinc-600">
          {_x('Loading applicable taxonomies…', 'feature.taxonomy')}
        </p>
      )}
      {error && (
        <AdminAlert tone="error" role="alert" className="space-y-2 text-sm">
          <p>
            {error} {__('Selected IDs are retained in the draft.')}
          </p>
          <AdminButton variant="secondary" size="sm" onClick={reload} disabled={disabled}>
            {__('Try reloading')}
          </AdminButton>
        </AdminAlert>
      )}
      {selectionError && (
        <AdminAlert tone="error" role="alert" className="text-sm">
          {selectionError}
        </AdminAlert>
      )}
      {selectedTags.length > 0 && (
        <div className="flex flex-wrap gap-2" role="list" aria-label={__('Selected tags')}>
          {selectedTags.map(tag => (
            <div
              key={tag.id}
              role="listitem"
              className="inline-flex items-center gap-1 rounded-full bg-od-accent-soft px-2.5 py-1 text-xs text-od-accent"
            >
              <span>{tag.name}</span>
              <AdminButton
                variant="ghost"
                size="sm"
                aria-label={__('Remove tag {{value1}}', { value1: tag.name })}
                disabled={disabled}
                className="h-5 rounded-full px-1 font-bold text-od-accent hover:bg-white/70"
                onClick={() => toggle(tag.id, false)}
              >
                ×
              </AdminButton>
            </div>
          ))}
        </div>
      )}
      <div className="grid min-w-0 grid-cols-1 gap-3 lg:grid-cols-2">
        {groups.map(group => {
          const visible = group.terms.filter(
            ({ term }) =>
              !normalizedSearch ||
              term.name.toLocaleLowerCase(bcp47).includes(normalizedSearch) ||
              term.slug.toLocaleLowerCase(bcp47).includes(normalizedSearch),
          );
          const pickedInGroup = group.terms.filter(({ term }) => selected.has(term.id));
          return (
            <AdminSubPanel as="fieldset" key={group.kind} disabled={disabled} className="bg-white p-3">
              <legend className="px-1 text-sm font-semibold text-zinc-800">
                {metadataLabel(group, 'title', group.title)} (
                {group.definition.settings?.selection_mode === 'single'
                  ? `${group.count}/1`
                  : `${group.count}/${maxTerms(group.kind)}`}
                )
              </legend>
              <TermPickerGroupBody
                group={group}
                visible={visible}
                pickedInGroup={pickedInGroup}
                selected={selected}
                maxForKind={maxTerms(group.kind)}
                totalSelectedCount={selected.size}
                searchQuery={search}
                loading={loading}
                disabled={disabled}
                hasError={Boolean(error)}
                primaryCategoryTermId={typeKey === 'post' ? primaryCategoryTermId : null}
                onSearchChange={setSearch}
                onToggleTerm={toggle}
                onSelectExclusiveTerm={selectExclusiveTerm}
                onPrimaryCategoryChange={typeKey === 'post' ? onPrimaryCategoryChange : undefined}
                canInlineCreate={canInlineCreate(group.definition)}
                onOpenInlineCreate={() => setInlineCreateKind(group.kind)}
              />
            </AdminSubPanel>
          );
        })}
      </div>
      {unknownIds.length > 0 && (
        <AdminSubPanel as="fieldset" disabled={disabled} className="border-amber-300 bg-amber-50/60 p-3">
          <legend className="px-1 text-sm font-medium text-amber-900">
            {loading ? __('Selected ID (loading list)') : __('Saved ID not found')}
          </legend>
          <p className="mb-2 text-xs text-amber-900">
            {loading
              ? __('Your selection is retained while loading.')
              : __('The item may have been deleted or become inaccessible. Clear selection if you no longer need this association.')}
          </p>
          <div className="flex flex-wrap gap-3">
            {unknownIds.map(id => (
              <label key={id} className="flex items-center gap-2 text-sm">
                <input
                  type="checkbox"
                  className={ADMIN_CHECKBOX_CLASS}
                  checked
                  onChange={() => toggle(id, false)}
                  disabled={disabled}
                />
                ID #{id}
              </label>
            ))}
          </div>
        </AdminSubPanel>
      )}
      <p className="text-xs text-zinc-600">
        {__('Only existing items can be associated. Unsaved selections do not change site data until you save.')}
      </p>
      {inlineCreateModal}
    </section>
  );
}
