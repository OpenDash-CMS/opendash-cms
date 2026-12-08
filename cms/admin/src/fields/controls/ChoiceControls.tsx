import { metadataLabel } from '../../i18n/metadata.ts';
import React, { useEffect, useId, useState } from 'react';
import {
  ResponsiveDot,
  SegmentedButtonsControl,
  ToggleSwitchControl,
} from '../../builder/StudioFieldControls.tsx';
import { AdminButton } from '../../components/AdminPrimitives.tsx';
import { useI18n } from '../../i18n/index.tsx';
import {
  FIELD_CONTROL_GRID_CLASS,
  fieldCheckboxClass,
  fieldChoiceChipClass,
  fieldInputClass,
  fieldRadioClass,
  useFieldVariant,
} from '../fieldControlTheme.ts';
import { CORE_ICON_MAP } from '../icons.ts';
import { fetchOptionsSource } from '../optionsSource.ts';
import type { DynamicSelectOption, FieldSpec, ResponsiveDotInfo, SelectOption } from '../types.ts';
import { FieldLabelHeader } from './BasicControls.tsx';

export const SelectControl: React.FC<{
  field: FieldSpec;
  value: unknown;
  contextTypeKey?: string | null;
  locale?: string | null;
  disabled?: boolean;
  responsiveInfo?: ResponsiveDotInfo;
  onChange: (next: string | string[]) => void;
  onApiError: (error: unknown, fallback: string) => void;
}> = ({
  field,
  value,
  contextTypeKey,
  locale,
  disabled = false,
  responsiveInfo,
  onChange,
  onApiError,
}) => {
  if (field.options_source) {
    return (
      <DynamicSelectControl
        field={field}
        value={value}
        contextTypeKey={contextTypeKey}
        locale={locale}
        disabled={disabled}
        onChange={onChange}
        onApiError={onApiError}
      />
    );
  }
  return (
    <StaticSelectControl
      field={field}
      value={value}
      disabled={disabled}
      responsiveInfo={responsiveInfo}
      onChange={onChange}
    />
  );
};

const StaticSelectControl: React.FC<{
  field: FieldSpec;
  value: unknown;
  disabled?: boolean;
  responsiveInfo?: ResponsiveDotInfo;
  onChange: (next: string | string[]) => void;
}> = ({ field, value, disabled = false, responsiveInfo, onChange }) => {
  const { __ } = useI18n();
  const id = useId();
  const variant = useFieldVariant();
  const options = field.options ?? [];

  if (field.multiple) {
    const selected = Array.isArray(value)
      ? value.filter((v): v is string => typeof v === 'string')
      : [];
    const selectedSet = new Set(selected);
    const toggle = (val: string) => {
      if (selectedSet.has(val)) {
        onChange(selected.filter(v => v !== val));
      } else {
        onChange([...selected, val]);
      }
    };
    return (
      <div className={FIELD_CONTROL_GRID_CLASS} data-testid={`field-select-multi-${field.key}`}>
        <FieldLabelHeader label={metadataLabel(field, 'label', field.label)} required={field.required} />
        <div className="col-span-full flex flex-wrap gap-1.5">
          {options.map(opt => {
            const active = selectedSet.has(opt.value);
            return (
              <button
                key={opt.value}
                type="button"
                disabled={disabled}
                aria-pressed={active}
                onClick={() => toggle(opt.value)}
                className={`${fieldChoiceChipClass(variant, active)} focus-visible:outline-2 focus-visible:outline-od-accent disabled:opacity-45`}
              >
                {metadataLabel(opt, 'label', opt.label)}
              </button>
            );
          })}
        </div>
      </div>
    );
  }

  const strVal = typeof value === 'string' ? value : '';
  const useSegmented =
    field.display === 'buttons' ||
    (!field.allow_null && options.length >= 2 && options.length <= 4 && options.every(o => o.label.length <= 10));
  if (useSegmented && options.length > 0 && options.length <= 6 && !field.allow_null) {
    return (
      <SegmentedButtonsControl
        label={metadataLabel(field, 'label', field.label)}
        value={strVal}
        options={options}
        disabled={disabled}
        variant={variant}
        responsiveInfo={responsiveInfo}
        onChange={val => onChange(val)}
      />
    );
  }

  return (
    <div className={FIELD_CONTROL_GRID_CLASS}>
      <div className="flex min-w-0 items-center gap-1.5">
        <FieldLabelHeader htmlFor={id} label={metadataLabel(field, 'label', field.label)} required={field.required} />
        <ResponsiveDot info={responsiveInfo} />
      </div>
      <select
        id={id}
        disabled={disabled}
        value={strVal}
        onChange={e => onChange(e.target.value)}
        className={`col-span-full ${fieldInputClass(variant)}`}
      >
        {(field.allow_null || !strVal) && (
          <option value="">{__("— Select —")}</option>
        )}
        {options.map(opt => (
          <option key={opt.value} value={opt.value}>
            {metadataLabel(opt, 'label', opt.label)}
          </option>
        ))}
      </select>
    </div>
  );
};

