import {
  EMPTY_DOCUMENT,
  MAX_BUILDER_DEPTH,
  allNodes,
  canParentAcceptChild,
  clone,
  findBlockSchema,
  matchesContextTarget,
  newNodeId,
  nodeTitle,
  object,
  withinBuilderLimits,
  type BlockNode,
  type BuilderDocument,
} from '../../builder/document.ts';
import { ApiClientError } from '../../api/client.ts';
import { exportCloudPackageZip } from '../../api/cloudLibrary.ts';
import type { PatternDeleteConflict } from '../../api/patterns.ts';
import { __ } from '../../i18n/index.tsx';
import type { BlockCatalogItemDto, BlockSchema } from '../../types.ts';
import { slugFromTitle } from '../editor/singleEditHelpers.ts';

export type InlinePatternMode = 'empty' | 'text' | 'html' | 'complex';

export interface PatternBlockSummaryItem {
  id: string;
  depth: number;
  label: string;
  blockId: string;
}

export type PatternJsonValidationResult =
  | { document: BuilderDocument; error: null }
  | { document: null; error: string };

const NODE_ID_RE = /^[a-z0-9][a-z0-9-]{0,63}$/;
const BLOCK_ID_RE = /^[a-z0-9][a-z0-9-]{0,63}\/[a-z0-9][a-z0-9-]{0,63}$/;
const PATTERN_CONTEXT = { kind: 'pattern' } as const;

function isSingleLeafBlock(
  doc: BuilderDocument | null | undefined,
  blockId: 'core/html' | 'core/text',
): boolean {
  if (!doc || doc.blocks.length !== 1) return false;
  const root = doc.blocks[0];
  return root.block_id === blockId && (!root.children || root.children.length === 0);
}

/** Classify a pattern document for the inline Content / HTML tab. */
export function detectInlinePatternMode(doc: BuilderDocument | null | undefined): InlinePatternMode {
  if (!doc || !Array.isArray(doc.blocks) || doc.blocks.length === 0) return 'empty';
  if (isSingleLeafBlock(doc, 'core/html')) return 'html';
  if (isSingleLeafBlock(doc, 'core/text')) return 'text';
  return 'complex';
}

/** Extract editable text/HTML content when the pattern is empty or single-root core/text or core/html. */
export function extractInlineSourceText(doc: BuilderDocument | null | undefined): string {
  const mode = detectInlinePatternMode(doc);
  if (mode === 'html') return String(doc?.blocks[0]?.props?.html ?? '');
  if (mode === 'text') return String(doc?.blocks[0]?.props?.content ?? '');
  return '';
}

/** Build an updated BuilderDocument while preserving existing node identity, metadata, and unrelated props. */
export function buildInlinePatternDocument(
  baseDoc: BuilderDocument,
  preferredKind: 'core/html' | 'core/text',
  rawText: string,
): BuilderDocument {
  if (!baseDoc || baseDoc.blocks.length === 0) {
    if (!rawText.trim()) return clone(EMPTY_DOCUMENT);
    return {
      schema_version: 1,
      blocks: [{
        id: newNodeId(preferredKind, baseDoc ?? EMPTY_DOCUMENT),
        block_id: preferredKind,
        props: preferredKind === 'core/html' ? { html: rawText } : { content: rawText },
      }],
    };
  }
  const mode = detectInlinePatternMode(baseDoc);
  if (mode === 'html' || mode === 'text') {
    const next = clone(baseDoc);
    const root = next.blocks[0];
    const nextProps = { ...(root.props ?? {}) };
    if (mode === 'html') nextProps.html = rawText;
    else nextProps.content = rawText;
    root.props = nextProps;
    return next;
  }
  return clone(baseDoc);
}

function validateNodeTree(
  nodes: unknown[],
  parentId: string | null,
  parentSchema: BlockSchema | undefined,
  depth: number,
  seenIds: Set<string>,
  catalog: readonly BlockCatalogItemDto[],
): string | null {
  if (depth > MAX_BUILDER_DEPTH) {
    return __("Pattern nesting exceeds the maximum depth of {{max}} levels.", { max: MAX_BUILDER_DEPTH });
  }
  for (const rawNode of nodes) {
    if (!object(rawNode)) {
      return __("Each block entry in “blocks” must be an object.");
    }
    const id = rawNode.id;
    const blockId = rawNode.block_id;
    if (typeof id !== 'string' || !NODE_ID_RE.test(id)) {
      return __("Every block requires a lowercase alphanumeric/hyphen “id” (1–64 chars).");
    }
    if (seenIds.has(id)) {
      return __("Duplicate block id “{{id}}”.", { id });
    }
    seenIds.add(id);

    if (typeof blockId !== 'string' || !BLOCK_ID_RE.test(blockId)) {
      return __("Block “{{id}}” has an invalid “block_id” (expected namespace/name).", { id });
    }
    if (blockId === 'core/pattern-ref' || blockId === 'core/list') {
      return __("Patterns cannot contain core/pattern-ref or core/list blocks.");
    }
    if (rawNode.props !== undefined && !object(rawNode.props)) {
      return __("Block “{{id}}” props must be an object.", { id });
    }
    if (rawNode.meta !== undefined && !object(rawNode.meta)) {
      return __("Block “{{id}}” meta must be an object.", { id });
    }
    if (rawNode.children !== undefined && !Array.isArray(rawNode.children)) {
      return __("Block “{{id}}” children must be an array.", { id });
    }

    let nodeSchema: BlockSchema | undefined;
    if (catalog.length > 0) {
      nodeSchema = findBlockSchema(catalog, blockId);
      if (!nodeSchema) {
        return __("Unknown block “{{id}}”.", { id: blockId });
      }
      if (!matchesContextTarget(PATTERN_CONTEXT, nodeSchema.allowed_contexts)) {
        return __("Block “{{id}}” is not allowed inside a Pattern.", { id: blockId });
      }
      if (!canParentAcceptChild(parentSchema, nodeSchema, parentId, blockId)) {
        return parentId === null
          ? __("Block “{{id}}” cannot be placed at the root of a Pattern.", { id: blockId })
          : __("Block “{{id}}” cannot be nested inside its parent container.", { id: blockId });
      }
    }

    if (Array.isArray(rawNode.children) && rawNode.children.length > 0) {
      const childErr = validateNodeTree(rawNode.children, id, nodeSchema, depth + 1, seenIds, catalog);
      if (childErr) return childErr;
    }
  }
  return null;
}

