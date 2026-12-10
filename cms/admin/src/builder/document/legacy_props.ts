import type { BlockSchema } from '../../types.ts';
import type { FieldSpec } from '../../fields/types.ts';
import { canonicalLegacyBlockId } from './types_and_tree.ts';

export const ENTRY_CARD_DISPLAY_KEYS: ReadonlySet<string> = new Set([
  'show_image',
  'aspect_ratio',
  'show_taxonomy',
  'show_date',
  'show_author',
  'show_reading_time',
  'show_excerpt',
  'excerpt_lines',
  'readmore_label',
]);

function isUiOnlyField(spec: FieldSpec): boolean {
  return spec.type === 'tab' || spec.type === 'accordion' || spec.type === 'message';
}

function schemaField(schema: BlockSchema | undefined, key: string): FieldSpec | undefined {
  return schema?.fields.find(f => !isUiOnlyField(f) && f.key === key);
}

function hasTargetField(schema: BlockSchema | undefined, key: string): boolean {
  if (!schema) return true;
  return schema.fields.some(f => !isUiOnlyField(f) && f.key === key);
}

function parseIntValue(val: unknown): number | null {
  if (typeof val === 'number' && Number.isFinite(val) && Number.isInteger(val)) {
    return val;
  }
  if (typeof val === 'string') {
    const trimmed = val.trim();
    if (/^-?\d+$/.test(trimmed)) {
      const parsed = Number.parseInt(trimmed, 10);
      return Number.isSafeInteger(parsed) ? parsed : null;
    }
  }
  return null;
}

function normalizeNumericProp(
  schema: BlockSchema | undefined,
  props: Record<string, unknown>,
  key: string,
): void {
  const spec = schemaField(schema, key);
  if (spec && spec.type !== 'range' && spec.type !== 'number') return;
  const raw = props[key];
  if (typeof raw === 'string') {
    const parsed = parseIntValue(raw);
    if (parsed !== null) props[key] = parsed;
    return;
  }
  if (raw && typeof raw === 'object' && !Array.isArray(raw)) {
    const map = { ...(raw as Record<string, unknown>) };
    let changed = false;
    for (const bp of ['desktop', 'tablet', 'mobile'] as const) {
      if (typeof map[bp] === 'string') {
        const parsed = parseIntValue(map[bp]);
        if (parsed !== null) {
          map[bp] = parsed;
          changed = true;
        }
      }
    }
    if (changed) props[key] = map;
  }
}

function normalizeAspectRatioWithLandscape(
  props: Record<string, unknown>,
  landscapeTarget: string,
): void {
  const raw = props.aspect_ratio;
  if (typeof raw !== 'string') return;
  const map: Record<string, string> = {
    square: '1_1',
    portrait: '3_4',
    classic: '4_3',
    landscape: landscapeTarget,
  };
  if (Object.hasOwn(map, raw)) {
    props.aspect_ratio = map[raw];
  }
}

function normalizeAspectRatio(props: Record<string, unknown>): void {
  normalizeAspectRatioWithLandscape(props, '4_3');
}

function normalizeMediaAspectRatio(props: Record<string, unknown>): void {
  normalizeAspectRatioWithLandscape(props, '16_9');
}

function normalizeTypographyBaseSize(props: Record<string, unknown>): void {
  const raw = props.size;
  if (raw === 'base') {
    props.size = 'md';
    return;
  }
  if (raw && typeof raw === 'object' && !Array.isArray(raw)) {
    const map = { ...(raw as Record<string, unknown>) };
    let changed = false;
    for (const bp of ['desktop', 'tablet', 'mobile'] as const) {
      if (map[bp] === 'base') {
        map[bp] = 'md';
        changed = true;
      }
    }
    if (changed) props.size = map;
  }
}

