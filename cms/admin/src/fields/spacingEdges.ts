import { isResponsiveMap } from './helpers.ts';
import type { FieldSpec, FieldViewport, SpacingValue } from './types.ts';

export type SpacingSide = 'top' | 'right' | 'bottom' | 'left';
export const SPACING_SIDES: readonly SpacingSide[] = ['top', 'right', 'bottom', 'left'];
export const STUDIO_SPACING_ACCORDION_KEY = 'od_studio_spacing';

export function parseSpacingBox(raw: unknown): SpacingValue | undefined {
  if (!raw || typeof raw !== 'object' || Array.isArray(raw)) return undefined;
  const obj = raw as Record<string, unknown>;
  const out: SpacingValue = {};
  for (const side of SPACING_SIDES) {
    const val = obj[side];
    if (typeof val === 'number' && Number.isFinite(val)) {
      out[side] = val === 0 ? 0 : val;
    }
  }
  return Object.keys(out).length > 0 ? out : undefined;
}

export function extractOwnViewportSpacing(raw: unknown, viewport: FieldViewport): SpacingValue | undefined {
  if (!isResponsiveMap(raw)) {
    return viewport === 'desktop' ? parseSpacingBox(raw) : undefined;
  }
  return parseSpacingBox(raw[viewport]);
}

export function resolveSpacingInheritedBox(
  raw: unknown,
  viewport: FieldViewport,
  fieldDefault?: unknown,
): SpacingValue | undefined {
  const def = parseSpacingBox(fieldDefault);
  const d = isResponsiveMap(raw) ? parseSpacingBox(raw.desktop) : parseSpacingBox(raw);
  const t = isResponsiveMap(raw) ? parseSpacingBox(raw.tablet) : undefined;

  const merge = (...layers: Array<SpacingValue | undefined>): SpacingValue | undefined => {
    const out: SpacingValue = {};
    for (const side of SPACING_SIDES) {
      for (let i = layers.length - 1; i >= 0; i--) {
        const v = layers[i]?.[side];
        if (typeof v === 'number' && Number.isFinite(v)) {
          out[side] = v === 0 ? 0 : v;
          break;
        }
      }
    }
    return Object.keys(out).length > 0 ? out : undefined;
  };

  if (viewport === 'desktop') return def;
  if (viewport === 'tablet') return merge(def, d);
  return merge(def, d, t);
}

export function patchSpacingBox(
  current: SpacingValue | undefined,
  patch: Partial<Record<SpacingSide, number | undefined>>,
): SpacingValue | undefined {
  const out: SpacingValue = { ...(current ?? {}) };
  for (const side of SPACING_SIDES) {
    if (!Object.prototype.hasOwnProperty.call(patch, side)) continue;
    const val = patch[side];
    if (typeof val === 'number' && Number.isFinite(val)) {
      out[side] = val === 0 ? 0 : val;
    } else {
      delete out[side];
    }
  }
  return Object.keys(out).length > 0 ? out : undefined;
}

/**
 * Updates only the target viewport's SpacingValue.
 * Keeps flat values flat when editing desktop, and promotes flat -> `{ desktop, [vp] }` only
 * when writing a tablet or mobile override without fabricating unset sides.
 */
export function patchResponsiveSpacingBox(
  raw: unknown,
  viewport: FieldViewport,
  nextOwnBox: SpacingValue | undefined,
): unknown {
  const cleanOwn = nextOwnBox ? parseSpacingBox(nextOwnBox) : undefined;
  if (!isResponsiveMap(raw)) {
    const flatBase = parseSpacingBox(raw);
    if (viewport === 'desktop') return cleanOwn;
    if (!cleanOwn) return flatBase;
    const out: Record<string, SpacingValue> = {};
    if (flatBase) out.desktop = flatBase;
    out[viewport] = cleanOwn;
    return out;
  }
  const out: Record<string, SpacingValue> = {};
  for (const bp of ['desktop', 'tablet', 'mobile'] as const) {
    if (bp === viewport) {
      if (cleanOwn) out[bp] = cleanOwn;
    } else {
      const existing = parseSpacingBox(raw[bp]);
      if (existing) out[bp] = existing;
    }
  }
  return Object.keys(out).length > 0 ? out : undefined;
}

