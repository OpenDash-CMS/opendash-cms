import { metadataLabel } from '../../i18n/metadata.ts';
import { useAdminConfirm } from '../../components/AdminConfirmProvider.tsx';
import { formatNumber } from '../../i18n/format.ts';
import { getEffectiveBcp47, __, _x, useI18n } from '../../i18n/index.tsx';
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { ApiClientError } from '../../api/client.ts';
import {
  deleteTaxonomyTerm,
  getTaxonomyDefinition,
  listAllTaxonomyTerms,
  type TaxonomyDefinition,
  type TaxonomyKind,
  type TaxonomyTerm,
} from '../../api/taxonomy.ts';
import type { AuthUser } from '../../types.ts';
import { EMPTY_ADMIN_LOCALE_STATE, type AdminLocaleState } from '../../api/locales.ts';
import {
  ADMIN_CHECKBOX_CLASS,
  ADMIN_CONTROL_CLASS,
  AdminAlert,
  AdminButton,
} from '../../components/AdminPrimitives.tsx';
import { TaxonomyTermCard } from './TaxonomyTermCard.tsx';
import { TermEditPage } from './TermEditPage.tsx';

interface TaxonomyPageProps {
  kind: TaxonomyKind;
  cptTypeKey?: string;
  routeMode?: 'new' | 'edit';
  selectedTermId?: number | null;
  user: AuthUser | null;
  siteInstanceId?: string;
  csrfToken: string | null;
  localeState?: AdminLocaleState;
  onApiError: (error: unknown, fallback: string) => void;
  onDirtyChange?: (dirty: boolean) => void;
  onNavigateHash: (hash: string) => void;
}

const PAGE_SIZE = 20;

function orderedTerms(
  hierarchical: boolean,
  terms: TaxonomyTerm[],
): Array<{ term: TaxonomyTerm; depth: number }> {
  const bcp47 = getEffectiveBcp47();
  const sort = (a: TaxonomyTerm, b: TaxonomyTerm) => a.name.localeCompare(b.name, bcp47) || a.id - b.id;
  if (!hierarchical) return [...terms].sort(sort).map(term => ({ term, depth: 0 }));
  const ids = new Set(terms.map(term => term.id));
  const children = new Map<number | null, TaxonomyTerm[]>();
  for (const term of terms) {
    const parent = term.parent_id !== null && ids.has(term.parent_id) ? term.parent_id : null;
    children.set(parent, [...(children.get(parent) ?? []), term]);
  }
  for (const group of children.values()) group.sort(sort);
  const result: Array<{ term: TaxonomyTerm; depth: number }> = [];
  const seen = new Set<number>();
  const visit = (parent: number | null, depth: number) => {
    for (const term of children.get(parent) ?? []) {
      if (seen.has(term.id)) continue;
      seen.add(term.id);
      result.push({ term, depth });
      visit(term.id, depth + 1);
    }
  };
  visit(null, 0);
  for (const term of [...terms].sort(sort)) {
    if (!seen.has(term.id)) {
      seen.add(term.id);
      result.push({ term, depth: 0 });
      visit(term.id, 1);
    }
  }
  return result;
}

