import { allowsChange } from './document/nodePolicy.ts';
import { expandCardLayout } from './document/component_expansion.ts';
import { insertVisualBlock } from './document/visual_insertion.ts';
import { validateStudioTemplate } from '../studio/studioTemplatePolicy.ts';
import type { TemplateEditPolicy } from '../api/studio.ts';
import { useAdminConfirm } from '../components/AdminConfirmProvider.tsx';
import { useI18n } from '../i18n/index.tsx';
import { useEffect, useRef, useState } from 'react';
import * as builderApi from '../api/builder.ts';
import type { BlockCatalogItemDto } from '../types.ts';
import {
  type BuilderContextTarget,
  type BuilderDocument,
  type BuilderViewport,
  type NodeMeta,
  type StudioBuilderClipboard,
  MAX_BUILDER_DEPTH,
  MAX_BUILDER_LISTS,
  MAX_BUILDER_PATTERN_INSTANCES,
  allNodes,
  canDeleteNode,
  canParentAcceptChild,
  canPasteOptions,
  cloneWithFreshNodeIds,
  copyNodeOptions,
  countBlocksByType,
  distinctPatternIdCount,
  duplicateNode,
  findActiveCatalogItem,
  hasLockedAncestor,
  insertBlock,
  isLockedNode,
  locate,
  matchesContextTarget,
  maxSubtreeDepth,
  moveNode,
  moveNodeSibling,
  studioNodeTitle,
  pasteNodeOptions,
  patchNodeProps,
  preservesAnchors,
  removeNode,
  setNodeMeta,
  setNodeProps,
  validateLoopInvariants,
  withinBuilderLimits,
} from './document.ts';
import { BuilderInspector } from './BuilderInspector.tsx';
import { PatternLibraryModal } from './PatternLibraryModal.tsx';
import { MediaPicker } from '../features/media/MediaPicker.tsx';
import { StudioBlockTree, type StudioMenuRequest } from '../studio/StudioBlockTree.tsx';
import { StudioBlockCatalog } from '../studio/StudioBlockCatalog.tsx';
import { DiagnosticsBanner } from './DiagnosticsBanner.tsx';
import type { BuilderDiagnostic } from '../api/builder.ts';
import type { TemplateDiagnostic } from '../api/client.ts';

export type StudioBuilderView = 'tree' | 'properties' | 'add';

export interface BuilderEditorCoreProps {
  builderView: StudioBuilderView;
  onBuilderViewChange: (view: StudioBuilderView) => void;
  menuRequest?: StudioMenuRequest | null;
  onMenuRequestHandled?: () => void;
  canvasPickSeq?: number;
  openPatternSeq?: number;
  addTargetParentId: string | null;
  onAddTargetParentIdChange: (id: string | null) => void;
  clipboard: StudioBuilderClipboard | null;
  onClipboardChange: (value: StudioBuilderClipboard | null) => void;
  document: BuilderDocument;
  selectedId: string | null;
  onSelect: (id: string | null) => void;
  onSavePolicy?: import('./document/nodePolicy.ts').PolicySave;
  onChangeDocument: (next: BuilderDocument, nextSelected?: string | null, removedId?: string) => boolean;
  csrfToken: string | null;
  viewport: BuilderViewport;
  themeRevision: number;
  contextTarget: BuilderContextTarget;
  contextTypeKey?: string | null;
  locale?: string | null;
  siteTimezone?: string;
  requiresContentSlot?: boolean;
  editPolicy?: TemplateEditPolicy | null;
  effectiveSources?: Record<string, unknown>;
  onEditPart?: (nodeId: string) => void;
  diagnostics?: BuilderDiagnostic[];
  templateDiagnostic?: TemplateDiagnostic | null;
  hadFreeformWrap?: boolean;
  hadRecovery?: boolean;
  disabled?: boolean;
  onMessage?: (text: string, failed?: boolean) => void;
  onApiError: (error: unknown, fallback: string) => void;
}

