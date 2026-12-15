import type { TemplateEditPolicy } from '../api/studio.ts';
import {
  type BuilderContextTarget,
  type BuilderDocument,
  type NodeLocation,
  MAX_BUILDER_CONTENT_SLOTS,
  MAX_BUILDER_DEPTH,
  MAX_BUILDER_LISTS,
  MAX_BUILDER_NODES,
  MAX_BUILDER_PATTERN_INSTANCES,
  allNodes,
  canParentAcceptChild,
  countBlocksByType,
  isLoopSchemaCompatible,
  matchesContextTarget,
  withinBuilderLimits,
} from '../builder/document.ts';
import { insertVisualBlock } from '../builder/document/visual_insertion.ts';
import type { BlockCatalogItemDto, BlockSchema } from '../types.ts';
import { validateStudioTemplate } from './studioTemplatePolicy.ts';

export type SimulateInsertFn = (
  document: BuilderDocument,
  blockId: string,
  parentId: string | null,
  catalog: readonly BlockCatalogItemDto[],
  contextTarget?: BuilderContextTarget | null,
  presetKey?: string,
) => { document: BuilderDocument; id: string } | null;

export interface InsertionReasonLabels {
  contentSlotLimit: string;
  listLimit: string;
  patternLimit: string;
  depthLimit: string;
  nodeLimit: string;
  byteLimit: string;
  cannotAdd: string;
}

export interface BlockChoiceEvaluation {
  blockId: string;
  defaultBlockedReason: string | null;
  blockedReason: string | null;
  hasAnyValidPreset: boolean;
  isPresetFallbackOnly: boolean;
}

export interface InsertionChoiceEvaluator {
  isCompatibleWithContext(item: BlockCatalogItemDto): boolean;
  evaluateCandidate(schema: BlockSchema, presetKey?: string): string | null;
  evaluateBlock(item: BlockCatalogItemDto): BlockChoiceEvaluation;
}

export function createInsertionChoiceEvaluator({
  document,
  parentId,
  parentLoc,
  parentSchema,
  blockSchemas,
  contextTarget,
  editPolicy,
  insideLoop,
  labels,
  simulate = insertVisualBlock,
}: {
  document: BuilderDocument;
  parentId: string | null;
  parentLoc: NodeLocation | undefined;
  parentSchema: BlockSchema | null;
  blockSchemas: readonly BlockCatalogItemDto[];
  contextTarget?: BuilderContextTarget | null;
  editPolicy?: TemplateEditPolicy | null;
  insideLoop: boolean;
  labels: InsertionReasonLabels;
  simulate?: SimulateInsertFn;
}): InsertionChoiceEvaluator {
  const simCache = new Map<string, string | null>();
  const catalogContext: BuilderContextTarget | null | undefined = insideLoop
    ? { kind: 'loop_item' }
    : contextTarget;
  const nodeCount = allNodes(document).length;

  const failureReasonFor = (schema: BlockSchema, presetKey?: string): string => {
    if (schema.id === 'core/entry-content' && countBlocksByType(document, 'core/entry-content') >= MAX_BUILDER_CONTENT_SLOTS) {
      return labels.contentSlotLimit;
    }
    if (schema.id === 'core/list' && countBlocksByType(document, 'core/list') >= MAX_BUILDER_LISTS) {
      return labels.listLimit;
    }
    if (schema.id === 'core/pattern-ref' && countBlocksByType(document, 'core/pattern-ref') >= MAX_BUILDER_PATTERN_INSTANCES) {
      return labels.patternLimit;
    }
    if ((parentLoc?.depth ?? 0) + 1 > MAX_BUILDER_DEPTH) {
      return labels.depthLimit;
    }
    const preset = presetKey ? schema.presets?.find(p => p.key === presetKey) : undefined;
    const childCount = preset?.children?.length ?? schema.default_children?.length ?? 0;
    return nodeCount + 1 + childCount > MAX_BUILDER_NODES ? labels.nodeLimit : labels.cannotAdd;
  };

  const evaluateCandidate = (schema: BlockSchema, presetKey?: string): string | null => {
    const cacheKey = `${schema.id}::${presetKey ?? ''}`;
    if (simCache.has(cacheKey)) {
      return simCache.get(cacheKey)!;
    }
    const simulated = simulate(document, schema.id, parentId, blockSchemas, contextTarget, presetKey);
    let reason: string | null = null;
    if (!simulated) {
      reason = failureReasonFor(schema, presetKey);
    } else if (editPolicy) {
      const issues = validateStudioTemplate(simulated.document, editPolicy);
      if (issues.length > 0) reason = issues[0].message_key;
    }
    if (reason === null && simulated && !withinBuilderLimits(simulated.document)) {
      reason = allNodes(simulated.document).length > MAX_BUILDER_NODES ? labels.nodeLimit : labels.byteLimit;
    }
    simCache.set(cacheKey, reason);
    return reason;
  };

  const evaluateBlock = (item: BlockCatalogItemDto): BlockChoiceEvaluation => {
    const defaultBlockedReason = evaluateCandidate(item.schema);
    const presets = item.schema.presets ?? [];
    if (defaultBlockedReason === null || presets.length === 0) {
      return {
        blockId: item.block_id,
        defaultBlockedReason,
        blockedReason: defaultBlockedReason,
        hasAnyValidPreset: presets.length > 0 && defaultBlockedReason === null,
        isPresetFallbackOnly: false,
      };
    }
    let anyPresetOk = false;
    for (const preset of presets) {
      if (evaluateCandidate(item.schema, preset.key) === null) {
        anyPresetOk = true;
        break;
      }
    }
    return {
      blockId: item.block_id,
      defaultBlockedReason,
      blockedReason: anyPresetOk ? null : defaultBlockedReason,
      hasAnyValidPreset: anyPresetOk,
      isPresetFallbackOnly: anyPresetOk,
    };
  };

  const isCompatibleWithContext = (item: BlockCatalogItemDto): boolean => {
    if (item.status !== 'active' || item.declaration_state !== 'declared') return false;
    if (!matchesContextTarget(catalogContext, item.schema.allowed_contexts)) return false;
    if (insideLoop && !isLoopSchemaCompatible(item.schema)) return false;
    if (canParentAcceptChild(parentSchema, item.schema, parentId)) return true;
    return evaluateBlock(item).blockedReason === null || evaluateCandidate(item.schema) !== labels.cannotAdd;
  };

  return {
    isCompatibleWithContext,
    evaluateCandidate,
    evaluateBlock,
  };
}
