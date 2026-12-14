import { __ } from '../i18n/index.tsx';
import type { BuilderDocument } from '../builder/document.ts';
import type {
  HomepagePreview,
  TemplateEffectiveSource,
  TemplatePreviewEntry,
  TemplatePreviewTerm,
  TemplateTargetInput,
} from './builder.ts';
import { requestJson } from './client.ts';
import type { ThemeDesignTokens } from './designTokens.ts';
import type { GeneralSettingsDraft } from './settings.ts';

export type StudioTargetGroup =
  | 'parts'
  | 'core'
  | 'content_types'
  | 'taxonomies'
  | 'page_layouts'
  | 'custom_templates'
  | 'overrides';

export type EntryContentRule = 'required_or_entry_block' | 'optional_max_one' | 'forbidden';

export interface ThemePartEditor {
  label: string; group: 'primary' | 'advanced';
  data_context: 'site' | 'entry' | 'listing' | 'taxonomy' | 'search' | 'not_found';
  preview_target: string | null;
}
export interface TemplateEditIssue {
  code: string; node_id: string | null; field_path: string | null;
  blocking: boolean; message_key: string; message_params: string[];
}
export interface TemplateEditPolicy {
  version: number; data_context: string; entry_content_rule: EntryContentRule;
  allowed_root_tags: string[]; max_depth: number; max_nodes: number; max_bytes: number;
}
export interface PartReference {
  kind: 'block_ref' | 'shell_call'; reference_id: string; target_key: string;
  node_id: string | null; label: string;
}
export interface TemplatePreviewContext {
  parent_target_key: string;
  part_path: Pick<PartReference, 'kind' | 'reference_id'>[];
}
export interface StudioTargetItem {
  canonical_target_key: string;
  label: string;
  group: StudioTargetGroup;
  target: TemplateTargetInput;
  override_id: number | null;
  version: number | null;
  effective_source: TemplateEffectiveSource;
  entry_content_rule: EntryContentRule;
  has_theme_source: boolean;
  editor_kind: 'builder' | 'html';
  part_editor?: ThemePartEditor | null;
  inherited_target_key?: string | null;
}

export interface StudioTargetsResponse {
  active_theme_id: string | null;
  active_theme_name: string | null;
  items: StudioTargetItem[];
}

export interface StudioTemplateDocument {
  resolution?: { requested_key: string; resolved_root_key: string | null; source_kind: string; read_only_reason: string | null; candidates: { target_key: string; reason: string }[] } | null;
  parent_usage?: { items: string[]; total: number } | null;
  target: TemplateTargetInput;
  canonical_target_key: string;
  resolved_root_key: string | null;
  region_key: string | null;
  effective_source: TemplateEffectiveSource;
  editable: boolean;
  document: BuilderDocument | null;
  override_id: number | null;
  version: number | null;
  active_theme_id: string | null;
  revision_digest: string | null;
  source_token: string;
  own_source_token: string;
  diagnostics: string[];
  references: PartReference[];
  edit_policy: TemplateEditPolicy;
  part_editor: ThemePartEditor | null;
  inherited_target_key: string | null;
}

export function getStudioTemplateDocument(
  target: string, previewLocale: string, signal?: AbortSignal,
): Promise<StudioTemplateDocument> {
  const query = new URLSearchParams({ target, preview_locale: previewLocale });
  return requestJson(`/api/admin/studio/template-document?${query}`, {
    signal, defaultErrorMessage: __("Could not load the effective template document."),
  });
}

export interface TransientStudioOverrides {
  general?: GeneralSettingsDraft;
  global_options?: Record<string, unknown>;
  theme_options?: Record<string, unknown>;
  design_tokens?: ThemeDesignTokens;
  menu_slots?: Record<string, number | null>;
  options_pages?: Record<string, Record<string, unknown>>;
}

export interface StudioPreviewInput {
  target: TemplateTargetInput;
  document?: BuilderDocument | null;
  preview_entry?: TemplatePreviewEntry | null;
  preview_term?: TemplatePreviewTerm | null;
  preview_annotations?: boolean;
  preview_locale?: string | null;
  transient?: TransientStudioOverrides | null;
  preview_context?: TemplatePreviewContext | null;
  validation_generation?: number;
}

export function getStudioTargets(signal?: AbortSignal): Promise<StudioTargetsResponse> {
  return requestJson<StudioTargetsResponse>('/api/admin/studio/targets', {
    signal,
    defaultErrorMessage: __("Could not load OpenDash Studio targets."),
  });
}

export function postStudioPreview(
  input: StudioPreviewInput,
  csrfToken: string,
  signal?: AbortSignal,
): Promise<HomepagePreview> {
  const payload: Record<string, unknown> = { target: input.target };
  if (input.validation_generation !== undefined) payload.validation_generation = input.validation_generation;
  if (input.preview_context) payload.preview_context = input.preview_context;
  if (input.document !== undefined) payload.document = input.document;
  if (input.preview_entry !== undefined) payload.preview_entry = input.preview_entry;
  if (input.preview_term !== undefined) payload.preview_term = input.preview_term;
  if (input.preview_annotations !== undefined) payload.preview_annotations = input.preview_annotations;
  if (input.preview_locale) payload.preview_locale = input.preview_locale;
  if (input.transient !== undefined && input.transient !== null) {
    const transient: TransientStudioOverrides = {};
    if (input.transient.general) {
      transient.general = {
        site_title: input.transient.general.site_title,
        tagline: input.transient.general.tagline,
        timezone: input.transient.general.timezone,
      };
    }
    if (input.transient.global_options) {
      transient.global_options = input.transient.global_options;
    }
    if (input.transient.theme_options) {
      transient.theme_options = input.transient.theme_options;
    }
    if (input.transient.design_tokens !== undefined) {
      transient.design_tokens = input.transient.design_tokens;
    }
    if (input.transient.menu_slots) {
      transient.menu_slots = input.transient.menu_slots;
    }
    if (input.transient.options_pages && Object.keys(input.transient.options_pages).length > 0) {
      transient.options_pages = input.transient.options_pages;
    }
    if (Object.keys(transient).length > 0) {
      payload.transient = transient;
    }
  }
  return requestJson<HomepagePreview>('/api/admin/studio/preview', {
    method: 'POST',
    csrfToken,
    contentType: 'application/json',
    signal,
    body: JSON.stringify(payload),
    defaultErrorMessage: __("Could not generate the OpenDash Studio preview."),
  });
}
