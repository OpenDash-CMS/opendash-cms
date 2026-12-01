import { insertBlock } from './clipboard_and_insert.ts';
import { locate, type BuilderDocument, type BuilderContextTarget } from './types_and_tree.ts';
import type { BlockCatalogItemDto } from '../../types.ts';

/** UI recipe only: existing stored recursive layouts remain legal. One returned tree = one Undo step. */
export function insertVisualBlock(document: BuilderDocument, blockId: string, parentId: string | null,
  catalog: readonly BlockCatalogItemDto[], contextTarget?: BuilderContextTarget | null, presetKey?: string,
  propsOverride?: Record<string, unknown>) {
  const parent = locate(document, parentId)?.node.block_id;
  const structural = ['core/section', 'core/row', 'core/column'];
  let next = document;
  let target = parentId;
  if (!structural.includes(blockId) && (parentId === null || parent === 'core/section' || parent === 'core/row')) {
    const wrappers = parentId === null ? structural : parent === 'core/section' ? structural.slice(1) : structural.slice(2);
    for (const wrapper of wrappers) {
      const result = insertBlock(next, wrapper, target, undefined, catalog, { contextTarget, ...(wrapper === 'core/row' ? { propsOverride: { columns: 1 }, childrenSpecs: [{ block_id: 'core/column', props: { span: 12 } }] } : {}) });
      if (!result) return null;
      next = result.document; target = result.id;
      // Row creates its first Column by schema default; use it rather than add an extra Column.
      if (wrapper === 'core/row') {
        const column = locate(next, target)?.node.children?.find(node => node.block_id === 'core/column');
        if (column) { target = column.id; break; }
      }
    }
  }
  return insertBlock(next, blockId, target, undefined, catalog, { contextTarget, presetKey, propsOverride });
}
