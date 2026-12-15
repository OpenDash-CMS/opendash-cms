import type { TemplateEditPolicy } from '../api/studio.ts';
import type { BlockNode, BuilderViewport } from './document.ts';
import type { FieldSpec } from '../fields/types.ts';
import { inheritMetadataDisplay } from '../i18n/metadata.ts';

export type SectionHeightMode = 'auto' | 'min' | 'full';
export type TagRestrictionReason = 'nested_only_section' | 'policy_restricted';

export interface ContextualFieldPolicyResult {
  fields: FieldSpec[];
  hasSectionHeightControls: boolean;
  legacyRowHAlign: string | null;
  tagRestricted: boolean;
  tagDisabled: boolean;
  tagRestrictionReason: TagRestrictionReason | null;
}

const RESPONSIVE_BPS: readonly BuilderViewport[] = ['desktop', 'tablet', 'mobile'];

function isPlainRecord(val: unknown): val is Record<string, unknown> {
  return Boolean(val) && typeof val === 'object' && !Array.isArray(val);
}

function isPositiveFiniteNumber(val: unknown): val is number {
  return typeof val === 'number' && Number.isFinite(val) && val > 0;
}

export function hasPositiveMinHeight(val: unknown): boolean {
  if (isPositiveFiniteNumber(val)) return true;
  if (!isPlainRecord(val)) return false;
  return RESPONSIVE_BPS.some(bp => isPositiveFiniteNumber(val[bp]));
}

export function inferSectionHeightMode(props: Record<string, unknown>): SectionHeightMode {
  if (props.full_screen === true) return 'full';
  if (hasPositiveMinHeight(props.min_height)) return 'min';
  return 'auto';
}

export function readResponsiveMinHeight(
  val: unknown,
  viewport: BuilderViewport,
): { explicit: number | undefined; effective: number | undefined; inheritedFrom: BuilderViewport | null } {
  if (typeof val === 'number' && Number.isFinite(val)) {
    return {
      explicit: viewport === 'desktop' ? val : undefined,
      effective: val > 0 ? val : undefined,
      inheritedFrom: viewport === 'desktop' || val <= 0 ? null : 'desktop',
    };
  }
  if (!isPlainRecord(val)) {
    return { explicit: undefined, effective: undefined, inheritedFrom: null };
  }
  const d = typeof val.desktop === 'number' && Number.isFinite(val.desktop) ? val.desktop : undefined;
  const t = typeof val.tablet === 'number' && Number.isFinite(val.tablet) ? val.tablet : undefined;
  const m = typeof val.mobile === 'number' && Number.isFinite(val.mobile) ? val.mobile : undefined;
  if (viewport === 'desktop') {
    return { explicit: d, effective: d && d > 0 ? d : undefined, inheritedFrom: null };
  }
  if (viewport === 'tablet') {
    if (t !== undefined) return { explicit: t, effective: t > 0 ? t : undefined, inheritedFrom: null };
    return { explicit: undefined, effective: d && d > 0 ? d : undefined, inheritedFrom: d && d > 0 ? 'desktop' : null };
  }
  if (m !== undefined) return { explicit: m, effective: m > 0 ? m : undefined, inheritedFrom: null };
  if (t !== undefined) return { explicit: undefined, effective: t > 0 ? t : undefined, inheritedFrom: t > 0 ? 'tablet' : null };
  return { explicit: undefined, effective: d && d > 0 ? d : undefined, inheritedFrom: d && d > 0 ? 'desktop' : null };
}

