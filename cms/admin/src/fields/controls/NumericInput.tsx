import { useContext, useId, useState } from 'react';
import { useI18n } from '../../i18n/index.tsx';
import { parseTypedNumber, type NumericLimits } from '../typedValues.ts';
import { useFieldText } from '../fieldUiState.ts';
import { usePendingInput } from '../usePendingInput.ts';
import { FieldDescription } from './FieldShell.tsx';

type Props = NumericLimits & {
  id: string;
  value?: number;
  disabled?: boolean;
  placeholder?: string;
  className: string;
  onChange: (n: number | null) => void;
};

export function NumericInput({ id, value, min, max, step, disabled = false, onChange, ...props }: Props) {
  const { __ } = useI18n();
  const hint = useId();
  const description = useContext(FieldDescription);
  const [partial, setPartial] = useFieldText(value ?? '', 'number', disabled);
  // Preserve the decimal separator and trailing zeroes while typing a valid number.
  const [editing, setEditing] = useState<{raw: string; n: number} | null>(null);
  const raw = partial ?? (editing && editing.n === value ? editing.raw : value ?? '');
  const invalid = partial !== null;
  const revert = () => { setPartial(null); setEditing(null); };
  const pending = usePendingInput(invalid, revert);
  const limits = [
    min != null && max != null ? __('Enter a value from {{min}} to {{max}}.', { min, max })
      : min != null ? '≥ ' + min : max != null ? '≤ ' + max : '',
    step != null ? __('Step') + ' ' + step : '',
  ].filter(Boolean).join(' · ');

  return <>
    <input {...props} {...pending} id={id} role="spinbutton" aria-valuemin={min} aria-valuemax={max} aria-valuenow={value} type="text" inputMode={min != null && min >= 0 ? 'decimal' : 'text'}
      aria-invalid={invalid} aria-describedby={[description, invalid && hint].filter(Boolean).join(' ') || undefined}
      disabled={disabled} value={raw} onBlur={() => setEditing(null)}
      onChange={e => {
        const text = e.currentTarget.value;
        const parsed = parseTypedNumber(text, {min, max, step});
        if (parsed === undefined) { setPartial(text); return; }
        setPartial(null);
        setEditing(parsed === null ? null : { raw: text, n: parsed });
        if (parsed !== (value ?? null)) onChange(parsed);
      }}
      onKeyDown={event => {
        pending.onKeyDown(event);
        if (event.nativeEvent.isComposing || invalid || !['ArrowUp', 'ArrowDown'].includes(event.key)) return;
        event.preventDefault();
        const by = step ?? 1;
        const base = min ?? 0;
        const tick = Math.round(((value ?? 0) - base) / by) + (event.key === 'ArrowUp' ? 1 : -1);
        const next = Number((base + tick * by).toPrecision(15));
        if (parseTypedNumber(String(next), {min, max, step}) === next) {
          setEditing(null);
          onChange(next);
        }
      }} />
    {invalid && <span id={hint} role="alert" className="block w-full text-xs text-rose-700">
      {limits || __('Numeric values must be finite.')} {' '}
      <button type="button" data-revert-field="" onClick={revert} className="underline">{__('Undo')}</button>
    </span>}
  </>;
}
