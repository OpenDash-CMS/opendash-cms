import { metadataLabel } from '../i18n/metadata.ts';
import type { TemplateEditPolicy } from '../api/studio.ts';
import { useI18n } from '../i18n/index.tsx';
import { useEffect, useMemo, useRef, useState } from 'react';
import { getBuilderIcons } from '../api/builder.ts';
import type { BlockCatalogItemDto, BlockCategory } from '../types.ts';
import {
  type CatalogGroupId,
  pickInitialOpenGroup,
  resolveBlockGroup,
  resolveContextCatalogPlan,
  sortGroupItemsForContext,
} from './blockCatalogGroups.ts';
import { createInsertionChoiceEvaluator } from './blockInsertionChoices.ts';
import {
  type BuilderContextTarget,
  type BuilderDocument,
  MAX_BUILDER_BYTES,
  MAX_BUILDER_NODES,
  allNodes,
  canParentAcceptChild,
  findActiveCatalogItem,
  hasLockedAncestor,
  isInsideLoopItem,
  isLockedNode,
  isLoopSchemaCompatible,
  locate,
  matchesContextTarget,
} from '../builder/document.ts';

export interface StudioBlockCatalogProps {
  document: BuilderDocument;
  /** null targets document root; non-null must refer to an active editable container block. */
  parentId: string | null;
  blockSchemas: BlockCatalogItemDto[];
  contextTarget?: BuilderContextTarget | null;
  editPolicy?: TemplateEditPolicy | null;
  disabled?: boolean;
  onInsertBlock: (parentId: string | null, blockId: string, presetKey?: string) => void;
  onOpenPatternLibrary: () => void;
  onOpenMediaPicker: (parentId: string | null) => void;
}

const SYMBOL_BY_CATEGORY: Record<BlockCategory, string> = {
  layout: '▤',
  content: 'T',
  media: '▣',
  interactive: '⚡',
  marketing: '★',
  template: '◈',
  plugin: '❖',
};

