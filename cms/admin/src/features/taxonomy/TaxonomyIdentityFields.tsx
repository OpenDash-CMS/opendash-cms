import { __ } from '../../i18n/index.tsx';
import { contentStructureKey } from '../content/contentStructureKeys.ts';
import { fieldClass, type FormValues } from './taxonomyDefinitionsHelpers.ts';

export function TaxonomyIdentityFields({ form, isNew, disabled, onChange }: {
  form: FormValues; isNew: boolean; disabled: boolean;
  onChange: (patch: Partial<FormValues>) => void;
}) {
  return <>
    <label className="block text-xs font-medium text-zinc-700">{__("Key *")}
      <input className={fieldClass} value={form.key} maxLength={64} required disabled={!isNew || disabled}
        onChange={event => { onChange({ key: event.target.value, keyManuallyEdited: true }); }} />
      <span className="mt-1 block text-xs font-normal text-zinc-500">{__("Use lowercase letters, digits and underscores; the key cannot change after creation.")}</span>
    </label>
    <label className="block text-xs font-medium text-zinc-700">{__("Display name *")}
      <input className={fieldClass} value={form.label} maxLength={100} required disabled={disabled}
        onChange={event => onChange({ label: event.target.value,
          ...(isNew && !form.keyManuallyEdited && (!form.key || form.key === contentStructureKey(form.label)) ? { key: contentStructureKey(event.target.value) } : {}) })} />
    </label>
  </>;
}
