import type { FieldSpec } from '../../fields/types.ts';
import { __ } from '../../i18n/index.tsx';
import type { FieldGroupDomain, LocationRuleGroups } from '../content/types.ts';
import { countDataFields, locationHasEntryTaxonomy } from './fieldBuilderHelpers.ts';

export type FieldEditorTab = 'general' | 'validation' | 'presentation' | 'conditions';

export interface FieldValidationIssue {
  path: string;
  message: string;
  tab: FieldEditorTab;
}

export interface FieldGroupValidationResult {
  formError: string;
  fieldErrors: Record<string, FieldValidationIssue>;
  firstPath: string | null;
}

const KEY_RE = /^[a-z][a-z0-9_]{0,63}$/;
const CSS_VAR_RE = /^--[a-zA-Z0-9_-]{1,62}$/;

function isUiOnly(spec: FieldSpec): boolean {
  return spec.type === 'tab' || spec.type === 'accordion' || spec.type === 'message';
}

function recordIssue(
  out: Record<string, FieldValidationIssue>,
  path: string,
  message: string,
  tab: FieldEditorTab,
): void {
  if (!out[path]) {
    out[path] = { path, message, tab };
  }
}

export function validateFieldGroupFields(
  fields: readonly FieldSpec[],
  domain: FieldGroupDomain,
  adminOnlyLocation: boolean,
  location: LocationRuleGroups,
  parentPath = '',
  depth = 0,
  out: Record<string, FieldValidationIssue> = {},
): Record<string, FieldValidationIssue> {
  const keyCounts = new Map<string, number>();
  for (const spec of fields) {
    const trimmed = spec.key.trim();
    if (trimmed) keyCounts.set(trimmed, (keyCounts.get(trimmed) ?? 0) + 1);
  }
  const hasEntryTaxRule = locationHasEntryTaxonomy(location);

  fields.forEach((spec, idx) => {
    const path = parentPath ? `${parentPath}.${idx}` : String(idx);
    const trimmedKey = spec.key.trim();
    const uiOnly = isUiOnly(spec);

    if (!spec.label.trim()) {
      recordIssue(out, path, __("Field label is required."), 'general');
    } else if (!KEY_RE.test(trimmedKey)) {
      recordIssue(
        out,
        path,
        __("Field key must be lowercase snake_case starting with a letter."),
        'general',
      );
    } else if ((keyCounts.get(trimmedKey) ?? 0) > 1) {
      recordIssue(
        out,
        path,
        __("Duplicate field key \"{{value1}}\".", { value1: trimmedKey }),
        'general',
      );
    }

    if (
      (spec.type === 'select' || spec.type === 'checkbox' || spec.type === 'radio_buttons') &&
      !spec.options_source &&
      !(spec.options ?? []).some(opt => opt.value.trim() !== '' && opt.label.trim() !== '')
    ) {
      recordIssue(
        out,
        path,
        __("Add at least one choice or select a dynamic options source."),
        'general',
      );
    }

    if (spec.type === 'entry_ref' && (!spec.target_types || spec.target_types.length === 0)) {
      recordIssue(out, path, __("Select at least one target content type."), 'general');
    }

    if (
      spec.type === 'term_ref' &&
      !(spec.taxonomy?.trim() || spec.taxonomy_from_field?.trim())
    ) {
      recordIssue(out, path, __("Select a target taxonomy."), 'general');
    }

    if (
      domain === 'content' &&
      depth === 0 &&
      spec.type === 'term_ref' &&
      spec.sync_entry_terms &&
      hasEntryTaxRule
    ) {
      recordIssue(
        out,
        path,
        __("sync_entry_terms cannot be used alongside an entry_taxonomy location rule."),
        'general',
      );
    }

    if ((spec.type === 'group' || spec.type === 'repeater') && (!spec.fields || spec.fields.length === 0)) {
      recordIssue(out, path, __("Add at least one nested sub-field."), 'general');
    }

    if (
      (spec.type === 'number' || spec.type === 'range' || spec.type === 'spacing') &&
      spec.min !== undefined &&
      spec.max !== undefined &&
      spec.min > spec.max
    ) {
      recordIssue(out, path, __("Minimum value cannot exceed maximum value."), 'validation');
    }

    if (
      (spec.type === 'text' || spec.type === 'textarea' || spec.type === 'email') &&
      spec.min_chars !== undefined &&
      spec.max_chars !== undefined &&
      spec.min_chars > spec.max_chars
    ) {
      recordIssue(out, path, __("Minimum length cannot exceed maximum length."), 'validation');
    }

    if (
      (spec.type === 'gallery' ||
        spec.type === 'checkbox' ||
        spec.type === 'entry_ref' ||
        spec.type === 'term_ref' ||
        spec.type === 'repeater') &&
      spec.min_items !== undefined &&
      spec.max_items !== undefined &&
      spec.min_items > spec.max_items
    ) {
      recordIssue(out, path, __("Minimum items cannot exceed maximum items."), 'validation');
    }

    if (spec.css_var && !CSS_VAR_RE.test(spec.css_var.trim())) {
      recordIssue(
        out,
        path,
        __("CSS custom variable must start with -- and use letters, digits, hyphens, or underscores."),
        'presentation',
      );
    }

    if (
      adminOnlyLocation &&
      !uiOnly &&
      (spec.public || spec.acl?.public_exposure !== 'private')
    ) {
      recordIssue(
        out,
        path,
        __("Admin-only location rules cannot include public fields; set exposure to Private."),
        'presentation',
      );
    }

    if (spec.fields && spec.fields.length > 0 && depth < 4) {
      validateFieldGroupFields(
        spec.fields,
        domain,
        adminOnlyLocation,
        location,
        path,
        depth + 1,
        out,
      );
    }
  });

  return out;
}

export function validateFieldGroupForm(input: {
  title: string;
  localKey: string;
  fields: readonly FieldSpec[];
  domain: FieldGroupDomain;
  adminOnlyLocation: boolean;
  location: LocationRuleGroups;
}): FieldGroupValidationResult {
  const fieldErrors = validateFieldGroupFields(
    input.fields,
    input.domain,
    input.adminOnlyLocation,
    input.location,
  );
  const firstPath = Object.keys(fieldErrors)[0] ?? null;

  if (!input.title.trim()) {
    return { formError: __("Group title is required."), fieldErrors, firstPath };
  }
  if (!KEY_RE.test(input.localKey.trim())) {
    return {
      formError: __("Local key must be lowercase snake_case starting with a letter."),
      fieldErrors,
      firstPath,
    };
  }
  const dataCount = countDataFields(input.fields);
  if (dataCount === 0 || dataCount > 64) {
    return {
      formError: __("Field group must define between 1 and 64 data fields."),
      fieldErrors,
      firstPath,
    };
  }
  if (firstPath) {
    return { formError: fieldErrors[firstPath].message, fieldErrors, firstPath };
  }
  return { formError: '', fieldErrors: {}, firstPath: null };
}