/** Idempotent Wave-1 legacy prop normalizer mirroring `opendash-core::legacy_props`. */
export function normalizeLegacyBlockProps(
  blockId: string,
  rawProps?: Record<string, unknown> | null,
  schema?: BlockSchema,
): Record<string, unknown> {
  const props: Record<string, unknown> = { ...(rawProps ?? {}) };
  const canonical = canonicalLegacyBlockId(blockId);

  if (
    canonical === 'core/product-list' ||
    canonical === 'core/product-categories' ||
    canonical === 'core/related-products' ||
    canonical === 'core/list'
  ) {
    normalizeNumericProp(schema, props, 'columns');
    normalizeNumericProp(schema, props, 'gap');
  }

  switch (canonical) {
    case 'core/product-list': {
      if (hasTargetField(schema, 'aspect_ratio')) {
        normalizeAspectRatio(props);
      }
      break;
    }
    case 'core/list': {
      if (hasTargetField(schema, 'limit') && Object.hasOwn(props, 'page_size')) {
        const ps = props.page_size;
        delete props.page_size;
        if (!Object.hasOwn(props, 'limit')) props.limit = ps;
      }
      if (hasTargetField(schema, 'include_ids') && Object.hasOwn(props, 'entry_ids')) {
        const ids = props.entry_ids;
        delete props.entry_ids;
        if (!Object.hasOwn(props, 'include_ids')) props.include_ids = ids;
      }
      if (hasTargetField(schema, 'term_ids') && Object.hasOwn(props, 'term_id')) {
        const tv = props.term_id;
        delete props.term_id;
        const parsed = parseIntValue(tv);
        if (parsed !== null && parsed > 0 && !Object.hasOwn(props, 'term_ids')) {
          props.term_ids = [parsed];
        }
      }
      if (hasTargetField(schema, 'pagination_mode') && Object.hasOwn(props, 'show_pagination')) {
        const sp = props.show_pagination;
        delete props.show_pagination;
        if (typeof sp === 'boolean' && !Object.hasOwn(props, 'pagination_mode')) {
          props.pagination_mode = sp ? 'numbers' : 'none';
        }
      }
      break;
    }
    case 'core/loop-item': {
      if (hasTargetField(schema, 'surface') && Object.hasOwn(props, 'surface_style')) {
        const style = props.surface_style;
        delete props.surface_style;
        if (!Object.hasOwn(props, 'surface')) {
          props.surface = style === 'unstyled' ? 'none' : style;
        }
      }
      break;
    }
    case 'core/product-gallery':
    case 'core/product-buy-box':
    case 'core/related-products':
    case 'core/product-reviews': {
      if (
        (canonical === 'core/product-gallery' || canonical === 'core/related-products') &&
        hasTargetField(schema, 'aspect_ratio')
      ) {
        normalizeAspectRatio(props);
      }
      if (hasTargetField(schema, 'source_mode') && Object.hasOwn(props, 'product_id')) {
        const parsed = parseIntValue(props.product_id);
        if (props.product_id === null || parsed === 0) {
          delete props.product_id;
          if (!Object.hasOwn(props, 'source_mode')) props.source_mode = 'current';
        } else if (parsed !== null && parsed > 0 && !Object.hasOwn(props, 'source_mode')) {
          props.source_mode = 'specific';
        }
      }
      if (
        canonical === 'core/product-reviews' &&
        hasTargetField(schema, 'heading') &&
        Object.hasOwn(props, 'title')
      ) {
        const title = props.title;
        delete props.title;
        if (!Object.hasOwn(props, 'heading')) props.heading = title;
      }
      break;
    }
    case 'core/gallery': {
      normalizeNumericProp(schema, props, 'columns');
      normalizeNumericProp(schema, props, 'gap');
      if (hasTargetField(schema, 'aspect_ratio')) normalizeMediaAspectRatio(props);
      break;
    }
    case 'core/slider': {
      normalizeNumericProp(schema, props, 'slides_per_view');
      normalizeNumericProp(schema, props, 'gap');
      normalizeNumericProp(schema, props, 'autoplay_seconds');
      break;
    }
    case 'core/image':
    case 'core/video': {
      if (hasTargetField(schema, 'aspect_ratio')) normalizeMediaAspectRatio(props);
      break;
    }
    case 'core/card': {
      if (hasTargetField(schema, 'tone')) {
        if (props.tone === 'outline') {
          props.tone = 'default';
          if (hasTargetField(schema, 'surface')) {
            props.surface = 'bordered';
            delete props.surface_style;
          }
          if (hasTargetField(schema, 'bg_color') && !Object.hasOwn(props, 'bg_color')) {
            props.bg_color = 'transparent';
          }
        } else if (props.tone === 'ghost') {
          props.tone = 'default';
          if (hasTargetField(schema, 'surface')) {
            props.surface = 'none';
            delete props.surface_style;
          }
        }
      }
      if (hasTargetField(schema, 'surface') && Object.hasOwn(props, 'surface_style')) {
        const style = props.surface_style;
        delete props.surface_style;
        if (!Object.hasOwn(props, 'surface')) {
          props.surface = style === 'unstyled' ? 'none' : style;
        }
      }
      if (hasTargetField(schema, 'aspect_ratio') && Object.hasOwn(props, 'media_ratio')) {
        const mr = props.media_ratio;
        delete props.media_ratio;
        if (!Object.hasOwn(props, 'aspect_ratio')) props.aspect_ratio = mr;
      }
      if (hasTargetField(schema, 'aspect_ratio')) {
        normalizeMediaAspectRatio(props);
      }
      if (
        hasTargetField(schema, 'icon') &&
        props.icon &&
        typeof props.icon === 'object' &&
        !Array.isArray(props.icon) &&
        typeof (props.icon as Record<string, unknown>).name === 'string'
      ) {
        props.icon = ((props.icon as Record<string, unknown>).name as string).trim();
      }
      break;
    }
    case 'core/heading':
    case 'core/entry-title':
    case 'core/archive-title': {
      if (hasTargetField(schema, 'size')) {
        normalizeTypographyBaseSize(props);
      }
      break;
    }
    case 'core/archive-pagination': {
      if (hasTargetField(schema, 'pagination_mode') && Object.hasOwn(props, 'style')) {
        const style = props.style;
        delete props.style;
        if (!Object.hasOwn(props, 'pagination_mode')) {
          props.pagination_mode = style;
        }
      }
      break;
    }
    default:
      break;
  }

  return props;
}

/** Structurally collapses `od_fs_acc_<n>`..`od_fs_end_<n>` accordion pairs whose body became empty. */
export function pruneEmptyFieldSetAccordions(fields: readonly FieldSpec[]): FieldSpec[] {
  const skipIndices = new Set<number>();
  for (let i = 0; i < fields.length; i += 1) {
    const start = fields[i];
    if (start.type !== 'accordion' || start.endpoint || !start.key.startsWith('od_fs_acc_')) {
      continue;
    }
    const suffix = start.key.slice('od_fs_acc_'.length);
    const endKey = `od_fs_end_${suffix}`;
    let endIdx = -1;
    for (let j = i + 1; j < fields.length; j += 1) {
      const candidate = fields[j];
      if (candidate.type === 'accordion' && candidate.endpoint && candidate.key === endKey) {
        endIdx = j;
        break;
      }
    }
    if (endIdx < 0) continue;
    let hasBody = false;
    for (let k = i + 1; k < endIdx; k += 1) {
      if (fields[k].type !== 'tab' && fields[k].type !== 'accordion') {
        hasBody = true;
        break;
      }
    }
    if (!hasBody) {
      skipIndices.add(i);
      skipIndices.add(endIdx);
    }
  }
  return fields.filter((_, idx) => !skipIndices.has(idx));
}
