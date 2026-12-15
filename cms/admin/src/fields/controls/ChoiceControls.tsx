import { metadataLabel } from '../../i18n/metadata.ts';
import React, { useEffect, useId, useRef, useState } from 'react';
import {
  ResponsiveDot,
  ToggleSwitchControl,
} from '../../builder/StudioFieldControls.tsx';
import { AdminButton } from '../../components/AdminPrimitives.tsx';
import { useI18n } from '../../i18n/index.tsx';
import {
  FIELD_CONTROL_GRID_CLASS,
  fieldCheckboxClass,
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
        responsiveInfo={responsiveInfo}
        contextTypeKey={contextTypeKey}
        locale={locale}
        disabled={disabled}
        onChange={onChange}
        onApiError={onApiError}
      />
    );
  }
  return (
    <ChoiceList
      field={field}
      value={value}
      disabled={disabled}
      responsiveInfo={responsiveInfo}
      onChange={onChange}
    />
  );
};

type SingleProps = {
  field: FieldSpec;
  value: unknown;
  disabled?: boolean;
  responsiveInfo?: ResponsiveDotInfo;
  onChange: (next: string) => void;
};

type ChoiceProps = Omit<SingleProps, 'onChange'> & {
  onChange: (next: string | string[]) => void;
  items?: DynamicSelectOption[];
  loading?: boolean;
  failed?: boolean;
  onRetry?(): void;
};

function ChoiceList({ field, value, disabled, onChange, responsiveInfo, items, loading, failed, onRetry }: ChoiceProps) {
  const { __ } = useI18n();
  const id = useId();
  const select = useRef<HTMLSelectElement>(null);
  const variant = useFieldVariant();
  const options: (SelectOption & DynamicSelectOption)[] = items ?? (field.options ?? []).map(opt => ({...opt, label:metadataLabel(opt, 'label', opt.label)}));
  const name = metadataLabel(field, 'label', field.label);
  const str = typeof value === 'string' ? value : '';
  const selected = Array.isArray(value) ? value.filter((v): v is string => typeof v === 'string') : [];
  const labels = new Map(options.map(opt => [opt.value, opt.meta ? opt.label + ' (' + opt.meta + ')' : opt.label]));
  const saved = (key: string) => labels.get(key) ?? (loading || failed ? key : __('Saved value (unavailable): {{value}}', {value:key}));
  const full = field.multiple && field.max_items != null && selected.length >= field.max_items;
  const multiple = Boolean(field.multiple);
  const remaining = multiple ? options.filter(o => !selected.includes(o.value)) : options;
  const emptyLabel = loading ? __('Loading…') : failed ? __('Could not load options') :
    full ? __('Selection limit reached.') : !options.length ? __('No available items in this source.') : __('— Select —');

  if (field.display === 'buttons' && !multiple && !field.allow_null && !loading && !failed &&
      options.length > 0 && options.length <= 6 && (!str || labels.has(str)) &&
      options.every(o => o.label.length <= 16)) {
    return <RadioButtonsControl field={{...field, options, layout:'buttons'}} value={str}
      disabled={disabled} responsiveInfo={responsiveInfo} onChange={onChange} />;
  }
  return (
    <div className={FIELD_CONTROL_GRID_CLASS}
      data-testid={multiple ? 'field-select-multi-' + field.key : items ? 'field-dynamic-select-' + field.key : undefined}>
      <div className="flex min-w-0 items-center gap-1.5">
        <FieldLabelHeader htmlFor={id} label={name} required={field.required} />
        <ResponsiveDot info={responsiveInfo} />
      </div>
      <div className="col-span-full min-w-0 space-y-1.5">
        <select ref={select} id={id} disabled={disabled || loading || failed || full || !options.length}
          className={fieldInputClass(variant)} value={multiple ? '' : str}
          onChange={event => {
            const next = event.target.value;
            if (!multiple) onChange(next);
            else if (next && !selected.includes(next) && !full) onChange([...selected, next]);
          }}>
          {(multiple || field.allow_null || items || !str) && <option value="">{emptyLabel}</option>}
          {!multiple && str && !labels.has(str) && <option value={str}>{saved(str)}</option>}
          {remaining.map(o => <option key={o.value} value={o.value}>{labels.get(o.value)}</option>)}
        </select>
        {failed && <AdminButton type="button" size="sm" variant="secondary" onClick={onRetry}>
          {__('Could not load options. Retry')}
        </AdminButton>}
        {multiple && selected.length > 0 && <div className="flex flex-wrap gap-1.5" aria-label={name} role="group">
          {selected.map(key => <button type="button" key={key} disabled={disabled || loading || failed}
            aria-label={__('Remove {{value1}}', {value1:saved(key)})}
            className="inline-flex max-w-full items-center gap-2 rounded-md border border-zinc-200 bg-zinc-50 px-2 py-1 text-left text-xs text-zinc-800 hover:bg-zinc-100 disabled:opacity-60"
            onClick={() => {
              onChange(selected.filter(s => s !== key));
              requestAnimationFrame(() => select.current?.focus({preventScroll:true}));
            }}>
            <span className="min-w-0">{saved(key)}</span><span aria-hidden="true">×</span>
          </button>)}
        </div>}
      </div>
    </div>
  );
}

