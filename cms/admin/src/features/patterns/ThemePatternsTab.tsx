import { useEffect, useRef, useState } from 'react';
import * as builder from '../../api/builder.ts';
import * as patterns from '../../api/patterns.ts';
import { isThemeAssetPath } from '../../api/themeAssetUrl.ts';
import {
  ADMIN_TOOLBAR_INPUT_CLASS, ADMIN_TOOLBAR_SELECT_CLASS, AdminAlert, AdminBadge,
  AdminButton, AdminEmptyState, AdminSubPanel,
} from '../../components/AdminPrimitives.tsx';
import { ModalDialog, ModalDialogHeader } from '../../components/ModalDialog.tsx';
import { __ } from '../../i18n/index.tsx';
import { metadataLabel } from '../../i18n/metadata.ts';
import { StudioBlockWireframe } from '../../studio/StudioBlockWireframe.tsx';
import type { BlockCatalogItemDto } from '../../types.ts';
import {
  hasNestedPatternOrList, nextAvailablePatternSlug, slugFromThemePatternKey, summarizePatternBlocks,
} from './patternDocumentHelpers.ts';

interface ThemePatternsTabProps {
  themeRevision: number;
  canWrite: boolean;
  csrfToken: string | null;
  onSavedPattern: (created: patterns.PatternRecord) => void;
  onApiError: (cause: unknown, fallback: string) => void;
  onErrorNotice: (message: string) => void;
}

