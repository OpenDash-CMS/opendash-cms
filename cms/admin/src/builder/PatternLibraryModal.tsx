import { metadataLabel } from '../i18n/metadata.ts';
import { isThemeAssetPath } from '../api/themeAssetUrl.ts';
import { SyncedPatternsTab } from './SyncedPatternsTab.tsx';
import { StudioBlockWireframe } from '../studio/StudioBlockWireframe.tsx';
import { useI18n } from '../i18n/index.tsx';
import { useEffect, useRef, useState } from 'react';
import { getThemePattern, listThemePatterns, type ThemePatternItem } from '../api/patterns.ts';
import { importCloudTemplate, type CloudCatalogItem } from '../api/cloudLibrary.ts';
import { CloudLibraryBrowser } from '../features/cloud-library/CloudLibraryBrowser.tsx';
import {
  ADMIN_TOOLBAR_INPUT_CLASS,
  AdminAlert,
  AdminButton,
  AdminTabs,
  type AdminTabItem,
} from '../components/AdminPrimitives.tsx';
import type { BuilderContextTarget, BuilderDocument } from './document.ts';

interface Props {
  allowSynced?: boolean;
  csrfToken?: string | null;
  contextTarget?: BuilderContextTarget | null;
  themeRevision?: number;
  onClose: () => void;
  onInsert: (document: BuilderDocument, title: string, source?: 'theme' | 'synced' | 'cloud') => boolean;
  onApiError: (error: unknown, fallback: string) => void;
}

/** Theme Library is a read-only source. Only the parent's explicit insertion
 * handler is allowed to change the unsaved Builder document. */