export function BuilderEditorCore({
  builderView,
  onBuilderViewChange,
  menuRequest,
  onMenuRequestHandled,
  canvasPickSeq,
  openPatternSeq = 0,
  addTargetParentId,
  onAddTargetParentIdChange,
  clipboard,
  onClipboardChange,
  document: draft,
  selectedId,
  onSelect,
  onSavePolicy,
  onChangeDocument,
  csrfToken,
  viewport,
  themeRevision,
  contextTarget,
  contextTypeKey = null,
  locale = null,
  siteTimezone,
  requiresContentSlot = false,
  editPolicy = null,
  effectiveSources = {},
  onEditPart,
  diagnostics = [],
  templateDiagnostic = null,
  hadFreeformWrap = false,
  hadRecovery = false,
  disabled = false,
  onMessage,
  onApiError,
}: BuilderEditorCoreProps) {
  const confirmActionMessage = useAdminConfirm();
  const { __, _x } = useI18n();
  const [expandedIds, setExpandedIds] = useState<Set<string>>(new Set());
  const [mediaTargetParentId, setMediaTargetParentId] = useState<string | null | undefined>(undefined);
  const [blockSchemas, setBlockSchemas] = useState<BlockCatalogItemDto[]>([]);
  const [catalogReady, setCatalogReady] = useState(false);
  const [catalogFailed, setCatalogFailed] = useState(false);
  const [catalogReload, setCatalogReload] = useState(0);
  const [showPatternLibrary, setShowPatternLibrary] = useState(false);
  const [showMediaPicker, setShowMediaPicker] = useState(false);
  const previousPatternSeqRef = useRef(openPatternSeq);

  useEffect(() => {
    if (previousPatternSeqRef.current === openPatternSeq) return;
    previousPatternSeqRef.current = openPatternSeq;
    if (openPatternSeq > 0) setShowPatternLibrary(true);
  }, [openPatternSeq]);

  useEffect(() => {
    setBlockSchemas([]);
    setCatalogReady(false); setCatalogFailed(false);
    if (!csrfToken) return;
    let alive = true;
    const refresh = () => {
      void builderApi.getBlockSchemas()
        .then(items => { if (alive) { setBlockSchemas(items); setCatalogReady(true); setCatalogFailed(false); } })
        .catch(cause => { if (alive) { setCatalogFailed(true); onApiError(cause, __("Could not load the block catalog.")); } });
    };
    refresh();
    window.addEventListener('focus', refresh);
    return () => { alive = false; window.removeEventListener('focus', refresh); };
  }, [themeRevision, csrfToken, catalogReload]);

  useEffect(() => {
    const current = locate(draft, selectedId);
    if (!current) return;
    setExpandedIds(previous => {
      const expanded = new Set(previous);
      for (let i = 1; i < current.path.length; i++) {
        const ancestor = allNodes(draft).find(entry => JSON.stringify(entry.path) === JSON.stringify(current.path.slice(0, i)));
        if (ancestor) expanded.add(ancestor.node.id);
      }
      return expanded;
    });
    if (builderView === 'tree') requestAnimationFrame(() => window.document.querySelector(`[data-testid="studio-tree-node-${selectedId}"]`)?.scrollIntoView({ block: 'nearest' }));
  }, [selectedId, builderView]);

  const applyUpdate = (next: BuilderDocument | null, nextSelected?: string | null, removedId?: string): boolean => {
    if (!next) return false;
    if (!allowsChange(draft, next)) {
      onMessage?.(__("This change would affect a protected block."), true);
      return false;
    }
    if (!preservesAnchors(draft, next, removedId, blockSchemas)) {
      onMessage?.(__("Unresolved nodes must retain their position, ancestors and content."), true);
      return false;
    }
    if (!withinBuilderLimits(next)) {
      onMessage?.(__("Builder exceeds the limit of 512 nodes or 8 MiB."), true);
      return false;
    }
    if (!validateLoopInvariants(next, blockSchemas)) {
      onMessage?.(__("Loop limits or block allowlist prevent this action."), true);
      return false;
    }
    if (editPolicy) {
      const issues = validateStudioTemplate(next, editPolicy);
      if (issues.length) { onMessage?.(issues[0].message_key, true); return false; }
    }
    return onChangeDocument(next, nextSelected, removedId);
  };

  const handleToggleListLoopItem = (listId: string, enable: boolean) => {
    if (disabled) return;
    if (enable) {
      const result = insertBlock(draft, 'core/loop-item', listId, 0, blockSchemas, {
        contextTarget,
        propsOverride: { layout: 'vertical', surface: 'bordered', card_link_to_entry: true },
        childrenSpecs: [
          { block_id: 'core/entry-featured-image', props: { aspect_ratio: '16_9' } },
          { block_id: 'core/entry-title', props: { tag: 'h3', size: { desktop: 'lg' }, link_to_entry: true } },
          { block_id: 'core/entry-excerpt', props: { max_lines: '2' } },
        ],
      });
      if (!result) {
        onMessage?.(__("Loop limits or block allowlist prevent this action."), true);
        return;
      }
      finishInsert(result.document, result.id, true);
      return;
    }
    const listLoc = locate(draft, listId);
    const loopChild = listLoc?.node.children?.find(c => c.block_id === 'core/loop-item');
    if (!loopChild) return;
    const next = removeNode(draft, loopChild.id, { requiresContentSlot, blockCatalog: blockSchemas });
    if (next) applyUpdate(next, listId, loopChild.id);
  };

  const finishInsert = (next: BuilderDocument, id: string, openProperties = false): boolean => {
    if (!applyUpdate(next, id)) return false;
    setExpandedIds(previous => {
      const nextExpanded = new Set(previous);
      const byId = new Map(allNodes(next).map(entry => [entry.node.id, entry]));
      let parent = byId.get(id)?.parentId ?? null;
      while (parent) {
        nextExpanded.add(parent);
        parent = byId.get(parent)?.parentId ?? null;
      }
      return nextExpanded;
    });
    onBuilderViewChange(openProperties ? 'properties' : 'tree');
    onAddTargetParentIdChange(null);
    return true;
  };

  const handleInsertBlock = (parentId: string | null, blockId: string, presetKey?: string) => {
    if (disabled) return;
    const schema = findActiveCatalogItem(blockSchemas, blockId)?.schema;
    const result = insertVisualBlock(draft, blockId, parentId, blockSchemas, contextTarget, presetKey);
    if (!result) {
      onMessage?.(__("Cannot add this block at the selected location."), true);
      return;
    }
    finishInsert(result.document, result.id, !schema?.supports_children);
  };

  const handleDropNode = (sourceId: string, targetParentId: string | null, targetIndex: number) => {
    if (disabled) return;
    const next = moveNode(draft, sourceId, targetParentId, targetIndex, blockSchemas, contextTarget);
    if (!next) {
      onMessage?.(__("Cannot move block into that target container."), true);
      return;
    }
    if (!applyUpdate(next, sourceId)) return;
    if (targetParentId) {
      setExpandedIds(prev => new Set([...prev, targetParentId]));
    }
  };

  const reorder = (id: string, direction: -1 | 1) => {
    if (disabled) return;
    const next = moveNodeSibling(draft, id, direction < 0 ? 'up' : 'down', blockSchemas, contextTarget);
    if (next) applyUpdate(next, id);
  };

  const duplicate = (id: string) => {
    if (disabled) return;
    const result = duplicateNode(draft, id, blockSchemas);
    if (result) finishInsert(result.document, result.id);
    else onMessage?.(__("Cannot duplicate a locked node or exceed Builder limits."), true);
  };

  const copyOptions = (id: string) => {
    if (disabled) return;
    const result = copyNodeOptions(draft, id, blockSchemas);
    if (result) onClipboardChange(result);
    else onMessage?.(__("This node does not allow copying properties."), true);
  };

  const canPaste = (id: string) => {
    const location = locate(draft, id);
    return Boolean(
      location
      && !hasLockedAncestor(draft, id, blockSchemas)
      && canPasteOptions(clipboard, location, blockSchemas),
    );
  };

  const pasteOptions = (id: string) => {
    if (disabled || !clipboard || !canPaste(id)) return;
    const next = pasteNodeOptions(draft, id, clipboard, blockSchemas);
    if (!applyUpdate(next, id)) onMessage?.(__("Copied properties are invalid for this node."), true);
  };

  const remove = async (id: string) => {
    if (disabled) return;
    if (hasLockedAncestor(draft, id, blockSchemas)) {
      onMessage?.(__("Cannot delete a node inside an inactive container."), true);
      return;
    }
    if (!canDeleteNode(draft, id, { requiresContentSlot, blockCatalog: blockSchemas })) {
      onMessage?.(__("This template must retain at least one entry content or entry display block."), true);
      return;
    }
    const entry = locate(draft, id);
    if (!entry) return;
    const next = removeNode(draft, id, { requiresContentSlot, blockCatalog: blockSchemas });
    if (!next) return;
    const lockedCount = allNodes(draft).filter(
      item =>
        item.path.length >= entry.path.length
        && entry.path.every((step, idx) => item.path[idx] === step)
        && isLockedNode(item.node, blockSchemas),
    ).length;
    const prompt = lockedCount
      ? __("This node contains {{count}} unresolved block(s). Permanently delete it from this Builder?", { count: lockedCount })
      : __("Delete this node and all its children?");
    if (!(await confirmActionMessage(prompt))) return;
    applyUpdate(next, entry.parentId, id);
  };

  const shortcutRef = useRef({ disabled, selectedId, duplicate, remove });
  shortcutRef.current = { disabled, selectedId, duplicate, remove };
  useEffect(() => {
    const listener = (event: KeyboardEvent) => {
      const state = shortcutRef.current;
      if (state.disabled || !state.selectedId || (event.target instanceof HTMLElement && event.target.closest('input,textarea,select,[contenteditable="true"],[role="dialog"]'))) return;
      if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === 'd') { event.preventDefault(); state.duplicate(state.selectedId); }
      else if (event.key === 'Delete' || event.key === 'Backspace') { event.preventDefault(); void state.remove(state.selectedId); }
    };
    window.addEventListener('keydown', listener); return () => window.removeEventListener('keydown', listener);
  }, []);

  const insertThemePattern = (
    sourceDocument: BuilderDocument,
    title: string,
    appendAtEnd = false,
    source: 'theme' | 'synced' | 'cloud' = 'theme',
  ): boolean => {
    if (!csrfToken || disabled) return false;
    if (sourceDocument.schema_version !== 1 || !Array.isArray(sourceDocument.blocks) || sourceDocument.blocks.length === 0) {
      onMessage?.(__("The theme pattern has no compatible Builder layout."), true);
      return false;
    }
    const sourceEntries = allNodes(sourceDocument);
    for (const rootBlock of sourceDocument.blocks) {
      if (maxSubtreeDepth(rootBlock) > MAX_BUILDER_DEPTH) {
        onMessage?.(__("The theme pattern exceeds the maximum nesting depth."), true);
        return false;
      }
      const rootSchema = findActiveCatalogItem(blockSchemas, rootBlock.block_id)?.schema;
      if (rootSchema && !canParentAcceptChild(null, rootSchema, null)) {
        onMessage?.(__("The theme pattern has no compatible Builder layout."), true);
        return false;
      }
    }
    for (const entry of sourceEntries) {
      const schema = findActiveCatalogItem(blockSchemas, entry.node.block_id)?.schema;
      if (schema && !matchesContextTarget(contextTarget, schema.allowed_contexts)) {
        onMessage?.(__("This pattern contains blocks incompatible with the current target."), true);
        return false;
      }
    }
    if (
      countBlocksByType(draft, 'core/list') + countBlocksByType(sourceDocument, 'core/list')
      > MAX_BUILDER_LISTS
    ) {
      onMessage?.(__("Builder supports at most eight content lists."), true);
      return false;
    }
    if (
      countBlocksByType(draft, 'core/pattern-ref') + countBlocksByType(sourceDocument, 'core/pattern-ref')
      > MAX_BUILDER_PATTERN_INSTANCES
    ) {
      onMessage?.(__("The pattern exceeds the limit of 16 pattern references."), true);
      return false;
    }

    const copy = cloneWithFreshNodeIds(sourceDocument, draft);
    const selectedRootIdx = locate(draft, selectedId)?.path[0];
    const insertAt = appendAtEnd || selectedRootIdx === undefined ? draft.blocks.length : selectedRootIdx + 1;
    const next: BuilderDocument = {
      schema_version: 1,
      blocks: [
        ...draft.blocks.slice(0, insertAt),
        ...copy.blocks,
        ...draft.blocks.slice(insertAt),
      ],
    };
    if (distinctPatternIdCount(next, blockSchemas) > MAX_BUILDER_PATTERN_INSTANCES) {
      onMessage?.(__("The pattern exceeds the limit of 16 reusable patterns."), true);
      return false;
    }
    if (!finishInsert(next, copy.blocks[0].id, false)) return false;
    onMessage?.(
      source === 'synced'
        ? __("Inserted synced pattern “{{title}}”. The website has not been updated.", { title })
        : __("Inserted a copy of “{{title}}”. The website has not been updated.", { title }),
    );
    return true;
  };

  const insertMediaImage = (ids: string[]) => {
    const mediaId = ids[0];
    if (!mediaId || !/^[a-zA-Z0-9_-]{1,128}$/.test(mediaId) || !csrfToken || disabled) return;
    const selected = locate(draft, selectedId);
    if (
      mediaTargetParentId === undefined
      && selected?.node.block_id === 'core/image'
      && !isLockedNode(selected.node, blockSchemas)
      && !hasLockedAncestor(draft, selected.node.id, blockSchemas)
    ) {
      const updated = patchNodeProps(draft, selected.node.id, { image: mediaId }, blockSchemas);
      if (!updated || !applyUpdate(updated, selected.node.id)) return;
    } else {
      const selectedSchema = selected ? findActiveCatalogItem(blockSchemas, selected.node.block_id)?.schema : undefined;
      const targetParent = mediaTargetParentId !== undefined
        ? mediaTargetParentId
        : (selected && selectedSchema?.supports_children ? selected.node.id : selected?.parentId ?? null);
      const inserted = insertBlock(draft, 'core/image', targetParent, undefined, blockSchemas, {
        contextTarget,
        propsOverride: { image: mediaId },
      });
      if (!inserted || !finishInsert(inserted.document, inserted.id, true)) {
        onMessage?.(__("Cannot insert image at this location."), true);
        return;
      }
    }
    setShowMediaPicker(false);
    setMediaTargetParentId(undefined);
    onMessage?.(__("Image inserted from Media Library into the draft. The website has not been updated."));
  };

  const openMedia = (parentId: string | null | undefined = undefined) => {
    setMediaTargetParentId(parentId);
    setShowMediaPicker(true);
  };

  const selectedLoc = locate(draft, selectedId);
  const addParentLoc = locate(draft, addTargetParentId);
  const inTreeHeaderTitle = builderView === 'properties'
    ? (selectedLoc ? studioNodeTitle(selectedLoc, blockSchemas) : __("Edit block"))
    : (addParentLoc ? __("Add to {{title}}", { title: studioNodeTitle(addParentLoc, blockSchemas) }) : _x("Add block", "builder.builder_workspace"));

  if (!catalogReady) return <div role="status" className="p-3 text-xs">{catalogFailed ? <button type="button" onClick={() => setCatalogReload(value => value + 1)}>{__('Could not load blocks. Retry')}</button> : __('Loading block catalog…')}</div>;
  return (
    <div className="od-studio-builder-core space-y-3" data-testid="studio-builder-core">
      {builderView !== 'tree' && (
        <div className={'mb-2 flex items-center border-b border-zinc-200 bg-white py-1.5 ' +
          (builderView === 'properties' ? 'sticky top-0 z-10' : '')}>
          <button
            type="button"
            title={inTreeHeaderTitle}
            onClick={event => {
              const root = event.currentTarget.closest('.od-studio-builder-core');
              onBuilderViewChange('tree');
              onAddTargetParentIdChange(null);
              if (selectedId) requestAnimationFrame(() => {
                root?.querySelector<HTMLElement>(`[role="treeitem"][data-node-id="${CSS.escape(selectedId)}"]`)?.focus();
              });
            }}
            data-testid="studio-inline-back-btn"
            className="flex min-w-0 flex-1 items-center gap-1.5 rounded-md px-1.5 py-1 text-left text-xs font-semibold text-zinc-900 hover:bg-zinc-100"
          >
            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true" className="shrink-0 text-zinc-500">
              <path d="m15 18-6-6 6-6" />
            </svg>
            <span className="truncate">{inTreeHeaderTitle}</span>
          </button>
        </div>
      )}

      {selectedLoc && <nav aria-label={__('Selected block path')} className="flex flex-wrap gap-1 text-[11px] text-zinc-400">{allNodes(draft).filter(entry => entry.path.length <= selectedLoc.path.length && entry.path.every((value, index) => value === selectedLoc.path[index])).map(entry => <button type="button" key={entry.node.id} className="hover:text-zinc-700" onClick={() => onSelect(entry.node.id)}>{studioNodeTitle(entry, blockSchemas)} /</button>)}</nav>}
      {(hadFreeformWrap || hadRecovery) && (
        <div role="status" className="rounded-lg border border-sky-200 bg-sky-50 p-2.5 text-xs text-sky-900" data-testid="studio-block-notice">
          {hadFreeformWrap && <p>{__("Previous plain-text content was automatically wrapped as a Builder block for editing.")}</p>}
          {hadRecovery && <p>{__("Malformed legacy block comments were safely recovered as text blocks.")}</p>}
        </div>
      )}

      {selectedLoc?.node.block_id === 'core/template-part' && onEditPart && <button type="button" className="self-start rounded-md bg-sky-50 px-2.5 py-1 text-[11px] font-medium text-sky-700 hover:bg-sky-100" disabled={disabled} onClick={() => onEditPart(selectedLoc.node.id)}>{__('Edit shared component')}</button>}
      {selectedLoc?.node.block_id.endsWith('/post-card') && <button type="button" className="rounded border p-2 text-xs" disabled={disabled} onClick={() => {
        const result = expandCardLayout(draft, selectedLoc.node.id, blockSchemas);
        if ('document' in result && result.document) finishInsert(result.document, result.selectedId, true);
        else onMessage?.('reason' in result ? result.reason : __('Cannot expand this card.'), true);
      }}>{__('Expand into editable Card')}</button>}
      <DiagnosticsBanner diagnostics={diagnostics} templateDiagnostic={templateDiagnostic} />

      {builderView === 'tree' && (
        <StudioBlockTree
          document={draft}
          selectedId={selectedId}
          blockSchemas={blockSchemas}
          contextTarget={contextTarget}
          disabled={disabled}
          expandedIds={expandedIds}
          onExpandedIdsChange={setExpandedIds}
          menuRequest={menuRequest}
          onMenuRequestHandled={onMenuRequestHandled}
          canvasPickSeq={canvasPickSeq}
          onSelect={onSelect}
          onEdit={id => { onSelect(id); onBuilderViewChange('properties'); }}
          onAdd={parentId => {
            if (disabled) return;
            onAddTargetParentIdChange(parentId);
            onBuilderViewChange('add');
          }}
          onQuickAddBlock={(parentId, blockId) => handleInsertBlock(parentId, blockId)}
          onMove={reorder}
          onDropNode={handleDropNode}
          onDuplicate={duplicate}
          onCopy={copyOptions}
          onPaste={pasteOptions}
          canPaste={canPaste}
          onDelete={remove}
          canDelete={id => canDeleteNode(draft, id, { requiresContentSlot, blockCatalog: blockSchemas })}
          onOpenPatternLibrary={() => setShowPatternLibrary(true)}
          onOpenMediaPicker={() => openMedia()}
        />
      )}

      {builderView === 'properties' && (
        <BuilderInspector
          onSavePolicy={onSavePolicy}
          document={draft}
          selectedId={selectedId}
          blockSchemas={blockSchemas}
          csrfToken={csrfToken ?? ''}
          viewport={viewport}
          contextTypeKey={selectedLoc?.node.block_id === 'core/accordion' &&
            !['single', 'single_custom', 'singular', 'page', 'page_layout', 'part'].includes(contextTarget.kind)
            ? null : contextTypeKey}
          locale={locale}
          siteTimezone={siteTimezone}
          editPolicy={editPolicy}
          effectiveSources={effectiveSources}
          requiresContentSlot={requiresContentSlot}
          hideHeader
          hideDeleteButton
          onChangeProps={(id, nextProps) => {
            const next = setNodeProps(draft, id, nextProps, blockSchemas);
            if (next) applyUpdate(next, id);
          }}
          onChangeMeta={(id, patch: Partial<NodeMeta>) => {
            const next = setNodeMeta(draft, id, patch, blockSchemas);
            if (next) applyUpdate(next, id);
          }}
          onToggleListLoopItem={handleToggleListLoopItem}
          onDelete={remove}
          onApiError={onApiError}
        />
      )}

      {builderView === 'add' && (
        <StudioBlockCatalog
          document={draft}
          editPolicy={editPolicy}
          parentId={addTargetParentId}
          blockSchemas={blockSchemas}
          contextTarget={contextTarget}
          disabled={disabled}
          onInsertBlock={handleInsertBlock}
          onOpenPatternLibrary={() => setShowPatternLibrary(true)}
          onOpenMediaPicker={id => openMedia(id)}
        />
      )}

      {showPatternLibrary && (
        <PatternLibraryModal allowSynced={contextTarget?.kind === 'entry_body'}
          csrfToken={csrfToken}
          contextTarget={contextTarget}
          themeRevision={themeRevision}
          onClose={() => setShowPatternLibrary(false)}
          onInsert={(source, title, kind) => insertThemePattern(
            source, title, builderView === 'add' && addTargetParentId === null, kind,
          )}
          onApiError={onApiError}
        />
      )}
      {showMediaPicker && (
        <MediaPicker
          mode="image"
          acceptKind="image"
          csrfToken={csrfToken}
          selectedIds={[]}
          onApply={insertMediaImage}
          onClose={() => { setShowMediaPicker(false); setMediaTargetParentId(undefined); }}
          onError={onApiError}
        />
      )}
    </div>
  );
}
