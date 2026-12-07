import type { TextDiffResult } from '../../api/revisions.ts';
import { __ } from '../../i18n/index.tsx';

function decodeBasicEntities(text: string): string {
  return text
    .replaceAll('&nbsp;', ' ')
    .replaceAll('&amp;', '&')
    .replaceAll('&lt;', '<')
    .replaceAll('&gt;', '>')
    .replaceAll('&quot;', '"')
    .replaceAll('&#39;', "'");
}

/** Strip OpenDash block boundary comments and HTML tags into readable plain text. */
export function stripHtmlAndBlockMarkers(raw: string): string {
  if (!raw) return '';
  const withoutComments = raw.replace(/<!--[\s\S]*?-->/g, ' ');
  const withoutTags = withoutComments.replace(/<[^>]+>/g, ' ');
  return decodeBasicEntities(withoutTags).replace(/\s+/g, ' ').trim();
}

function summarizeBuilderBlockNode(node: unknown): string {
  if (!node || typeof node !== 'object') return '';
  const rec = node as Record<string, unknown>;
  const blockId = typeof rec.block_id === 'string' ? rec.block_id.replace(/^core\//, '') : '';
  const meta = rec.meta && typeof rec.meta === 'object' ? (rec.meta as Record<string, unknown>) : null;
  const props = rec.props && typeof rec.props === 'object' ? (rec.props as Record<string, unknown>) : null;
  const title =
    (meta && typeof meta.name === 'string' && meta.name.trim()) ||
    (props && typeof props.title === 'string' && props.title.trim()) ||
    (props && typeof props.label === 'string' && props.label.trim()) ||
    '';
  const textSnippet =
    props && typeof props.content === 'string' ? stripHtmlAndBlockMarkers(props.content) : '';
  const children = Array.isArray(rec.children)
    ? rec.children.map(summarizeBuilderBlockNode).filter(Boolean)
    : [];
  const head = [blockId, title].filter(Boolean).join(': ');
  const parts = [head, textSnippet.slice(0, 120), children.join(' · ')].filter(Boolean);
  return parts.join(' — ');
}

/** Convert raw HTML, OpenDash block markers, or Builder JSON into human-readable summary text. */
export function humanizeBuilderValue(val: unknown): string {
  if (val === undefined || val === null) return '';
  if (typeof val === 'boolean') return val ? __('Yes') : __('No');
  if (typeof val === 'number') return String(val);
  if (typeof val === 'string') {
    const trimmed = val.trim();
    if (!trimmed) return '';
    if (trimmed.startsWith('{') || trimmed.startsWith('[')) {
      try {
        return humanizeBuilderValue(JSON.parse(trimmed));
      } catch {
        /* keep text */
      }
    }
    if (trimmed.includes('<!-- od:') || /<[a-zA-Z!/][^>]*>/.test(trimmed)) {
      const text = stripHtmlAndBlockMarkers(trimmed);
      return text || __('(Formatted content)');
    }
    return trimmed;
  }
  if (Array.isArray(val)) {
    if (!val.length) return '';
    return val
      .map(item => {
        if (item && typeof item === 'object') {
          const r = item as Record<string, unknown>;
          if (typeof r.name === 'string') return r.name;
          if (typeof r.title === 'string') return r.title;
          if (typeof r.label === 'string') return r.label;
        }
        return humanizeBuilderValue(item);
      })
      .filter(Boolean)
      .join(', ');
  }
  if (typeof val === 'object') {
    const rec = val as Record<string, unknown>;
    if (Array.isArray(rec.blocks)) {
      const summarized = rec.blocks.map(summarizeBuilderBlockNode).filter(Boolean);
      return summarized.length
        ? summarized.join('\n')
        : __('{{count}} builder block(s)', { count: rec.blocks.length });
    }
    const pairs = Object.entries(rec)
      .filter(([, v]) => v !== undefined && v !== null && v !== '' && v !== false)
      .map(([k, v]) =>
        v === true ? formatHumanDiffFieldLabel(k) : `${formatHumanDiffFieldLabel(k)}: ${humanizeBuilderValue(v)}`,
      );
    return pairs.join(' · ');
  }
  return String(val);
}

/** Map internal field/SEO keys to human-readable localized labels. */
export function formatHumanDiffFieldLabel(key: string, fallbackLabel?: string): string {
  switch (key) {
    case 'title':
      return __('Title');
    case 'slug':
      return __('Slug');
    case 'body':
      return __('Body content');
    case 'excerpt':
      return __('Excerpt');
    case 'featured_image':
      return __('Featured image');
    case 'publication_status':
      return __('Publication status');
    case 'published_at':
      return __('Publication date');
    case 'parent_id':
      return __('Parent');
    case 'menu_order':
      return __('Menu order');
    case 'custom_path':
      return __('Custom URL path');
    case 'content_mode':
      return __('Editing mode');
    case 'page_layout_key':
      return __('Page layout');
    case 'custom_template_key':
      return __('Custom template');
    case 'og_image_id':
      return __('Social image');
    case 'canonical_url':
      return __('Canonical URL');
    case 'noindex':
      return __('Hide from search engines (noindex)');
    case 'nofollow':
      return __('Nofollow links');
    case 'nosnippet':
      return __('Disable search snippet');
    case 'max_image_preview':
      return __('Maximum image preview');
    case 'focus_keywords':
      return __('Focus keywords');
    case 'robots':
      return __('Search indexing rules');
    case 'description':
      return __('Description');
    default:
      if (fallbackLabel && fallbackLabel.trim()) return fallbackLabel;
      return key.replace(/_/g, ' ').replace(/\b\w/g, ch => ch.toUpperCase());
  }
}

/** Format scalar or structured field values for non-technical revision readers. */
export function formatHumanRevisionScalar(val: unknown, emptyLabel = __('(empty)')): string {
  if (val === undefined || val === null || val === '') return emptyLabel;
  if (val === 'draft') return __('Draft');
  if (val === 'published') return __('Published');
  if (val === 'editor') return __('Content Editor');
  if (val === 'builder') return __('Visual Studio');
  if (typeof val === 'boolean') return val ? __('Yes') : __('No');
  const text = humanizeBuilderValue(val);
  return text || emptyLabel;
}

/** Strip block/HTML markup from diff lines for readable comparison while retaining actual text edits. */
export function normalizeHumanDiffLines(diff: TextDiffResult): TextDiffResult {
  const hunks = diff.hunks
    .map(hunk => {
      const lines = hunk.lines
        .map(line => {
          const clean = stripHtmlAndBlockMarkers(line.text);
          if (!clean && (line.text.includes('<!--') || /<[^>]+>/.test(line.text))) {
            return null;
          }
          return {
            ...line,
            text: clean || line.text,
            word_spans: clean ? undefined : line.word_spans,
          };
        })
        .filter((line): line is NonNullable<typeof line> => line !== null);
      return lines.length > 0 ? { ...hunk, lines } : null;
    })
    .filter((hunk): hunk is NonNullable<typeof hunk> => hunk !== null);
  return { ...diff, hunks };
}
