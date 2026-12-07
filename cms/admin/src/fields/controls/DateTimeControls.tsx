import { metadataLabel } from '../../i18n/metadata.ts';
import React, { useId } from 'react';
import { AdminButton } from '../../components/AdminPrimitives.tsx';
import { useI18n } from '../../i18n/index.tsx';
import { FIELD_CONTROL_GRID_CLASS, fieldInputClass, useFieldVariant } from '../fieldControlTheme.ts';
import { formatDateTimeForSiteTz, parseSiteTzToUtcIso } from '../helpers.ts';
import type { FieldSpec } from '../types.ts';
import { FieldLabelHeader } from './BasicControls.tsx';
export const DateControl: React.FC<{
  field: FieldSpec;
  value: unknown;
  disabled?: boolean;
  onChange: (next: string) => void;
}> = ({ field, value, disabled = false, onChange }) => {
  const id = useId();
  const variant = useFieldVariant();
  const strVal = typeof value === 'string' ? value : '';

  return (
    <div className={FIELD_CONTROL_GRID_CLASS} data-testid={`field-date-${field.key}`}>
      <FieldLabelHeader htmlFor={id} label={metadataLabel(field, 'label', field.label)} required={field.required} />
      <input
        id={id}
        type="date"
        value={strVal}
        min={field.min_date}
        max={field.max_date}
        disabled={disabled}
        onChange={e => onChange(e.target.value)}
        className={`col-span-full ${fieldInputClass(variant)}`}
      />
    </div>
  );
};

export const DateTimeControl: React.FC<{
  field: FieldSpec;
  value: unknown;
  siteTimezone?: string;
  disabled?: boolean;
  onChange: (next: string) => void;
}> = ({ field, value, siteTimezone = 'UTC', disabled = false, onChange }) => {
  const { __ } = useI18n();
  const id = useId();
  const variant = useFieldVariant();
  const utcStr = typeof value === 'string' ? value : '';
  const localStr = formatDateTimeForSiteTz(utcStr, siteTimezone);

  return (
    <div className={FIELD_CONTROL_GRID_CLASS} data-testid={`field-datetime-${field.key}`}>
      <FieldLabelHeader
        htmlFor={id}
        label={metadataLabel(field, 'label', field.label)}
        required={field.required}
        badge={siteTimezone || 'UTC'}
      />
      <div className="col-span-full flex items-center gap-1.5">
        <input
          id={id}
          type="datetime-local"
          step={1}
          value={localStr}
          disabled={disabled}
          onChange={e => {
            const raw = e.target.value;
            if (!raw) {
              onChange('');
              return;
            }
            const iso = parseSiteTzToUtcIso(raw, siteTimezone);
            if (iso) onChange(iso);
          }}
          className={`${fieldInputClass(variant)} flex-1`}
        />
        {utcStr && !field.required && (
          <AdminButton
            size="sm"
            variant="secondary"
            disabled={disabled}
            onClick={() => onChange('')}
          >
            {__("Clear")}
          </AdminButton>
        )}
      </div>
    </div>
  );
};

export const TimeControl: React.FC<{
  field: FieldSpec;
  value: unknown;
  disabled?: boolean;
  onChange: (next: string) => void;
}> = ({ field, value, disabled = false, onChange }) => {
  const id = useId();
  const variant = useFieldVariant();
  const strVal = typeof value === 'string' ? value : '';

  return (
    <div className={FIELD_CONTROL_GRID_CLASS} data-testid={`field-time-${field.key}`}>
      <FieldLabelHeader htmlFor={id} label={metadataLabel(field, 'label', field.label)} required={field.required} />
      <input
        id={id}
        type="time"
        step={1}
        value={strVal}
        disabled={disabled}
        onChange={e => onChange(e.target.value)}
        className={`col-span-full ${fieldInputClass(variant)}`}
      />
    </div>
  );
};
