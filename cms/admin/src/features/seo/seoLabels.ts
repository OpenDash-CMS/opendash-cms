import { __, N__ } from '../../i18n/index.tsx';
export function seoReasonLabel(code: string): string {
  const labels: Record<string, string> = {
    not_found: __('Content not found'), private_target: __('Private content'), trashed: __('Content is in Trash'), unpublished: __('Content is not published'), locale_disabled: __('Locale is disabled'), provider_inactive: __('Content provider is inactive'), nonpublic_type: __('Content type is not public'), no_public_route: __('No public URL'), missing_public_origin: __('Public origin is not configured.'), site_indexing_disabled: __('Indexing disabled'), noindex: __('Effective noindex restriction'), nonself_canonical: __('Canonical points to another URL'), sitemap_scope_excluded: __('Excluded by sitemap settings'), empty_archive: __('Archive has no public content'),
  }; return labels[code] ?? code;
}
export function seoSourceLabel(source: string): string {
  if (source === 'manual') return __('Manual'); if (source.startsWith('plugin:')) return __('Plugin'); if (source.startsWith('theme:')) return __('Theme'); if (source === 'extension') return __('Theme or plugin');
  if (source.startsWith('profile:site')) return __('Site default'); if (source.startsWith('profile:home')) return __('Homepage default'); if (source.startsWith('profile:cpt')) return __('Content type default'); if (source.startsWith('profile:taxonomy')) return __('Taxonomy default'); return __('Built-in default');
}
export function seoRuleLabel(rule: string): string {
  const labels: Record<string, string> = {
    title_present: __('SEO title'), description_present: __('SEO description'), title_display_length: __('Title display length'), description_display_length: __('Description display length'), indexing: __('Indexing'), self_canonical: __('Canonical URL'), main_heading: __('Main heading'), heading_order: __('Heading order'), image_alt: __('Image descriptions'), internal_link: __('Internal links'), internal_links: __('Internal links'), keyword_title: __('Primary topic in title'), keyword_description: __('Primary topic in description'), keyword_content: __('Primary topic in content'),
  }; return labels[rule] ?? rule;
}

export function seoRulePassLabel(rule: string): string {
  const labels: Record<string, string> = {
    title_present: __('SEO title is set.'),
    description_present: __('SEO description is set.'),
    title_display_length: __('SEO title length fits search results.'),
    description_display_length: __('SEO description length fits search results.'),
    indexing: __('Search engines are allowed to index this page.'),
    self_canonical: __('Canonical URL points to this page.'),
    main_heading: __('Main heading structure looks good.'),
    heading_order: __('Heading hierarchy is in order.'),
    image_alt: __('Images have appropriate alt descriptions.'),
    internal_link: __('Content includes an internal link.'),
    internal_links: __('Content includes an internal link.'),
    keyword_title: __('Primary topic appears in the SEO title.'),
    keyword_description: __('Primary topic appears in the SEO description.'),
    keyword_content: __('Primary topic is covered in the content.'),
  };
  return labels[rule] ?? __('Meets recommended SEO guidance.');
}

const findingMessages: Record<string, string> = {
  "title_present": N__("Add a descriptive SEO title."),
  "description_present": N__("Add a useful search description."),
  "title_display_length": N__("A long title may be shortened in search results."),
  "description_display_length": N__("A long description may be shortened in search results."),
  "indexing": N__("This page has an effective noindex restriction."),
  "self_canonical": N__("The canonical URL points to another page."),
  "main_heading": N__("Review the page's main heading in the public preview."),
  "heading_order": N__("Avoid skipping heading levels."),
  "image_alt": N__("Describe informative images or explicitly mark them decorative."),
  "internal_link": N__("Consider a useful internal content link."),
  "keyword_title": N__("Consider the primary topic in the SEO title."),
  "keyword_description": N__("Consider the primary topic in the description."),
  "keyword_content": N__("Review whether the content addresses the primary topic."),
};
export function seoFindingMessage(rule: string, raw: string): string {
  const msgid = findingMessages[rule];
  return msgid === raw ? __(msgid) : raw;
}
