import { FieldDescription } from './FieldShell.tsx';
import { useContext } from 'react';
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
  const inputType = field.type === 'email' ? 'email' : field.type === 'url' ? 'url' : 'text';
  const maxLen = field.max_chars ?? (field.type === 'email' ? 254 : field.type === 'url' ? 2048 : 512);

  return (
    <div className={FIELD_CONTROL_GRID_CLASS}>
      <FieldLabelHeader htmlFor={id} label={metadataLabel(field, 'label', field.label)} required={field.required} />
      <div className="col-span-full">
        <AffixWrap prepend={field.prepend} append={field.append}>
          <input
            id={id}
            aria-describedby={descriptionId}
            type={inputType}
            value={str}
            maxLength={maxLen}
            placeholder={metadataLabel(field, 'placeholder', field.placeholder)}
            disabled={disabled}
            onChange={e => onChange(e.target.value)}
            className={fieldInputClass(variant)}
          />
        </AffixWrap>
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

  return (
    <div className={FIELD_CONTROL_GRID_CLASS}>
      <FieldLabelHeader htmlFor={id} label={metadataLabel(field, 'label', field.label)} required={field.required} />
      <textarea
        id={id}
        rows={rows}
        value={str}
        maxLength={maxLen}
        placeholder={metadataLabel(field, 'placeholder', field.placeholder)}
        disabled={disabled}
        onChange={e => onChange(e.target.value)}
        className={`col-span-full ${fieldTextareaClass(variant, isCode)}`}
      />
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
      <input
        id={id}
        type="number"
        min={field.min}
        max={field.max}
        step={field.step ?? 'any'}
        placeholder={metadataLabel(field, 'placeholder', field.placeholder)}
        disabled={disabled}
        value={numVal}
        onChange={e => {
          const raw = e.target.value.trim();
          if (!raw) {
            onChange(null);
            return;
          }
          const parsed = Number(raw);
          if (Number.isFinite(parsed)) onChange(parsed);
        }}
        className={fieldInputClass(variant)}
      />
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