/** Parse and validate raw BuilderDocument JSON against Pattern context, depth, and parent rules. */
export function validatePatternBuilderJson(
  rawText: string,
  catalog: readonly BlockCatalogItemDto[],
): PatternJsonValidationResult {
  let parsed: unknown;
  try {
    parsed = JSON.parse(rawText);
  } catch (err) {
    const msg = err instanceof Error ? err.message : __("Syntax error");
    return { document: null, error: __("Invalid JSON: {{message}}", { message: msg }) };
  }
  if (!object(parsed) || parsed.schema_version !== 1 || !Array.isArray(parsed.blocks)) {
    return {
      document: null,
      error: __("Builder JSON must be an object with schema_version: 1 and a blocks array."),
    };
  }
  const treeErr = validateNodeTree(parsed.blocks, null, undefined, 1, new Set(), catalog);
  if (treeErr) {
    return { document: null, error: treeErr };
  }
  const candidate: BuilderDocument = {
    schema_version: 1,
    blocks: parsed.blocks as BlockNode[],
  };
  if (!withinBuilderLimits(candidate)) {
    return {
      document: null,
      error: __("Pattern document exceeds the maximum allowed node or byte limit."),
    };
  }
  return { document: candidate, error: null };
}

/** Return true when a document contains nested pattern-ref or content-list blocks disallowed in Patterns. */
export function hasNestedPatternOrList(doc: BuilderDocument | null | undefined): boolean {
  return allNodes(doc).some(
    entry => entry.node.block_id === 'core/pattern-ref' || entry.node.block_id === 'core/list',
  );
}

/** Summarize block hierarchy for multi-block patterns in the Content / HTML overview. */
export function summarizePatternBlocks(
  doc: BuilderDocument | null | undefined,
  catalog: readonly BlockCatalogItemDto[],
): PatternBlockSummaryItem[] {
  return allNodes(doc).map(entry => ({
    id: entry.node.id,
    depth: entry.depth,
    label: nodeTitle(entry, catalog),
    blockId: entry.node.block_id,
  }));
}

/** Convert a Theme Pattern snake_case key into a valid pattern kebab slug (`[a-z][a-z0-9-]*`). */
export function slugFromThemePatternKey(key: string): string {
  const normalized = slugFromTitle(key.replace(/_/g, '-'));
  if (/^[a-z][a-z0-9-]{0,63}$/.test(normalized)) return normalized;
  return 'theme-pattern';
}

/** Resolve a unique pattern slug <= 64 chars by appending `-2`, `-3`, ... against existing slugs. */
export function nextAvailablePatternSlug(baseSlug: string, existingSlugs: ReadonlySet<string>): string {
  const cleanBase = /^[a-z][a-z0-9-]{0,63}$/.test(baseSlug) ? baseSlug : slugFromThemePatternKey(baseSlug);
  if (!existingSlugs.has(cleanBase)) return cleanBase;
  for (let suffix = 2; suffix <= 999; suffix += 1) {
    const tag = `-${suffix}`;
    const prefix = cleanBase.slice(0, Math.max(1, 64 - tag.length)).replace(/-+$/, '') || 'pattern';
    const candidate = `${prefix}${tag}`;
    if (!existingSlugs.has(candidate)) return candidate;
  }
  return `${cleanBase.slice(0, 54).replace(/-+$/, '')}-${Date.now().toString(36).slice(-6)}`.slice(0, 64);
}

/** Extract structured 409 reference details when deleting an in-use pattern fails without force. */
export function parsePatternDeleteConflict(error: unknown): PatternDeleteConflict | null {
  if (!(error instanceof ApiClientError) || error.status !== 409) return null;
  const fromDetails = error.details as Partial<PatternDeleteConflict> | undefined;
  if (
    fromDetails
    && Number.isSafeInteger(fromDetails.referencing_count)
    && Array.isArray(fromDetails.referencing_entries)
  ) {
    return fromDetails as PatternDeleteConflict;
  }
  try {
    const body: unknown = JSON.parse(error.message);
    if (!body || typeof body !== 'object') return null;
    const info = body as Partial<PatternDeleteConflict>;
    return Number.isSafeInteger(info.referencing_count) && Array.isArray(info.referencing_entries)
      ? (info as PatternDeleteConflict)
      : null;
  } catch {
    return null;
  }
}

/** Export a portable Cloud Template ZIP package for a pattern and trigger browser download. */
export async function downloadPatternCloudZip(id: number, slugValue: string): Promise<void> {
  const blob = await exportCloudPackageZip('pattern', id);
  const url = URL.createObjectURL(blob);
  const anchor = document.createElement('a');
  anchor.href = url;
  anchor.download = `${slugValue}-cloud-package.zip`;
  document.body.appendChild(anchor);
  anchor.click();
  anchor.remove();
  window.setTimeout(() => URL.revokeObjectURL(url), 1000);
}
