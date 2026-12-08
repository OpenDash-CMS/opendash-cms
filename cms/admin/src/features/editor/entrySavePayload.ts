import { seoAuthoringForSave } from './seoDraft.ts';
import type { ProductCommerceInput } from '../../api/commerce.ts';
import type { EditorDraftPayload } from './EditorDraftStore.ts';
import { diffEditorPayload } from './EditorDraftStore.ts';
import { supportAllowsField } from './editorFieldValidation.ts';
import type { ContentFieldValue } from '../content/types.ts';
import {
  effectiveContentTypeSettings,
  type EffectiveEditorConfigWithSettings,
} from '../../api/content.ts';

export interface BuildCompositeSaveArgs {
  typeKey: string;
  entryId: number | null;
  snapshot: EditorDraftPayload;
  baseline: EditorDraftPayload | null;
  config: EffectiveEditorConfigWithSettings;
  effectiveSettings: ReturnType<typeof effectiveContentTypeSettings>;
  nextPublication: 'draft' | 'published';
  expectedSchemaToken: string;
  activeFieldKeys: Set<string> | null | undefined;
  themeKeyDirty: boolean;
  selectedThemeKey: string | null;
  hasMultipleLocales: boolean;
  entryLocale: string;
  canWriteRoute: boolean;
  canWriteSeo: boolean;
  customCreatedAt: string | null;
  customUpdatedAt: string | null;
  commerce?: ProductCommerceInput;
}

export function buildCompositeEntrySavePayload(args: BuildCompositeSaveArgs) {
  const {
    typeKey,
    entryId,
    snapshot,
    baseline,
    config,
    effectiveSettings,
    nextPublication,
    expectedSchemaToken,
    activeFieldKeys,
    themeKeyDirty,
    selectedThemeKey,
    hasMultipleLocales,
    entryLocale,
    canWriteRoute,
    canWriteSeo,
    customCreatedAt,
    customUpdatedAt,
    commerce,
  } = args;

  const submitValues: Record<string, ContentFieldValue> = {};
  for (const [fk, eff] of Object.entries(config.effective_fields)) {
    if ((activeFieldKeys && !activeFieldKeys.has(fk)) || !eff.editable || !supportAllowsField(typeKey, fk, effectiveSettings)) {
      continue;
    }
    if (snapshot.cleared_fields.includes(fk)) {
      submitValues[fk] = null;
    } else if (fk in snapshot.values) {
      submitValues[fk] = snapshot.values[fk];
    }
  }

  return {
    ...(themeKeyDirty ? {
      [typeKey === 'page' ? 'page_layout_key' : 'custom_template_key']: selectedThemeKey,
    } : {}),
    expected_version: entryId === null ? undefined : (snapshot.version ?? undefined),
    expected_schema_token: expectedSchemaToken,
    title: snapshot.title.trim(),
    slug: snapshot.slug.trim(),
    publication_status: nextPublication,
    ...((effectiveSettings.supports.includes('builder') || snapshot.content_mode === 'editor')
      && baseline?.content_mode !== snapshot.content_mode
      ? { content_mode: snapshot.content_mode } : {}),
    values: submitValues,
    term_ids: baseline && diffEditorPayload(baseline, snapshot).includes('term_ids')
      ? snapshot.term_ids : undefined,
    ...(typeKey === 'post' && config.taxonomies.includes('category')
      && baseline?.primary_category_term_id !== snapshot.primary_category_term_id
      ? { primary_category_term_id: snapshot.primary_category_term_id } : {}),
    ...(effectiveSettings.hierarchical && (baseline?.parent_id !== snapshot.parent_id || snapshot.parent_id != null)
      ? { parent_id: snapshot.parent_id ?? null } : {}),
    ...((effectiveSettings.hierarchical || effectiveSettings.supports.includes('menu_order'))
      && baseline?.menu_order !== snapshot.menu_order
      ? { menu_order: snapshot.menu_order ?? 0 } : {}),
    ...(entryId === null ? { auto_unique_slug: true } : {}),
    ...(entryId === null && hasMultipleLocales && entryLocale ? { locale: entryLocale } : {}),
    ...(canWriteRoute ? {
      custom_path: snapshot.custom_path?.trim() ? snapshot.custom_path.trim() : null,
    } : {}),
    ...(canWriteSeo ? seoAuthoringForSave(snapshot) : {}),
    ...(canWriteSeo ? {
      seo: {
        title: snapshot.seo?.title?.trim() || null,
        description: snapshot.seo?.description?.trim() || null,
        og_image_id: snapshot.seo?.og_image_id?.trim() || null,
        canonical_url: snapshot.seo?.canonical_url?.trim() || null,
        noindex: Boolean(snapshot.seo?.noindex),
      },
    } : {}),
    ...(customCreatedAt ? { created_at: customCreatedAt } : {}),
    ...(customUpdatedAt ? { updated_at: customUpdatedAt } : {}),
    ...(commerce ? { commerce } : {}),
  };
}
