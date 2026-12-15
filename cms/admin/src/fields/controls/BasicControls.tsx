import { FieldDescription } from './FieldShell.tsx';
import { useContext, useLayoutEffect, useState } from 'react';
import { NumericInput } from './NumericInput.tsx';
import { useFieldText } from '../fieldUiState.ts';
import { usePendingInput } from '../usePendingInput.ts';
import { validFieldEmail, validFieldUrl } from '../typedValues.ts';
import { metadataLabel } from '../../i18n/metadata.ts';
import React, { useId } from 'react';
import { RangeNumberControl, ResponsiveDot } from '../../builder/StudioFieldControls.tsx';
import { useI18n } from '../../i18n/index.tsx';
import {
  FIELD_CONTROL_GRID_CLASS,
  fieldInputClass,
  fieldLabelTextClass,
  fieldTextareaClass,
  useFieldVariant,
} from '../fieldControlTheme.ts';
import type { FieldSpec, ResponsiveDotInfo } from '../types.ts';

function AffixWrap({
  prepend,
  append,
  children,
}: {
  prepend?: string;
  append?: string;
  children: React.ReactNode;
}) {
  if (!prepend && !append) return <>{children}</>;
  return (
    <div className="flex items-stretch overflow-hidden rounded-md border border-zinc-300 bg-white focus-within:border-od-accent focus-within:ring-1 focus-within:ring-od-accent">
      {prepend && (
        <span className="flex items-center border-r border-zinc-200 bg-zinc-50 px-2 text-xs text-zinc-600">
          {prepend}
        </span>
      )}
      <div className="min-w-0 flex-1 [&_input]:border-0 [&_input]:rounded-none [&_input]:focus-visible:outline-none">
        {children}
      </div>
      {append && (
        <span className="flex items-center border-l border-zinc-200 bg-zinc-50 px-2 text-xs text-zinc-600">
          {append}
        </span>
      )}
    </div>
  );
}

export function FieldLabelHeader({
  htmlFor,
  label,
  required,
  badge,
}: {
  htmlFor?: string;
  label: string;
  required?: boolean;
  badge?: string;
}) {
  const { __ } = useI18n();
  const variant = useFieldVariant();
  const labelClass = fieldLabelTextClass(variant);
  return (
    <div className="flex items-center justify-between gap-2">
      {htmlFor ? (
        <label htmlFor={htmlFor} className={labelClass}>
          {label}
          {required && <span className="ml-0.5 text-rose-600" aria-label={__("Required")}>*</span>}
        </label>
      ) : (
        <span className={labelClass}>
          {label}
          {required && <span className="ml-0.5 text-rose-600" aria-label={__("Required")}>*</span>}
        </span>
      )}
      {badge && <span className="font-mono text-[11px] text-zinc-500">{badge}</span>}
    </div>
  );
}

export function TextControl({
  field,
  value,
  disabled,
  onChange,
}: {
  field: FieldSpec;
  value: unknown;
  disabled?: boolean;
  onChange: (next: string) => void;
}) {
  const id = useId();
  const variant = useFieldVariant();
  const str = typeof value === 'string' ? value : '';
  const descriptionId = useContext(FieldDescription);
  const { __ } = useI18n();
  const [partial, setPartial] = useFieldText(str, field.type, !!disabled);
  const [touched, setTouched] = useState(false);
  const pending = usePendingInput(partial !== null, () => setPartial(null));
  const maxLen = field.max_chars ?? (field.type === 'email' ? 254 : field.type === 'url' ? 2048 : 512);
  const text = partial ?? str;
  const size = Array.from(text).length;
  const invalid = partial !== null && touched;
  const help = id + '-help';
  return (
    <div className={FIELD_CONTROL_GRID_CLASS}>
      <FieldLabelHeader htmlFor={id} label={metadataLabel(field, 'label', field.label)} required={field.required}
        badge={size >= maxLen * .8 ? size + ' / ' + maxLen : undefined} />
      <div className="col-span-full">
        <AffixWrap prepend={field.prepend} append={field.append}>
          <input {...pending} id={id} aria-invalid={invalid}
            aria-describedby={[descriptionId, (invalid || field.type === 'url') && help].filter(Boolean).join(' ') || undefined}
            type={field.type === 'email' ? 'email' : 'text'} inputMode={field.type === 'url' ? 'url' : undefined}
            value={text} placeholder={metadataLabel(field, 'placeholder', field.placeholder)}
            disabled={disabled} onBlur={() => setTouched(true)}
            onChange={e => {
              const next = e.currentTarget.value;
              const ok = Array.from(next).length <= maxLen && (!next || (field.type === 'email'
                ? validFieldEmail(next) : field.type !== 'url' || validFieldUrl(next)));
              setPartial(ok ? null : next);
              if (ok) { onChange(next); setTouched(false); }
            }}
            onKeyDown={event => {
              if (event.key === 'Enter' || ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 's')) setTouched(true);
              pending.onKeyDown(event);
            }}
            className={fieldInputClass(variant)} />
        </AffixWrap>
        {invalid ? <p id={help} role="alert" className="mt-1 text-xs text-rose-700">
          {size > maxLen ? size + ' / ' + maxLen : field.type === 'email' ? __('Invalid email address.') :
            __('Invalid URL (use /..., https://..., http://..., #..., mailto: or tel:).')} {' '}
          <button type="button" data-revert-field="" onClick={() => setPartial(null)} className="underline">{__('Undo')}</button>
        </p> : field.type === 'url' && <p id={help} className="mt-1 text-xs text-zinc-500">{__('https://... or /path')}</p>}
      </div>
    </div>
  );
}

