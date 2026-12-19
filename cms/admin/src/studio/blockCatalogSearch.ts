import { metadataLabel } from '../i18n/metadata.ts';
import { lookupCoreIconPaths } from '../fields/icons.ts';
import type { BlockCatalogItemDto } from '../types.ts';

export interface ResolvedCatalogIcon {
  readonly iconName: string;
  readonly paths: string;
  readonly isFallback: boolean;
}

const VALID_ICON_SLUG_RE = /^[a-z0-9-]+$/;

const LAYOUT_ICON_OVERRIDES: Readonly<Record<string, string>> = {
  'core/section': 'maximize',
  'core/row': 'layout-grid',
  'core/column': 'panel-left',
  'core/stack': 'boxes',
  'core/divider': 'minus',
  'core/spacer': 'move',
};

const ICON_SLUG_ALIASES: Readonly<Record<string, string>> = {
  'columns-2': 'layout-grid',
  layout: 'maximize',
  'move-vertical': 'move',
  layers: 'boxes',
  'chevrons-up-down': 'chevron-down',
  heading: 'type',
  code: 'sliders-horizontal',
  square: 'container',
};

export function resolveCatalogIcon(blockId: string, schemaIcon?: string | null): ResolvedCatalogIcon {
  const layoutOverride = LAYOUT_ICON_OVERRIDES[blockId];
  if (layoutOverride) {
    const paths = lookupCoreIconPaths(layoutOverride);
    if (paths) return { iconName: layoutOverride, paths, isFallback: false };
  }

  const rawSlug = typeof schemaIcon === 'string' ? schemaIcon.trim() : '';
  if (rawSlug && VALID_ICON_SLUG_RE.test(rawSlug)) {
    const direct = lookupCoreIconPaths(rawSlug);
    if (direct) return { iconName: rawSlug, paths: direct, isFallback: false };
    const mapped = ICON_SLUG_ALIASES[rawSlug];
    if (mapped) {
      const aliasPaths = lookupCoreIconPaths(mapped);
      if (aliasPaths) return { iconName: mapped, paths: aliasPaths, isFallback: false };
    }
  }

  const fallbackName = 'box';
  return {
    iconName: fallbackName,
    paths: lookupCoreIconPaths(fallbackName) ?? '<rect x="3" y="3" width="18" height="18" rx="2" />',
    isFallback: true,
  };
}

export function normalizeCatalogSearch(input: string): string {
  return input
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .replace(/[đĐ]/g, 'd')
    .toLocaleLowerCase()
    .replace(/[^a-z0-9]+/g, ' ')
    .trim();
}