export const DynamicSelectControl: React.FC<{
  field: FieldSpec;
  value: unknown;
  contextTypeKey?: string | null;
  locale?: string | null;
  disabled?: boolean;
  onChange: (next: string | string[]) => void;
  onApiError: (error: unknown, fallback: string) => void;
}> = ({ field, value, contextTypeKey, locale, disabled = false, onChange, onApiError }) => {
  const { __ } = useI18n();
  const id = useId();
  const variant = useFieldVariant();
  const source = field.options_source;
  const [items, setItems] = useState<DynamicSelectOption[]>([]);
  const [loading, setLoading] = useState(false);
  const [failed, setFailed] = useState(false);
  const [attempt, setAttempt] = useState(0);

  useEffect(() => {
    if (!source) return;
    const controller = new AbortController();
    setLoading(true);
    setItems([]);
    setFailed(false);
    fetchOptionsSource(source, {
      typeKey: contextTypeKey,
      locale,
      signal: controller.signal,
    })
      .then(list => {
        if (!controller.signal.aborted) setItems(list);
      })
      .catch(err => {
        if (!controller.signal.aborted) {
          setFailed(true);
          onApiError(err, __("Could not load dynamic options source."));
        }
      })
      .finally(() => {
        if (!controller.signal.aborted) setLoading(false);
      });
    return () => controller.abort();
  }, [source, contextTypeKey, locale, onApiError, attempt]);

  if (field.multiple) {
    const selected = Array.isArray(value)
      ? value.filter((v): v is string => typeof v === 'string')
      : [];
    const selectedSet = new Set(selected);
    const toggle = (val: string) => {
      if (selectedSet.has(val)) {
        onChange(selected.filter(v => v !== val));
      } else {
        onChange([...selected, val]);
      }
    };
    return (
      <div className={FIELD_CONTROL_GRID_CLASS}>
        <FieldLabelHeader label={metadataLabel(field, 'label', field.label)} required={field.required} />
        <div className="col-span-full">
          {failed ? (
            <AdminButton size="sm" variant="secondary" onClick={() => setAttempt(v => v + 1)}>
              {__("Could not load options. Retry")}
            </AdminButton>
          ) : loading ? (
            <p className="text-xs text-zinc-500">{__("Loading…")}</p>
          ) : items.length === 0 ? (
            <p className="text-xs italic text-zinc-400">{__("No available items in this source.")}</p>
          ) : (
            <div className="flex flex-wrap gap-1.5">
              {items.map(opt => {
                const active = selectedSet.has(opt.value);
                return (
                  <button
                    key={opt.value}
                    type="button"
                    disabled={disabled}
                    aria-pressed={active}
                    onClick={() => toggle(opt.value)}
                    className={`${fieldChoiceChipClass(variant, active)} focus-visible:outline-2 focus-visible:outline-od-accent disabled:opacity-45`}
                  >
                    {metadataLabel(opt, 'label', opt.label)}
                  </button>
                );
              })}
            </div>
          )}
        </div>
      </div>
    );
  }

  const strVal = typeof value === 'string' ? value : '';
  const hasSavedMissing = Boolean(strVal) && !items.some(item => item.value === strVal);

  return (
    <div className={FIELD_CONTROL_GRID_CLASS} data-testid={`field-dynamic-select-${field.key}`}>
      <FieldLabelHeader htmlFor={id} label={metadataLabel(field, 'label', field.label)} required={field.required} />
      <div className="col-span-full space-y-1.5">
        <select
          id={id}
          disabled={disabled || loading}
          value={strVal}
          onChange={e => onChange(e.target.value)}
          className={fieldInputClass(variant)}
        >
          <option value="">
            {loading ? __("Loading…") : failed ? __("Could not load options") : items.length === 0 ? __("No available items in this source.") : __("— Select —")}
          </option>
          {hasSavedMissing && (
            <option value={strVal}>
              {__("Saved value (unavailable): {{value}}", { value: strVal })}
            </option>
          )}
          {items.map(item => (
            <option key={item.value} value={item.value}>
              {item.meta ? `${item.label} (${item.meta})` : item.label}
            </option>
          ))}
        </select>
        {failed && (
          <AdminButton size="sm" variant="secondary" onClick={() => setAttempt(v => v + 1)}>
            {__("Retry")}
          </AdminButton>
        )}
      </div>
    </div>
  );
};

