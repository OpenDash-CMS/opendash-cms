import { useEffect, useState } from 'react';
import {
  ADMIN_TOOLBAR_INPUT_CLASS,
  ADMIN_TOOLBAR_SELECT_CLASS,
  AdminAlert,
  AdminBadge,
  AdminButton,
  AdminEmptyState,
  AdminTabs,
  type AdminTabItem,
} from '../../components/AdminPrimitives.tsx';

export function resolveCloudTaxonomyLabel(
  key: string,
  entries: ReadonlyArray<{ key: string; label: string }>,
  fallback = '',
): string {
  const match = entries.find(entry => entry.key === key);
  const label = match?.label?.trim();
  if (label) return label;
  return key.trim() || fallback;
}

export function cloudPatternDisableReason(
  opts: {
    isCompatible: boolean;
    requiresNewerCms?: boolean;
    hasListBlock: boolean;
    mode: 'studio' | 'admin';
    allowPageSections: boolean;
    canSavePattern: boolean;
    hasCsrfToken: boolean;
    busy: boolean;
  },
  translate: (text: string) => string = text => text,
): string {
  if (opts.busy) return '';
  if (!opts.hasCsrfToken) return translate('Sign in again to use cloud templates.');
  if (!opts.isCompatible) {
    return opts.requiresNewerCms
      ? translate('Requires a newer version of OpenDash CMS.')
      : translate('Missing required blocks in this theme or site.');
  }
  if (opts.mode === 'studio' && !opts.allowPageSections && opts.hasListBlock) {
    return translate('Contains core/list, which cannot be inserted here.');
  }
  if (opts.mode === 'admin' && opts.hasListBlock) {
    return translate('Uses core/list, which cannot be saved as a reusable pattern.');
  }
  if (opts.mode === 'admin' && !opts.canSavePattern) {
    return translate('You do not have permission to save patterns.');
  }
  return '';
}
import { useI18n } from '../../i18n/index.tsx';
import {
  listCloudCatalog,
  type CloudCatalogItem,
  type CloudCatalogResponse,
} from '../../api/cloudLibrary.ts';
import { CloudTemplatePreviewModal, isSafePreviewUrl } from './CloudTemplatePreviewModal.tsx';

interface Props {
  mode: 'studio' | 'admin';
  csrfToken: string | null;
  canSavePattern?: boolean;
  busySlug?: string | null;
  refreshSignal?: number;
  allowPageSections?: boolean;
  onApiError: (cause: unknown, fallback: string) => void;
  onInsertCopy?: (item: CloudCatalogItem) => void;
  onSavePattern?: (item: CloudCatalogItem) => void;
  onCreateDraftPage?: (item: CloudCatalogItem) => void;
  onNavigateHash?: (hash: string) => void;
}

