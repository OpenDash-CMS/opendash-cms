import { useI18n } from '../../i18n/index.tsx';

export function PermalinkBaseChoice({ name, value, present, disabled, onChange }: {
  name: string; value: string | null | undefined; present: boolean; disabled: boolean;
  onChange: (value: string | null | undefined) => void;
}) {
  const { __ } = useI18n();
  const mode = !present ? 'inherit' : value === null ? 'system' : 'custom';
  return (
    <fieldset disabled={disabled} className="m-0 mt-2.5 flex flex-wrap gap-2 border-0 p-0" aria-label={__("URL base mode")}>
      {(['inherit', 'system', 'custom'] as const).map((option) => {
        const active = mode === option;
        return (
          <label
            key={option}
            className={`inline-flex items-center gap-2 rounded-lg border px-2.5 py-1.5 text-xs font-medium transition-colors ${
              disabled ? 'cursor-not-allowed opacity-60' : 'cursor-pointer'
            } ${
              active
                ? 'border-od-accent bg-od-accent-soft/50 text-zinc-950'
                : 'border-zinc-200 bg-white text-zinc-700 hover:border-zinc-300'
            }`}
          >
            <input
              type="radio"
              className="h-4 w-4 shrink-0 border-zinc-300 accent-od-accent"
              name={name}
              value={option}
              checked={active}
              onChange={() => onChange(option === 'inherit' ? undefined : option === 'system' ? null : value ?? '')}
            />
            <span>{option === 'inherit' ? __("Inherit") : option === 'system' ? __("System") : __("Custom")}</span>
          </label>
        );
      })}
    </fieldset>
  );
}
