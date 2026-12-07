import { requestJson } from '../../api/client.ts';
import {
  effectiveContentTypeSettings,
  type ContentListColumn,
  type ContentTypeSettings,
  type OwnedContentTypeWithSettings,
} from '../../api/content.ts';
import type { TaxonomyDefinition } from '../../api/taxonomy.ts';
import { __ } from '../../i18n/index.tsx';
import type { AuthUser } from '../../types.ts';
import type { ContentTypeCreationDraft } from './ContentTypeForm.tsx';

export interface ConfiguredTaxonomies {
  taxonomies: string[];
  effective: string[];
  has_override: boolean;
  /** Read under the same backend snapshot as taxonomies for safe CAS. */
  type_version: number;
}

export interface SavedTaxonomyDraft {
  /** Version and exact membership from the moment the user began editing. */
  baseVersion: number;
  baseline: string[];
  selected: string[];
  stale: boolean;
}

export interface SavedCptSettingsDraft {
  /** Version of the server CPT before the user's unsaved edits. */
  baseVersion: number;
  baselineLabel: string;
  baselineSingularLabel: string;
  baselineDescription: string;
  baselineRewriteBase: string;
  baselineSettings: ContentTypeSettings;
  label: string;
  singularLabel: string;
  description: string;
  rewriteBase: string;
  settings: ContentTypeSettings;
  stale: boolean;
}

export interface LoadedTaxonomyState {
  identity: string;
  available: TaxonomyDefinition[];
  applied: string[];
  baseVersion: number;
  stale: boolean;
}

// Module-level RAM only, never browser storage. A 401 removes the component
// without clearing this map; re-login to another site/account/role cannot read
// another identity's drafts. Include CPT key to safely switch CPTs and return.
export const taxonomyDraftMemory = new Map<string, SavedTaxonomyDraft>();
export const settingsDraftMemory = new Map<string, SavedCptSettingsDraft>();
export const createCptDraftMemory = new Map<string, ContentTypeCreationDraft>();

export const scopeKey = (
  siteId: string | undefined,
  user: AuthUser | null | undefined,
  typeKey: string,
): string | null =>
  siteId && siteId !== 'default-site' && user?.id && user.role === 'admin' && typeKey
    ? JSON.stringify([siteId, user.id, user.role, typeKey])
    : null;

export const sameKeys = (left: string[], right: string[]): boolean =>
  [...left].sort().join('\u0000') === [...right].sort().join('\u0000');

export const copyColumns = (cols?: ContentListColumn[]): ContentListColumn[] =>
  (cols ?? []).map(c => ({ ...c }));

export const copySettings = (value: ContentTypeSettings): ContentTypeSettings => ({
  ...value,
  supports: [...value.supports],
  list_columns: copyColumns(value.list_columns),
});

export interface CptSettingsMeta {
  label: string;
  singularLabel: string;
  description: string;
  rewriteBase: string;
  settings: ContentTypeSettings;
}

export const settingsDiffer = (meta: CptSettingsMeta, base: CptSettingsMeta): boolean =>
  meta.label !== base.label ||
  meta.singularLabel !== base.singularLabel ||
  meta.description !== base.description ||
  meta.rewriteBase !== base.rewriteBase ||
  meta.settings.public !== base.settings.public ||
  meta.settings.has_archive !== base.settings.has_archive ||
  Boolean(meta.settings.hierarchical) !== Boolean(base.settings.hierarchical) ||
  (meta.settings.archive_per_page ?? 12) !== (base.settings.archive_per_page ?? 12) ||
  (meta.settings.default_sort ?? 'published_at_desc') !== (base.settings.default_sort ?? 'published_at_desc') ||
  Boolean(meta.settings.exclude_from_sitemap) !== Boolean(base.settings.exclude_from_sitemap) ||
  (meta.settings.menu_name ?? '') !== (base.settings.menu_name ?? '') ||
  (meta.settings.menu_icon ?? '') !== (base.settings.menu_icon ?? '') ||
  (meta.settings.menu_position ?? 50) !== (base.settings.menu_position ?? 50) ||
  (meta.settings.show_in_menu !== false) !== (base.settings.show_in_menu !== false) ||
  JSON.stringify(meta.settings.list_columns ?? []) !== JSON.stringify(base.settings.list_columns ?? []) ||
  meta.settings.publication !== base.settings.publication ||
  !sameKeys(meta.settings.supports, base.settings.supports);

export function getConfiguredTaxonomies(typeKey: string, signal?: AbortSignal): Promise<ConfiguredTaxonomies> {
  return requestJson(`/api/admin/taxonomy/eligibility/${encodeURIComponent(typeKey)}/configured`, {
    signal,
    defaultErrorMessage: __("Could not load configured taxonomies."),
  });
}