export const CheckboxGroupControl: React.FC<{
  field: FieldSpec;
  value: unknown;
  disabled?: boolean;
  onChange: (next: string[]) => void;
}> = ({ field, value, disabled = false, onChange }) => {
  const variant = useFieldVariant();
  const options = field.options ?? [];
  const selected = Array.isArray(value)
    ? value.filter((v): v is string => typeof v === 'string')
    : [];
  const maxItems = field.max_items ?? options.length;
  const isHorizontal = field.layout === 'horizontal';

  const toggle = (optVal: string, checked: boolean) => {
    if (checked) {
      if (selected.length >= maxItems || selected.includes(optVal)) return;
      onChange([...selected, optVal]);
    } else {
      onChange(selected.filter(v => v !== optVal));
    }
  };

  return (
    <div className={FIELD_CONTROL_GRID_CLASS} data-testid={`field-checkbox-${field.key}`}>
      <FieldLabelHeader label={metadataLabel(field, 'label', field.label)} required={field.required} />
      <div className={`col-span-full ${isHorizontal ? 'flex flex-wrap gap-3' : 'space-y-1.5'}`}>
        {options.map(opt => {
          const checked = selected.includes(opt.value);
          return (
            <label
              key={opt.value}
              className={`inline-flex cursor-pointer items-center gap-2 ${variant === 'admin' ? 'text-sm text-zinc-800' : 'text-xs text-zinc-800'}`}
            >
              <input
                type="checkbox"
                className={fieldCheckboxClass(variant)}
                checked={checked}
                disabled={disabled || (!checked && selected.length >= maxItems)}
                onChange={e => toggle(opt.value, e.target.checked)}
              />
              <span>{metadataLabel(opt, 'label', opt.label)}</span>
            </label>
          );
        })}
      </div>
    </div>
  );
};