export function hasMixedDefinedValues(vals: Array<number | null | undefined>): boolean {
  const nums = vals.filter((v): v is number => typeof v === 'number');
  if (nums.length === 0) return false;
  if (nums.length < vals.length) return true;
  return nums.some(v => v !== nums[0]);
}

function isSpacingOnlyAccordion(sectionItems: readonly FieldSpec[]): boolean {
  const concrete = sectionItems.filter(f => f.type !== 'tab' && f.type !== 'message');
  return concrete.length > 0 && concrete.every(f => f.type === 'spacing');
}

/**
 * In `studio_block` context, normalizes spacing-only accordions (e.g. Section's "Gap" accordion)
 * and top-level spacing fields into one collapsed `Spacing` accordion, leaving mixed non-spacing
 * accordions (such as `[padding, color]`) untouched.
 */
export function normalizeStudioSpacingGroups(
  items: readonly FieldSpec[],
  spacingLabel: string,
): FieldSpec[] {
  const collectedSpacing: FieldSpec[] = [];
  const stripped: Array<FieldSpec | null> = [];
  let insertIndex = -1;

  for (let i = 0; i < items.length; i++) {
    const item = items[i];
    if (item.type === 'accordion' && !item.endpoint) {
      let endIdx = i + 1;
      while (endIdx < items.length && !(items[endIdx].type === 'accordion')) {
        endIdx++;
      }
      const hasExplicitEnd = endIdx < items.length && Boolean(items[endIdx].endpoint);
      const body = items.slice(i + 1, endIdx);
      if (isSpacingOnlyAccordion(body)) {
        if (insertIndex === -1) insertIndex = stripped.length;
        stripped.push(null);
        collectedSpacing.push(...body.filter(f => f.type === 'spacing'));
        i = hasExplicitEnd ? endIdx : endIdx - 1;
        continue;
      }
      stripped.push(...items.slice(i, hasExplicitEnd ? endIdx + 1 : endIdx));
      i = hasExplicitEnd ? endIdx : endIdx - 1;
      continue;
    }
    if (item.type === 'spacing') {
      if (insertIndex === -1) insertIndex = stripped.length;
      stripped.push(null);
      collectedSpacing.push(item);
      continue;
    }
    stripped.push(item);
  }

  if (collectedSpacing.length === 0 || insertIndex === -1) {
    return [...items];
  }

  const accHeader: FieldSpec = {
    key: STUDIO_SPACING_ACCORDION_KEY,
    type: 'accordion',
    label: spacingLabel,
    open_by_default: false,
  };
  const accEnd: FieldSpec = {
    key: `${STUDIO_SPACING_ACCORDION_KEY}_end`,
    type: 'accordion',
    label: '',
    endpoint: true,
  };
  const spacingBlock = [accHeader, ...collectedSpacing, accEnd];
  const out: FieldSpec[] = [];
  for (let i = 0; i < stripped.length; i++) {
    if (i === insertIndex) out.push(...spacingBlock);
    const entry = stripped[i];
    if (entry) out.push(entry);
  }
  return out;
}

export function summarizeSpacingGroup(
  fields: readonly FieldSpec[],
  values: Record<string, unknown>,
  viewport: FieldViewport,
  labels: { unset: string; padding: string; margin: string },
): string {
  const active: string[] = [];
  for (const field of fields) {
    if (field.type !== 'spacing') continue;
    const raw = values[field.key];
    const own = extractOwnViewportSpacing(raw, viewport);
    const inherited = resolveSpacingInheritedBox(raw, viewport, field.default);
    const box = own ?? inherited;
    if (!box) continue;
    const nums = SPACING_SIDES.map(s => box[s]).filter((n): n is number => typeof n === 'number');
    if (nums.length === 0) continue;
    const name = field.property === 'margin' ? labels.margin : labels.padding;
    const allEqual = nums.length === 4 && nums.every(n => n === nums[0]);
    active.push(allEqual ? `${name} ${nums[0]}px` : `${name}`);
  }
  return active.length > 0 ? active.join(' · ') : labels.unset;
}
