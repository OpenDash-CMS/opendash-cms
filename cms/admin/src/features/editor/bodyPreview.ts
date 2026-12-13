import type { BlockSpan, BodySpan } from './mixedBodyCodec.ts';
import { parseMixedBody } from './mixedBodyCodec.ts';
import type { BlockCatalogItemDto } from '../../types.ts';
import type { FieldSpec } from '../../fields/types.ts';

export function inspectBody(source: string) {
  try { return parseMixedBody(source); }
  catch {
    const diagnostic = 'Body exceeds 8 MiB.';
    return { source, spans: [], diagnostic, issue: { code: diagnostic, offset: 0, opening: 0 } };
  }
}

export function blockIds(spans: BodySpan[]): Set<string> {
  const ids = new Set<string>();
  function visit(nodes: BodySpan[]) {
    for (const node of nodes) if (node.kind === 'block') {
      ids.add(node.payload.id);
      visit(node.children);
    }
  }
  visit(spans);
  return ids;
}

// Parse into inert template contents. Only plain strings leave this function.
function text(html: string) {
  const template = document.createElement('template');
  template.innerHTML = html;
  const root = template.content;
  root.querySelectorAll('script,style,iframe,object,embed,svg,template,noscript').forEach(node => node.remove());
  root.querySelectorAll('br,p,div,li,h1,h2,h3,h4,h5,h6,tr').forEach(node => node.after('\n'));
  return (root.textContent ?? '').replace(/[ \t]+/g, ' ').replace(/\s*\n\s*/g, '\n').trim();
}

export function collectBlockText(span: BlockSpan, source: string, catalog: Map<string, BlockCatalogItemDto>, label: (span: BlockSpan) => string) {
  const lines: string[] = [];
  const add = (value: unknown, rich = false) => {
    if (typeof value !== 'string' || /{{|{%/.test(value)) return;
    const line = rich ? text(value) : value.trim();
    if (line) lines.push(line);
  };
  function richFields(fields: FieldSpec[], props: Record<string, unknown>) {
    for (const field of fields) {
      const value = props[field.key];
      if (field.type === 'richtext') add(value, true);
      if (field.type === 'group' || field.type === 'repeater') {
        for (const row of Array.isArray(value) ? value : [value]) {
          if (row && typeof row === 'object') richFields(field.fields ?? [], row as Record<string, unknown>);
        }
      }
    }
  }
  function walk(node: BlockSpan) {
    const count = lines.length;
    const props = node.payload.props ?? {};
    const item = catalog.get(node.blockId);
    switch (node.blockId) {
      case 'core/text': add(node.inner ? source.slice(node.inner.start, node.inner.end) : props.content, true); break;
      case 'core/heading': add(props.text); break;
      case 'core/button': add((props.cta as {label?: string} | undefined)?.label); break;
      case 'core/image': add(props.alt); break;
      case 'core/contact-form': add(props.submit_label); break;
      default: richFields(item?.schema.fields ?? [], props);
    }
    for (const child of node.children) {
      if (child.kind === 'html' && child.raw.trim()) add(child.raw, true);
      if (child.kind === 'block') walk(child);
    }
    if (lines.length === count) lines.push(label(node));
  }
  walk(span);
  return lines.join('\n');
}

// Each gap between two root blocks gets exactly one editable region.
export function buildBodyPreview(source: string) {
  const parsed = inspectBody(source);
  const blocks = parsed.spans.filter((s): s is BlockSpan => s.kind === 'block');
  const gaps = Array.from({ length: blocks.length + 1 }, (_, i) => {
    const start = blocks[i - 1]?.end ?? 0;
    const end = blocks[i]?.start ?? source.length;
    return { start, end, raw: source.slice(start, end) };
  });
  return { ...parsed, blocks, gaps };
}
