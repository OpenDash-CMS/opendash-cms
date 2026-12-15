import { useEffect, useState } from 'react';
import { useI18n } from '../../i18n/index.tsx';
import { usePendingInput } from '../usePendingInput.ts';

export function SpacingInput({ value, min, max, unit, disabled, label, testId, update, className }: {
  value: number; min: number; max: number; unit: string; disabled: boolean; label: string;
  testId?: string; update: (n: number) => void; className: string;
}) {
  const { __ } = useI18n();
  const [raw, setRaw] = useState<string | null>(null);
  const revert = () => setRaw(null);
  const pending = usePendingInput(raw !== null, revert);
  useEffect(() => setRaw(null), [value]);
  return <>
    <input {...pending} aria-label={label} data-testid={testId} disabled={disabled}
      type="text" inputMode={min < 0 ? 'text' : 'decimal'} value={raw ?? value}
      className={className} aria-invalid={raw !== null}
      onChange={event => {
        const text = event.currentTarget.value;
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
