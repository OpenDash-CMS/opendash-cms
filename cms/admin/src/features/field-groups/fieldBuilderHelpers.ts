import { N__ } from '../../i18n/markers.ts';
import type { FieldSpec, FieldType, SelectOption } from '../../fields/types.ts';
import type {
  FieldGroupDomain,
  FieldGroupPresentation,
  LocationRuleGroups,
} from '../content/types.ts';

export const DATA_FIELD_TYPES: ReadonlyArray<{ type: FieldType; label: string; group: string }> = [
  { type: 'text', label: N__('Text'), group: N__('Basic') },
  { type: 'textarea', label: N__('Text Area'), group: N__('Basic') },
  { type: 'number', label: N__('Number'), group: N__('Basic') },
  { type: 'range', label: N__('Range Slider'), group: N__('Basic') },
  { type: 'email', label: N__('Email'), group: N__('Basic') },
  { type: 'url', label: N__('URL'), group: N__('Basic') },
  { type: 'secret', label: N__('Secret / Password'), group: N__('Basic') },
  { type: 'richtext', label: N__('Rich Text Editor'), group: N__('Content') },
  { type: 'media', label: N__('Media / Image / File'), group: N__('Content') },
  { type: 'gallery', label: N__('Media Gallery'), group: N__('Content') },
  { type: 'link', label: N__('Link (URL + Label)'), group: N__('Content') },
  { type: 'select', label: N__('Select Dropdown'), group: N__('Choice') },
  { type: 'checkbox', label: N__('Checkbox Group'), group: N__('Choice') },
  { type: 'radio_buttons', label: N__('Radio Buttons'), group: N__('Choice') },
  { type: 'boolean', label: N__('True / False Toggle'), group: N__('Choice') },
  { type: 'color', label: N__('Color Picker'), group: N__('Visual') },
  { type: 'icon', label: N__('Icon Picker'), group: N__('Visual') },
  { type: 'spacing', label: N__('Spacing Box'), group: N__('Visual') },
  { type: 'date', label: N__('Date'), group: N__('DateTime') },
  { type: 'datetime', label: N__('Date & Time'), group: N__('DateTime') },
  { type: 'time', label: N__('Time'), group: N__('DateTime') },
  { type: 'entry_ref', label: N__('Entry Reference'), group: N__('Relational') },
  { type: 'term_ref', label: N__('Taxonomy Term Reference'), group: N__('Relational') },
  { type: 'group', label: N__('Field Group (Nested)'), group: N__('Structural') },
  { type: 'repeater', label: N__('Repeater (Rows)'), group: N__('Structural') },
  { type: 'tab', label: N__('Layout Tab'), group: N__('Layout') },
  { type: 'accordion', label: N__('Layout Accordion'), group: N__('Layout') },
  { type: 'message', label: N__('Info Message'), group: N__('Layout') },
];

export const DEFAULT_PRESENTATION: FieldGroupPresentation = {
  region: 'main_bottom',
  order: 50,
  collapsible: true,
  collapsed_by_default: false,
  style: 'card',
  label_placement: 'top',
};

export function snakeKeyFromLabel(raw: string): string {
  const clean = raw
    .replace(/[\u0111\u0110]/g, 'd')
    .toLowerCase()
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .replace(/[^a-z0-9]+/g, '_')
    .replace(/^_+|_+$/g, '')
    .slice(0, 64);
  return clean && /^[a-z]/.test(clean) ? clean : `field_${clean || 'item'}`.slice(0, 64);
}

export function uniqueFieldKey(baseKey: string, siblings: readonly Pick<FieldSpec, 'key'>[]): string {
  const existing = new Set(siblings.map(f => f.key));
  if (!existing.has(baseKey)) return baseKey;
  let idx = 2;
  while (existing.has(`${baseKey.slice(0, 64 - String(idx).length - 1)}_${idx}`)) idx += 1;
  return `${baseKey.slice(0, 64 - String(idx).length - 1)}_${idx}`;
}

export function createBlankFieldSpec(
  siblings: readonly FieldSpec[],
  adminOnlyLocation = false,
  type: FieldType = 'text',
  domain: FieldGroupDomain = 'content',
): FieldSpec {
  const isUiOnly = type === 'tab' || type === 'accordion' || type === 'message';
  const key = uniqueFieldKey(isUiOnly ? `ui_${type}` : 'new_field', siblings);
  const isOptionsPrivateDefault = domain === 'options_page';
  return {
    type,
    key,
    label: 'New Field',
    ...(isUiOnly ? {} : { required: false }),
    width: 100,
    ...(type === 'select' || type === 'checkbox' || type === 'radio_buttons'
      ? { options: [{ value: 'option_1', label: 'Option 1' }] }
      : {}),
    ...(type === 'entry_ref' ? { target_types: ['post'] } : {}),
    ...(type === 'term_ref' ? { taxonomy: 'category' } : {}),
    ...(type === 'range' ? { min: 0, max: 100, step: 1 } : {}),
    ...(type === 'group' || type === 'repeater' ? { fields: [] } : {}),
    ...(type === 'message' ? { tone: 'info' as const, body: '' } : {}),
    ...(isUiOnly
      ? {}
      : {
          ...(isOptionsPrivateDefault ? { public: false } : {}),
          acl: {
            min_view_role: adminOnlyLocation ? 'admin' : 'editor',
            min_edit_role: adminOnlyLocation ? 'admin' : 'editor',
            public_exposure: adminOnlyLocation || isOptionsPrivateDefault ? 'private' : 'public',
          },
        }),
  };
}

