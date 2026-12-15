import { useFieldText } from '../fieldUiState.ts';
import { useI18n } from '../../i18n/index.tsx';
import { usePendingInput } from '../usePendingInput.ts';

export function SpacingInput({ value, placeholder, min, max, unit, disabled, label, testId, update, className }: {
  value: number | undefined; placeholder?: string; min: number; max: number; unit: string; disabled: boolean; label: string;
  testId?: string; update: (n: number | undefined) => void; className: string;
}) {
  const { __ } = useI18n();
  const [raw, setRaw] = useFieldText(value ?? '', testId ?? label, disabled);
  const revert = () => setRaw(null);
  const pending = usePendingInput(raw !== null, revert);
  return <>
    <input {...pending} aria-label={label} data-testid={testId} disabled={disabled}
      type="text" inputMode={min < 0 ? 'text' : 'decimal'} value={raw ?? (value === undefined ? '' : value)}
      placeholder={placeholder}
      className={className} aria-invalid={raw !== null}
      onChange={event => {
        const text = event.currentTarget.value;
        if (text.trim() === '') {
          setRaw(null);
          update(undefined);
          return;
        }
        const number = Number(text.replace(',', '.'));
        if (!/^-?(?:\d+|\d*[.,]\d+)$/.test(text) || number < min || number > max ||
            (unit === 'px' && !Number.isInteger(number))) {
          setRaw(text);
          return;
        }
        setRaw(null);
        update(number);
      }} />
    {raw !== null && <span role="alert" className="block text-xs text-rose-700">
      {__('Enter a value from {{min}} to {{max}}.', { min, max })}
      <button type="button" data-revert-field="" onClick={revert} className="underline">{__('Undo')}</button>
    </span>}
  </>;
}
