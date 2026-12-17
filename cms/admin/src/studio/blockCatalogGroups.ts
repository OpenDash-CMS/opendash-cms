import type { BuilderContextTarget } from '../builder/document.ts';
import type { BlockCatalogItemDto, BlockCategory } from '../types.ts';

export type CatalogGroupId =
  | 'layout'
  | 'basic_content'
  | 'media'
  | 'navigation'
  | 'dynamic_content'
  | 'interactive'
  | 'marketing'
  | 'products'
  | 'cart_checkout'
  | 'customer_account'
  | 'template'
  | 'theme'
  | 'plugin';

export const CORE_GROUP_IDS_BY_SHORT_NAME: Readonly<Record<CatalogGroupId, readonly string[]>> = {
  layout: ['column', 'divider', 'row', 'section', 'spacer', 'stack'],
  basic_content: ['badge', 'button', 'card', 'heading', 'html', 'icon', 'spec-list', 'text'],
  media: ['banner', 'embed', 'gallery', 'image', 'video'],
  navigation: ['breadcrumbs', 'language-switcher', 'menu', 'search-form', 'site-brand', 'toc'],
  dynamic_content: ['list', 'loop-item', 'search-results', 'term-list'],
  interactive: ['accordion', 'accordion-item', 'contact-form', 'popup', 'slide', 'slider', 'tab-panel', 'tabs'],
  marketing: ['countdown', 'feature-list', 'logo-strip', 'pricing-card', 'social-follow', 'social-share', 'stats', 'testimonial'],
  products: [
    'product-active-filters', 'product-add-to-cart', 'product-attributes', 'product-buy-box',
    'product-card', 'product-categories', 'product-field', 'product-filters', 'product-gallery',
    'product-list', 'product-price', 'product-quantity', 'product-rating', 'product-reviews',
    'product-search', 'product-sort', 'product-stock', 'product-variants', 'related-products',
  ],
  cart_checkout: [
    'cart-badge', 'cart-coupon', 'cart-items', 'cart-summary', 'checkout-address',
    'checkout-contact', 'checkout-form', 'checkout-submit', 'checkout-summary',
    'commerce-condition', 'mini-cart', 'order-confirmation', 'order-tracking',
    'payment-methods', 'shipping-methods',
  ],
  customer_account: ['customer-account', 'customer-addresses', 'customer-downloads', 'customer-orders', 'wishlist-badge'],
  template: [
    'archive-description', 'archive-featured-image', 'archive-loop', 'archive-pagination',
    'archive-title', 'entry-content', 'entry-excerpt', 'entry-featured-image',
    'entry-field', 'entry-meta', 'entry-nav', 'entry-related', 'entry-terms',
    'entry-title', 'pattern-ref', 'template-part',
  ],
  theme: [],
  plugin: [],
};

const SHORT_ID_TO_GROUP: ReadonlyMap<string, CatalogGroupId> = (() => {
  const map = new Map<string, CatalogGroupId>();
  for (const [groupId, shortIds] of Object.entries(CORE_GROUP_IDS_BY_SHORT_NAME) as Array<[CatalogGroupId, readonly string[]]>) {
    for (const shortId of shortIds) {
      map.set(shortId, groupId);
    }
  }
  return map;
})();

const CATEGORY_FALLBACK: Readonly<Record<BlockCategory, CatalogGroupId>> = {
  layout: 'layout',
  content: 'basic_content',
  media: 'media',
  interactive: 'interactive',
  marketing: 'marketing',
  template: 'template',
  plugin: 'plugin',
};

export function resolveBlockGroup(
  item: Pick<BlockCatalogItemDto, 'block_id' | 'owner_kind' | 'schema'>,
): CatalogGroupId {
  if (item.owner_kind === 'theme') return 'theme';
  if (item.owner_kind === 'plugin') return 'plugin';
  if (item.block_id.startsWith('core/')) {
    const shortId = item.block_id.slice('core/'.length);
    const mapped = SHORT_ID_TO_GROUP.get(shortId);
    if (mapped) return mapped;
  }
  return CATEGORY_FALLBACK[item.schema.category] ?? 'basic_content';
}

export const ENTRY_GROUP_ORDER: readonly CatalogGroupId[] = [
  'basic_content',
  'layout',
  'media',
  'interactive',
  'marketing',
  'navigation',
  'dynamic_content',
  'products',
  'cart_checkout',
  'customer_account',
  'template',
  'theme',
  'plugin',
];

