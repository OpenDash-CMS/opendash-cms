import { metadataLabel } from '../i18n/metadata.ts';
import type { TemplateEditPolicy } from '../api/studio.ts';
import { useI18n } from '../i18n/index.tsx';
import { useEffect, useMemo, useRef, useState } from 'react';
import type { BlockCatalogItemDto } from '../types.ts';
import {
  type CatalogGroupId,
  pickInitialOpenGroup,
  resolveBlockGroup,
  resolveContextCatalogPlan,
  sortGroupItemsForContext,
} from './blockCatalogGroups.ts';
import { matchesCatalogSearch, normalizeCatalogSearch, resolveCatalogIcon } from './blockCatalogSearch.ts';
import { type BlockChoiceEvaluation, createInsertionChoiceEvaluator } from './blockInsertionChoices.ts';
import { filterRecentIds, getRecentBlocks } from './recentBlocks.ts';
import { StudioBlockPresets } from './StudioBlockPresets.tsx';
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
  recentScopeKey?: string | null;
  disabled?: boolean;
  onInsertBlock: (parentId: string | null, blockId: string, presetKey?: string) => void;
  onOpenPatternLibrary: () => void;
  onOpenMediaPicker: (parentId: string | null) => void;
}

export function StudioBlockCatalog({
  document,
  parentId,
  blockSchemas,
  contextTarget = null,
  editPolicy = null,
  recentScopeKey = null,
  disabled = false,
  onInsertBlock,
  onOpenPatternLibrary,
  onOpenMediaPicker,
}: StudioBlockCatalogProps) {
  const { __, _x } = useI18n();
  const [query, setQuery] = useState('');
  const [presetItemId, setPresetItemId] = useState<string | null>(null);
  const [recentOpen, setRecentOpen] = useState(true);
  const [manualOpenGroups, setManualOpenGroups] = useState<Set<CatalogGroupId> | null>(null);
  const searchInputRef = useRef<HTMLInputElement | null>(null);
  const rootSectionRef = useRef<HTMLElement | null>(null);
  const savedScrollTopRef = useRef(0);
  const returnFocusBlockIdRef = useRef<string | null>(null);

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

  const normalized = normalizeCatalogSearch(query);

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
    item => evaluator.isCompatibleWithContext(item) && matchesCatalogSearch(item, normalized),
  );
  const recentEntries = !normalized && recentScopeKey
    ? filterRecentIds(
      getRecentBlocks(recentScopeKey),
      blockId => findActiveCatalogItem(blockSchemas, blockId),
      item => evaluator.isCompatibleWithContext(item) && evaluator.evaluateBlock(item).blockedReason === null,
    ).map(item => ({ item, choice: evaluator.evaluateBlock(item) }))
    : [];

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
        const selector = `[data-catalog-group]:not([data-catalog-group="recent"]) [data-block-id="${CSS.escape(blockId)}"]`;
        const target = rootSectionRef.current?.querySelector<HTMLElement>(selector)
          ?? rootSectionRef.current?.querySelector<HTMLElement>(`[data-block-id="${CSS.escape(blockId)}"]`);
        target?.focus();
      }
    });
  };

  const activePresetItem = presetItemId
    ? compatibleItems.find(item => item.block_id === presetItemId) ?? null
    : null;

  if (activePresetItem && (activePresetItem.schema.presets?.length ?? 0) > 0) {
    return (
      <div ref={rootSectionRef as React.RefObject<HTMLDivElement>}>
        <StudioBlockPresets
          item={activePresetItem}
          parentId={parentId}
          disabled={disabled}
          choice={evaluator.evaluateBlock(activePresetItem)}
          evaluator={evaluator}
          onBack={restoreListFocus}
          onInsertBlock={onInsertBlock}
        />
      </div>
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

  const shortcutBtn = 'flex min-w-0 flex-1 items-center justify-center gap-1.5 bg-white px-2.5 py-2 '
    + 'text-xs font-medium text-zinc-700 transition-colors hover:bg-zinc-50 hover:text-zinc-950 '
    + 'focus-visible:outline-2 focus-visible:outline-offset-[-2px] focus-visible:outline-od-accent disabled:cursor-not-allowed disabled:opacity-45';
  const allBlocked = groupedSections.length > 0 && groupedSections.every(s => !s.hasValidChoice);

  const renderCatalogCard = (
    item: BlockCatalogItemDto,
    choice: BlockChoiceEvaluation,
    keyPrefix: string,
  ) => {
    const icon = resolveCatalogIcon(item.block_id, item.schema.icon);
    const hasPresets = (item.schema.presets?.length ?? 0) > 0;
    const blocked = choice.blockedReason;
    return (
      <button
        key={keyPrefix + item.block_id}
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
        className="flex min-w-0 items-center gap-2 rounded px-2 py-1.5 text-left transition-colors hover:bg-zinc-100 focus-visible:outline-2 focus-visible:outline-od-accent disabled:cursor-not-allowed disabled:opacity-45"
      >
        <span
          className="flex h-4 w-4 shrink-0 items-center justify-center text-od-accent"
          data-icon-name={icon.iconName}
          aria-hidden="true"
        >
          <svg
            viewBox="0 0 24 24"
            className="h-4 w-4"
            fill="none"
            stroke="currentColor"
            strokeWidth={2}
            strokeLinecap="round"
            strokeLinejoin="round"
            dangerouslySetInnerHTML={{ __html: icon.paths }}
          />
        </span>
        <span className="min-w-0 flex-1 truncate text-xs font-medium text-zinc-800">
          {metadataLabel(item.schema, 'title', item.schema.title)}
        </span>
        {hasPresets && <span aria-hidden="true" className="shrink-0 text-[11px] text-zinc-400">›</span>}
      </button>
    );
  };

  return (
    <section ref={rootSectionRef} className="min-w-0 bg-white" aria-label={_x("Add block", "studio.add_block_61")}>
      <div className="sticky top-0 z-10 border-b border-zinc-200 bg-white/95 backdrop-blur-xs">
        <div className="px-3 py-2">
          <label className="block text-xs font-medium text-zinc-700">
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
              className="block h-8 w-full rounded-md border border-zinc-200 bg-zinc-50 px-2.5 text-xs text-zinc-900 placeholder:text-zinc-400 focus:border-od-accent focus:bg-white focus-visible:outline-2 focus-visible:outline-od-accent"
            />
          </label>
        </div>

        {(parentId === null || canPickImage) && !normalized && (
          <div className="flex divide-x divide-zinc-200 border-t border-zinc-200">
            {parentId === null && (
              <button
                type="button"
                data-testid="studio-open-pattern-library"
                title={libraryLimit ? __("Document size or node limit reached") : __("Insert layout at the end of the page.")}
                className={shortcutBtn}
                disabled={disabled || libraryLimit}
                onClick={onOpenPatternLibrary}
              >
                <span aria-hidden="true" className="shrink-0 text-sm text-od-accent">▦</span>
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
                <span aria-hidden="true" className="shrink-0 text-sm text-od-accent">▧</span>
                <span className="truncate">{__("Media library")}</span>
              </button>
            )}
          </div>
        )}
      </div>

      {allBlocked && (
        <p role="status" className="border-b border-amber-200 bg-amber-50 px-3 py-2 text-xs text-amber-800">
          {__("All blocks are blocked at this location.")}
        </p>
      )}

      <div className="divide-y divide-zinc-200 border-b border-zinc-200">
        {recentEntries.length > 0 && (
          <div data-catalog-group="recent" className="bg-white">
            <button
              type="button"
              aria-expanded={recentOpen}
              aria-controls="od-cat-group-recent"
              onClick={() => setRecentOpen(prev => !prev)}
              className="flex min-h-9 w-full items-center justify-between gap-2 bg-white px-3 py-2 text-left text-xs font-semibold text-zinc-900 hover:bg-zinc-50 focus-visible:outline-2 focus-visible:outline-offset-[-2px] focus-visible:outline-od-accent"
            >
              <span className="flex min-w-0 items-center gap-1.5">
                <span aria-hidden="true" className="w-3 shrink-0 font-mono text-[11px] text-zinc-500">{recentOpen ? '▾' : '▸'}</span>
                <span className="truncate">{__("Recent")}</span>
              </span>
              <span className="shrink-0 text-[11px] font-normal tabular-nums text-zinc-400">{recentEntries.length}</span>
            </button>
            {recentOpen && (
              <div id="od-cat-group-recent" className="grid grid-cols-2 gap-x-1 gap-y-0.5 border-t border-zinc-100 bg-white px-1.5 py-1.5">
                {recentEntries.map(({ item, choice }) => renderCatalogCard(item, choice, 'recent:'))}
              </div>
            )}
          </div>
        )}
        {groupedSections.map(section => {
          const isOpen = effectiveOpenGroups.has(section.key);
          const panelId = `od-cat-group-${section.key}`;
          return (
            <div key={section.key} data-catalog-group={section.key} className="bg-white">
              <button
                type="button"
                aria-expanded={isOpen}
                aria-controls={panelId}
                onClick={() => toggleGroup(section.key)}
                className="flex min-h-9 w-full items-center justify-between gap-2 bg-white px-3 py-2 text-left text-xs font-semibold text-zinc-900 hover:bg-zinc-50 focus-visible:outline-2 focus-visible:outline-offset-[-2px] focus-visible:outline-od-accent"
              >
                <span className="flex min-w-0 items-center gap-1.5">
                  <span aria-hidden="true" className="w-3 shrink-0 font-mono text-[11px] text-zinc-500">{isOpen ? '▾' : '▸'}</span>
                  <span className="truncate">{metadataLabel(section, 'title', section.title)}</span>
                </span>
                <span className="shrink-0 text-[11px] font-normal tabular-nums text-zinc-400">{section.items.length}</span>
              </button>

              {isOpen && (
                <div id={panelId} className="grid grid-cols-2 gap-x-1 gap-y-0.5 border-t border-zinc-100 bg-white px-1.5 py-1.5">
                  {section.items.map(({ item, choice }) => renderCatalogCard(item, choice, ''))}
                </div>
              )}
            </div>
          );
        })}
      </div>

      {compatibleItems.length === 0 && (
        <p className="px-3 py-4 text-xs text-zinc-500">
          {__("No blocks are available for this location.")}
        </p>
      )}
    </section>
  );
}
