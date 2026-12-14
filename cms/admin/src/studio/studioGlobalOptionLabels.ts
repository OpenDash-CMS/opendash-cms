import type { FieldSpec } from '../fields/types.ts';
import { __ } from '../i18n/index.tsx';

function localizeGlobalFieldLabel(label: string): string {
  switch (label) {
    case 'Social links': return __('Social links');
    case 'Contact & footer': return __('Contact & footer');
    case 'Site logo': return __('Site logo');
    case 'Primary brand color': return __('Primary brand color');
    case 'Phone number': return __('Phone number');
    case 'Address': return __('Address');
    case 'Footer note': return __('Footer note');
    case 'Contact email': return __('Contact email');
    default: return label;
  }
}

export function localizeGlobalOptionFields(fields: FieldSpec[]): FieldSpec[] {
  return fields.map(spec => ({
    ...spec,
    label: localizeGlobalFieldLabel(spec.label),
    ...(spec.fields ? { fields: localizeGlobalOptionFields(spec.fields) } : {}),
  }));
}