export function serializeSelectOptions(options?: readonly SelectOption[]): string {
  return (options ?? [])
    .map(opt => (opt.icon ? `${opt.value}|${opt.label}|${opt.icon}` : `${opt.value}|${opt.label}`))
    .join('\n');
}

export function parseSelectOptions(raw: string): SelectOption[] {
  const out: SelectOption[] = [];
  for (const line of raw.split(/\r?\n/)) {
    const trimmed = line.trim();
    if (!trimmed) continue;
    const parts = trimmed.split('|');
    const value = (parts[0] ?? '').trim();
    const label = (parts[1] ?? value).trim();
    const icon = (parts[2] ?? '').trim();
    if (!value) continue;
    out.push(icon ? { value, label, icon } : { value, label });
  }
  return out;
}

export function inferDomainFromLocation(groups: LocationRuleGroups): FieldGroupDomain {
  for (const branch of groups) {
    for (const rule of branch) {
      if (rule.param === 'taxonomy_term') return 'term';
      if (rule.param === 'options_page') return 'options_page';
    }
  }
  return 'content';
}

export function locationHasEntryTaxonomy(groups: LocationRuleGroups): boolean {
  return groups.some(branch => branch.some(rule => rule.param === 'entry_taxonomy'));
}

export function isLocationRestrictedToAdminOnly(groups: LocationRuleGroups): boolean {
  if (groups.length === 0) return false;
  return groups.every(branch =>
    branch.some(rule => rule.param === 'user_role' && rule.op === 'eq' && rule.value === 'admin') ||
    branch.some(rule => rule.param === 'user_role' && rule.op === 'neq' && rule.value === 'editor'),
  );
}

export function hasAnyPublicFieldRecursive(fields: readonly FieldSpec[]): boolean {
  return fields.some(spec => {
    if (spec.type === 'tab' || spec.type === 'accordion' || spec.type === 'message') {
      return false;
    }
    if (spec.public || spec.acl?.public_exposure !== 'private') return true;
    return spec.fields ? hasAnyPublicFieldRecursive(spec.fields) : false;
  });
}

export function countDataFields(fields: readonly FieldSpec[]): number {
  return fields.filter(f => f.type !== 'tab' && f.type !== 'accordion' && f.type !== 'message').length;
}

export function moveArrayItem<T>(list: readonly T[], fromIdx: number, toIdx: number): T[] {
  if (fromIdx < 0 || fromIdx >= list.length || toIdx < 0 || toIdx >= list.length || fromIdx === toIdx) {
    return [...list];
  }
  const next = [...list];
  const [moved] = next.splice(fromIdx, 1);
  next.splice(toIdx, 0, moved);
  return next;
}

export function syncFieldsForDomain(
  fields: readonly FieldSpec[],
  domain: FieldGroupDomain,
  adminOnlyLocation: boolean,
  depth = 0,
): FieldSpec[] {
  return fields.map(spec => {
    const isUiOnly = spec.type === 'tab' || spec.type === 'accordion' || spec.type === 'message';
    const next: FieldSpec = { ...spec };
    if (next.fields) {
      next.fields = syncFieldsForDomain(next.fields, domain, adminOnlyLocation, depth + 1);
    }
    if (isUiOnly) {
      delete next.acl;
      delete next.public;
      delete next.translatable;
      delete next.show_in_list;
      delete next.sync_entry_terms;
      return next;
    }
    if (domain === 'options_page') {
      delete next.show_in_list;
      delete next.sync_entry_terms;
      if (depth === 0) {
        const minView = adminOnlyLocation ? 'admin' : (next.acl?.min_view_role ?? 'editor');
        const minEdit = minView === 'admin' ? 'admin' : (next.acl?.min_edit_role ?? 'editor');
        const makePublic = !adminOnlyLocation && minView === 'editor' && Boolean(next.public);
        next.public = makePublic;
        next.acl = {
          min_view_role: minView,
          min_edit_role: minEdit,
          public_exposure: makePublic ? 'public' : 'private',
        };
      } else {
        delete next.public;
        delete next.translatable;
      }
    } else {
      delete next.public;
      delete next.translatable;
      if (domain === 'term') {
        delete next.show_in_list;
        delete next.sync_entry_terms;
      }
    }
    return next;
  });
}
