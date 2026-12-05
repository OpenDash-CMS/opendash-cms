import { metadataLabel } from '../../i18n/metadata.ts';
import { resolveRichTextMedia } from '../../fields/controls/richTextMedia.ts';
import type { FieldSpec } from '../../fields/types.ts';
import type { BlockCatalogItemDto } from '../../types.ts';
import { sanitizeRichHtmlForVisual, cleanRichText, stripRichHtmlToPreview, type RichTextSanitizeOptions } from '../../fields/controls/richTextHtml.ts';
import { acceptsText, htmlTextNodes } from './mixedBodyHtml.ts';
import { BLOCK_BODY_BYTES, commentJson, parseMixedBody, textBlockSource, TEXT_CHARS, type BlockSpan, type BodySpan } from './mixedBodyCodec.ts';

export interface BodySlot {
  token: string; label: string; labelSource?: { object: object; key: string }; labelKey?: "content" | "text" | "add"; parent: string | null; original: string; baseline: string;
  start: number; end: number; block?: BlockSpan; path?: (string | number)[];
  prepared?: { value: string; source: string }; insertion: boolean; maxBytes: number; value: string;
}
export interface BodyProjection {
  source: string; html: string; slots: BodySlot[]; diagnostic: string | null;
  shells: { token: string; parent: string | null; labelSource?: { object: object; key: string; raw: string }; labelKey?: "preserved" | "html" }[]; usedIds: Set<string>;
}
const escape = (s: string) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/"/g, '&quot;');
function slotHtml(html: string, opts?: RichTextSanitizeOptions): string {
  const clean = cleanRichText(html, opts);
  if (opts?.unfiltered) return clean.trim() ? clean : '';
  return !stripRichHtmlToPreview(clean) && !/<(?:img|hr|table)\b/i.test(clean) ? '' : clean;
}
const active = (item?: BlockCatalogItemDto) => item?.status === 'active' && item.declaration_state === 'declared';
function literal(value: unknown): value is string { return typeof value === 'string' && !value.includes('{{') && !value.includes('{%'); }
function richPaths(fields: FieldSpec[], values: Record<string, unknown>, path: (string | number)[] = []): { field: FieldSpec; path: (string | number)[]; value: string }[] {
  return fields.flatMap(field => {
    const value = values[field.key] ?? field.default; const next = [...path, field.key];
    if (field.type === 'richtext' && !field.responsive && literal(value)) return [{ field, path: next, value }];
    if (field.type === 'group' && value && typeof value === 'object' && !Array.isArray(value)) return richPaths(field.fields ?? [], value as Record<string, unknown>, next);
    if (field.type === 'repeater' && Array.isArray(value)) return value.flatMap((row, i) => row && typeof row === 'object' && !Array.isArray(row) ? richPaths(field.fields ?? [], row, [...next, i]) : []);
    return [];
  });
}
export function projectMixedBody(source: string, catalog: BlockCatalogItemDto[], opts?: RichTextSanitizeOptions): BodyProjection {
  const parsed = parseMixedBody(source);
  const result: BodyProjection = { source, html: '', slots: [], shells: [], diagnostic: parsed.diagnostic, usedIds: new Set() };
  const nonce = crypto.randomUUID().replace(/-/g, '');
  let sequence = 0;
  const token = () => `${nonce}-${++sequence}`;
  const slot = (html: string, start: number, end: number, parent: string | null, label: string, options: Partial<BodySlot> = {}) => {
    const key = token();
    result.slots.push({ token: key, label, parent, original: html, baseline: slotHtml(html, opts), value: html, start, end, insertion: false, maxBytes: 4_194_304, ...options });
    return `<div data-od-slot="${key}" class="od-builder-editable${options.insertion ? ' od-builder-insertion' : ''}" contenteditable="true">${sanitizeRichHtmlForVisual(html, opts) || '<p><br></p>'}</div>`;
  };
  const walk = (spans: BodySpan[], parent: string | null, canInsert: boolean, start: number, end: number, allowed = true): string => {
    const parts: string[] = [];
    if (canInsert && allowed) parts.push(slot('', start, start, parent, 'Add text', { insertion: true, labelKey: 'add', maxBytes: BLOCK_BODY_BYTES }));
    for (const span of spans) {
      if (span.kind === 'html') {
        if (span.raw.trim()) {
          if (canInsert && allowed) parts.push(slot(span.raw, span.start, span.end, parent, 'Text', { labelKey: 'text', maxBytes: BLOCK_BODY_BYTES }));
          else parts.push(protectedRegion('HTML', [], parent));
        }
      } else if (span.kind === 'opaque') parts.push(protectedRegion('Preserved Builder region', [], parent));
      else {
        result.usedIds.add(span.payload.id);
        const item = catalog.find(entry => entry.block_id === span.blockId);
        const enabled = allowed && (active(item) || (!catalog.length && span.blockId === 'core/text'));
        const shell = token(); result.shells.push({ token: shell, parent, labelSource: item ? { object: item.schema, key: 'title', raw: item.schema.title } : undefined });
        const inner: string[] = [];
        if (enabled && span.inner && Array.from(source.slice(span.inner.start, span.inner.end)).length <= TEXT_CHARS) {
          inner.push(slot(source.slice(span.inner.start, span.inner.end), span.inner.start, span.inner.end, shell, item?.schema.title ?? 'Text', { block: span, labelSource: item ? { object: item.schema, key: 'title' } : undefined, labelKey: item ? undefined : 'text' }));
        } else if (enabled && !span.inner) {
          for (const entry of richPaths(item?.schema.fields ?? (span.blockId === 'core/text' ? [{ type: 'richtext', key: 'content', label: 'Content' }] : []), span.payload.props ?? {})) {
            inner.push(slot(entry.value, span.start, span.headerEnd, shell, entry.field.label, { block: span, path: entry.path, maxBytes: entry.field.max_bytes ?? 4_194_304, labelSource: item ? { object: entry.field, key: 'label' } : undefined, labelKey: item ? undefined : 'content' }));
          }
        }
        if (span.children.length) inner.push(walk(span.children, shell, acceptsText(item), span.headerEnd, span.closeStart, enabled));
        else if (enabled && acceptsText(item)) inner.push(slot('', span.headerEnd, span.headerEnd, shell, 'Add text', { insertion: true, labelKey: 'add' }));
        parts.push(`<div data-od-shell="${shell}" class="od-builder-protected" contenteditable="false"><div class="od-builder-label">${escape(item?.schema.title ?? span.blockId)}</div>${inner.join('')}</div>`);
      }
      if (canInsert && allowed) parts.push(slot('', span.end, span.end, parent, 'Add text', { insertion: true, labelKey: 'add', maxBytes: BLOCK_BODY_BYTES }));
    }
    if (!spans.length && canInsert && allowed && start !== end) parts.push(slot(source.slice(start, end), start, end, parent, 'Text', { labelKey: 'text' }));
    return parts.join('');
  };
  const protectedRegion = (label: string, _children: never[], parent: string | null) => {
    const key = token(); result.shells.push({ token: key, parent, labelKey: label === 'HTML' ? 'html' : 'preserved' });
    return `<div data-od-shell="${key}" contenteditable="false" class="od-builder-protected"><span class="od-builder-label">${escape(label)}</span></div>`;
  };
  result.html = walk(parsed.spans, null, true, 0, source.length);
  return result;
}
function nearestShell(el: Element): string | null { return el.parentElement?.closest('[data-od-shell]')?.getAttribute('data-od-shell') ?? null; }
function elements(root: HTMLElement, attribute: string): Element[] { return Array.from(root.querySelectorAll(`[${attribute}]`)); }
export function bindProjection(projection: BodyProjection, root: HTMLElement, opts?: RichTextSanitizeOptions): void {
  verifyProjection(projection, root);
  for (const slot of projection.slots) slot.baseline = slotHtml(root.querySelector(`[data-od-slot="${slot.token}"]`)!.innerHTML, opts);
}
export function verifyProjection(projection: BodyProjection, root: HTMLElement): void {
  const shells = elements(root, 'data-od-shell'); const slots = elements(root, 'data-od-slot');
  if (shells.length !== projection.shells.length || slots.length !== projection.slots.length) throw new Error('Builder structure was changed. Undo the last edit to preserve your blocks.');
  const verify = (list: Element[], expected: { token: string; parent: string | null }[], attr: string) => list.forEach((el, index) => {
    if (el.getAttribute(attr) !== expected[index].token || nearestShell(el) !== expected[index].parent) throw new Error('Builder structure was changed. Undo the last edit to preserve your blocks.');
  });
  verify(shells, projection.shells, 'data-od-shell'); verify(slots, projection.slots, 'data-od-slot');
  for (const el of Array.from(root.children)) {
    if (!el.hasAttribute('data-od-slot') && !el.hasAttribute('data-od-shell')) throw new Error('Add text inside an editable text region.');
  }
  for (const shell of shells) for (const child of Array.from(shell.children)) {
    if (!child.hasAttribute('data-od-slot') && !child.hasAttribute('data-od-shell') && child.className !== 'od-builder-label') throw new Error('Add text inside an editable text region.');
  }
}
export function extractMixedBody(projection: BodyProjection, root: HTMLElement, opts?: RichTextSanitizeOptions): string {
  verifyProjection(projection, root);
  const patches: { start: number; end: number; value: string }[] = [];
  const headers = new Map<BlockSpan, Record<string, unknown>>();
  for (const slot of projection.slots) {
    const el = root.querySelector(`[data-od-slot="${slot.token}"]`)!;
    const value = slotHtml(el.innerHTML, opts);
    if (value === slot.baseline) continue;
    if (new TextEncoder().encode(value).length > slot.maxBytes) throw new Error('Text exceeds its allowed size.');
    if (slot.block?.inner && Array.from(value).length > TEXT_CHARS) throw new Error('Text block exceeds 4,194,304 characters. Split it in Studio.');
    slot.value = value;
    if (slot.path && slot.block) {
      let props = headers.get(slot.block);
      if (!props) { props = structuredClone(slot.block.payload.props ?? {}); headers.set(slot.block, props); }
      let object: unknown = props;
      for (const key of slot.path.slice(0, -1)) object = (object as Record<string | number, unknown>)[key];
      (object as Record<string | number, unknown>)[slot.path[slot.path.length - 1]] = value;
    } else {
      const needsWrap = Array.from(value).length > TEXT_CHARS || new TextEncoder().encode(value).length > 4_194_304;
      if (needsWrap && slot.prepared?.value !== value) {
        slot.prepared = { value, source: htmlTextNodes(value, projection.usedIds).map(textBlockSource).join('\n') };
      }
      const replacement = needsWrap ? slot.prepared!.source : value;
      patches.push({ start: slot.start, end: slot.end, value: replacement });
    }
  }
  for (const [block, props] of headers) {
    const header = projection.source.slice(block.start, block.headerEnd);
    patches.push({ start: block.start, end: block.headerEnd, value: `<!-- od:${block.blockId} ${commentJson({ ...block.payload, props })}${header.slice(0, -3).trimEnd().endsWith('/') ? ' /' : ''}-->` });
  }
  // Patches refer to the original source. Multiple insertions at a boundary keep slot order.
  let result = projection.source;
  for (const patch of patches.sort((a, b) => b.start - a.start || b.end - a.end)) result = result.slice(0, patch.start) + patch.value + result.slice(patch.end);
  if (new TextEncoder().encode(result).length > BLOCK_BODY_BYTES) throw new Error('Body exceeds 8 MiB.');
  return result;
}