export const DynamicSelectControl: React.FC<React.ComponentProps<typeof SelectControl>> = props => {
  const { __ } = useI18n();
  const { field, contextTypeKey, locale, onApiError } = props;
  const source = field.options_source;
  const [items, setItems] = useState<DynamicSelectOption[]>([]);
  const [loading, setLoading] = useState(true);
  const [failed, setFailed] = useState(false);
  const [attempt, setAttempt] = useState(0);
  const error = useRef(onApiError);
  error.current = onApiError;
  useEffect(() => {
    if (!source) return;
    const controller = new AbortController();
    setLoading(true);
    setItems([]);
    setFailed(false);
    fetchOptionsSource(source, { typeKey:contextTypeKey, locale, force:attempt > 0, signal:controller.signal })
      .then(list => { if (!controller.signal.aborted) setItems(list); })
      .catch(reason => {
        if (controller.signal.aborted) return;
        setFailed(true);
        error.current(reason, __('Could not load dynamic options source.'));
      })
      .finally(() => { if (!controller.signal.aborted) setLoading(false); });
    return () => controller.abort();
  }, [source, contextTypeKey, locale, attempt]);
  return <ChoiceList {...props} items={items} loading={loading} failed={failed} onRetry={() => setAttempt(v => v+1)} />;
};

export function CheckboxGroupControl({ field, value, disabled, onChange }: Omit<SingleProps,'onChange'> & {
  onChange: (next: string[]) => void;
}) {
  const { __ } = useI18n();
  const variant = useFieldVariant();
  const options = field.options ?? [];
  const chosen = Array.isArray(value) ? value.filter((v): v is string => typeof v === 'string') : [];
  const missing = chosen.filter(v => !options.some(o => o.value === v));
  const full = chosen.length >= (field.max_items ?? options.length);
  const label = metadataLabel(field, 'label', field.label);
  return <div className={FIELD_CONTROL_GRID_CLASS} data-testid={'field-checkbox-' + field.key}>
    <FieldLabelHeader label={label} required={field.required} />
    <div role="group" aria-label={label} className={'col-span-full flex gap-1 ' +
        (field.layout === 'horizontal' ? 'flex-wrap' : 'flex-col')}>
      {[...options, ...missing.map(value => ({value, label:__('Saved value (unavailable): {{value}}', {value})}))].map(opt => {
        const checked = chosen.includes(opt.value);
        return <label key={opt.value} className={'flex min-h-8 max-w-full cursor-pointer items-center gap-2 rounded-md px-2 py-1 hover:bg-zinc-50 ' +
          (variant === 'admin' ? 'text-sm' : 'text-xs')}>
          <input type="checkbox" className={fieldCheckboxClass(variant) + ' shrink-0'} checked={checked}
            disabled={disabled || (!checked && full)}
            onChange={() => onChange(checked ? chosen.filter(v => v !== opt.value) : [...chosen, opt.value])} />
          <span>{metadataLabel(opt, 'label', opt.label)}</span>
        </label>;
      })}
    </div>
    {full && field.max_items != null && <span role="status" className="col-span-full text-xs text-zinc-600">{__('Selection limit reached.')}</span>}
  </div>;
}

export function RadioButtonsControl({ field, value, disabled, onChange, responsiveInfo }: SingleProps) {
  const { __ } = useI18n();
  const variant = useFieldVariant();
  const name = useId();
  const label = metadataLabel(field, 'label', field.label);
  const options: SelectOption[] = field.options ?? [];
  const plain = field.layout === 'radio';
  const stack = plain || options.some(o => metadataLabel(o, 'label', o.label).length > 16);
  return <div className={FIELD_CONTROL_GRID_CLASS} data-testid={(plain ? 'field-radio-' : 'field-radio-buttons-') + field.key}>
    <div className="flex min-w-0 items-center gap-1.5">
      <FieldLabelHeader label={label} required={field.required} />
      <ResponsiveDot info={responsiveInfo} />
    </div>
    <div role="radiogroup" aria-label={label} className={'col-span-full flex gap-1 ' + (stack ? 'flex-col' : 'flex-wrap')}>
      {options.map(opt => {
        const icon = opt.icon ? CORE_ICON_MAP.get(opt.icon) : undefined;
        const active = value === opt.value;
        return <label key={opt.value} className={'relative flex min-h-8 min-w-0 max-w-full cursor-pointer items-center gap-1.5 rounded-md px-2 py-1 text-xs focus-within:ring-2 focus-within:ring-od-accent ' +
          (disabled ? 'cursor-default opacity-50 ' : '') + (plain ? 'hover:bg-zinc-50' :
            'grow border ' + (stack ? '' : 'justify-center ') + (active ? 'border-od-accent bg-od-accent-soft text-od-accent' : 'border-zinc-200 bg-white text-zinc-700 hover:bg-zinc-50'))}>
          <input type="radio" name={name} value={opt.value} checked={active} disabled={disabled}
            className={plain ? fieldRadioClass(variant) : 'sr-only'} onChange={() => onChange(opt.value)} />
          {icon && <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={2}
            className="h-3.5 w-3.5 shrink-0" aria-hidden="true" dangerouslySetInnerHTML={{__html:icon}} />}
          <span>{metadataLabel(opt, 'label', opt.label)}</span>
        </label>;
      })}
    </div>
    {typeof value === 'string' && value && !options.some(o=>o.value===value) &&
      <p className="col-span-full text-xs text-zinc-600">{__('Saved value (unavailable): {{value}}', {value})}</p>}
  </div>;
}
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
