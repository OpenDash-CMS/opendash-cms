import { metadataLabel } from '../../i18n/metadata.ts';
import type { BlockCatalogItemDto } from '../../types.ts';
import { cleanRichText, sanitizeRichHtmlForVisual } from '../../fields/controls/richTextHtml.ts';
import { resolveRichTextMedia } from '../../fields/controls/richTextMedia.ts';
import { buildBodyPreview, collectBlockText } from './bodyPreview.ts';
import type { BlockSpan } from './mixedBodyCodec.ts';

const escape = (s: string) => s.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;');

export async function createBodyCanvas(source: string, items: BlockCatalogItemDto[], view: string) {
  const { gaps, blocks } = buildBodyPreview(source);
  const catalog = new Map(items.map(item => [item.block_id, item]));
  const label = (node: BlockSpan) => {
    const item = catalog.get(node.blockId);
    return item ? metadataLabel(item.schema, 'title', item.schema.title) : node.blockId;
  };
  // DOM tree construction detects HTML wrappers spanning a Studio boundary.
  const nonce = crypto.randomUUID();
  const template = document.createElement('template');
  template.innerHTML = gaps.map(g => g.raw).join('<!--' + nonce + '-->');
  if (Array.from(template.content.childNodes).filter(n => n.nodeType === 8 && n.nodeValue === nonce).length !== blocks.length) {
    throw new Error('boundary');
  }
  for (const gap of gaps) if (gap.raw.includes('/uploads/')) await resolveRichTextMedia(gap.raw);
  const keys: string[] = [];
  const html = gaps.map(({ raw }, index) => {
    const key = nonce + '-' + index;
    keys.push(key);
    const content = sanitizeRichHtmlForVisual(raw);
    const slot = '<div class="od-builder-editable od-gap" data-od-slot="' + key + '" contenteditable="true">' +
      (content || '<p><br></p>') + '</div>';
    const block = blocks[index];
    if (!block) return slot;
    const body = collectBlockText(block, source, catalog, label);
    const title = label(block);
    return slot + '<div class="od-builder-protected od-summary" data-od-shell="' + key + '" contenteditable="false">' +
      '<div class="od-builder-label"><span>Studio · ' + escape(title) + '</span>' +
      '<button type="button" class="od-source">' + escape(view) + '</button></div>' +
      (body === title ? '' : '<div class="od-summary-text">' + escape(body).replaceAll('\n', '<br>') + '</div>') + '</div>';
  }).join('');

  function regions(root: HTMLElement) {
    const children = Array.from(root.childNodes).filter(n => n.nodeType !== 3 || n.textContent?.trim());
    if (children.length !== keys.length + blocks.length ||
        root.querySelectorAll('[data-od-slot],[data-od-shell]').length !== children.length ||
        children.some((n, i) => n.nodeType !== 1 || (n as Element).getAttribute(i % 2 ? 'data-od-shell' : 'data-od-slot') !== keys[Math.floor(i / 2)])) {
      throw new Error('structure');
    }
    return keys.map((_, i) => children[i * 2] as HTMLElement);
  }
  function capture(root: HTMLElement) {
    return regions(root).map(el => cleanRichText(el.innerHTML));
  }
  let baseline: string[] = [];
  return {
    html,
    onlyBlocks: blocks.length > 0 && gaps.every(g => !g.raw.trim()),
    bind(root: HTMLElement) { baseline = capture(root); },
    index(key: string) { return keys.indexOf(key); },
    read(root: HTMLElement) {
      const current = capture(root);
      if (baseline.length !== current.length) throw new Error('unbound');
      return gaps.map((gap, i) => {
        const block = blocks[i];
        // TinyMCE normalizes whitespace outside paragraphs. Keep the source
        // separators around an edited region, including CRLF before a marker.
        let raw = gap.raw;
        if (baseline[i] !== current[i]) {
          const leading = raw.length - raw.trimStart().length;
          const trailing = Math.max(leading, raw.trimEnd().length);
          raw = raw.slice(0, leading) + current[i] + raw.slice(trailing);
        }
        return raw + (block ? source.slice(block.start, block.end) : '');
      }).join('');
    },
  };
}
