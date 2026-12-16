import type { BlockNode, BuilderDocument, NodeMeta } from './types_and_tree.ts';

type Policy = NonNullable<NodeMeta['edit_policy']>;
export type PolicySave = (next: BuilderDocument) => void;
export function policySource(nodes: BlockNode[], id: string, source?: BlockNode): BlockNode | undefined {
  for (const node of nodes) {
    const effective = source?.meta?.edit_policy === 'locked' ? source : node.meta?.edit_policy ? node : source;
    if (node.id === id) return effective;
    const found = policySource(node.children ?? [], id, effective);
    if (found) return found;
  }
}

export function containsPolicy(node: BlockNode | undefined): boolean {
  return Boolean(node?.meta?.edit_policy || node?.children?.some(containsPolicy));
}

function stable(value: unknown): string {
  return JSON.stringify(value, (_, item) => item && typeof item === 'object' && !Array.isArray(item)
    ? Object.fromEntries(Object.keys(item).sort().map(k => [k, item[k]])) : item);
}

function compatible(before: BlockNode[], after: BlockNode[], inherited?: Policy): boolean {
  for (let i = 0; i < Math.max(before.length, after.length); i++) {
    const a = before[i], b = after[i];
    if (!inherited && !containsPolicy(a) && !containsPolicy(b)) continue;
    if (!a || !b || a.id !== b.id || a.block_id !== b.block_id || a.meta?.edit_policy !== b.meta?.edit_policy) return false;
    const policy = inherited === 'locked' ? inherited : a.meta?.edit_policy ?? inherited;
    if (policy === 'locked' && (stable(a.props ?? {}) !== stable(b.props ?? {}) || stable(a.meta ?? {}) !== stable(b.meta ?? {}))) return false;
    if (policy === 'structure' && stable({ ...a.meta, name: undefined }) !== stable({ ...b.meta, name: undefined })) return false;
    if (!compatible(a.children ?? [], b.children ?? [], policy)) return false;
  }
  return true;
}

export function allowsChange(before: BuilderDocument, after: BuilderDocument): boolean {
  return compatible(before.blocks, after.blocks);
}

export function setPolicy(doc: BuilderDocument, id: string, policy: Policy | ''): BuilderDocument {
  const next = structuredClone(doc);
  function visit(nodes: BlockNode[]) {
    for (const node of nodes) {
      if (node.id === id) {
        const meta = { ...node.meta };
        if (policy) meta.edit_policy = policy;
        else delete meta.edit_policy;
        if (Object.keys(meta).length) node.meta = meta;
        else delete node.meta;
      } else visit(node.children ?? []);
    }
  }
  visit(next.blocks);
  return next;
}

export function resolveInspectorPolicyPlacement(input: {
  locked: boolean;
  hasSchema: boolean;
  sourceId: string | null;
  nodeId: string;
  fixed: boolean;
  hasSavePolicy: boolean;
}): { showTopBanner: boolean; showTopSelector: boolean; showDetailsSelector: boolean } {
  if (input.locked) {
    return { showTopBanner: false, showTopSelector: false, showDetailsSelector: false };
  }
  const selfOwnedPolicy = Boolean(input.sourceId && input.sourceId === input.nodeId);
  const canEditPolicy = Boolean(input.hasSavePolicy && (!input.fixed || selfOwnedPolicy));
  if (!input.sourceId) {
    return {
      showTopBanner: false,
      showTopSelector: false,
      showDetailsSelector: input.hasSchema && canEditPolicy,
    };
  }
  if (selfOwnedPolicy) {
    return {
      showTopBanner: true,
      showTopSelector: canEditPolicy,
      showDetailsSelector: false,
    };
  }
  return {
    showTopBanner: true,
    showTopSelector: false,
    showDetailsSelector: input.hasSchema && canEditPolicy,
  };
}
