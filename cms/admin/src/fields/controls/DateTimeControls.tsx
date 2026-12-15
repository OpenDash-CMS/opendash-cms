import { metadataLabel } from '../../i18n/metadata.ts';
import { useId } from 'react';
import { AdminButton } from '../../components/AdminPrimitives.tsx';
import { useI18n } from '../../i18n/index.tsx';
import { FIELD_CONTROL_GRID_CLASS, fieldInputClass, useFieldVariant } from '../fieldControlTheme.ts';
import { formatDateTimeForSiteTz, parseSiteTzToUtcIso } from '../helpers.ts';
import { useFieldText } from '../fieldUiState.ts';
import { usePendingInput } from '../usePendingInput.ts';
import type { FieldSpec } from '../types.ts';
import { FieldLabelHeader } from './BasicControls.tsx';

type Props = {
  field: FieldSpec;
  value: unknown;
  siteTimezone?: string;
  disabled?: boolean;
  onChange: (next: string) => void;
};

function CalendarControl({field, value, siteTimezone = 'UTC', disabled = false, onChange}: Props) {
  const { __ } = useI18n();
  const id = useId();
  const variant = useFieldVariant();
  const date = field.type === 'date';
  const zoned = field.type === 'datetime';
  const stored = typeof value === 'string' ? value : '';
  const current = zoned ? formatDateTimeForSiteTz(stored, siteTimezone) : stored;
  const [partial, setPartial] = useFieldText(current, field.type, disabled);
  const pending = usePendingInput(partial !== null, () => setPartial(null));
  const bounds = [field.min_date, field.max_date].filter(Boolean).join(' – ');

  return (
    <div className={FIELD_CONTROL_GRID_CLASS} data-testid={`field-${field.type}-${field.key}`}>
      <div className="col-span-full flex min-w-0 flex-wrap items-center justify-between gap-1">
        <FieldLabelHeader htmlFor={id} label={metadataLabel(field, 'label', field.label)} required={field.required} />
        {!field.required && <AdminButton type="button" size="sm" variant="ghost" data-revert-field=""
          disabled={disabled || (!stored && partial === null)} onClick={() => { setPartial(null); onChange(''); }}>
          {__('Clear')}
        </AdminButton>}
      </div>
      <div className="col-span-full min-w-0">
        <input {...pending} id={id} type={zoned ? 'datetime-local' : date ? 'date' : 'time'}
          value={partial ?? current} step={date ? undefined : 1}
          min={date ? field.min_date : undefined} max={date ? field.max_date : undefined}
          disabled={disabled} aria-invalid={partial !== null}
          aria-describedby={partial !== null ? id + '-error' : undefined}
          onChange={event => {
            const input = event.currentTarget;
            const raw = input.value;
            const next = raw && zoned ? parseSiteTzToUtcIso(raw, siteTimezone) : raw;
            if (input.validity.badInput || input.validity.rangeOverflow || input.validity.rangeUnderflow || (raw && !next)) {
              setPartial(raw);
              return;
            }
            setPartial(null);
            onChange(next);
          }}
          className={fieldInputClass(variant)} />
        {zoned && <p className="mt-1 text-xs text-zinc-500">{__('Time zone')} · {siteTimezone || 'UTC'}</p>}
      </div>
      {partial !== null && <p role="alert" id={id + '-error'} className="col-span-full text-xs text-rose-700">
        {date ? __('Invalid date format.') : __('Invalid time format.')} {date && bounds}{' '}
        <button data-revert-field="" type="button" onClick={() => setPartial(null)} className="underline">{__('Undo')}</button>
      </p>}
    </div>
  );
}

export { CalendarControl as DateControl, CalendarControl as DateTimeControl, CalendarControl as TimeControl };
