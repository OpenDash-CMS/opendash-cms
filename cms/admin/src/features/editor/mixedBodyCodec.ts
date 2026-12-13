import type { BlockNode, BuilderDocument } from '../../builder/document.ts';

export interface HtmlSpan { kind: 'html'; start: number; end: number; raw: string; }
export interface OpaqueSpan { kind: 'opaque'; start: number; end: number; raw: string; }
export interface BlockSpan {
  kind: 'block'; start: number; end: number; headerEnd: number; closeStart: number;
  blockId: string; payload: { id: string; props?: Record<string, unknown>; meta?: BlockNode['meta'] };
  children: BodySpan[]; inner?: { start: number; end: number };
}
export type BodySpan = HtmlSpan | OpaqueSpan | BlockSpan;
export interface MixedBody { source: string; spans: BodySpan[]; diagnostic: string | null; issue?: { code: string; offset: number; opening: number }; }
export const BLOCK_BODY_BYTES = 8 * 1024 * 1024;
export const TEXT_CHARS = 4_194_304;
const BLOCK_ID = /^[a-z0-9][a-z0-9-]*\/[a-z0-9][a-z0-9-]*$/;
export function commentJson(value: unknown): string {
  return JSON.stringify(value).replace(/</g, '\\u003c').replace(/>/g, '\\u003e').replace(/--/g, '\\u002d\\u002d');
}
export function hasBuilderBlocks(source: string): boolean { return source.includes('<!-- od:'); }
function marker(source: string, from: number): number {
  let pos = from;
  while ((pos = source.indexOf('<!-- ', pos)) >= 0) {
    if (source.startsWith('<!-- od:', pos) || source.startsWith('<!-- /od:', pos)) return pos;
    pos += 5;
  }
  return -1;
}
export function parseMixedBody(source: string): MixedBody {
  if (new TextEncoder().encode(source).length > BLOCK_BODY_BYTES) throw new Error('Body exceeds 8 MiB.');
  const ids = new Set<string>();
  let cursor = 0; let nodeCount = 0;
  let opening = 0;
  let issue: MixedBody['issue'];
  const html = (start: number, end: number): HtmlSpan => ({ kind: 'html', start, end, raw: source.slice(start, end) });
  const block = (depth: number): BlockSpan => {
    opening = cursor;
    if (++nodeCount > 512) throw new Error('Builder exceeds 512 nodes.');
    if (depth > 8) throw new Error('Builder nesting exceeds 8.');
    const start = cursor;
    const close = source.indexOf('-->', start);
    if (close < 0) throw new Error('Unterminated Builder block.');
    const head = source.slice(start + 8, close).trim();
    const selfClosing = head.endsWith('/');
    const body = selfClosing ? head.slice(0, -1).trim() : head;
    const split = body.search(/\s/);
    if (split < 0) throw new Error('Invalid Builder header.');
    const blockId = body.slice(0, split);
    const payload = (() => {
      try { return JSON.parse(body.slice(split)); }
      catch { throw new Error('Invalid block JSON.'); }
    })();
    if (!BLOCK_ID.test(blockId) || !payload || typeof payload.id !== 'string'
      || !/^[a-z0-9][a-z0-9-]{1,63}$/.test(payload.id) || ids.has(payload.id)
      || Object.keys(payload).some(key => !['id', 'props', 'meta'].includes(key))
      || (payload.props !== undefined && (!payload.props || typeof payload.props !== 'object' || Array.isArray(payload.props)))) {
      throw new Error('Invalid or duplicate Builder identity.');
    }
    ids.add(payload.id);
    cursor = close + 3;
    const node: BlockSpan = { kind: 'block', start, end: cursor, headerEnd: cursor, closeStart: cursor, blockId, payload, children: [] };
    if (selfClosing) return node;
    if (blockId === 'core/text') {
      const end = source.indexOf('<!-- /od:core/text -->', cursor);
      const boundary = marker(source, cursor);
      if (end < 0 || boundary !== end) {
        cursor = boundary < 0 ? start : boundary;
        throw new Error('Unclosed Text block.');
      }
      const leading = source.slice(cursor).match(/^\r?\n/)?.[0].length ?? 0;
      const trailing = source.slice(cursor, end).match(/\r?\n$/)?.[0].length ?? 0;
      node.inner = { start: cursor + leading, end: Math.max(cursor + leading, end - trailing) };
      node.closeStart = end; cursor = end + '<!-- /od:core/text -->'.length; node.end = cursor;
      return node;
    }
    while (cursor < source.length) {
      opening = start;
      const next = marker(source, cursor);
      if (next < 0) throw new Error('Unclosed Builder container.');
      if (next > cursor) node.children.push(html(cursor, next));
      cursor = next;
      if (source.startsWith('<!-- /od:', next)) {
        const end = source.indexOf('-->', next);
        if (end < 0 || source.slice(next + 9, end).trim() !== blockId) throw new Error('Mismatched Builder boundary.');
        node.closeStart = next; cursor = end + 3; node.end = cursor; return node;
      }
      node.children.push(block(depth + 1));
    }
    opening = start;
    throw new Error('Unclosed Builder container.');
  };
  const spans: BodySpan[] = [];
  let diagnostic: string | null = null;
  while (cursor < source.length) {
    const next = marker(source, cursor);
    if (next < 0) { spans.push(html(cursor, source.length)); break; }
    if (next > cursor) spans.push(html(cursor, next));
    cursor = opening = next;
    try {
      if (source.startsWith('<!-- /od:', next)) throw new Error('Stray Builder boundary.');
      spans.push(block(1));
    } catch (error) {
      const code = error instanceof Error ? error.message : 'Invalid Builder header.';
      issue = { code, offset: code === 'Unclosed Builder container.' ? opening : cursor, opening };
      spans.push({ kind: 'opaque', start: next, end: source.length, raw: source.slice(next) });
      diagnostic = code;
      break;
    }
  }
  return { source, spans, diagnostic, issue };
}
export function blockNode(span: BlockSpan, children: BlockNode[] = []): BlockNode {
  return { id: span.payload.id, block_id: span.blockId, props: structuredClone(span.payload.props ?? {}),
    ...(span.payload.meta ? { meta: structuredClone(span.payload.meta) } : {}), children };
}
export function textBlockSource(node: BlockNode): string {
  const props = { ...node.props }; const content = props.content;
  delete props.content;
  return `<!-- od:core/text ${commentJson({ id: node.id, ...(Object.keys(props).length ? { props } : {}), ...(node.meta ? { meta: node.meta } : {}) })} -->\n${content ?? ''}\n<!-- /od:core/text -->`;
}
export function sourceIdentity(document: BuilderDocument): string[] {
  const ids: string[] = [];
  const walk = (nodes: BlockNode[]) => nodes.forEach(node => { ids.push(node.id); walk(node.children ?? []); });
  walk(document.blocks); return ids;
}

// Free HTML occupies one slot regardless of the Text chunks that Studio will
// create. Explicit block IDs are never synthesized from the visual position.
export function policyProjection(source: string) {
  const parsed = parseMixedBody(source);
  if (parsed.diagnostic) throw new Error(parsed.diagnostic);
  const walk = (spans: BodySpan[]): BlockNode[] => spans.flatMap(span => {
    if (span.kind !== 'block') return span.raw.trim()
      ? [{ id: '@html', block_id: 'core/text', props: { content: span.raw } }] : [];
    const node = blockNode(span, walk(span.children));
    if (span.inner) node.props = { ...node.props, content: source.slice(span.inner.start, span.inner.end) };
    return [node];
  });
  return { schema_version: 1, blocks: walk(parsed.spans) };
}