/** Route chooses the fixed taxonomy kind. Lists never mount an editor form. */
export function TaxonomyPage({
  kind,
  cptTypeKey,
  routeMode = 'new',
  selectedTermId = null,
  user,
  siteInstanceId,
  csrfToken,
  localeState = EMPTY_ADMIN_LOCALE_STATE,
  onApiError,
  onDirtyChange,
  onNavigateHash,
}: TaxonomyPageProps) {
  const confirmActionMessage = useAdminConfirm();
  useI18n();
  const termFormContainerRef = useRef<HTMLDivElement | null>(null);
  const [terms, setTerms] = useState<TaxonomyTerm[]>([]);
  const [definition, setDefinition] = useState<TaxonomyDefinition | null>(null);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState('');
  const [error, setError] = useState('');
  const [search, setSearch] = useState('');
  const [filterLocale, setFilterLocale] = useState('all');
  const [page, setPage] = useState(0);
  const [selectedIds, setSelectedIds] = useState<Set<number>>(new Set());
  const admin = user?.role === 'admin';
  const canCreateTerms = admin || Boolean(definition?.settings?.editor_can_create_terms);
  const listHash = cptTypeKey
    ? `#/cpt/${encodeURIComponent(cptTypeKey)}/taxonomy/${encodeURIComponent(kind)}`
    : kind === 'category'
      ? '#/posts/categories'
      : kind === 'tag'
        ? '#/posts/tags'
        : `#/taxonomy/${encodeURIComponent(kind)}/terms`;
  const editHash = (id: number) => `${listHash}/${id}/edit`;

  const refresh = useCallback(
    async (signal?: AbortSignal) => {
      if (!user) return;
      setLoading(true);
      try {
        const localeParam =
          localeState.hasMultipleLocales && filterLocale !== 'all' ? filterLocale : undefined;
        const [received, descriptor] = await Promise.all([
          listAllTaxonomyTerms(kind, signal, localeParam),
          getTaxonomyDefinition(kind, signal),
        ]);
        if (signal?.aborted) return;
        setTerms(received);
        setSelectedIds(previous => new Set([...previous].filter(id => received.some(term => term.id === id))));
        setDefinition(descriptor);
        setError('');
      } catch (cause) {
        if (signal?.aborted) return;
        setTerms([]);
        setDefinition(null);
        setError(cause instanceof Error ? cause.message : __('Could not load taxonomy.'));
        onApiError(cause, __('Could not load taxonomy.'));
      } finally {
        if (!signal?.aborted) setLoading(false);
      }
    },
    [kind, user?.id, user?.role, localeState.hasMultipleLocales, filterLocale],
  );

  useEffect(() => {
    setSearch('');
    setPage(0);
    setNotice('');
    setError('');
    setTerms([]);
    setSelectedIds(new Set());
    const controller = new AbortController();
    void refresh(controller.signal);
    return () => controller.abort();
  }, [refresh]);

  useEffect(() => {
    if (routeMode === 'edit' && selectedTermId !== null && typeof window !== 'undefined' && window.innerWidth < 1024) {
      termFormContainerRef.current?.scrollIntoView({ behavior: 'smooth', block: 'start' });
    }
  }, [routeMode, selectedTermId]);

  const ordered = useMemo(
    () => orderedTerms(Boolean(definition?.hierarchical), terms),
    [definition?.hierarchical, terms],
  );
  const bcp47 = getEffectiveBcp47();
  const query = search.trim().toLocaleLowerCase(bcp47);
  const filtered = ordered.filter(
    ({ term }) =>
      !query ||
      term.name.toLocaleLowerCase(bcp47).includes(query) ||
      term.slug.includes(query) ||
      String(term.id) === query,
  );
  const pages = Math.max(1, Math.ceil(filtered.length / PAGE_SIZE));
  const currentPage = Math.min(page, pages - 1);
  const visible = filtered.slice(currentPage * PAGE_SIZE, (currentPage + 1) * PAGE_SIZE);
  const byId = useMemo(() => new Map(terms.map(term => [term.id, term])), [terms]);

  const remove = async (term: TaxonomyTerm) => {
    if (!admin || !csrfToken || busy) return;
    if (
      !(await confirmActionMessage(
        __(
          'Permanently delete term "{{value1}}" (#{{value2}}) in taxonomy {{value3}}? Content associations or child terms will block deletion.',
          { value1: term.name, value2: term.id, value3: kind },
        ),
      ))
    ) {
      return;
    }
    setBusy(true);
    setError('');
    setNotice('');
    try {
      await deleteTaxonomyTerm(term.id, term.version, csrfToken);
      setNotice(__('Deleted #{{value1}}.', { value1: term.id }));
      if (selectedTermId === term.id) {
        onNavigateHash(listHash);
      }
      await refresh();
    } catch (cause) {
      setError(
        cause instanceof ApiClientError && cause.status === 412
          ? __('The item changed (412). Reload the list before deleting.')
          : cause instanceof Error
            ? cause.message
            : __('Could not delete the term.'),
      );
      onApiError(cause, __('Could not delete the term.'));
    } finally {
      setBusy(false);
    }
  };

  const removeSelected = async () => {
    if (!admin || !csrfToken || busy || selectedIds.size === 0) return;
    if (
      !(await confirmActionMessage(
        __(
          'Permanently delete {{count}} selected terms? Content associations or child terms will block deletion. Processing stops at the first blocked term.',
          { count: selectedIds.size },
        ),
      ))
    ) {
      return;
    }
    setBusy(true);
    setError('');
    setNotice('');
    let deleted = 0;
    try {
      for (const { term } of [...ordered].reverse()) {
        if (!selectedIds.has(term.id)) continue;
        await deleteTaxonomyTerm(term.id, term.version, csrfToken);
        deleted++;
        setSelectedIds(previous => {
          const next = new Set(previous);
          next.delete(term.id);
          return next;
        });
        if (selectedTermId === term.id) onNavigateHash(listHash);
      }
      setNotice(__('Deleted {{count}} terms.', { count: deleted }));
      await refresh();
    } catch (cause) {
      await refresh();
      setError(
        __('Deleted {{count}} terms before stopping. Remaining terms are still selected.', {
          count: deleted,
        }) +
          ' ' +
          (cause instanceof ApiClientError && cause.status === 412
            ? __('The item changed (412). Reload the list before deleting.')
            : cause instanceof Error
              ? cause.message
              : __('Could not delete the term.')),
      );
      onApiError(cause, __('Could not delete the term.'));
    } finally {
      setBusy(false);
    }
  };

  return (
    <section className="w-full min-w-0 space-y-4" data-testid="taxonomy-page" data-taxonomy-kind={kind}>
      <header className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-base font-semibold text-zinc-950">
            {definition?.label ??
              (kind === 'category' ? _x('Category', 'feature.content') : kind === 'tag' ? __('Tags') : kind)}{' '}
            ({terms.length})
          </h2>
          {definition && (
            <p className="mt-0.5 text-xs text-zinc-500">
              {definition.hierarchical
                ? __(
                    'Hierarchical taxonomies support up to 8 levels; the parent can change without changing the ID.',
                  )
                : __('Flat taxonomies have no parent; changing the name or slug preserves the ID.')}
            </p>
          )}
          {!admin && user && (
            <p className="mt-0.5 text-xs text-zinc-500">
              {__('Editors can edit authorized extension fields; only admins can edit core properties.')}
            </p>
          )}
          {definition &&
            (definition.provider_status !== 'active' || definition.declaration_state !== 'declared') && (
              <p className="mt-0.5 text-xs text-amber-700">
                {__('Taxonomy is inactive; saved terms remain visible.')}
              </p>
            )}
        </div>
        <div className="flex flex-wrap gap-2">
          {admin && (
            <AdminButton
              variant="secondary"
              size="sm"
              disabled={busy}
              onClick={() => onNavigateHash('#/content-structure/taxonomies')}
            >
              {__('Taxonomy definitions')}
            </AdminButton>
          )}
          <AdminButton
            variant="secondary"
            size="sm"
            loading={loading}
            disabled={loading || busy}
            onClick={() => void refresh()}
          >
            {__('Refresh')}
          </AdminButton>
          {canCreateTerms && routeMode === 'edit' && (
            <AdminButton
              variant="primary"
              size="sm"
              disabled={
                busy ||
                loading ||
                !definition ||
                definition.provider_status !== 'active' ||
                definition.declaration_state !== 'declared'
              }
              onClick={() => onNavigateHash(listHash)}
            >
              {__('+ Add new')}
            </AdminButton>
          )}
        </div>
      </header>

      {error && <AdminAlert tone="error">{error}</AdminAlert>}
      {notice && <AdminAlert tone="success">{notice}</AdminAlert>}

      <div
        className="grid grid-cols-1 items-start gap-6 lg:grid-cols-[minmax(0,2fr)_minmax(0,3fr)]"
        data-testid="taxonomy-split-layout"
      >
        <div className="min-w-0 space-y-3" data-testid="taxonomy-list-column">
          <div className="flex flex-wrap items-end gap-3">
            <label
              htmlFor="taxonomy-search"
              className="flex min-w-0 flex-1 flex-col gap-1 text-xs font-medium text-zinc-600"
            >
              <span>{__('Search by name, slug or ID')}</span>
              <input
                id="taxonomy-search"
                type="search"
                value={search}
                onChange={event => {
                  setSearch(event.target.value);
                  setPage(0);
                }}
                placeholder={__('Enter name, slug or ID...')}
                className={ADMIN_CONTROL_CLASS}
              />
            </label>
            {localeState.hasMultipleLocales && (
              <label className="flex flex-col gap-1 text-xs font-medium text-zinc-600">
                <span>{__('Language')}</span>
                <select
                  aria-label={__('Filter taxonomy language')}
                  data-testid="taxonomy-locale-filter"
                  value={filterLocale}
                  onChange={event => {
                    setFilterLocale(event.target.value);
                    setPage(0);
                  }}
                  className={ADMIN_CONTROL_CLASS}
                >
                  <option value="all">{__('All languages')}</option>
                  {localeState.allLocales.map(loc => (
                    <option key={loc.code} value={loc.code}>
                      {metadataLabel(loc, 'label', loc.label)} ({loc.code})
                    </option>
                  ))}
                </select>
              </label>
            )}
          </div>
          {admin && (terms.length > 0 || selectedIds.size > 0) && (
            <div className="flex items-center justify-between gap-3 text-xs text-zinc-700">
              <label className="flex items-center gap-2">
                <input
                  type="checkbox"
                  disabled={loading || busy || !visible.length}
                  className={ADMIN_CHECKBOX_CLASS}
                  checked={visible.length > 0 && visible.every(({ term }) => selectedIds.has(term.id))}
                  onChange={event =>
                    setSelectedIds(previous => {
                      const next = new Set(previous);
                      for (const { term } of visible) {
                        if (event.target.checked) next.add(term.id);
                        else next.delete(term.id);
                      }
                      return next;
                    })
                  }
                />
                {__('Select this page')}
              </label>
              <AdminButton
                variant="danger"
                size="sm"
                disabled={loading || busy || !csrfToken || !selectedIds.size}
                onClick={() => void removeSelected()}
              >
                {__('Delete selected ({{count}})', { count: selectedIds.size })}
              </AdminButton>
            </div>
          )}
          {loading && (
            <p role="status" className="text-xs text-zinc-500">
              {__('Loading list...')}
            </p>
          )}
          <div className="divide-y divide-zinc-200 border-t border-zinc-200" aria-busy={loading}>
            {!loading && visible.length === 0 && (
              <p className="py-4 text-sm text-zinc-500">
                {search ? _x('No matching items.', 'feature.taxonomy') : __('No items yet.')}
              </p>
            )}
            {visible.map(({ term, depth }) => (
              <TaxonomyTermCard
                key={term.id}
                term={term}
                depth={depth}
                definition={definition}
                byId={byId}
                localeState={localeState}
                admin={admin}
                busy={busy}
                loading={loading}
                csrfToken={csrfToken}
                selected={routeMode === 'edit' && selectedTermId === term.id}
                checked={selectedIds.has(term.id)}
                editHash={editHash(term.id)}
                onToggleChecked={isChecked =>
                  setSelectedIds(previous => {
                    const next = new Set(previous);
                    if (isChecked) next.add(term.id);
                    else next.delete(term.id);
                    return next;
                  })
                }
                onEdit={onNavigateHash}
                onDelete={target => void remove(target)}
              />
            ))}
          </div>
          {filtered.length > 0 && (
            <nav
              aria-label={__('Taxonomy pagination')}
              className="flex flex-wrap items-center justify-between gap-3 text-xs text-zinc-600"
            >
              <span>
                {__('Showing')} {filtered.length ? currentPage * PAGE_SIZE + 1 : 0}–
                {Math.min(filtered.length, (currentPage + 1) * PAGE_SIZE)} / {filtered.length}
              </span>
              <div className="flex items-center gap-2">
                <AdminButton
                  variant="secondary"
                  size="sm"
                  disabled={loading || currentPage === 0}
                  onClick={() => setPage(currentPage - 1)}
                >
                  {__('Previous')}
                </AdminButton>
                <span className="tabular-nums">
                  {__('Page {{page}}', { page: formatNumber(currentPage + 1) })}/{formatNumber(pages)}
                </span>
                <AdminButton
                  variant="secondary"
                  size="sm"
                  disabled={loading || currentPage + 1 >= pages}
                  onClick={() => setPage(currentPage + 1)}
                >
                  {__('Next')}
                </AdminButton>
              </div>
            </nav>
          )}
        </div>

        <div
          id="taxonomy-term-form"
          ref={termFormContainerRef}
          tabIndex={-1}
          className="min-w-0 lg:sticky lg:top-6 lg:self-start"
          data-testid="taxonomy-form-column"
        >
          {routeMode === 'edit' && selectedTermId !== null ? (
            <TermEditPage
              key={`edit-${kind}-${selectedTermId}-${user?.id ?? 'guest'}-${user?.role ?? 'none'}`}
              embedded
              kind={kind}
              mode="edit"
              cptTypeKey={cptTypeKey}
              termId={selectedTermId}
              user={user}
              siteInstanceId={siteInstanceId}
              csrfToken={csrfToken}
              localeState={localeState}
              onApiError={onApiError}
              onDirtyChange={onDirtyChange ?? (() => {})}
              onNavigateHash={onNavigateHash}
              onSaved={() => void refresh()}
              onCancelEdit={() => onNavigateHash(listHash)}
            />
          ) : canCreateTerms ? (
            <TermEditPage
              key={`new-${kind}-${user?.id ?? 'guest'}-${user?.role ?? 'none'}`}
              embedded
              kind={kind}
              mode="new"
              cptTypeKey={cptTypeKey}
              termId={null}
              user={user}
              siteInstanceId={siteInstanceId}
              csrfToken={csrfToken}
              localeState={localeState}
              onApiError={onApiError}
              onDirtyChange={onDirtyChange ?? (() => {})}
              onNavigateHash={onNavigateHash}
              onSaved={() => void refresh()}
              onCancelEdit={() => {
                onDirtyChange?.(false);
                setNotice('');
              }}
            />
          ) : (
            <AdminAlert tone="info">
              {__('Select a term from the list on the left to edit its extension fields.')}
            </AdminAlert>
          )}
        </div>
      </div>
    </section>
  );
}
