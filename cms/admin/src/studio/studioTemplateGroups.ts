import type { StudioTargetItem } from '../api/studio.ts';
import type { OwnedContentTypeWithSettings } from '../api/content.ts';

export interface StudioCptTemplateGroup {
  key: string;
  typeKey: string;
  label: string;
  targets: StudioTargetItem[];
}

export interface StudioTemplateBuckets {
  headerFooter: StudioTargetItem[];
  pages: StudioTargetItem[];
  blog: StudioTargetItem[];
  commerce: StudioTargetItem[];
  cptGroups: StudioCptTemplateGroup[];
  collapseCptRoot: boolean;
  core: StudioTargetItem[];
}

export type StudioPreviewLabelKey =
  | 'homepage'
  | 'sample_page'
  | 'blog_archive'
  | 'blog_post'
  | 'shop'
  | 'product_page'
  | 'search'
  | 'not_found';

export interface StudioPreviewSwitcherOption {
  key: string;
  label: string;
  labelKey?: StudioPreviewLabelKey;
  item: StudioTargetItem;
}

const RESERVED_CONTENT_TYPES = new Set(['post', 'page', 'pattern', 'section', 'product']);
const BLOG_TAXONOMIES = new Set(['category', 'post_tag']);
const COMMERCE_TAXONOMIES = new Set(['product_cat', 'product_tag']);

export function classifyStudioTargets(
  targets: readonly StudioTargetItem[],
  cptTypes: readonly OwnedContentTypeWithSettings[],
  commerceEnabled: boolean,
  cptTaxonomies: Readonly<Record<string, ReadonlyArray<{ key: string; label?: string }>>> = {},
): StudioTemplateBuckets {
  const headerFooter: StudioTargetItem[] = [];
  const pages: StudioTargetItem[] = [];
  const blog: StudioTargetItem[] = [];
  const commerce: StudioTargetItem[] = [];
  const core: StudioTargetItem[] = [];
  const cptBuckets = new Map<string, StudioTargetItem[]>();

  const dynamicCpts = cptTypes.filter(cpt => {
    const key = cpt.descriptor.key;
    if (RESERVED_CONTENT_TYPES.has(key)) return false;
    if (cpt.status === 'provider_inactive' || cpt.declaration_state === 'withdrawn') return false;
    return true;
  });

  const cptTaxonomyOwner = new Map<string, string>();
  for (const cpt of dynamicCpts) {
    const typeKey = cpt.descriptor.key;
    cptBuckets.set(typeKey, []);
    for (const tax of cpt.taxonomies ?? []) {
      if (!BLOG_TAXONOMIES.has(tax) && !COMMERCE_TAXONOMIES.has(tax) && !cptTaxonomyOwner.has(tax)) {
        cptTaxonomyOwner.set(tax, typeKey);
      }
    }
    for (const tax of cptTaxonomies[typeKey] ?? []) {
      if (!BLOG_TAXONOMIES.has(tax.key) && !COMMERCE_TAXONOMIES.has(tax.key) && !cptTaxonomyOwner.has(tax.key)) {
        cptTaxonomyOwner.set(tax.key, typeKey);
      }
    }
  }

  for (const item of targets) {
    const { kind, content_type: contentType, taxonomy } = item.target;

    if (item.group === 'parts' || kind === 'part') {
      headerFooter.push(item);
      continue;
    }

    if (
      kind === 'page'
      || kind === 'page_layout'
      || ((kind === 'single' || kind === 'singular') && contentType === 'page')
      || (kind === 'single_custom' && (!contentType || contentType === 'page'))
    ) {
      pages.push(item);
      continue;
    }

    if (
      contentType === 'post'
      || (taxonomy !== undefined && BLOG_TAXONOMIES.has(taxonomy))
    ) {
      blog.push(item);
      continue;
    }

    if (
      commerceEnabled
      && (contentType === 'product' || (taxonomy !== undefined && COMMERCE_TAXONOMIES.has(taxonomy)))
    ) {
      commerce.push(item);
      continue;
    }

    if (contentType && cptBuckets.has(contentType)) {
      cptBuckets.get(contentType)!.push(item);
      continue;
    }

    if (taxonomy && cptTaxonomyOwner.has(taxonomy)) {
      const ownerKey = cptTaxonomyOwner.get(taxonomy)!;
      cptBuckets.get(ownerKey)?.push(item);
      continue;
    }

    core.push(item);
  }

  const cptGroups: StudioCptTemplateGroup[] = [];
  for (const cpt of dynamicCpts) {
    const key = cpt.descriptor.key;
    const list = cptBuckets.get(key) ?? [];
    if (list.length === 0) continue;
    cptGroups.push({
      key: `cpt:${key}`,
      typeKey: key,
      label: cpt.descriptor.label || key,
      targets: list,
    });
  }

  return {
    headerFooter,
    pages,
    blog,
    commerce,
    cptGroups,
    collapseCptRoot: cptGroups.length >= 4,
    core,
  };
}

export function buildPreviewSwitcherOptions(
  targets: readonly StudioTargetItem[],
  commerceEnabled: boolean,
  translate: (text: string) => string = text => text,
): StudioPreviewSwitcherOption[] {
  const byKey = new Map(targets.map(item => [item.canonical_target_key, item]));
  const options: StudioPreviewSwitcherOption[] = [];
  const seen = new Set<string>();

  const pushIfFound = (key: string, label: string, labelKey: StudioPreviewLabelKey) => {
    const item = byKey.get(key);
    if (!item || seen.has(key)) return;
    seen.add(key);
    options.push({ key, label, labelKey, item });
  };

  pushIfFound('index', translate('Homepage'), 'homepage');
  if (byKey.has('page')) {
    pushIfFound('page', translate('Sample Page'), 'sample_page');
  } else {
    pushIfFound('single:type:page', translate('Sample Page'), 'sample_page');
  }
  pushIfFound('archive:type:post', translate('Blog archive'), 'blog_archive');
  pushIfFound('single:type:post', translate('Blog post'), 'blog_post');

  if (commerceEnabled) {
    pushIfFound('archive:type:product', translate('Shop'), 'shop');
    pushIfFound('single:type:product', translate('Product page'), 'product_page');
  }

  for (const item of targets) {
    const ct = item.target.content_type;
    if (!ct || RESERVED_CONTENT_TYPES.has(ct) || seen.has(item.canonical_target_key)) continue;
    if (item.target.kind === 'archive' || item.target.kind === 'single') {
      seen.add(item.canonical_target_key);
      options.push({ key: item.canonical_target_key, label: item.label, item });
    }
  }

  pushIfFound('search', translate('Search'), 'search');
  pushIfFound('not_found', translate('404 page'), 'not_found');

  return options;
}

export function resolveAutoPreviewTargetKey(
  targets: readonly StudioTargetItem[],
  hint: 'commerce' | 'blog' | null,
): string | null {
  if (!hint) return null;
  const byKey = new Map(targets.map(item => [item.canonical_target_key, item]));
  if (hint === 'commerce') {
    if (byKey.has('archive:type:product')) return 'archive:type:product';
    if (byKey.has('single:type:product')) return 'single:type:product';
    return null;
  }
  if (byKey.has('archive:type:post')) return 'archive:type:post';
  if (byKey.has('single:type:post')) return 'single:type:post';
  return null;
}