export function patchResponsiveMinHeight(
  prev: unknown,
  viewport: BuilderViewport,
  px: number | undefined,
): unknown {
  const clamped = px !== undefined && Number.isFinite(px) && px > 0 ? Math.min(960, Math.round(px)) : undefined;
  if (!isPlainRecord(prev)) {
    if (viewport === 'desktop') return clamped;
    const base: Record<string, number> = {};
    if (typeof prev === 'number' && Number.isFinite(prev) && prev > 0) base.desktop = prev;
    if (clamped !== undefined) base[viewport] = clamped;
    return Object.keys(base).length > 0 ? base : undefined;
  }
  const next: Record<string, number> = {};
  for (const bp of RESPONSIVE_BPS) {
    if (bp !== viewport && isPositiveFiniteNumber(prev[bp])) next[bp] = prev[bp] as number;
  }
  if (clamped !== undefined) next[viewport] = clamped;
  return Object.keys(next).length > 0 ? next : undefined;
}

/**
 * Computes Section prop updates for Height mode changes.
 * Returning `null` means switching to `'min'` requires a confirmed positive number first (no AST mutation yet).
 */
export function buildSectionHeightTransition(
  props: Record<string, unknown>,
  nextMode: SectionHeightMode,
  nextMinHeight?: unknown,
): Record<string, unknown> | null {
  if (nextMode === 'auto') {
    const next: Record<string, unknown> = { ...props, full_screen: false };
    delete next.min_height;
    return next;
  }
  if (nextMode === 'full') {
    return { ...props, full_screen: true };
  }
  const candidate = nextMinHeight !== undefined ? nextMinHeight : props.min_height;
  if (!hasPositiveMinHeight(candidate)) {
    return null;
  }
  return { ...props, full_screen: false, min_height: candidate };
}

/** Mirrors backend `blocks_layout_grid::resolve_row_layout_mode` in opendash-engine. */
export function resolveRowLayoutMode(
  rowNode: Pick<BlockNode, 'block_id' | 'props' | 'children'> | null | undefined,
): 'equal' | 'grid_12' {
  if (!rowNode || rowNode.block_id !== 'core/row') return 'equal';
  const explicit = rowNode.props?.layout_mode;
  if (typeof explicit === 'string') {
    return explicit.trim() === 'grid_12' ? 'grid_12' : 'equal';
  }
  if (rowNode.props && Object.prototype.hasOwnProperty.call(rowNode.props, 'columns') && rowNode.props.columns !== undefined) {
    return 'equal';
  }
  if (
    rowNode.children?.some(
      child =>
        child.block_id === 'core/column'
        && child.props
        && Object.prototype.hasOwnProperty.call(child.props, 'span')
        && child.props.span !== undefined,
    )
  ) {
    return 'grid_12';
  }
  return 'equal';
}

export function isDefaultRowHAlign(val: unknown): boolean {
  return val === undefined || val === null || val === '' || val === 'start';
}

