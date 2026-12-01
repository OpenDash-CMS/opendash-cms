import type { BlockCatalogItemDto, DefaultChildSpec } from '../../types.ts';
import { allNodes, clone, findActiveCatalogItem, locate, newNodeId, type BlockNode, type BuilderDocument } from './types_and_tree.ts';
import { canParentAcceptChild, withinBuilderLimits } from './validation.ts';
import { validateLoopInvariants } from './loop_validation.ts';

export type ComponentExpansion = { document: BuilderDocument; selectedId: string } | { reason: string };

/** Expand a retained leaf locally; the server remains the authority at Save. */
export function expandCardLayout(
  document: BuilderDocument, id: string, catalog: readonly BlockCatalogItemDto[],
): ComponentExpansion {
  const location = locate(document, id);
  if (!location || !location.node.block_id.endsWith('/post-card')) return { reason: 'Select a Post Card to expand.' };
  if (location.depth > 6) return { reason: 'Move this card to a shallower location before expanding its layout.' };
  const owner = location.node.block_id.split('/')[0];
  const schema = findActiveCatalogItem(catalog, owner + '/post-card-layout')?.schema;
  const parent = location.parentId ? locate(document, location.parentId) : null;
  const parentSchema = parent ? findActiveCatalogItem(catalog, parent.node.block_id)?.schema ?? null : null;
  if (!schema || !canParentAcceptChild(parentSchema, schema, location.parentId)) {
    return { reason: 'This location cannot contain an editable Post Card layout.' };
  }
  const next = clone(document);
  const target = locate(next, id)!;
  const ids = new Set(allNodes(next).map(item => item.node.id));
  const create = (spec: DefaultChildSpec): BlockNode => {
    const id = newNodeId(spec.block_id, ids);
    ids.add(id);
    return { id, block_id: spec.block_id, props: clone(spec.props ?? {}),
      ...(spec.children?.length ? { children: spec.children.map(create) } : {}) };
  };
  const defaults = Object.fromEntries(schema.fields.filter(f => f.default !== undefined).map(f => [f.key, clone(f.default)]));
  target.node.block_id = schema.id;
  target.node.props = { ...defaults, ...target.node.props };
  target.node.children = (schema.default_children ?? []).map(create);
  if (!withinBuilderLimits(next) || !validateLoopInvariants(next, catalog)) {
    return { reason: 'This card would exceed the layout limits. Simplify the loop before expanding it.' };
  }
  return { document: next, selectedId: id };
}

/** Explicit local normalization preserves the label a retained Footer renders. */
export function normalizeFooterContactProps(blockId: string, props: Record<string, unknown>): Record<string, unknown> | null {
  if (blockId !== 'opendash-starter-theme/footer-brand' || props.contact_cta_source !== 'custom'
    || props.contact_cta_label_source !== 'custom' || typeof props.contact_cta_label !== 'string') return null;
  const link = props.contact_cta;
  if (!link || typeof link !== 'object' || Array.isArray(link)) return null;
  return { ...props, contact_cta: { ...link, label: props.contact_cta_label }, contact_cta_label_source: 'theme', contact_cta_label: '' };
}
