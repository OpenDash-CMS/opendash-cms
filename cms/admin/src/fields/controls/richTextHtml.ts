import { canonicalRichImage } from './richTextMedia.ts';
function escapeText(raw: string): string {
  return raw
    .replaceAll('&', '&amp;')
    .replaceAll('<', '&lt;')
    .replaceAll('>', '&gt;')
    .replaceAll('"', '&quot;');
}

function isSafeLinkHref(raw: string): boolean {
  const s = raw.trim();
  if (!s || s.length > 2048 || /[\s\0\x01-\x1f\x7f]/.test(s)) return false;
  if (s === '#' || /^#[a-zA-Z0-9_-]{1,128}$/.test(s)) return true;
  if (s.startsWith('/') && !s.startsWith('//') && !s.includes('\\') && !s.includes('..')) return true;
  const lower = s.toLowerCase();
  if (lower.startsWith('mailto:') || lower.startsWith('tel:')) return s.length > 5;
  return lower.startsWith('http://') || lower.startsWith('https://');
}

function serializeChildNodes(node: Node, insideBlock: boolean): string {
  if (node.nodeType === Node.TEXT_NODE) {
    return escapeText(node.textContent ?? '');
  }
  if (node.nodeType !== Node.ELEMENT_NODE) return '';
  const el = node as HTMLElement;
  const tag = el.tagName.toLowerCase();
  if (tag === 'br' || tag === 'hr') return `<${tag}>`;
  if (tag === 'img') {
    const source = el.getAttribute('src') ?? '';
    const id = canonicalRichImage(source, el.getAttribute('data-od-media-id'));
    if (!id) return '';
    return `<img src="/media/${id}/file" data-od-media-id="${id}" alt="${escapeText((el.getAttribute('alt') ?? '').slice(0, 300))}">`;
  }
  if (['script', 'style', 'iframe', 'object', 'svg', 'math', 'template'].includes(tag)) return '';

  const mapped = tag === 'b' ? 'strong' : tag === 'i' ? 'em' : tag === 'strike' ? 's' : tag;
  const isBlockTag = mapped === 'p' || mapped === 'blockquote' || mapped === 'ul' || mapped === 'ol' || mapped === 'li';
  const inner = Array.from(el.childNodes)
    .map(child => serializeChildNodes(child, insideBlock || isBlockTag))
    .join('');

  if (mapped === 'div') {
    const clean = inner.trim();
    if (!clean) return '';
    return insideBlock ? clean : `<p>${clean}</p>`;
  }
  if (mapped === 'a') {
    const href = el.getAttribute('href') ?? '';
    if (!isSafeLinkHref(href)) return inner;
    return `<a href="${escapeText(href.trim())}" rel="noopener noreferrer">${inner}</a>`;
  }
  if (['strong', 'em', 'u', 'p', 'ul', 'ol', 'li', 'blockquote', 'h2', 'h3', 'h4', 's', 'del', 'code', 'pre', 'table', 'thead', 'tbody', 'tr', 'th', 'td'].includes(mapped)) {
    if ((mapped === 'p' || mapped === 'blockquote') && !inner.trim()) return '';
    return `<${mapped}>${inner}</${mapped}>`;
  }
  return inner;
}

export function serializeCleanRichHtml(root: HTMLElement): string {
  const parts: string[] = [];
  let inlineBuffer = '';
  const flushInline = () => {
    const trimmed = inlineBuffer.trim();
    if (trimmed) parts.push(`<p>${trimmed}</p>`);
    inlineBuffer = '';
  };

  for (const child of Array.from(root.childNodes)) {
    if (child.nodeType === Node.TEXT_NODE) {
      inlineBuffer += escapeText(child.textContent ?? '');
      continue;
    }
    if (child.nodeType !== Node.ELEMENT_NODE) continue;
    const tag = (child as HTMLElement).tagName.toLowerCase();
    if (['p', 'div', 'ul', 'ol', 'blockquote', 'h2', 'h3', 'h4', 'pre', 'table', 'hr'].includes(tag)) {
      flushInline();
      const serialized = serializeChildNodes(child, false);
      if (serialized) parts.push(serialized);
    } else {
      inlineBuffer += serializeChildNodes(child, true);
    }
  }
  flushInline();
  return parts.join('');
}

export interface RichTextSanitizeOptions {
  unfiltered?: boolean;
}

export function sanitizeRichHtmlForVisual(value: string, opts?: RichTextSanitizeOptions): string {
  if (opts?.unfiltered) {
    return value.replaceAll('src="/media/', 'src="/api/admin/media/');
  }
  const root = document.createElement('div');
  const parsed = new DOMParser().parseFromString(value, 'text/html');
  root.append(...Array.from(parsed.body.childNodes));
  return serializeCleanRichHtml(root).replaceAll('src="/media/', 'src="/api/admin/media/');
}

export function stripRichHtmlToPreview(html: string): string {
  if (!html) return '';
  if (typeof DOMParser !== 'undefined') {
    try {
      const doc = new DOMParser().parseFromString(html, 'text/html');
      return (doc.body.textContent ?? '').replace(/\s+/g, ' ').trim();
    } catch {
      // Fallback below if parser unavailable
    }
  }
  return html.replace(/<[^>]+>/g, ' ').replace(/\s+/g, ' ').trim();
}

// Editors flush synchronously before save/navigation so the final keystroke is included.
const flushers = new Set<() => boolean>();
export function registerRichTextFlush(flush: () => boolean): () => void {
  flushers.add(flush);
  return () => { flushers.delete(flush); };
}
export function flushRichTextEditors(): boolean {
  let valid = true;
  for (const flush of flushers) if (!flush()) valid = false;
  return valid;
}
export function cleanRichText(html: string, opts?: RichTextSanitizeOptions): string {
  if (opts?.unfiltered) {
    return html.replaceAll('src="/api/admin/media/', 'src="/media/');
  }
  const parsed = new DOMParser().parseFromString(html, 'text/html');
  return serializeCleanRichHtml(parsed.body);
}