export function applyStudioContextualFieldPolicy({
  node,
  parentNode,
  fields,
  editPolicy,
  isRoot,
}: {
  node: BlockNode;
  parentNode: BlockNode | null;
  fields: readonly FieldSpec[];
  editPolicy?: TemplateEditPolicy | null;
  isRoot: boolean;
}): ContextualFieldPolicyResult {
  const props = node.props ?? {};
  const isSection = node.block_id === 'core/section';
  const hasSectionHeightControls = isSection && fields.some(f => f.key === 'full_screen' || f.key === 'min_height');
  const rowMode = node.block_id === 'core/row' ? resolveRowLayoutMode(node) : null;
  const parentRowMode = node.block_id === 'core/column' && parentNode?.block_id === 'core/row'
    ? resolveRowLayoutMode(parentNode)
    : null;
  const stackBelow = typeof props.stack_below === 'string' ? props.stack_below : 'md';
  const legacyRowHAlign = node.block_id === 'core/row' && !isDefaultRowHAlign(props.h_align)
    ? String(props.h_align)
    : null;

  let tagRestricted = false;
  let tagDisabled = false;
  let tagRestrictionReason: TagRestrictionReason | null = null;

  const out: FieldSpec[] = [];
  for (const field of fields) {
    if (hasSectionHeightControls && (field.key === 'full_screen' || field.key === 'min_height')) {
      continue;
    }
    if (node.block_id === 'core/column' && field.key === 'span' && parentRowMode !== 'grid_12') {
      continue;
    }
    if (node.block_id === 'core/row') {
      if (field.key === 'columns' && rowMode !== 'equal') continue;
      if (field.key === 'reverse_mobile' && stackBelow === 'none') continue;
      if (field.key === 'h_align') continue;
    }
    if (isSection && field.key === 'tag' && (editPolicy || !isRoot)) {
      const allowed = isRoot
        ? (editPolicy?.allowed_root_tags ?? field.options?.map(o => o.value) ?? ['section'])
        : ['section'];
      const filteredOpts = field.options?.filter(opt => allowed.includes(opt.value)) ?? [];
      const shrunk = Boolean(field.options && filteredOpts.length < field.options.length);
      if (shrunk || filteredOpts.length <= 1 || !isRoot) {
        tagRestricted = true;
        tagDisabled = filteredOpts.length <= 1;
        tagRestrictionReason = !isRoot ? 'nested_only_section' : 'policy_restricted';
      }
      const nextTagField = inheritMetadataDisplay({ ...field, options: filteredOpts }, field);
      out.push(nextTagField);
      continue;
    }
    out.push(field);
  }

  return {
    fields: out,
    hasSectionHeightControls,
    legacyRowHAlign,
    tagRestricted,
    tagDisabled,
    tagRestrictionReason,
  };
}

export interface LayoutGroupLabels {
  backgroundOverlay: string;
  borderEffects: string;
  htmlTagSticky: string;
  mobileOrder: string;
  gridPosition: string;
  surfaceRadius: string;
  stickyLayer: string;
  surfaceBox: string;
  spacing: string;
}

interface LayoutSpecPlan {
  primary: readonly string[];
  accordions: ReadonlyArray<{ key: string; labelKey: keyof LayoutGroupLabels; keys: readonly string[] }>;
}

const LAYOUT_SPECS: Readonly<Record<string, LayoutSpecPlan>> = {
  'core/section': {
    primary: ['content_width', 'spacing_y', 'surface'],
    accordions: [
      {
        key: 'od_layout_bg',
        labelKey: 'backgroundOverlay',
        keys: ['bg_color', 'bg_gradient', 'bg_image', 'bg_video', 'bg_overlay', 'bg_focal_x', 'bg_focal_y', 'text_scheme'],
      },
      { key: 'od_layout_border', labelKey: 'borderEffects', keys: ['border', 'bleed', 'reveal', 'reveal_delay'] },
      { key: 'od_layout_spacing', labelKey: 'spacing', keys: ['padding', 'margin'] },
      { key: 'od_layout_tag', labelKey: 'htmlTagSticky', keys: ['tag', 'sticky'] },
    ],
  },
  'core/row': {
    primary: ['layout_mode', 'columns', 'gap', 'stack_below', 'v_align'],
    accordions: [
      { key: 'od_layout_mobile', labelKey: 'mobileOrder', keys: ['reverse_mobile', 'equal_rows'] },
      { key: 'od_layout_spacing', labelKey: 'spacing', keys: ['padding', 'margin'] },
    ],
  },
  'core/column': {
    primary: ['span', 'v_align', 'surface', 'text_align'],
    accordions: [
      { key: 'od_layout_grid_pos', labelKey: 'gridPosition', keys: ['row_span', 'order'] },
      { key: 'od_layout_surface', labelKey: 'surfaceRadius', keys: ['tone', 'bg_color', 'radius', 'hover_effect'] },
      { key: 'od_layout_sticky', labelKey: 'stickyLayer', keys: ['sticky', 'sticky_offset', 'z_index'] },
      { key: 'od_layout_spacing', labelKey: 'spacing', keys: ['padding', 'margin'] },
    ],
  },
  'core/stack': {
    primary: ['direction', 'gap', 'justify', 'align', 'wrap'],
    accordions: [
      {
        key: 'od_layout_stack_surface',
        labelKey: 'surfaceBox',
        keys: ['surface', 'tone', 'bg_color', 'radius', 'hover_effect', 'max_width', 'center_box', 'z_index'],
      },
      { key: 'od_layout_spacing', labelKey: 'spacing', keys: ['padding', 'margin'] },
    ],
  },
  'core/divider': {
    primary: ['line_style', 'thickness', 'width_pct', 'align', 'color'],
    accordions: [
      { key: 'od_layout_spacing', labelKey: 'spacing', keys: ['padding', 'margin'] },
    ],
  },
  'core/spacer': {
    primary: ['height'],
    accordions: [],
  },
};