export function TextareaControl({
  field,
  value,
  disabled,
  onChange,
}: {
  field: FieldSpec;
  value: unknown;
  disabled?: boolean;
  onChange: (next: string) => void;
}) {
  const id = useId();
  const variant = useFieldVariant();
  const str = typeof value === 'string' ? value : '';
  const rows = field.rows ?? 4;
  const maxLen = field.max_chars ?? 4000;
  const isCode = field.key === 'html' || maxLen > 65536;
  const { __ } = useI18n();
  const [partial, setPartial] = useFieldText(str, field.type, !!disabled);
  const text = partial ?? str;
  const { ref, ...pending } = usePendingInput<HTMLTextAreaElement>(partial !== null, () => setPartial(null));
  const [expanded, setExpanded] = useState(false);
  const [long, setLong] = useState(false);
  const help = useContext(FieldDescription);
  const size = Array.from(text).length;
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    function fit(input: HTMLTextAreaElement) {
      const top = input.scrollTop;
      input.style.height = 'auto';
      const height = Math.max(input.offsetHeight, input.scrollHeight + 2);
      input.style.height = Math.min(expanded ? window.innerHeight * .68 : 200, height) + 'px';
      input.scrollTop = top;
      setLong(height > 200);
    }
    fit(el);
    let width = el.clientWidth;
    const resize = new ResizeObserver(() => {
      if (width !== el.clientWidth) { width = el.clientWidth; fit(el); }
    });
    resize.observe(el);
    return () => resize.disconnect();
  }, [text, rows, expanded, ref]);
  return (
    <div className={FIELD_CONTROL_GRID_CLASS}>
      <FieldLabelHeader htmlFor={id} label={metadataLabel(field, 'label', field.label)} required={field.required}
        badge={size >= maxLen * .8 ? size + ' / ' + maxLen : undefined} />
      {long && <button type="button" aria-controls={id} aria-expanded={expanded}
        onClick={() => setExpanded(v => !v)} className="rounded px-1 text-xs text-od-accent hover:underline">
        {expanded ? __('Collapse') : __('Expand')}
      </button>}
      <textarea {...pending} ref={ref} id={id} aria-invalid={partial !== null}
        aria-describedby={[help, partial !== null && id + '-error'].filter(Boolean).join(' ') || undefined}
        rows={rows} value={text}
        placeholder={metadataLabel(field, 'placeholder', field.placeholder)} disabled={disabled}
        onChange={e => {
          const next = e.currentTarget.value;
          if (Array.from(next).length > maxLen) { setPartial(next); return; }
          setPartial(null);
          onChange(next);
        }}
        className={`col-span-full ${fieldTextareaClass(variant, isCode)}`} />
      {partial !== null && <p id={id + '-error'} role="alert" className="col-span-full text-xs text-rose-700">
        {size} / {maxLen}{' '}
        <button type="button" data-revert-field="" onClick={() => setPartial(null)} className="underline">{__('Undo')}</button>
      </p>}
    </div>
  );
}

export function NumberControl({
  field,
  value,
  disabled,
  responsiveInfo,
  onChange,
}: {
  field: FieldSpec;
  value: unknown;
  disabled?: boolean;
  responsiveInfo?: ResponsiveDotInfo;
  onChange: (next: number | null) => void;
}) {
  const id = useId();
  const variant = useFieldVariant();
  const numVal = typeof value === 'number' && Number.isFinite(value) ? value : '';
  const badge = field.unit ? field.unit : undefined;
  const inputNode = (
    <AffixWrap prepend={field.prepend} append={field.append}>
      <NumericInput id={id} min={field.min} max={field.max} step={field.step}
        placeholder={metadataLabel(field, 'placeholder', field.placeholder)} disabled={disabled}
        value={numVal === '' ? undefined : numVal} onChange={onChange} className={fieldInputClass(variant)} />
    </AffixWrap>
  );

  if (variant === 'admin') {
    return (
      <div className={FIELD_CONTROL_GRID_CLASS}>
        <div className="flex min-w-0 items-center gap-1.5">
          <FieldLabelHeader htmlFor={id} label={metadataLabel(field, 'label', field.label)} required={field.required} badge={badge} />
          <ResponsiveDot info={responsiveInfo} />
        </div>
        <div className="col-span-full">{inputNode}</div>
      </div>
    );
  }

  return (
    <div className="flex items-center justify-between gap-2">
      <div className="flex min-w-0 items-center gap-1.5">
        <FieldLabelHeader htmlFor={id} label={metadataLabel(field, 'label', field.label)} required={field.required} badge={badge} />
        <ResponsiveDot info={responsiveInfo} />
      </div>
      <div className="w-24 shrink-0">{inputNode}</div>
    </div>
  );
}

export function RangeControl({
  field,
  value,
  disabled,
  responsiveInfo,
  onChange,
}: {
  field: FieldSpec;
  value: unknown;
  disabled?: boolean;
  responsiveInfo?: ResponsiveDotInfo;
  onChange: (next: number | undefined) => void;
}) {
  const variant = useFieldVariant();
  const numVal = typeof value === 'number' && Number.isFinite(value) ? value : undefined;
  return (
    <RangeNumberControl
      label={metadataLabel(field, 'label', field.label)}
      value={numVal}
      fallbackValue={typeof field.default === 'number' ? field.default : field.min ?? 0}
      min={field.min ?? 0}
      max={field.max ?? 100}
      step={field.step ?? 1}
      unit={field.unit}
      placeholder={metadataLabel(field, 'placeholder', field.placeholder)}
      disabled={disabled}
      variant={variant}
      responsiveInfo={responsiveInfo}
      onChange={onChange}
    />
  );
}