export function ThemePatternsTab({
  themeRevision, canWrite, csrfToken, onSavedPattern, onApiError, onErrorNotice,
}: ThemePatternsTabProps) {
  const [categories, setCategories] = useState<string[]>(['all']);
  const [items, setItems] = useState<patterns.ThemePatternItem[]>([]);
  const [category, setCategory] = useState('all');
  const [query, setQuery] = useState('');
  const [debouncedQuery, setDebouncedQuery] = useState('');
  const [loading, setLoading] = useState(true);
  const [savingKey, setSavingKey] = useState<string | null>(null);
  const [failedImages, setFailedImages] = useState<Set<string>>(() => new Set());
  const [previewItem, setPreviewItem] = useState<patterns.ThemePatternItem | null>(null);
  const [previewDoc, setPreviewDoc] = useState<patterns.ThemePatternDocument | null>(null);
  const [previewLoading, setPreviewLoading] = useState(false);
  const [previewError, setPreviewError] = useState('');
  const [catalog, setCatalog] = useState<BlockCatalogItemDto[]>([]);
  const reqSeq = useRef(0);

  useEffect(() => {
    const timer = window.setTimeout(() => setDebouncedQuery(query), 250);
    return () => window.clearTimeout(timer);
  }, [query]);

  useEffect(() => {
    const seq = ++reqSeq.current;
    const controller = new AbortController();
    setLoading(true);
    void patterns.listThemePatterns(category, debouncedQuery, controller.signal)
      .then(res => {
        if (controller.signal.aborted || seq !== reqSeq.current) return;
        setCategories(res.categories);
        setItems(res.items);
      })
      .catch(cause => {
        if (controller.signal.aborted || seq !== reqSeq.current) return;
        onApiError(cause, __("Could not load the theme pattern library."));
      })
      .finally(() => { if (seq === reqSeq.current) setLoading(false); });
    return () => controller.abort();
  }, [category, debouncedQuery, themeRevision]);

  useEffect(() => {
    if (!previewItem) { setPreviewDoc(null); setPreviewError(''); return; }
    const controller = new AbortController();
    setPreviewLoading(true);
    setPreviewError('');
    void Promise.all([
      patterns.getThemePattern(previewItem.key, controller.signal),
      catalog.length > 0 ? Promise.resolve(catalog) : builder.getBlockSchemas().catch(() => [] as BlockCatalogItemDto[]),
    ])
      .then(([doc, schemas]) => {
        if (controller.signal.aborted) return;
        setPreviewDoc(doc);
        if (schemas.length > 0 && catalog.length === 0) setCatalog(schemas);
      })
      .catch(cause => {
        if (controller.signal.aborted) return;
        setPreviewError(cause instanceof Error ? cause.message : __("Could not load the theme pattern content."));
      })
      .finally(() => { if (!controller.signal.aborted) setPreviewLoading(false); });
    return () => controller.abort();
  }, [previewItem?.key]);

  const handleSaveCopy = async (item: patterns.ThemePatternItem) => {
    if (!canWrite || !csrfToken || savingKey) return;
    setSavingKey(item.key);
    try {
      const [themeDoc, existingList] = await Promise.all([
        patterns.getThemePattern(item.key),
        patterns.listPatterns(),
      ]);
      if (hasNestedPatternOrList(themeDoc.document)) {
        onErrorNotice(__("This theme pattern contains page-only blocks and cannot be saved as a Pattern."));
        return;
      }
      const existingSlugs = new Set(existingList.items.map(entry => entry.slug));
      const slug = nextAvailablePatternSlug(slugFromThemePatternKey(item.key), existingSlugs);
      const created = await patterns.createPattern({
        title: themeDoc.title,
        slug,
        document: themeDoc.document,
      }, csrfToken);
      setPreviewItem(null);
      onSavedPattern(created);
    } catch (cause) {
      const msg = cause instanceof Error ? cause.message : __("Could not save theme pattern copy.");
      onErrorNotice(msg);
      onApiError(cause, msg);
    } finally { setSavingKey(null); }
  };

  const hasFilter = category !== 'all' || Boolean(query.trim());
  const previewBlocks = previewDoc ? summarizePatternBlocks(previewDoc.document, catalog) : [];
  const previewTitle = previewItem ? metadataLabel(previewItem, 'title', previewItem.title) : '';
  const previewDesc = previewItem?.description ? metadataLabel(previewItem, 'description', previewItem.description) : '';

  return (
    <div className="space-y-4" data-testid="theme-patterns-tab">
      <div className="flex flex-wrap items-center gap-2">
        <input
          type="search"
          aria-label={__("Search theme patterns")}
          data-testid="theme-patterns-search"
          className={ADMIN_TOOLBAR_INPUT_CLASS}
          placeholder={__("Search theme patterns…")}
          value={query}
          onChange={event => setQuery(event.target.value)}
        />
        <select
          aria-label={__("Filter theme pattern category")}
          data-testid="theme-patterns-category"
          className={ADMIN_TOOLBAR_SELECT_CLASS}
          value={category}
          onChange={event => setCategory(event.target.value)}
        >
          {categories.map(cat => (
            <option key={cat} value={cat}>{cat === 'all' ? __("All categories") : cat}</option>
          ))}
        </select>
      </div>

      {loading && <p role="status" className="text-xs text-zinc-500">{__("Loading theme patterns…")}</p>}

      {!loading && items.length > 0 && (
        <div className="grid grid-cols-1 gap-4 md:grid-cols-2 lg:grid-cols-3" data-testid="theme-patterns-grid">
          {items.map(item => {
            const showImg = isThemeAssetPath(item.preview_url) && !failedImages.has(item.key);
            const itemTitle = metadataLabel(item, 'title', item.title);
            const itemDesc = item.description ? metadataLabel(item, 'description', item.description) : '';
            return (
              <article
                key={item.id}
                className="flex min-w-0 flex-col overflow-hidden rounded-xl border border-zinc-200 bg-white"
                data-testid={`theme-pattern-card-${item.key}`}
              >
                {showImg ? (
                  <img
                    src={item.preview_url ?? undefined}
                    alt={itemTitle}
                    loading="lazy"
                    className="h-40 w-full border-b border-zinc-100 object-cover object-top"
                    onError={() => setFailedImages(prev => new Set(prev).add(item.key))}
                  />
                ) : (
                  <div className="border-b border-zinc-100 bg-zinc-50/70 p-4">
                    <StudioBlockWireframe kind={item.key} />
                  </div>
                )}
                <div className="flex flex-1 flex-col justify-between gap-3 p-4">
                  <div className="space-y-1.5">
                    <div className="flex items-start justify-between gap-2">
                      <h3 className="text-sm font-semibold text-zinc-950">{itemTitle}</h3>
                      <AdminBadge>{item.category}</AdminBadge>
                    </div>
                    {itemDesc && <p className="text-xs text-zinc-600">{itemDesc}</p>}
                  </div>
                  <div className="flex flex-wrap items-center gap-2">
                    <AdminButton
                      variant="secondary"
                      size="sm"
                      data-testid={`theme-pattern-preview-${item.key}`}
                      onClick={() => setPreviewItem(item)}
                    >
                      {__("Preview")}
                    </AdminButton>
                    {canWrite && (
                      <AdminButton
                        variant="primary"
                        size="sm"
                        loading={savingKey === item.key}
                        disabled={Boolean(savingKey)}
                        data-testid={`theme-pattern-save-${item.key}`}
                        onClick={() => void handleSaveCopy(item)}
                      >
                        {savingKey === item.key ? __("Saving…") : __("Save copy to My Patterns")}
                      </AdminButton>
                    )}
                  </div>
                </div>
              </article>
            );
          })}
        </div>
      )}

      {!loading && items.length === 0 && (
        <AdminEmptyState
          action={hasFilter ? (
            <AdminButton variant="secondary" size="sm" onClick={() => { setCategory('all'); setQuery(''); }}>
              {__("Reset filters")}
            </AdminButton>
          ) : undefined}
        >
          {hasFilter ? __("No theme patterns match your filter.") : __("The active theme does not declare any patterns.")}
        </AdminEmptyState>
      )}

      {previewItem && (
        <ModalDialog
          testId="theme-pattern-preview-modal"
          title={previewTitle}
          busy={Boolean(savingKey)}
          onClose={() => setPreviewItem(null)}
        >
          <ModalDialogHeader
            title={previewTitle}
            busy={Boolean(savingKey)}
            onClose={() => setPreviewItem(null)}
            actions={canWrite ? (
              <AdminButton
                variant="primary"
                size="sm"
                loading={savingKey === previewItem.key}
                onClick={() => void handleSaveCopy(previewItem)}
              >
                {__("Save copy to My Patterns")}
              </AdminButton>
            ) : undefined}
          />
          <div className="space-y-4">
            {isThemeAssetPath(previewItem.preview_url) && !failedImages.has(previewItem.key) ? (
              <img
                src={previewItem.preview_url}
                alt={previewTitle}
                className="max-h-72 w-full rounded-lg border border-zinc-200 object-contain bg-zinc-50"
              />
            ) : (
              <div className="rounded-lg border border-zinc-200 bg-zinc-50 p-4">
                <StudioBlockWireframe kind={previewItem.key} />
              </div>
            )}
            {previewDesc && <p className="text-sm text-zinc-600">{previewDesc}</p>}
            {previewLoading && <p role="status" className="text-xs text-zinc-500">{__("Loading theme pattern structure…")}</p>}
            {previewError && <AdminAlert tone="error">{previewError}</AdminAlert>}
            {previewDoc && (
              <AdminSubPanel className="space-y-2">
                <p className="text-xs font-semibold text-zinc-900">
                  {__("Included blocks ({{count}})", { count: previewBlocks.length })}
                </p>
                <ul className="space-y-1 text-xs text-zinc-700">
                  {previewBlocks.map(node => (
                    <li key={node.id} style={{ paddingLeft: `${(node.depth - 1) * 14}px` }} className="flex items-center gap-2">
                      <span className="font-medium text-zinc-900">{metadataLabel(node, 'label', node.label)}</span>
                      <span className="font-mono text-[11px] text-zinc-500">{node.blockId}</span>
                    </li>
                  ))}
                </ul>
                <details className="pt-2">
                  <summary className="cursor-pointer text-xs font-medium text-od-accent hover:underline">
                    {__("Inspect Builder JSON")}
                  </summary>
                  <pre className="mt-2 max-h-60 overflow-auto rounded-md border border-zinc-200 bg-white p-2.5 font-mono text-[11px] text-zinc-800">
                    {JSON.stringify(previewDoc.document, null, 2)}
                  </pre>
                </details>
              </AdminSubPanel>
            )}
          </div>
        </ModalDialog>
      )}
    </div>
  );
}