export function putTaxonomyEligibility(
  typeKey: string,
  version: number,
  taxonomies: string[],
  token: string,
): Promise<OwnedContentTypeWithSettings> {
  return requestJson(`/api/admin/taxonomy/eligibility/${encodeURIComponent(typeKey)}`, {
    method: 'PUT',
    csrfToken: token,
    ifMatchVersion: version,
    contentType: 'application/json',
    body: JSON.stringify({ taxonomies, expected_version: version }),
    defaultErrorMessage: __("Could not update assigned taxonomies."),
  });
}

export function buildRebasedCptDraft(
  activeKey: string,
  fresh: OwnedContentTypeWithSettings,
  saved: SavedCptSettingsDraft,
): {
  conflicts: string[];
  mergedLabel: string;
  mergedSingular: string;
  mergedDesc: string;
  mergedRewrite: string;
  mergedSettings: ContentTypeSettings;
  nextDraft: SavedCptSettingsDraft;
} {
  const newSettings = effectiveContentTypeSettings(activeKey, fresh.descriptor.settings);
  const freshSingular = fresh.descriptor.singular_label ?? '';
  const freshDesc = fresh.descriptor.description ?? '';
  const freshRewrite = fresh.rewrite_base ?? '';
  const prev = saved.baselineSettings;
  const changed = {
    label: saved.label !== saved.baselineLabel,
    singularLabel: saved.singularLabel !== saved.baselineSingularLabel,
    description: saved.description !== saved.baselineDescription,
    rewriteBase: saved.rewriteBase !== saved.baselineRewriteBase,
    public: saved.settings.public !== prev.public,
    has_archive: saved.settings.has_archive !== prev.has_archive,
    hierarchical: Boolean(saved.settings.hierarchical) !== Boolean(prev.hierarchical),
    publication: saved.settings.publication !== prev.publication,
    supports: !sameKeys(saved.settings.supports, prev.supports),
  };
  const conflicts = [
    ...(changed.label && fresh.descriptor.label !== saved.baselineLabel ? ['label'] : []),
    ...(changed.singularLabel && freshSingular !== saved.baselineSingularLabel ? ['singular_label'] : []),
    ...(changed.description && freshDesc !== saved.baselineDescription ? ['description'] : []),
    ...(changed.rewriteBase && freshRewrite !== saved.baselineRewriteBase ? ['rewrite_base'] : []),
    ...(changed.public && newSettings.public !== prev.public ? ['public'] : []),
    ...(changed.has_archive && newSettings.has_archive !== prev.has_archive ? ['has_archive'] : []),
    ...(changed.hierarchical && Boolean(newSettings.hierarchical) !== Boolean(prev.hierarchical) ? ['hierarchical'] : []),
    ...(changed.publication && newSettings.publication !== prev.publication ? ['publication'] : []),
    ...(changed.supports && !sameKeys(newSettings.supports, prev.supports) ? ['supports'] : []),
  ];
  const mergedSettings: ContentTypeSettings = {
    ...newSettings,
    public: changed.public ? saved.settings.public : newSettings.public,
    has_archive: changed.has_archive ? saved.settings.has_archive : newSettings.has_archive,
    hierarchical: changed.hierarchical ? saved.settings.hierarchical : newSettings.hierarchical,
    publication: changed.publication ? saved.settings.publication : newSettings.publication,
    supports: [...(changed.supports ? saved.settings.supports : newSettings.supports)],
    list_columns: copyColumns(saved.settings.list_columns),
  };
  const mergedLabel = changed.label ? saved.label : fresh.descriptor.label;
  const mergedSingular = changed.singularLabel ? saved.singularLabel : freshSingular;
  const mergedDesc = changed.description ? saved.description : freshDesc;
  const mergedRewrite = changed.rewriteBase ? saved.rewriteBase : freshRewrite;
  const nextDraft: SavedCptSettingsDraft = {
    baseVersion: fresh.version,
    baselineLabel: fresh.descriptor.label,
    baselineSingularLabel: freshSingular,
    baselineDescription: freshDesc,
    baselineRewriteBase: freshRewrite,
    baselineSettings: copySettings(newSettings),
    label: mergedLabel,
    singularLabel: mergedSingular,
    description: mergedDesc,
    rewriteBase: mergedRewrite,
    settings: copySettings(mergedSettings),
    stale: false,
  };
  return { conflicts, mergedLabel, mergedSingular, mergedDesc, mergedRewrite, mergedSettings, nextDraft };
}
