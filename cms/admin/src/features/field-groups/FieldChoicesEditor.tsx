import React from 'react';
import { useRowUids } from '../../components/useRowUids.ts';
import type { SelectOption } from '../../fields/types.ts';
import { __, useI18n } from '../../i18n/index.tsx';
import { moveArrayItem } from './fieldBuilderHelpers.ts';

interface Props {
  options: readonly SelectOption[];
  disabled?: boolean;
  onChange: (options: SelectOption[]) => void;
}

export const FieldChoicesEditor: React.FC<Props> = ({ options, disabled, onChange }) => {
  useI18n();
  const rowUids = useRowUids(options);
  const control = 'h-8 w-full min-w-0 rounded-md border border-zinc-300 bg-white px-2.5 text-xs text-zinc-900 focus-visible:outline-2 focus-visible:outline-od-accent disabled:opacity-50';
  const button = 'inline-flex h-8 items-center justify-center rounded-md border border-zinc-300 bg-white px-2.5 text-xs font-medium text-zinc-700 hover:border-zinc-400 hover:bg-zinc-50 focus-visible:outline-2 focus-visible:outline-od-accent disabled:opacity-40';
  return (
    <fieldset className="space-y-2" disabled={disabled} data-testid="field-choices-editor">
      <legend className="mb-2 text-xs font-medium text-zinc-700">{__("Choices")}</legend>
      {options.map((option, index) => (
        <div key={rowUids[index]} className="grid grid-cols-1 gap-2 sm:grid-cols-[1fr_1fr_1fr_auto]">
          {(['value', 'label', 'icon'] as const).map(key => (
            <label key={key} className="flex min-w-0 flex-col gap-1 text-xs text-zinc-700">
              <span>{key === 'value' ? __("Value") : key === 'label' ? __("Label") : __("Icon")}</span>
              <input className={control} value={option[key] ?? ''}
                onChange={e => onChange(options.map((item, i) => i === index
                  ? { ...item, [key]: key === 'icon' ? e.target.value || undefined : e.target.value } : item))} />
            </label>
          ))}
          <div className="flex items-end gap-1">
            <button type="button" className={button} disabled={index === 0} aria-label={__("Move choice up")}
              onClick={() => onChange(moveArrayItem([...options], index, index - 1))}>↑</button>
            <button type="button" className={button} disabled={index === options.length - 1} aria-label={__("Move choice down")}
              onClick={() => onChange(moveArrayItem([...options], index, index + 1))}>↓</button>
            <button type="button" className="inline-flex h-8 w-8 items-center justify-center rounded-md border border-rose-200 bg-rose-50 text-xs font-medium text-rose-700 hover:border-rose-300 hover:bg-rose-100 focus-visible:outline-2 focus-visible:outline-od-accent disabled:opacity-40" aria-label={__("Remove choice")}
              onClick={() => onChange(options.filter((_, i) => i !== index))}>×</button>
          </div>
        </div>
      ))}
      <button type="button" className={button} onClick={() => onChange([...options, { value: '', label: '' }])}>
        {__("Add choice")}
      </button>
    </fieldset>
  );
};