export function StudioBlockCatalog({
  document,
  parentId,
  blockSchemas,
  contextTarget = null,
  editPolicy = null,
  disabled = false,
  onInsertBlock,
  onOpenPatternLibrary,
  onOpenMediaPicker,
}: StudioBlockCatalogProps) {
  const { __, _x } = useI18n();
  const [query, setQuery] = useState('');
  const [iconMap, setIconMap] = useState<Map<string, string>>(() => new Map());
  const [presetItemId, setPresetItemId] = useState<string | null>(null);
  const [manualOpenGroups, setManualOpenGroups] = useState<Set<CatalogGroupId> | null>(null);
  const searchInputRef = useRef<HTMLInputElement | null>(null);
  const rootSectionRef = useRef<HTMLElement | null>(null);
  const savedScrollTopRef = useRef(0);
  const returnFocusBlockIdRef = useRef<string | null>(null);

  useEffect(() => {
    const controller = new AbortController();
    void getBuilderIcons(controller.signal)
      .then(res => {
        const next = new Map<string, string>();
        for (const item of res.icons) {
          next.set(item.name, item.svg);
        }
        setIconMap(next);
      })
      .catch(() => {});
    return () => controller.abort();
  }, []);

  const groupTitles: Readonly<Record<CatalogGroupId, string>> = {
    layout: __("Layout"),
    basic_content: __("Basic Content"),
    media: _x("Media", "studio.media"),
    navigation: __("Navigation"),
    dynamic_content: __("Dynamic Content"),
    interactive: __("Interactive"),
    marketing: __("Marketing"),
    products: __("Products"),
    cart_checkout: __("Cart & Checkout"),
    customer_account: __("Customer Account"),
    template: __("Template"),
    theme: __("Theme Blocks"),
    plugin: __("Plugin Blocks"),
  };

  const parentLoc = parentId !== null ? locate(document, parentId) : undefined;
  const parentItem = parentLoc ? findActiveCatalogItem(blockSchemas, parentLoc.node.block_id) : undefined;
  const parentSchema = parentItem?.schema ?? null;
  const parentLocked = parentLoc
    ? isLockedNode(parentLoc.node, blockSchemas) || hasLockedAncestor(document, parentLoc.node.id, blockSchemas)
    : false;
  const invalidParent = parentId !== null && (!parentLoc || !parentSchema?.supports_children || parentLocked);

  const nodeCount = allNodes(document).length;
  const docBytes = new TextEncoder().encode(JSON.stringify(document)).byteLength;
  const libraryLimit = nodeCount >= MAX_BUILDER_NODES || docBytes >= MAX_BUILDER_BYTES;

  const reasonLabels = {
    contentSlotLimit: __("Limit of one entry content block"),
    listLimit: __("Limit of eight lists"),
    patternLimit: __("Limit of 16 pattern references"),
    depthLimit: __("Maximum nesting depth of 8 reached"),
    nodeLimit: __("512-node limit"),
    byteLimit: __("8 MiB limit"),
    cannotAdd: __("Cannot add at this location"),
  };

  const normalized = query.trim().toLocaleLowerCase();
  const matchesQuery = (item: BlockCatalogItemDto): boolean => {
    if (!normalized) return true;
    if (
      metadataLabel(item.schema, 'title', item.schema.title).toLocaleLowerCase().includes(normalized)
      || item.block_id.toLocaleLowerCase().includes(normalized)
    ) {
      return true;
    }
    return Boolean(item.schema.presets?.some(p => p.title.toLocaleLowerCase().includes(normalized)));
  };

  const insideLoop = parentId !== null && isInsideLoopItem(document, parentId);
  const catalogPlan = resolveContextCatalogPlan({
    contextTarget,
    parentBlockId: parentLoc?.node.block_id ?? null,
    insideLoop,
  });

  const evaluator = useMemo(
    () =>
      createInsertionChoiceEvaluator({
        document,
        parentId,
        parentLoc,
        parentSchema,
        blockSchemas,
        contextTarget,
        editPolicy,
        insideLoop,
        labels: reasonLabels,
      }),
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [document, parentId, parentLoc?.node.id, parentLoc?.depth, blockSchemas, contextTarget, editPolicy, insideLoop],
  );

  const catalogContext = insideLoop ? ({ kind: 'loop_item' } as const) : contextTarget;
  const compatibleItems = blockSchemas.filter(
    item => evaluator.isCompatibleWithContext(item) && matchesQuery(item),
  );

  const groupedSections = catalogPlan.groupOrder
    .map(key => {
      const items = sortGroupItemsForContext(
        compatibleItems.filter(item => resolveBlockGroup(item) === key),
        catalogPlan.priorityBlockId,
      ).map(item => ({ item, choice: evaluator.evaluateBlock(item) }));
      return {
        key,
        title: groupTitles[key],
        items,
        hasValidChoice: items.some(entry => entry.choice.blockedReason === null),
      };
    })
    .filter(section => section.items.length > 0);

  const defaultOpenId = pickInitialOpenGroup(
    groupedSections.map(s => ({ id: s.key, hasValidChoice: s.hasValidChoice })),
    catalogPlan.preferredGroup,
  );

  useEffect(() => {
    setPresetItemId(null);
    setManualOpenGroups(null);
  }, [parentId]);

  const effectiveOpenGroups = useMemo(() => {
    if (normalized) return new Set(groupedSections.map(s => s.key));
    if (manualOpenGroups) return manualOpenGroups;
    return defaultOpenId ? new Set([defaultOpenId]) : new Set<CatalogGroupId>();
  }, [normalized, manualOpenGroups, defaultOpenId, groupedSections]);

  if (invalidParent) {
    return (
      <section className="p-3" aria-label={_x("Add block", "studio.add_block_61")}>
        <p className="rounded-lg border border-amber-200 bg-amber-50 p-3 text-sm text-amber-800">
          {__("This container no longer exists or cannot accept child blocks.")}
        </p>
      </section>
    );
  }

  const toggleGroup = (groupId: CatalogGroupId): void => {
    const base = new Set(effectiveOpenGroups);
    if (base.has(groupId)) base.delete(groupId);
    else base.add(groupId);
    setManualOpenGroups(base);
  };

  const restoreListFocus = (): void => {
    const blockId = returnFocusBlockIdRef.current;
    const scrollTop = savedScrollTopRef.current;
    setPresetItemId(null);
    requestAnimationFrame(() => {
      const scroller = rootSectionRef.current?.closest<HTMLElement>('[data-studio-field-scroll], .overflow-y-auto');
      if (scroller) scroller.scrollTop = scrollTop;
      if (blockId) {
        rootSectionRef.current?.querySelector<HTMLElement>(`[data-block-id="${CSS.escape(blockId)}"]`)?.focus();
      }
    });
  };

  const activePresetItem = presetItemId
    ? compatibleItems.find(item => item.block_id === presetItemId) ?? null
    : null;

  if (activePresetItem && (activePresetItem.schema.presets?.length ?? 0) > 0) {
    const presetChoice = evaluator.evaluateBlock(activePresetItem);
    const presets = activePresetItem.schema.presets ?? [];
    return (
      <section
        ref={rootSectionRef}
        className="min-w-0 space-y-3 p-2.5"
        aria-label={metadataLabel(activePresetItem.schema, 'title', activePresetItem.schema.title)}
        onKeyDown={e => {
          if (e.key === 'Escape') {
            e.preventDefault();
            restoreListFocus();
          }
        }}
      >
        <div className="sticky top-0 z-10 flex items-center justify-between gap-2 border-b border-slate-200 bg-zinc-50/95 pb-2">
          <button
            type="button"
            onClick={restoreListFocus}
            className="inline-flex items-center gap-1 rounded border border-slate-300 bg-white px-2 py-1 text-xs font-medium text-slate-700 hover:bg-slate-50"
          >
            {__("Back")}
          </button>
          <span className="min-w-0 truncate text-xs font-semibold text-slate-900">
            {metadataLabel(activePresetItem.schema, 'title', activePresetItem.schema.title)}
          </span>
          <button
            type="button"
            disabled={disabled || presetChoice.defaultBlockedReason !== null}
            title={presetChoice.defaultBlockedReason ?? activePresetItem.block_id}
            onClick={() => onInsertBlock(parentId, activePresetItem.block_id)}
            className="shrink-0 rounded bg-slate-900 px-2 py-1 text-[11px] font-medium text-white hover:bg-slate-800 disabled:opacity-45"
          >
            {__("Insert default")}
          </button>
        </div>
        <div className="grid grid-cols-1 gap-1.5">
          {presets.map(preset => {
            const presetBlocked = evaluator.evaluateCandidate(activePresetItem.schema, preset.key);
            return (
              <button
                key={`${activePresetItem.block_id}:${preset.key}`}
                type="button"
                disabled={disabled || !!presetBlocked}
                title={presetBlocked ?? preset.title}
                onClick={() => onInsertBlock(parentId, activePresetItem.block_id, preset.key)}
                data-preset-key={preset.key}
                className="flex w-full items-center justify-between gap-2 rounded-lg border border-slate-200 bg-white px-3 py-2 text-left text-xs font-medium text-slate-800 hover:border-sky-300 hover:bg-sky-50 disabled:cursor-not-allowed disabled:opacity-50"
              >
                <span className="truncate">{metadataLabel(preset, 'title', preset.title)}</span>
                {presetBlocked && <span className="shrink-0 text-[11px] text-rose-600">{presetBlocked}</span>}
              </button>
            );
          })}
        </div>
      </section>
    );
  }

  const imageCatalogItem = findActiveCatalogItem(blockSchemas, 'core/image');
  const canPickImage = Boolean(
    imageCatalogItem
    && matchesContextTarget(catalogContext, imageCatalogItem.schema.allowed_contexts)
    && canParentAcceptChild(parentSchema, imageCatalogItem.schema, parentId)
    && (!insideLoop || isLoopSchemaCompatible(imageCatalogItem.schema)),
  );
  const mediaLimit = imageCatalogItem ? evaluator.evaluateCandidate(imageCatalogItem.schema) : null;

  const shortcutBtn = 'flex min-w-0 flex-1 items-center gap-2 rounded-lg border border-slate-200 bg-white px-2.5 py-2 '
    + 'text-left text-xs font-medium text-slate-800 hover:border-sky-300 hover:bg-sky-50 '
    + 'focus-visible:outline-2 focus-visible:outline-sky-600 disabled:cursor-not-allowed disabled:opacity-45';
  const allBlocked = groupedSections.length > 0 && groupedSections.every(s => !s.hasValidChoice);

  return (
    <section ref={rootSectionRef} className="min-w-0 space-y-2.5 p-2.5" aria-label={_x("Add block", "studio.add_block_61")}>
      <div className="sticky top-0 z-10 space-y-2 border-b border-slate-200/80 bg-zinc-50/95 pb-2 backdrop-blur-sm">
        <label className="block text-xs font-medium text-slate-700">
          <span className="sr-only">{__("Find block or element")}</span>
          <input
            ref={searchInputRef}
            type="search"
            value={query}
            onChange={event => setQuery(event.target.value)}
            onKeyDown={e => {
              if (e.key === 'Escape' && query) {
                e.preventDefault();
                setQuery('');
              }
            }}
            placeholder={__("Search by name or block ID…")}
            aria-label={__("Find block or element")}
            className="block h-8 w-full rounded-lg border border-slate-200 bg-white px-2.5 text-xs text-slate-800 focus-visible:outline-2 focus-visible:outline-sky-600"
          />
        </label>

        {(parentId === null || canPickImage) && !normalized && (
          <div className="flex flex-wrap gap-1.5">
            {parentId === null && (
              <button
                type="button"
                data-testid="studio-open-pattern-library"
                title={libraryLimit ? __("Document size or node limit reached") : __("Insert layout at the end of the page.")}
                className={shortcutBtn}
                disabled={disabled || libraryLimit}
                onClick={onOpenPatternLibrary}
              >
                <span aria-hidden="true" className="shrink-0 text-sm text-sky-600">▦</span>
                <span className="truncate">{__("Patterns")}</span>
              </button>
            )}

            {canPickImage && (
              <button
                type="button"
                disabled={disabled || !!mediaLimit}
                data-testid="studio-open-media-picker"
                title={mediaLimit ?? __("Insert image from media library…")}
                onClick={() => onOpenMediaPicker(parentId)}
                className={shortcutBtn}
              >
                <span aria-hidden="true" className="shrink-0 text-sm text-sky-600">▧</span>
                <span className="truncate">{__("Media library")}</span>
              </button>
            )}
          </div>
        )}
      </div>

      {allBlocked && (
        <p role="status" className="rounded-lg border border-amber-200 bg-amber-50 px-2.5 py-2 text-xs text-amber-800">
          {__("All blocks are blocked at this location.")}
        </p>
      )}

      <div className="space-y-1.5">
        {groupedSections.map(section => {
          const isOpen = effectiveOpenGroups.has(section.key);
          const panelId = `od-cat-group-${section.key}`;
          return (
            <div key={section.key} data-catalog-group={section.key} className="rounded-lg border border-slate-200 bg-white">
              <button
                type="button"
                aria-expanded={isOpen}
                aria-controls={panelId}
                onClick={() => toggleGroup(section.key)}
                className="flex min-h-9 w-full items-center justify-between gap-2 px-2.5 py-1.5 text-left text-xs font-semibold text-slate-800 hover:bg-slate-50"
              >
                <span className="truncate">{metadataLabel(section, 'title', section.title)}</span>
                <span className="flex shrink-0 items-center gap-1.5 text-[11px] font-normal text-slate-500">
                  <span className="rounded-full bg-slate-100 px-1.5 py-0.5 tabular-nums">{section.items.length}</span>
                  <span aria-hidden="true">{isOpen ? '▾' : '▸'}</span>
                </span>
              </button>

              {isOpen && (
                <div id={panelId} className="grid grid-cols-2 gap-1.5 border-t border-slate-100 p-2">
                  {section.items.map(({ item, choice }) => {
                    const symbol = SYMBOL_BY_CATEGORY[item.schema.category];
                    const customSvg = item.schema.icon ? iconMap.get(item.schema.icon) : undefined;
                    const presets = item.schema.presets ?? [];
                    const hasPresets = presets.length > 0;
                    const blocked = choice.blockedReason;
                    return (
                      <button
                        key={item.block_id}
                        type="button"
                        disabled={disabled || !!blocked}
                        title={blocked ?? item.block_id}
                        data-block-id={item.block_id}
                        data-has-presets={hasPresets ? 'true' : undefined}
                        onClick={() => {
                          if (hasPresets) {
                            const scroller = rootSectionRef.current?.closest<HTMLElement>('[data-studio-field-scroll], .overflow-y-auto');
                            savedScrollTopRef.current = scroller?.scrollTop ?? 0;
                            returnFocusBlockIdRef.current = item.block_id;
                            setPresetItemId(item.block_id);
                          } else {
                            onInsertBlock(parentId, item.block_id);
                          }
                        }}
                        className="flex min-w-0 items-center gap-2 rounded-md border border-slate-200 bg-white px-2 py-1.5 text-left hover:border-sky-300 hover:bg-sky-50 focus-visible:outline-2 focus-visible:outline-sky-600 disabled:cursor-not-allowed disabled:opacity-45"
                      >
                        {customSvg ? (
                          <span
                            className="flex h-6 w-6 shrink-0 items-center justify-center rounded bg-sky-50 text-sky-700 [&>svg]:h-3.5 [&>svg]:w-3.5"
                            aria-hidden="true"
                            dangerouslySetInnerHTML={{ __html: customSvg }}
                          />
                        ) : (
                          <span className="flex h-6 w-6 shrink-0 items-center justify-center rounded bg-sky-50 text-xs font-semibold text-sky-700" aria-hidden="true">
                            {symbol}
                          </span>
                        )}
                        <span className="min-w-0 flex-1 truncate text-xs font-medium text-slate-800">
                          {metadataLabel(item.schema, 'title', item.schema.title)}
                        </span>
                        {hasPresets && <span aria-hidden="true" className="shrink-0 text-[11px] text-slate-400">›</span>}
                      </button>
                    );
                  })}
                </div>
              )}
            </div>
          );
        })}
      </div>

      {compatibleItems.length === 0 && (
        <p className="rounded-lg border border-dashed border-slate-200 px-3 py-4 text-sm text-slate-500">
          {__("No blocks are available for this location.")}
        </p>
      )}
    </section>
  );
}