export async function resolveMixedBodyMedia(source: string): Promise<void> {
  const parsed = parseMixedBody(source);
  const strings = new Set<string>();
  const values = (value: unknown) => {
    if (typeof value === 'string' && value.includes('/uploads/')) strings.add(value);
    else if (value && typeof value === 'object') Object.values(value).forEach(values);
  };
  const walk = (spans: BodySpan[]) => spans.forEach(span => {
    if (span.kind === 'html') strings.add(span.raw);
    else if (span.kind === 'block') {
      if (span.inner) strings.add(source.slice(span.inner.start, span.inner.end));
      values(span.payload.props); walk(span.children);
    }
  });
  walk(parsed.spans);
  for (const html of strings) await resolveRichTextMedia(html);
}

export type ProjectionLabels = Record<'content' | 'text' | 'add' | 'preserved' | 'html', string>;
export function bodySlotLabel(slot: BodySlot, labels: ProjectionLabels): string {
  if (slot.labelSource) return metadataLabel(slot.labelSource.object, slot.labelSource.key, slot.label);
  return slot.labelKey ? labels[slot.labelKey] : slot.label;
}
/** Update protected captions only; never touch editable slots, token identity or pending HTML. */
export function refreshProjectionLabels(projection: BodyProjection, root: HTMLElement, labels: ProjectionLabels): void {
  for (const shell of projection.shells) {
    const element = root.querySelector(`[data-od-shell="${shell.token}"]`)?.querySelector(':scope > .od-builder-label');
    if (element && shell.labelSource) element.textContent = metadataLabel(shell.labelSource.object, shell.labelSource.key, shell.labelSource.raw);
    else if (element && shell.labelKey) element.textContent = labels[shell.labelKey];
  }
}
