import { __ } from '../../i18n/index.tsx';
import type { EntryRouteSnapshot, EntrySeoSnapshot } from '../../api/seo.ts';
import type {
  CompositeEntrySaveResult,
  ContentEntryRecord,
  ContentFieldValue,
} from '../content/types.ts';
import { diffEditorPayload, type EditorDraftPayload } from './EditorDraftStore.ts';

function cloneDraftValue<T>(value: T): T {
  if (Array.isArray(value)) {
    return value.map(item => cloneDraftValue(item)) as unknown as T;
  }
  if (value && typeof value === 'object') {
    const out: Record<string, unknown> = {};
    for (const [k, v] of Object.entries(value as Record<string, unknown>)) {
      if (v !== undefined) {
        out[k] = cloneDraftValue(v);
      }
    }
    return out as T;
  }
  return value;
}

/** Deep-clone an editor draft payload so baseline and draft references never alias. */
export function cloneEditorDraftPayload(payload: EditorDraftPayload): EditorDraftPayload {
  return cloneDraftValue(payload);
}

const EMPTY_SEO = { title: null, description: null, og_image_id: null, canonical_url: null, noindex: false };

export function resolveEntryThemeKeys(typeKey: string, entry: ContentEntryRecord) {
  const pageLayoutKey = (entry as ContentEntryRecord & { page_layout_key?: string | null }).page_layout_key ?? null;
  const customTemplateKey =
    (entry as ContentEntryRecord & { custom_template_key?: string | null }).custom_template_key ?? null;
  return {
    pageLayoutKey,
    customTemplateKey,
    themeKey: typeKey === 'page' ? pageLayoutKey : customTemplateKey,
  };
}

export function buildNewEntryBaseline(publication: 'draft_publish' | 'immediate'): EditorDraftPayload {
  return {
    id: null,
    version: null,
    title: '',
    slug: '',
    slug_touched: false,
    publication_status: publication === 'draft_publish' ? 'draft' : 'published',
    content_mode: 'editor',
    values: {},
    cleared_fields: [],
    term_ids: [],
    primary_category_term_id: null,
    parent_id: null,
    menu_order: 0,
    page_layout_key: null,
    custom_template_key: null,
    custom_path: '',
    seo: EMPTY_SEO,
  };
}

export function buildLoadedEntryBaseline(
  typeKey: string,
  rec: ContentEntryRecord,
  allowedValues: Record<string, ContentFieldValue>,
  routeSnap: EntryRouteSnapshot | null,
  seoSnap: EntrySeoSnapshot | null,
): EditorDraftPayload {
  const { pageLayoutKey, customTemplateKey } = resolveEntryThemeKeys(typeKey, rec);
  return {
    id: rec.id,
    version: rec.version,
    title: rec.title,
    slug: rec.slug,
    slug_touched: true,
    locale: rec.locale,
    publication_status: rec.publication_status,
    content_mode: rec.content_mode,
    values: allowedValues,
    cleared_fields: [],
    term_ids: rec.term_ids ?? [],
    primary_category_term_id: rec.primary_category_term_id ?? null,
    parent_id: rec.parent_id ?? null,
    menu_order: rec.menu_order ?? 0,
    page_layout_key: pageLayoutKey,
    custom_template_key: customTemplateKey,
    custom_path: routeSnap?.custom_path ?? '',
    seo_authoring: seoSnap?.seo_authoring,
    seo: seoSnap
      ? {
          title: seoSnap.title,
          description: seoSnap.description,
          og_image_id: seoSnap.og_image_id,
          canonical_url: seoSnap.canonical_url,
          noindex: seoSnap.noindex,
        }
      : EMPTY_SEO,
  };
}

