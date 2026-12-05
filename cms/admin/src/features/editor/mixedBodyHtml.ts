import { newNodeId, type BlockNode, type BuilderDocument } from '../../builder/document.ts';
import type { BlockCatalogItemDto } from '../../types.ts';
import { cleanRichText, type RichTextSanitizeOptions } from '../../fields/controls/richTextHtml.ts';
import { blockNode, parseMixedBody, TEXT_CHARS, type BodySpan } from './mixedBodyCodec.ts';

const chars = (html: string) => Array.from(html).length;
const bytes = (html: string) => new TextEncoder().encode(html).length;
const fits = (html: string) => chars(html) <= TEXT_CHARS && bytes(html) <= 4_194_304;
/** Split only DOM-safe fragments; preserve ancestors when splitting long text. */
export function splitTextHtml(html: string): string[] {
  if (fits(html)) return [html];
  const body = new DOMParser().parseFromString(html, 'text/html').body;
  const divide = (node: Node, prefix = '', suffix = ''): string[] => {
    const raw = node.nodeType === Node.TEXT_NODE
      ? (node.textContent ?? '').replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;')
      : (node as Element).outerHTML;
    if (fits(prefix + raw + suffix)) return [prefix + raw + suffix];
    if (node.nodeType === Node.TEXT_NODE) {
      const points = Array.from(node.textContent ?? ''); const pieces: string[] = [];
      let current = ''; let size = 0; let byteSize = 0;
      const available = TEXT_CHARS - chars(prefix + suffix);
      const availableBytes = 4_194_304 - bytes(prefix + suffix);
      for (const point of points) {
        const escaped = point.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
        if (size + chars(escaped) > available || byteSize + bytes(escaped) > availableBytes) {
          if (!current) throw new Error('HTML element exceeds the Text block limit.');
          pieces.push(prefix + current + suffix); current = ''; size = 0; byteSize = 0;
        }
        current += escaped; size += chars(escaped); byteSize += bytes(escaped);
      }
      if (current) pieces.push(prefix + current + suffix);
      return pieces;
    }
    const el = node as HTMLElement;
    if (!el.childNodes.length || el.id || el.querySelector('[id]') || ['table', 'pre'].includes(el.tagName.toLowerCase())) {
      throw new Error('HTML element exceeds the Text block limit. Split this element before opening Builder.');
    }
    const shell = el.cloneNode(false) as HTMLElement;
    const outer = shell.outerHTML;
    const opening = outer.slice(0, outer.indexOf('>') + 1);
    const closing = `</${el.tagName.toLowerCase()}>`;
    return Array.from(el.childNodes).flatMap(child => divide(child, prefix + opening, closing + suffix));
  };
  const pieces = Array.from(body.childNodes).flatMap(node => divide(node));
  if (!pieces.length || pieces.some(piece => !fits(piece))) throw new Error('Could not safely prepare Text blocks.');
  return pieces;
}
export function htmlTextNodes(html: string, used: Set<string>): BlockNode[] {
  if (!html.trim()) return [];
  return splitTextHtml(html).map(content => {
    const id = newNodeId('core/text', used); used.add(id);
    return { id, block_id: 'core/text', props: { content }, children: [] };
  });
}
export function acceptsText(item?: BlockCatalogItemDto): boolean {
  if (!item || item.status !== 'active' || item.declaration_state !== 'declared' || !item.schema.supports_children) return false;
  const patterns = item.schema.allowed_children;
  if (!patterns?.length) return true;
  const match = (pattern: string) => pattern === '*' || pattern === 'core/*' || pattern === 'core/text';
  return !patterns.some(p => p.startsWith('!') && match(p.slice(1))) && patterns.some(p => !p.startsWith('!') && match(p));
}
/** Use authoritative raw body rather than the server's already chunked GET document. */
export function prepareBodyForStudio(source: string, catalog: BlockCatalogItemDto[]): BuilderDocument {
  const parsed = parseMixedBody(source);
  if (parsed.diagnostic) throw new Error(parsed.diagnostic);
  const used = new Set<string>();
  const collect = (spans: BodySpan[]) => spans.forEach(span => { if (span.kind === 'block') { used.add(span.payload.id); collect(span.children); } });
  collect(parsed.spans);
  const walk = (spans: BodySpan[], canInsert: boolean): BlockNode[] => spans.flatMap(span => {
    if (span.kind !== 'block') {
      if (!span.raw.trim()) return [];
      if (!canInsert) throw new Error('HTML is inside a restricted Builder container. Move it to a Text-compatible position.');
      return htmlTextNodes(span.raw, used);
    }
    const node = blockNode(span);
    if (span.inner) {
      const content = source.slice(span.inner.start, span.inner.end);
      if (!fits(content)) throw new Error('Existing Text block exceeds its limit. Original source is retained.');
      node.props = { ...node.props, content };
    } else node.children = walk(span.children, acceptsText(catalog.find(item => item.block_id === span.blockId)));
    return [node];
  });
  return { schema_version: 1, blocks: walk(parsed.spans, true) };
}
export function safeEditedHtml(value: string, opts?: RichTextSanitizeOptions): string {
  // Block comments and projection identities are never imported from HTML paste/source.
  return cleanRichText(value, opts);
}
