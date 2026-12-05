import React from 'react';
import type { FieldSpec } from '../../fields/types.ts';
import { __, useI18n } from '../../i18n/index.tsx';

interface Props {
  field: FieldSpec;
  section: 'general' | 'validation';
  disabled?: boolean;
  onChange: (patch: Partial<FieldSpec>) => void;
}
type NumericKey = 'rows' | 'min_chars' | 'max_chars' | 'max_bytes' | 'min' | 'max' | 'step' | 'min_items' | 'max_items';
type TextKey = 'prepend' | 'append' | 'min_date' | 'max_date' | 'button_label';
const CONTROL = 'h-8 w-full min-w-0 rounded-md border border-zinc-300 bg-white px-2.5 text-xs text-zinc-900 focus-visible:outline-2 focus-visible:outline-od-accent disabled:opacity-50';
const LABEL = 'flex flex-col gap-1 text-xs font-medium text-zinc-700';

/** Controls follow the core schema's type-specific attribute hygiene rules. */
export const FieldAdvancedSettings: React.FC<Props> = ({ field, section, disabled, onChange }) => {
  useI18n();
  const is = (...types: FieldSpec['type'][]) => types.includes(field.type);
  const number = (key: NumericKey, label: string, min?: number, max?: number, step: number | 'any' = 1) => (
    <label className={LABEL}>
      <span>{label}</span>
      <input type="number" className={CONTROL} value={field[key] ?? ''} disabled={disabled} min={min} max={max} step={step}
        onChange={e => onChange({ [key]: e.target.value === '' ? undefined : Number(e.target.value) })} />
    </label>
  );
  const text = (key: TextKey, label: string, date = false, maxLength?: number) => (
    <label className={LABEL}>
      <span>{label}</span>
      <input type={date ? 'date' : 'text'} className={CONTROL} value={field[key] ?? ''} disabled={disabled} maxLength={maxLength}
        onChange={e => onChange({ [key]: e.target.value || undefined })} />
    </label>
  );
  const select = <K extends keyof FieldSpec>(key: K, label: string, choices: readonly (readonly [string, string])[]) => (
    <label className={LABEL}>
      <span>{label}</span>
      <select className={CONTROL} value={String(field[key] ?? '')} disabled={disabled}
        onChange={e => onChange({ [key]: e.target.value || undefined })}>
        <option value="">{__("Default")}</option>
        {choices.map(([value, name]) => <option key={value} value={value}>{name}</option>)}
        {field[key] && !choices.some(([value]) => value === field[key]) && <option value={String(field[key])}>{String(field[key])}</option>}
      </select>
    </label>
  );
  const checkbox = (key: 'allow_alpha' | 'open_by_default' | 'multi_expand' | 'endpoint', label: string) => (
    <label className="flex items-center gap-2 text-xs text-zinc-700">
      <input type="checkbox" className="h-4 w-4 shrink-0 rounded border-zinc-300 accent-od-accent" checked={Boolean(field[key])} disabled={disabled} onChange={e => onChange({ [key]: e.target.checked })} />
      <span>{label}</span>
    </label>
  );
  if (section === 'validation') return (
    <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-4">
      <label className="flex items-center gap-2 text-xs font-medium text-zinc-800 sm:col-span-4">
        <input type="checkbox" className="h-4 w-4 shrink-0 rounded border-zinc-300 accent-od-accent" checked={Boolean(field.required)} disabled={disabled} onChange={e => onChange({ required: e.target.checked })} />
        <span>{__("Required")}</span>
      </label>
      {is('text', 'textarea', 'email') && <>{number('min_chars', __("Min chars"), 0)}{number('max_chars', __("Max chars"), 0)}</>}
      {is('richtext') && number('max_bytes', __("Maximum bytes"), 1)}
      {is('number', 'range', 'spacing') && <>
        {number('min', __("Min value"), undefined, undefined, 'any')}
        {number('max', __("Max value"), undefined, undefined, 'any')}
        {number('step', __("Step"), 0, undefined, 'any')}
      </>}
      {is('gallery', 'checkbox', 'entry_ref', 'term_ref', 'repeater') && <>
        {number('min_items', __("Minimum items"), 0)}{number('max_items', __("Maximum items"), 1)}
      </>}
      {is('date') && <>{text('min_date', __("Earliest date"), true)}{text('max_date', __("Latest date"), true)}</>}
    </div>
  );
  return (
    <div className={is('text', 'number', 'email', 'url', 'spacing') ? 'grid grid-cols-1 gap-2.5 sm:grid-cols-2' : 'grid grid-cols-1 gap-2.5 sm:grid-cols-3'}>
      {is('textarea') && number('rows', __("Rows"), 2, 16)}
      {is('text', 'number', 'email', 'url') && <>
        {text('prepend', __("Prefix"), false, 32)}{text('append', __("Suffix"), false, 32)}
      </>}
      {is('media', 'gallery') && select('media_kind', __("Media kind"), [
        ['image', __("Image")], ['video', __("Video")], ...(is('media') ? [['file', __("File")]] as const : []), ['any', __("Any")],
      ])}
      {is('checkbox', 'radio_buttons', 'repeater') && select('layout', __("Layout"), is('checkbox')
        ? [['vertical', __("Vertical")], ['horizontal', __("Horizontal")]]
        : is('radio_buttons') ? [['buttons', __("Buttons")], ['radio', __("Radio buttons")]]
          : [['accordion', __("Accordion")], ['table', __("Table")], ['block', __("Block")]])}
      {is('repeater') && <>
        {text('button_label', __("Add item button label"), false, 64)}
        {select('item_label_field', __("Item label field"), (field.fields ?? []).map(child => [child.key, child.label || child.key]))}
      </>}
      {is('select') && select('display', __("Choice display"), [['dropdown', __("Dropdown select")], ['buttons', __("Buttons")]])}
      {is('spacing') && <>
        {select('unit', __("Unit"), ['px', 'rem', 'em', '%', 'vw', 'vh'].map(unit => [unit, unit]))}
        {select('property', __("Spacing property"), [['padding', __("Padding")], ['margin', __("Margin")]])}
      </>}
      {is('color') && checkbox('allow_alpha', __("Allow transparency"))}
      {is('tab') && select('placement', __("Tab placement"), [['top', __("Top aligned")], ['left', __("Left aligned")]])}
      {is('accordion') && <>
        {checkbox('open_by_default', __("Open by default"))}{checkbox('multi_expand', __("Allow multiple open sections"))}
        {checkbox('endpoint', __("End accordion section"))}
      </>}
    </div>
  );
};
