import { useI18n } from '../../i18n/index.tsx';

export function PermalinkBaseChoice({ name, value, present, disabled, onChange }: {
  name: string; value: string | null | undefined; present: boolean; disabled: boolean;
  onChange: (value: string | null | undefined) => void;
}) {
  const { __ } = useI18n();
  const mode = !present ? 'inherit' : value === null ? 'system' : 'custom';
  return <fieldset disabled={disabled} className="mt-2 flex flex-wrap gap-3" aria-label={__("URL base mode")}>
    {(['inherit', 'system', 'custom'] as const).map(option => <label key={option} className="flex items-center gap-1 text-xs">
      <input type="radio" name={name} value={option} checked={mode === option}
        onChange={() => onChange(option === 'inherit' ? undefined : option === 'system' ? null : value ?? '')} />
      {option === 'inherit' ? __("Inherit") : option === 'system' ? __("System") : __("Custom")}
    </label>)}
  </fieldset>;
}