const EXACT_ALIAS_MAP: Readonly<Record<string, readonly string[]>> = {
  'core/section': ['phần', 'khu vực', 'mục', 'khung', 'section', 'khối bao'],
  'core/row': ['hàng', 'dòng', 'lưới', 'chia cột', 'row', 'grid', 'cột ngang'],
  'core/column': ['cột', 'cot', 'ô cột', 'column'],
  'core/stack': ['ngăn xếp', 'xếp dọc', 'xếp chồng', 'khối dọc', 'stack', 'nhóm'],
  'core/divider': ['đường kẻ', 'phân cách', 'ngăn cách', 'gạch ngang', 'divider'],
  'core/spacer': ['khoảng cách', 'khoảng trống', 'giãn cách', 'khoang cach', 'spacer'],
  'core/heading': ['tiêu đề', 'đề mục', 'heading'],
  'core/text': ['văn bản', 'đoạn văn', 'nội dung chữ', 'text'],
  'core/button': ['nút', 'nút bấm', 'button', 'cta'],
  'core/badge': ['nhãn', 'huy hiệu', 'badge'],
  'core/card': ['thẻ', 'thẻ nội dung', 'card'],
  'core/html': ['mã html', 'nhúng html', 'html'],
  'core/icon': ['biểu tượng', 'icon'],
  'core/spec-list': ['bảng thông số', 'thông số kỹ thuật', 'spec'],
  'core/image': ['hình ảnh', 'ảnh', 'image'],
  'core/gallery': ['thư viện ảnh', 'bộ ảnh', 'gallery'],
  'core/video': ['video', 'phim', 'clip'],
  'core/banner': ['biểu ngữ', 'banner'],
  'core/embed': ['nhúng', 'embed'],
  'core/menu': ['trình đơn', 'điều hướng', 'menu'],
  'core/breadcrumbs': ['đường dẫn', 'dấu vết', 'breadcrumbs'],
  'core/language-switcher': ['chuyển ngôn ngữ', 'ngôn ngữ'],
  'core/search-form': ['tìm kiếm', 'khung tìm kiếm', 'search'],
  'core/site-brand': ['thương hiệu', 'logo trang'],
  'core/toc': ['mục lục', 'toc'],
  'core/list': ['danh sách', 'vòng lặp', 'list'],
  'core/loop-item': ['mục lặp', 'loop item'],
  'core/search-results': ['kết quả tìm kiếm'],
  'core/term-list': ['danh mục phân loại', 'danh sách thẻ'],
  'core/accordion': ['xổ xuống', 'hỏi đáp', 'accordion'],
  'core/accordion-item': ['mục xổ xuống', 'câu hỏi'],
  'core/tabs': ['thẻ tab', 'tab', 'tabs'],
  'core/tab-panel': ['nội dung tab', 'panel'],
  'core/contact-form': ['biểu mẫu', 'liên hệ', 'form'],
  'core/popup': ['hộp thoại', 'cửa sổ nổi', 'popup', 'modal'],
  'core/slider': ['trình chiếu', 'băng chuyền', 'slider'],
  'core/slide': ['trang chiếu', 'slide'],
  'core/pricing-card': ['bảng giá', 'thẻ giá', 'pricing'],
  'core/testimonial': ['đánh giá khách hàng', 'nhận xét'],
  'core/stats': ['thống kê', 'số liệu'],
  'core/countdown': ['đếm ngược'],
  'core/feature-list': ['tính năng', 'ưu điểm'],
  'core/logo-strip': ['dải logo', 'đối tác'],
  'core/social-follow': ['mạng xã hội', 'theo dõi'],
  'core/social-share': ['chia sẻ'],
  'core/wishlist-badge': ['yêu thích', 'danh sách yêu thích', 'tim', 'wishlist', 'favorite'],
  'core/recently-viewed-products': ['đã xem', 'vừa xem', 'xem gần đây', 'recently viewed'],
  'core/free-shipping-progress': ['miễn phí vận chuyển', 'freeship', 'free shipping', 'thanh tiến trình'],
  'core/flash-sale': ['flash sale', 'khuyến mãi', 'giảm giá chớp nhoáng', 'săn sale'],
};

function resolvePrefixAliases(blockId: string): readonly string[] {
  if (
    blockId.startsWith('core/product-')
    || blockId === 'core/related-products'
    || blockId === 'core/flash-sale'
    || blockId === 'core/recently-viewed-products'
  ) {
    return ['sản phẩm', 'san pham', 'hàng hóa', 'product'];
  }
  if (
    blockId.startsWith('core/cart-')
    || blockId === 'core/mini-cart'
    || blockId === 'core/commerce-condition'
    || blockId === 'core/wishlist-badge'
    || blockId === 'core/free-shipping-progress'
  ) {
    return ['giỏ hàng', 'gio hang', 'thương mại', 'cart', 'cửa hàng', 'storefront'];
  }
  if (blockId.startsWith('core/entry-') || blockId.startsWith('core/archive-')) {
    return ['mẫu trang', 'bài viết', 'lưu trữ', 'template'];
  }
  return [];
}

export function matchesCatalogSearch(item: BlockCatalogItemDto, normalizedQuery: string): boolean {
  if (!normalizedQuery) return true;

  const candidates: string[] = [
    item.block_id,
    item.schema.title,
    metadataLabel(item.schema, 'title', item.schema.title),
  ];

  for (const preset of item.schema.presets ?? []) {
    candidates.push(preset.key, preset.title, metadataLabel(preset, 'title', preset.title));
  }
  for (const alias of EXACT_ALIAS_MAP[item.block_id] ?? []) {
    candidates.push(alias);
  }
  for (const prefixAlias of resolvePrefixAliases(item.block_id)) {
    candidates.push(prefixAlias);
  }

  for (const candidate of candidates) {
    if (normalizeCatalogSearch(candidate).includes(normalizedQuery)) {
      return true;
    }
  }
  return false;
}