export function isStandardizedLayoutBlock(blockId: string): boolean {
  return Object.prototype.hasOwnProperty.call(LAYOUT_SPECS, blockId);
}

/**
 * Reorders and groups fields for the 6 Core Layout blocks into focused primary controls plus
 * collapsed secondary accordions, while keeping any custom/synthetic tabs or accordions intact.
 */
export function organizeLayoutBlockFields(
  blockId: string,
  fields: readonly FieldSpec[],
  labels: LayoutGroupLabels,
): FieldSpec[] {
  const plan = LAYOUT_SPECS[blockId];
  if (!plan || fields.length === 0) return [...fields];

  const preservedTail: FieldSpec[] = [];
  const layoutCandidates: FieldSpec[] = [];
  let keepingCustom = false;
  let keepingTab = false;
  let skipGeneratedAcc = false;

  for (const f of fields) {
    if (f.type === 'tab') {
      keepingTab = true;
      keepingCustom = false;
      skipGeneratedAcc = false;
      preservedTail.push(f);
      continue;
    }
    if (keepingTab) {
      preservedTail.push(f);
      continue;
    }
    if (f.type === 'accordion') {
      if (f.endpoint) {
        if (keepingCustom) preservedTail.push(f);
        keepingCustom = false;
        skipGeneratedAcc = false;
      } else if (f.key.startsWith('od_fs_acc_')) {
        skipGeneratedAcc = true;
        keepingCustom = false;
      } else {
        keepingCustom = true;
        skipGeneratedAcc = false;
        preservedTail.push(f);
      }
      continue;
    }
    if (keepingCustom) {
      preservedTail.push(f);
    } else {
      layoutCandidates.push(f);
    }
  }
  void skipGeneratedAcc;

  return buildOrganizedLayout(plan, layoutCandidates, preservedTail, labels);
}

function buildOrganizedLayout(
  plan: LayoutSpecPlan,
  concrete: readonly FieldSpec[],
  preservedTail: readonly FieldSpec[],
  labels: LayoutGroupLabels,
): FieldSpec[] {
  const byKey = new Map(concrete.map(f => [f.key, f]));
  const used = new Set<string>();
  const out: FieldSpec[] = [];

  for (const key of plan.primary) {
    const f = byKey.get(key);
    if (f) {
      out.push(f);
      used.add(key);
    }
  }

  const secondarySections: FieldSpec[] = [];
  for (const sec of plan.accordions) {
    const matched: FieldSpec[] = [];
    for (const key of sec.keys) {
      const f = byKey.get(key);
      if (f && !used.has(key)) {
        matched.push(f);
        used.add(key);
      }
    }
    if (matched.length > 0) {
      secondarySections.push(
        { key: sec.key, type: 'accordion', label: labels[sec.labelKey], open_by_default: false },
        ...matched,
        { key: `${sec.key}_end`, type: 'accordion', label: '', endpoint: true },
      );
    }
  }

  for (const f of concrete) {
    if (!used.has(f.key)) out.push(f);
  }
  out.push(...preservedTail, ...secondarySections);
  return out;
}