export const TEMPLATE_GROUP_ORDER: readonly CatalogGroupId[] = [
  'layout',
  'template',
  'navigation',
  'basic_content',
  'media',
  'dynamic_content',
  'interactive',
  'marketing',
  'products',
  'cart_checkout',
  'customer_account',
  'theme',
  'plugin',
];

export const PRODUCT_GROUP_ORDER: readonly CatalogGroupId[] = [
  'products',
  'cart_checkout',
  'customer_account',
  'layout',
  'basic_content',
  'media',
  'template',
  'navigation',
  'dynamic_content',
  'interactive',
  'marketing',
  'theme',
  'plugin',
];

function isProductContext(contextTarget?: BuilderContextTarget | null): boolean {
  if (!contextTarget) return false;
  if ('type_key' in contextTarget && contextTarget.type_key === 'product') {
    return true;
  }
  if (contextTarget.kind === 'part') {
    const dc = contextTarget.data_context ?? '';
    const pk = contextTarget.part_key ?? '';
    return dc.includes('product') || pk.includes('product') || pk.includes('cart');
  }
  return false;
}

function isEntryLikeContext(contextTarget?: BuilderContextTarget | null): boolean {
  return Boolean(
    contextTarget
    && (contextTarget.kind === 'entry_body' || contextTarget.kind === 'pattern' || contextTarget.kind === 'theme_pattern'),
  );
}

export interface ContextCatalogOrder {
  groupOrder: CatalogGroupId[];
  preferredGroup: CatalogGroupId;
  priorityBlockId: string | null;
}

export function resolveContextCatalogPlan({
  contextTarget,
  parentBlockId,
  insideLoop,
}: {
  contextTarget?: BuilderContextTarget | null;
  parentBlockId?: string | null;
  insideLoop: boolean;
}): ContextCatalogOrder {
  const productCtx = isProductContext(contextTarget);
  const entryCtx = isEntryLikeContext(contextTarget);

  let baseOrder: readonly CatalogGroupId[] = TEMPLATE_GROUP_ORDER;
  if (productCtx) baseOrder = PRODUCT_GROUP_ORDER;
  else if (entryCtx) baseOrder = ENTRY_GROUP_ORDER;

  let preferredGroup: CatalogGroupId = productCtx
    ? 'products'
    : entryCtx
      ? 'basic_content'
      : 'layout';
  let priorityBlockId: string | null = null;

  if (parentBlockId === 'core/row') {
    preferredGroup = 'layout';
    priorityBlockId = 'core/column';
  } else if (parentBlockId === 'core/tabs') {
    preferredGroup = 'interactive';
    priorityBlockId = 'core/tab-panel';
  } else if (parentBlockId === 'core/accordion') {
    preferredGroup = 'interactive';
    priorityBlockId = 'core/accordion-item';
  } else if (parentBlockId === 'core/slider') {
    preferredGroup = 'interactive';
    priorityBlockId = 'core/slide';
  } else if (insideLoop || contextTarget?.kind === 'loop_item') {
    preferredGroup = productCtx ? 'products' : 'template';
  }

  const groupOrder = [preferredGroup, ...baseOrder.filter(id => id !== preferredGroup)];
  return { groupOrder, preferredGroup, priorityBlockId };
}

export function pickInitialOpenGroup(
  nonEmptyGroups: ReadonlyArray<{ id: CatalogGroupId; hasValidChoice: boolean }>,
  preferredGroup: CatalogGroupId,
): CatalogGroupId | null {
  const preferredValid = nonEmptyGroups.find(g => g.id === preferredGroup && g.hasValidChoice);
  if (preferredValid) return preferredValid.id;
  const firstValid = nonEmptyGroups.find(g => g.hasValidChoice);
  if (firstValid) return firstValid.id;
  return nonEmptyGroups[0]?.id ?? null;
}

export function sortGroupItemsForContext(
  items: readonly BlockCatalogItemDto[],
  priorityBlockId: string | null,
): BlockCatalogItemDto[] {
  if (!priorityBlockId) return [...items];
  const prioritized = items.filter(item => item.block_id === priorityBlockId);
  if (prioritized.length === 0) return [...items];
  return [...prioritized, ...items.filter(item => item.block_id !== priorityBlockId)];
}
