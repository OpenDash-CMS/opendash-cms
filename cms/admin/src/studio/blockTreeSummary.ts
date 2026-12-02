import type { BlockNode } from '../builder/document.ts';

function readResponsiveScalar(raw: unknown): unknown {
  if (raw && typeof raw === 'object' && !Array.isArray(raw)) {
    const map = raw as Record<string, unknown>;
    return map.desktop ?? map.tablet ?? map.mobile;
  }
  return raw;
}

/** Concise inline summary for Block Tree rows (e.g. "4/12", "48px", text snippet). */
export function getBlockTreeSummary(node: BlockNode): string | null {
  const props = node.props ?? {};
  if (node.block_id === 'core/column') {
    const span = readResponsiveScalar(props.span);
    if (typeof span === 'number' && Number.isFinite(span)) return `${span}/12`;
  }
  if (node.block_id === 'core/spacer') {
    const height = readResponsiveScalar(props.height);
    if (typeof height === 'number' && Number.isFinite(height)) return `${height}px`;
  }
  if (node.block_id === 'core/template-part') {
    const pk = props.part_key;
    if (typeof pk === 'string' && pk.trim()) return pk.trim();
  }
  for (const key of ['text', 'label', 'title', 'content']) {
    const raw = props[key];
    if (typeof raw === 'string' && raw.trim()) {
      const clean = raw.replace(/<[^>]+>/g, ' ').replace(/\s+/g, ' ').trim();
      if (clean) return clean.length > 24 ? `${clean.slice(0, 24)}…` : clean;
    }
  }
  return null;
}

/** Short visibility badge when a block is hidden on all or specific viewports. */
export function getBlockVisibilityBadge(node: BlockNode): string | null {
  const props = node.props ?? {};
  if (props.hidden === true) return 'Hidden';
  const hidden: string[] = [];
  if (props.hide_on_desktop === true) hidden.push('D');
  if (props.hide_on_tablet === true) hidden.push('T');
  if (props.hide_on_mobile === true) hidden.push('M');
  if (hidden.length === 3) return 'Hidden';
  if (hidden.length > 0) return `Hide ${hidden.join('/')}`;
  return null;
}