export function buildSavedEntryDraftPayload(
  typeKey: string,
  snapshot: EditorDraftPayload,
  res: CompositeEntrySaveResult,
): EditorDraftPayload {
  const { pageLayoutKey, customTemplateKey } = resolveEntryThemeKeys(typeKey, res.entry);
  return {
    ...snapshot,
    custom_created_at: null,
    custom_updated_at: null,
    id: res.entry.id,
    version: res.entry.version,
    title: res.entry.title,
    slug: res.entry.slug,
    slug_touched: true,
    locale: res.entry.locale,
    publication_status: res.entry.publication_status,
    content_mode: res.entry.content_mode,
    values: res.entry.values,
    cleared_fields: [],
    term_ids: res.entry.term_ids ?? snapshot.term_ids,
    primary_category_term_id: res.entry.primary_category_term_id ?? null,
    parent_id: res.entry.parent_id ?? null,
    menu_order: res.entry.menu_order ?? 0,
    page_layout_key: pageLayoutKey,
    custom_template_key: customTemplateKey,
    custom_path: res.custom_path ?? '',
    seo_authoring: res.seo_authoring,
    seo_proposal_acceptance: undefined,
    seo: res.seo
      ? {
          title: res.seo.title,
          description: res.seo.description,
          og_image_id: res.seo.og_image_id,
          canonical_url: res.seo.canonical_url,
          noindex: res.seo.noindex,
        }
      : snapshot.seo,
  };
}

export function extractMediaPickerSelectedIds(
  raw: ContentFieldValue | undefined,
  kind: 'image' | 'gallery',
): string[] {
  if (Array.isArray(raw)) return raw.map(String);
  if (typeof raw === 'string') {
    return kind === 'gallery'
      ? raw.split(/[\n,]+/).map(id => id.trim()).filter(Boolean)
      : raw
        ? [raw]
        : [];
  }
  return [];
}

export type DirtySectionKey =
  | 'title_slug'
  | 'status_schedule'
  | 'body'
  | 'mixed_html'
  | 'content_fields'
  | 'taxonomies'
  | 'seo'
  | 'route'
  | 'attributes'
  | 'template'
  | 'metabox';

export interface SummarizeDirtySectionsInput {
  baseline: EditorDraftPayload | null;
  draft: EditorDraftPayload | null;
  themeKeyDirty: boolean;
  metaboxDirty: boolean;
  mixedSourceDirty: boolean;
}

const SECTION_LABELS: Record<DirtySectionKey, () => string> = {
  title_slug: () => __('Title & slug'),
  status_schedule: () => __('Status & schedule'),
  body: () => __('Body content'),
  mixed_html: () => __('Unapplied slot HTML'),
  content_fields: () => __('Content fields'),
  taxonomies: () => __('Taxonomies'),
  seo: () => __('SEO'),
  route: () => __('Custom URL path'),
  attributes: () => __('Attributes & order'),
  template: () => __('Theme template'),
  metabox: () => __('Plugin metaboxes'),
};

function fieldKeyToSection(key: string): DirtySectionKey {
  if (key === 'title' || key === 'slug') return 'title_slug';
  if (key === 'publication_status' || key === 'custom_created_at' || key === 'custom_updated_at') {
    return 'status_schedule';
  }
  if (key === 'body' || key === 'content_mode') return 'body';
  if (key === 'term_ids' || key === 'primary_category_term_id') return 'taxonomies';
  if (key === 'seo' || key === 'seo_authoring' || key === 'seo_proposal_acceptance') return 'seo';
  if (key === 'custom_path') return 'route';
  if (key === 'parent_id' || key === 'menu_order') return 'attributes';
  if (key === 'page_layout_key' || key === 'custom_template_key') return 'template';
  return 'content_fields';
}

/** Compute ordered unique dirty section identifiers from baseline/draft divergence and sub-editors. */
export function summarizeDirtySectionKeys({
  baseline,
  draft,
  themeKeyDirty,
  metaboxDirty,
  mixedSourceDirty,
}: SummarizeDirtySectionsInput): DirtySectionKey[] {
  const seen = new Set<DirtySectionKey>();
  if (baseline && draft) {
    for (const key of diffEditorPayload(baseline, draft)) {
      seen.add(fieldKeyToSection(key));
    }
  }
  if (themeKeyDirty) seen.add('template');
  if (mixedSourceDirty) seen.add('mixed_html');
  if (metaboxDirty) seen.add('metabox');

  const ordered: DirtySectionKey[] = [
    'title_slug',
    'status_schedule',
    'body',
    'mixed_html',
    'content_fields',
    'taxonomies',
    'seo',
    'route',
    'attributes',
    'template',
    'metabox',
  ];
  return ordered.filter(section => seen.has(section));
}

/** Return localized human-readable section names for unsaved-change summaries. */
export function summarizeDirtySections(input: SummarizeDirtySectionsInput): string[] {
  return summarizeDirtySectionKeys(input).map(key => SECTION_LABELS[key]());
}