export const RadioButtonsControl: React.FC<{
  field: FieldSpec;
  value: unknown;
  disabled?: boolean;
  responsiveInfo?: ResponsiveDotInfo;
  onChange: (next: string) => void;
}> = ({ field, value, disabled = false, responsiveInfo, onChange }) => {
  const variant = useFieldVariant();
  const options: SelectOption[] = field.options ?? [];
  const strVal = typeof value === 'string' ? value : '';
  const hasIcons = options.some(o => Boolean(o.icon));

  if (field.layout === 'radio') {
    return (
      <div className={FIELD_CONTROL_GRID_CLASS} data-testid={`field-radio-${field.key}`}>
        <FieldLabelHeader label={metadataLabel(field, 'label', field.label)} required={field.required} />
        <div className="col-span-full space-y-1.5" role="radiogroup" aria-label={metadataLabel(field, 'label', field.label)}>
          {options.map(opt => (
            <label
              key={opt.value}
              className={`flex cursor-pointer items-center gap-2 ${variant === 'admin' ? 'text-sm text-zinc-800' : 'text-xs text-zinc-800'}`}
            >
              <input
                type="radio"
                className={fieldRadioClass(variant)}
                name={`radio-${field.key}`}
                value={opt.value}
                checked={strVal === opt.value}
                disabled={disabled}
                onChange={() => onChange(opt.value)}
              />
              <span>{metadataLabel(opt, 'label', opt.label)}</span>
            </label>
          ))}
        </div>
      </div>
    );
  }

  if (hasIcons) {
    return (
      <div className={FIELD_CONTROL_GRID_CLASS} data-testid={`field-radio-buttons-${field.key}`}>
        <div className="flex min-w-0 items-center gap-1.5">
          <FieldLabelHeader label={metadataLabel(field, 'label', field.label)} required={field.required} />
          <ResponsiveDot info={responsiveInfo} />
        </div>
        <div className="col-span-full flex flex-wrap gap-1.5" role="radiogroup" aria-label={metadataLabel(field, 'label', field.label)}>
          {options.map(opt => {
            const active = strVal === opt.value;
            const iconPaths = opt.icon ? CORE_ICON_MAP.get(opt.icon) : undefined;
            return (
              <button
                key={opt.value}
                type="button"
                role="radio"
                aria-checked={active}
                disabled={disabled}
                onClick={() => onChange(opt.value)}
                className={
                  'inline-flex items-center gap-1.5 rounded-md border px-2.5 py-1.5 text-xs font-medium transition-colors focus-visible:outline-2 focus-visible:outline-od-accent disabled:opacity-45 ' +
                  (active
                    ? 'border-od-accent bg-od-accent text-white'
                    : 'border-zinc-200 bg-white text-zinc-700 hover:bg-zinc-50')
                }
              >
                {iconPaths && (
                  <svg
                    viewBox="0 0 24 24"
                    fill="none"
                    stroke="currentColor"
                    strokeWidth={2}
                    strokeLinecap="round"
                    strokeLinejoin="round"
                    className="h-3.5 w-3.5 shrink-0"
                    aria-hidden="true"
                    dangerouslySetInnerHTML={{ __html: iconPaths }}
                  />
                )}
                <span>{metadataLabel(opt, 'label', opt.label)}</span>
              </button>
            );
          })}
        </div>
      </div>
    );
  }

  return (
    <SegmentedButtonsControl
      label={metadataLabel(field, 'label', field.label)}
      value={strVal}
      options={options}
      disabled={disabled}
      variant={variant}
      responsiveInfo={responsiveInfo}
      onChange={val => onChange(val)}
    />
  );
};

export const BooleanControl: React.FC<{
  field: FieldSpec;
  value: unknown;
  disabled?: boolean;
  onChange: (next: boolean) => void;
}> = ({ field, value, disabled = false, onChange }) => {
  const variant = useFieldVariant();
  const checked = Boolean(value);
  const stateLabel = checked ? field.on_label : field.off_label;

  return (
    <ToggleSwitchControl
      label={metadataLabel(field, 'label', field.label)}
      description={stateLabel}
      checked={checked}
      disabled={disabled}
      variant={variant}
      testId={`field-boolean-${field.key}`}
      onChange={onChange}
    />
  );
};