export function CloudLibraryBrowser({
  mode,
  csrfToken,
  canSavePattern = false,
  busySlug = null,
  refreshSignal = 0,
  allowPageSections = true,
  onApiError,
  onInsertCopy,
  onSavePattern,
  onCreateDraftPage,
  onNavigateHash,
}: Props) {
  const { __ } = useI18n();
  const [kindFilter, setKindFilter] = useState<'all' | 'section' | 'page'>('all');
  const [category, setCategory] = useState('all');
  const [collection, setCollection] = useState('all');
  const [search, setSearch] = useState('');
  const [debouncedQuery, setDebouncedQuery] = useState('');
  const [manualRefresh, setManualRefresh] = useState(0);
  const [catalog, setCatalog] = useState<CloudCatalogResponse | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState('');
  const [previewSlug, setPreviewSlug] = useState<string | null>(null);
  const [failedSlugs, setFailedSlugs] = useState<Record<string, boolean>>({});

  useEffect(() => {
    const timer = window.setTimeout(() => setDebouncedQuery(search), 250);
    return () => window.clearTimeout(timer);
  }, [search]);

  useEffect(() => {
    const controller = new AbortController();
    setLoading(true);
    setError('');
    listCloudCatalog({
      kind: kindFilter,
      category,
      collection,
      q: debouncedQuery,
      refresh: manualRefresh > 0,
      signal: controller.signal,
    })
      .then(data => {
        if (!controller.signal.aborted) {
          setCatalog(data);
          setFailedSlugs({});
        }
      })
      .catch(cause => {
        if (controller.signal.aborted) return;
        setError(__("Could not connect to Cloud Template Library."));
        setCatalog(null);
        onApiError(cause, __("Could not load Cloud Template Library."));
      })
      .finally(() => {
        if (!controller.signal.aborted) setLoading(false);
      });
    return () => controller.abort();
  }, [kindFilter, category, collection, debouncedQuery, manualRefresh, refreshSignal]);

  const items = catalog?.items ?? [];
  const categories = catalog?.categories ?? [];
  const collections = catalog?.collections ?? [];
  const previewItem = previewSlug ? items.find(i => i.slug === previewSlug) ?? null : null;
  const hasActiveFilters = kindFilter !== 'all' || category !== 'all' || collection !== 'all' || Boolean(search.trim()) || Boolean(debouncedQuery.trim());
  const resetFilters = () => {
    setKindFilter('all');
    setCategory('all');
    setCollection('all');
    setSearch('');
    setDebouncedQuery('');
  };

  const kindTabs: AdminTabItem<'all' | 'section' | 'page'>[] = [
    { id: 'all', label: __("All templates") },
    { id: 'section', label: __("Sections") },
    { id: 'page', label: __("Full pages") },
  ];

  return (
    <div className="space-y-4" data-testid="cloud-library-browser">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <AdminTabs
          tabs={kindTabs}
          activeId={kindFilter}
          onChange={setKindFilter}
          ariaLabel={__("Filter by template kind")}
          idPrefix="cloud-kind"
          wrap
        />
        <div className="flex flex-wrap items-center gap-2">
          <input
            type="search"
            aria-label={__("Search cloud templates")}
            className={ADMIN_TOOLBAR_INPUT_CLASS}
            placeholder={__("Search sections and pages…")}
            value={search}
            onChange={event => setSearch(event.target.value)}
            data-testid="cloud-search-input"
          />
          <select
            aria-label={__("Filter by category")}
            className={ADMIN_TOOLBAR_SELECT_CLASS}
            value={category}
            onChange={event => setCategory(event.target.value)}
            data-testid="cloud-category-select"
          >
            <option value="all">{__("All categories")}</option>
            {categories.map(cat => {
              const optLabel = cat.label;
              return <option key={cat.key} value={cat.key}>{optLabel}</option>;
            })}
          </select>
          <select
            aria-label={__("Filter by collection")}
            className={ADMIN_TOOLBAR_SELECT_CLASS}
            value={collection}
            onChange={event => setCollection(event.target.value)}
            data-testid="cloud-collection-select"
          >
            <option value="all">{__("All collections")}</option>
            {collections.map(col => {
              const optLabel = col.label;
              return <option key={col.key} value={col.key}>{optLabel}</option>;
            })}
          </select>
          <AdminButton
            variant="secondary"
            size="sm"
            disabled={loading || Boolean(busySlug)}
            onClick={() => setManualRefresh(v => v + 1)}
            data-testid="cloud-refresh-btn"
          >
            {__("Refresh")}
          </AdminButton>
        </div>
      </div>

      {catalog?.stale && (
        <AdminAlert tone="warning">
          {__("Showing cached cloud templates because the remote catalog is temporarily unreachable.")}
        </AdminAlert>
      )}
      {error && <AdminAlert tone="error">{error}</AdminAlert>}

      {loading ? (
        <p role="status" className="text-sm text-zinc-600">{__("Loading cloud templates…")}</p>
      ) : items.length === 0 ? (
        <AdminEmptyState
          data-testid="cloud-library-empty-state"
          action={hasActiveFilters ? (
            <AdminButton variant="secondary" size="sm" data-testid="cloud-reset-filters" onClick={resetFilters}>
              {__("Reset filters")}
            </AdminButton>
          ) : undefined}
        >
          {__("No cloud templates match the active filters.")}
        </AdminEmptyState>
      ) : (
        <div className="grid grid-cols-1 gap-4 md:grid-cols-2 xl:grid-cols-3" data-testid="cloud-library-grid">
          {items.map(item => {
            const slug = item.slug;
            const kind = item.kind;
            const catKey = item.category;
            const cardTitle = item.title;
            const cardDesc = item.description ?? '';
            const previewUrl = item.preview_url;
            const savedId = item.saved_pattern_id ?? null;
            const compat = item.compatibility;
            const isCompat = compat.compatible;
            const needsUpdate = compat.requires_newer_cms;
            const requiredBlocks = item.required_blocks;
            const hasList = requiredBlocks.includes('core/list');
            const isBusy = busySlug === slug;
            const disableStudio = !csrfToken || !isCompat || (!allowPageSections && hasList) || Boolean(busySlug);
            const disableSave = !csrfToken || !canSavePattern || !isCompat || hasList || Boolean(busySlug);
            const disablePage = !csrfToken || !isCompat || Boolean(busySlug);
            const catLabel = resolveCloudTaxonomyLabel(catKey, categories, __("Uncategorized"));
            const studioTitle = cloudPatternDisableReason({ isCompatible: isCompat, requiresNewerCms: needsUpdate, hasListBlock: hasList, mode: 'studio', allowPageSections, canSavePattern, hasCsrfToken: Boolean(csrfToken), busy: Boolean(busySlug) }, __);
            const saveTitle = cloudPatternDisableReason({ isCompatible: isCompat, requiresNewerCms: needsUpdate, hasListBlock: hasList, mode: 'admin', allowPageSections, canSavePattern, hasCsrfToken: Boolean(csrfToken), busy: Boolean(busySlug) }, __);

            return (
              <article
                key={slug}
                data-testid={`cloud-card-${slug}`}
                className="flex min-w-0 flex-col overflow-hidden rounded-xl border border-zinc-200 bg-white"
              >
                {isSafePreviewUrl(previewUrl) && !failedSlugs[slug] ? (
                  <img
                    src={previewUrl}
                    alt={__("Preview: {{title}}", { title: cardTitle })}
                    loading="lazy"
                    onError={() => setFailedSlugs(prev => ({ ...prev, [slug]: true }))}
                    className="aspect-[16/10] w-full border-b border-zinc-200 bg-zinc-50 object-cover object-top"
                  />
                ) : (
                  <div className="flex aspect-[16/10] w-full items-center justify-center border-b border-zinc-200 bg-zinc-50 px-4 text-center text-xs text-zinc-500">
                    {__("Portable Core template preview")}
                  </div>
                )}

                <div className="flex flex-1 flex-col gap-2.5 p-4">
                  <div className="flex flex-wrap items-center gap-1.5">
                    <AdminBadge tone="neutral">
                      {kind === 'page' ? __("Full page") : __("Section")}
                    </AdminBadge>
                    <AdminBadge tone="neutral">{catLabel}</AdminBadge>
                    {savedId !== null && <AdminBadge tone="success">{__("Saved")}</AdminBadge>}
                    {!isCompat && (
                      <AdminBadge tone="warning">
                        {needsUpdate ? __("Requires update") : __("Unavailable blocks")}
                      </AdminBadge>
                    )}
                  </div>

                  <h3 className="m-0 text-base font-semibold text-zinc-950">{cardTitle}</h3>
                  {cardDesc && <p className="text-sm text-zinc-600">{cardDesc}</p>}

                  <div className="mt-auto flex flex-wrap items-center gap-2 pt-2">
                    <AdminButton
                      variant="secondary"
                      size="sm"
                      disabled={Boolean(busySlug)}
                      onClick={() => setPreviewSlug(slug)}
                      data-testid={`cloud-preview-${slug}`}
                    >
                      {__("Preview")}
                    </AdminButton>

                    {mode === 'studio' ? (
                      <AdminButton
                        variant="primary"
                        size="sm"
                        disabled={disableStudio}
                        loading={isBusy}
                        title={studioTitle || undefined}
                        onClick={() => onInsertCopy?.(item)}
                        data-testid={`cloud-insert-${slug}`}
                      >
                        {isBusy ? __("Inserting…") : __("Insert a copy")}
                      </AdminButton>
                    ) : (
                      <>
                        <AdminButton
                          variant="primary"
                          size="sm"
                          disabled={disableSave}
                          loading={isBusy}
                          title={saveTitle || undefined}
                          onClick={() => onSavePattern?.(item)}
                          data-testid={`cloud-save-pattern-${slug}`}
                        >
                          {__("Save to My Patterns")}
                        </AdminButton>
                        <AdminButton
                          variant="secondary"
                          size="sm"
                          disabled={disablePage}
                          loading={isBusy}
                          onClick={() => onCreateDraftPage?.(item)}
                          data-testid={`cloud-create-page-${slug}`}
                        >
                          {__("Create draft page")}
                        </AdminButton>
                      </>
                    )}
                  </div>
                </div>
              </article>
            );
          })}
        </div>
      )}

      {previewItem && (
        <CloudTemplatePreviewModal
          item={previewItem}
          mode={mode}
          csrfToken={csrfToken}
          canSavePattern={canSavePattern}
          allowPageSections={allowPageSections}
          categoryLabel={resolveCloudTaxonomyLabel(previewItem.category, categories, __("Uncategorized"))}
          collectionLabel={previewItem.collection ? resolveCloudTaxonomyLabel(previewItem.collection, collections) : ''}
          busy={busySlug === previewItem.slug}
          onClose={() => setPreviewSlug(null)}
          onInsertCopy={onInsertCopy}
          onSavePattern={onSavePattern}
          onCreateDraftPage={onCreateDraftPage}
          onNavigateHash={onNavigateHash}
        />
      )}
    </div>
  );
}