export function PatternLibraryModal({
  onClose,
  onInsert,
  onApiError,
  allowSynced = false,
  csrfToken = null,
  contextTarget = null,
  themeRevision = 0,
}: Props) {
  const { __ } = useI18n();
  const [tab, setTab] = useState<'theme' | 'synced' | 'cloud'>('theme');
  const [category, setCategory] = useState('all');
  const [search, setSearch] = useState('');
  const [query, setQuery] = useState('');
  const [categories, setCategories] = useState<string[]>(['all']);
  const [items, setItems] = useState<ThemePatternItem[]>([]);
  const [loading, setLoading] = useState(true);
  const [inserting, setInserting] = useState<string | null>(null);
  const [error, setError] = useState('');
  const searchRef = useRef<HTMLInputElement>(null);
  const dialogRef = useRef<HTMLDivElement>(null);
  const insertAbort = useRef<AbortController | null>(null);

  useEffect(() => {
    const previouslyFocused = document.activeElement as HTMLElement | null;
    searchRef.current?.focus();
    return () => {
      insertAbort.current?.abort();
      previouslyFocused?.focus();
    };
  }, []);

  useEffect(() => {
    const timer = window.setTimeout(() => setQuery(search), 250);
    return () => window.clearTimeout(timer);
  }, [search]);

  useEffect(() => {
    if (tab !== 'theme') return;
    const controller = new AbortController();
    setLoading(true);
    setError('');
    listThemePatterns(category, query, controller.signal)
      .then(catalog => {
        if (controller.signal.aborted) return;
        setCategories(catalog.categories);
        setItems(catalog.items);
      })
      .catch(cause => {
        if (controller.signal.aborted) return;
        setError(__("Could not load patterns. Try searching again."));
        setItems([]);
        onApiError(cause, __("Could not load the pattern library."));
      })
      .finally(() => { if (!controller.signal.aborted) setLoading(false); });
    return () => controller.abort();
  }, [category, query, themeRevision, tab]);

  const insertTheme = async (item: ThemePatternItem) => {
    if (inserting) return;
    const controller = new AbortController();
    insertAbort.current = controller;
    setInserting(item.key);
    setError('');
    try {
      const result = await getThemePattern(item.key, controller.signal);
      if (controller.signal.aborted) return;
      if (result.source !== 'theme' || result.key !== item.key) {
        throw new Error(__("The returned pattern does not match the selected item."));
      }
      if (onInsert(result.document, result.title, 'theme')) onClose();
      else setError(__("The pattern was not inserted. Check the Builder message."));
    } catch (cause) {
      if (controller.signal.aborted) return;
      setError(__("Could not insert the pattern. The current layout is preserved."));
      onApiError(cause, __("Could not load the theme pattern."));
    } finally {
      if (!controller.signal.aborted) setInserting(null);
    }
  };

  const insertCloud = async (item: CloudCatalogItem) => {
    if (inserting || !csrfToken) return;
    const controller = new AbortController();
    insertAbort.current = controller;
    setInserting(item.slug);
    setError('');
    try {
      const result = await importCloudTemplate(
        {
          slug: item.slug,
          mode: 'prepare_document',
          target_context: contextTarget ?? { kind: 'entry_body', type_key: 'page' },
        },
        csrfToken,
        controller.signal,
      );
      if (controller.signal.aborted) return;
      if (result.mode !== 'prepare_document') {
        throw new Error(__("The returned pattern does not match the selected item."));
      }
      if (onInsert(result.document, result.title, 'cloud')) onClose();
      else setError(__("The pattern was not inserted. Check the Builder message."));
    } catch (cause) {
      if (controller.signal.aborted) return;
      setError(__("Could not import cloud template. Your current layout is preserved."));
      onApiError(cause, __("Could not load Cloud Template Library."));
    } finally {
      if (!controller.signal.aborted) setInserting(null);
    }
  };

  const sourceTabs: AdminTabItem<'theme' | 'synced' | 'cloud'>[] = [
    { id: 'theme', label: __('Theme patterns'), disabled: Boolean(inserting) },
    { id: 'synced', label: __('Synced patterns'), disabled: Boolean(inserting) },
    { id: 'cloud', label: __('Cloud library'), disabled: Boolean(inserting) },
  ];

  const subtitle = tab === 'cloud'
    ? __("Cloud templates synced from OpenDash CMS. Insert a copy to edit independently.")
    : __("Patterns from the active theme. Insert a copy to edit independently.");

  const allowPageSections = !contextTarget
    || (contextTarget.kind === 'entry_body' && (!contextTarget.type_key || contextTarget.type_key === 'page'));

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-zinc-950/55 p-3 sm:p-6"
      data-testid="pattern-library-overlay" onMouseDown={event => {
        if (event.target === event.currentTarget && !inserting) onClose();
      }}>
      <div ref={dialogRef} role="dialog" aria-modal="true" aria-labelledby="pattern-library-heading"
        className="flex h-[min(90vh,850px)] w-full max-w-6xl flex-col overflow-hidden rounded-2xl border border-zinc-200 bg-white"
        data-testid="pattern-library-modal"
        onKeyDown={event => {
          if (event.key === 'Escape' && !inserting) { event.preventDefault(); onClose(); }
          if (event.key !== 'Tab') return;
          const focusable = Array.from(dialogRef.current?.querySelectorAll<HTMLElement>(
            'button:not(:disabled), input:not(:disabled), select:not(:disabled), a[href]'
          ) ?? []);
          if (!focusable.length) return;
          if (event.shiftKey && document.activeElement === focusable[0]) {
            event.preventDefault();
            focusable[focusable.length - 1].focus();
          } else if (!event.shiftKey && document.activeElement === focusable[focusable.length - 1]) {
            event.preventDefault();
            focusable[0].focus();
          }
        }}>
        <header className="flex flex-wrap items-start justify-between gap-3 border-b border-zinc-200 p-5">
          <div>
            <h2 id="pattern-library-heading" className="!m-0 text-xl font-semibold text-zinc-950">
              {__("Explore all patterns")}
            </h2>
            <p className="mt-1 text-sm text-zinc-600">{subtitle}</p>
          </div>
          <AdminButton variant="secondary" size="sm" aria-label={__("Close pattern library")}
            disabled={Boolean(inserting)} onClick={onClose}>{__("Close")}</AdminButton>
        </header>

        <div className="border-b border-zinc-200 px-5 py-2.5">
          <AdminTabs
            tabs={sourceTabs}
            activeId={tab}
            onChange={nextTab => {
              if (!inserting) {
                setError('');
                setTab(nextTab);
              }
            }}
            ariaLabel={__('Pattern sources')}
            idPrefix="pattern-tab"
            testId="pattern-tab"
            wrap
          />
        </div>

        {tab !== 'cloud' && (
          <div className="border-b border-zinc-200 p-4 sm:px-5">
            <label htmlFor="pattern-library-search" className="mb-1 block text-xs font-semibold text-zinc-700">
              {__("Find patterns")}
            </label>
            <input ref={searchRef} id="pattern-library-search" type="search"
              className={ADMIN_TOOLBAR_INPUT_CLASS}
              placeholder={__("Search by name, description or category…")}
              value={search} onChange={event => setSearch(event.target.value)} />
          </div>
        )}

        {error && (
          <div className="px-5 pt-3">
            <AdminAlert tone="error">{error}</AdminAlert>
          </div>
        )}

        {tab === 'cloud' ? (
          <div className="min-h-0 flex-1 overflow-y-auto p-4 sm:p-5">
            <CloudLibraryBrowser
              mode="studio"
              csrfToken={csrfToken}
              allowPageSections={allowPageSections}
              busySlug={inserting}
              onApiError={onApiError}
              onInsertCopy={item => void insertCloud(item)}
            />
          </div>
        ) : tab === 'synced' ? (
          <div className="min-h-0 overflow-auto p-5">
            <SyncedPatternsTab query={query} canInsert={allowSynced} onApiError={onApiError} onInsert={(id, title) => {
              const document: BuilderDocument = {
                schema_version: 1,
                blocks: [{
                  id: 'synced-section',
                  block_id: 'core/section',
                  children: [{
                    id: 'synced-row',
                    block_id: 'core/row',
                    children: [{
                      id: 'synced-column',
                      block_id: 'core/column',
                      children: [{ id: 'synced-ref', block_id: 'core/pattern-ref', props: { pattern_id: String(id) } }],
                    }],
                  }],
                }],
              };
              const inserted = onInsert(document, title, 'synced'); if (inserted) onClose(); return inserted;
            }} />
          </div>
        ) : (
          <div className="flex min-h-0 flex-1 flex-col sm:flex-row">
            <nav aria-label={__("Pattern categories")} className="flex shrink-0 gap-1 overflow-x-auto border-b border-zinc-200 p-3 sm:w-52 sm:flex-col sm:overflow-y-auto sm:border-b-0 sm:border-r">
              {categories.map(name => (
                <AdminButton
                  key={name}
                  variant={name === category ? 'secondary' : 'ghost'}
                  size="sm"
                  className={name === category ? 'justify-start border-od-accent text-od-accent' : 'justify-start'}
                  aria-pressed={name === category}
                  onClick={() => setCategory(name)}
                >
                  {name === 'all' ? __("All") : name}
                </AdminButton>
              ))}
            </nav>
            <div className="min-h-0 flex-1 overflow-y-auto p-4 sm:p-5">
              {loading ? <p role="status" className="text-sm text-zinc-600">{__("Loading pattern library…")}</p>
                : items.length === 0
                  ? <p className="rounded-lg border border-dashed border-zinc-300 p-8 text-center text-sm text-zinc-600">{__("No matching patterns in the active theme.")}
                  </p>
                  : <div className="grid grid-cols-1 gap-4 md:grid-cols-2 xl:grid-cols-3" data-testid="pattern-library-grid">
                    {items.map(item => (
                      <article key={item.id}
                        className="flex min-w-0 flex-col overflow-hidden rounded-xl border border-zinc-200 bg-white">
                        {isThemeAssetPath(item.preview_url)
                          ? <img src={item.preview_url} alt={__("Preview: {{title}}", { title: item.title })}
                              loading="lazy" className="h-40 w-full bg-zinc-100 object-cover" />
                          : <StudioBlockWireframe kind={item.key} />}
                        <div className="flex flex-1 flex-col gap-2 p-4">
                          <span className="text-xs font-medium uppercase tracking-wide text-od-accent">{item.category}</span>
                          <h3 className="!m-0 text-base font-semibold text-zinc-950">{metadataLabel(item, 'title', item.title)}</h3>
                          {item.description && <p className="text-sm text-zinc-600">{metadataLabel(item, 'description', item.description)}</p>}
                          <AdminButton variant="primary" size="sm" className="mt-auto w-full" disabled={Boolean(inserting)}
                            data-testid={'insert-theme-pattern-' + item.key}
                            onClick={() => void insertTheme(item)}>
                            {inserting === item.key ? __("Inserting…") : __("Insert a copy")}
                          </AdminButton>
                        </div>
                      </article>
                    ))}
                  </div>}
            </div>
          </div>
        )}
      </div>
    </div>
  );
}
