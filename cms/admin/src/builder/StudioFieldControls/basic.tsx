import { metadataLabel } from '../../i18n/metadata.ts';
import {
  FIELD_CONTROL_GRID_CLASS,
  fieldLabelTextClass,
  type FieldSurfaceVariant,
} from '../../fields/fieldControlTheme.ts';
import { useI18n } from '../../i18n/index.tsx';
import { useEffect, useId, useState } from 'react';
import { RESET_BTN_CLASS, TW_GAP_STEPS, pxToTwStep, ResponsiveDot, type ResponsiveDotInfo } from './shared.tsx';
export function ToggleSwitchControl({
  id, label, description, checked, disabled = false, variant = 'studio', onChange, testId,
}: {
  id?: string;
  label: string;
  description?: string;
  checked: boolean;
  disabled?: boolean;
  variant?: FieldSurfaceVariant;
  onChange: (checked: boolean) => void;
  testId?: string;
}) {
  const autoId = useId();
  const controlId = id ?? autoId;
  const isAdmin = variant === 'admin';
  return (
    <div className="flex items-center justify-between gap-3 py-0.5">
      <label htmlFor={controlId} className="min-w-0 flex-1 cursor-pointer select-none">
        <span className={`block ${isAdmin ? 'text-sm font-medium text-zinc-800' : 'text-xs font-medium text-zinc-800'}`}>{label}</span>
        {description && <span className="block text-[11px] text-zinc-500">{description}</span>}
      </label>
      <button
        id={controlId}
        type="button"
        role="switch"
        aria-checked={checked}
        disabled={disabled}
        data-testid={testId}
        onClick={() => onChange(!checked)}
        className={'relative inline-flex h-5 w-9 shrink-0 cursor-pointer items-center rounded-full border border-transparent transition-colors disabled:cursor-not-allowed disabled:opacity-45 ' +
          (isAdmin ? 'focus-visible:outline-2 focus-visible:outline-od-accent ' : 'focus-visible:outline-2 focus-visible:outline-sky-600 ') +
          (checked ? (isAdmin ? 'bg-od-accent' : 'bg-sky-600') : 'bg-zinc-300')}
      >
        <span
          aria-hidden="true"
          className={'inline-block h-3.5 w-3.5 rounded-full bg-white shadow-sm transition-transform ' +
            (checked ? 'translate-x-[18px]' : 'translate-x-[2px]')}
        />
      </button>
    </div>
  );
}

export function RangeNumberControl({
  id, label, readout, badge, value, fallbackValue, min = 0, max = 100, step = 1, unit, placeholder,
  disabled = false, variant = 'studio', responsiveInfo, onChange, onReset, resetLabel,
}: {
  id?: string;
  label: string;
  readout?: string;
  badge?: string;
  value: number | undefined;
  fallbackValue?: number;
  min?: number;
  max?: number;
  step?: number;
  unit?: string;
  placeholder?: string;
  disabled?: boolean;
  variant?: FieldSurfaceVariant;
  responsiveInfo?: ResponsiveDotInfo;
  onChange: (next: number | undefined) => void;
  onReset?: () => void;
  resetLabel?: string;
}) {
  const { __ } = useI18n();
  const autoId = useId();
  const inputId = id ?? autoId;
  const effective = value ?? fallbackValue;
  const sliderVal = effective ?? min;
  const isAdmin = variant === 'admin';
  const scrubProps = isAdmin
    ? {}
    : {
        title: __("Drag left/right to adjust"),
        onPointerDown: (e: React.PointerEvent<HTMLDivElement>) => {
          if (disabled || (e.target as HTMLElement).closest('button')) return;
          const startX = e.clientX;
          const startVal = sliderVal;
          const onMove = (ev: PointerEvent) => {
            const delta = Math.round((ev.clientX - startX) / 6) * step;
            const next = Math.min(max, Math.max(min, Number((startVal + delta).toFixed(4))));
            onChange(next);
          };
          const onUp = () => {
            window.removeEventListener('pointermove', onMove);
            window.removeEventListener('pointerup', onUp);
          };
          window.addEventListener('pointermove', onMove);
          window.addEventListener('pointerup', onUp);
        },
      };

  return (
    <div className={FIELD_CONTROL_GRID_CLASS}>
      <div
        className={`flex min-w-0 items-center gap-1.5 ${isAdmin ? '' : 'cursor-ew-resize select-none'}`.trim()}
        {...scrubProps}
      >
        <label htmlFor={inputId} className={`${isAdmin ? '' : 'cursor-ew-resize '}${fieldLabelTextClass(variant)}`.trim()}>
          {label}
          {badge && <span className="ml-1 font-normal text-zinc-500">{badge}</span>}
        </label>
        <ResponsiveDot info={responsiveInfo} />
      </div>
      {(readout || onReset) && (
        <div className="flex items-center justify-end gap-1.5">
          {readout && <span className="font-mono text-[11px] text-zinc-500">{readout}</span>}
          {onReset && (
            <button type="button" disabled={disabled} className={RESET_BTN_CLASS} onClick={onReset}>
              {resetLabel ?? __("Default")}
            </button>
          )}
        </div>
      )}
      <div className="col-span-full space-y-1.5">
        {min === 1 && max === 12 && step === 1 && (
          <div className="grid grid-cols-12 gap-0.5 pt-0.5" role="group" aria-label={label}>
            {Array.from({ length: 12 }, (_, idx) => idx + 1).map(col => (
              <button
                key={col}
                type="button"
                disabled={disabled}
                onClick={() => onChange(col)}
                className={`${isAdmin ? 'h-8 text-xs' : 'h-5 text-[10px]'} rounded-[3px] font-medium transition-colors ${
                  col <= sliderVal
                    ? (isAdmin ? 'bg-od-accent text-white' : 'bg-sky-600 text-white')
                    : 'bg-zinc-100 text-zinc-500 hover:bg-zinc-200'
                }`}
              >
                {col}
              </button>
            ))}
          </div>
        )}
        <div className="flex items-center gap-2">
          <input
            type="range"
            min={min}
            max={max}
            step={step}
            value={Math.min(max, Math.max(min, sliderVal))}
            disabled={disabled}
            aria-label={label}
            onChange={e => {
              const n = Number(e.target.value);
              if (Number.isFinite(n)) onChange(n);
            }}
            className={`h-1.5 min-w-0 flex-1 cursor-pointer ${isAdmin ? 'accent-od-accent' : 'accent-sky-600'}`}
          />
          <div
            className={
              isAdmin
                ? 'flex h-9 items-center rounded-md border border-zinc-300 bg-white px-2.5 focus-within:border-od-accent'
                : 'flex h-7 items-center rounded-md border border-zinc-300 bg-white px-1.5'
            }
          >
            <input
              id={inputId}
              type="number"
              min={min}
              max={max}
              step={step}
              value={value ?? ''}
              placeholder={placeholder ?? (fallbackValue !== undefined ? String(fallbackValue) : '')}
              disabled={disabled}
              onChange={e => {
                const raw = e.target.value;
                if (raw === '') {
                  onChange(undefined);
                  return;
                }
                const n = Number(raw);
                if (Number.isFinite(n)) onChange(n);
              }}
              className={`${isAdmin ? 'w-14 text-sm' : 'w-11 text-xs'} bg-transparent text-right font-mono text-zinc-900 tabular-nums focus:outline-none`}
            />
            {unit && <span className="ml-1 text-[10px] font-medium text-zinc-500">{unit}</span>}
          </div>
        </div>
      </div>
    </div>
  );
}

export function TailwindGapControl({
  id, label, value, disabled = false, responsiveInfo, onChange, testIdPrefix,
}: {
  id?: string;
  label?: string;
  value: number;
  disabled?: boolean;
  responsiveInfo?: ResponsiveDotInfo;
  onChange: (px: number) => void;
  testIdPrefix?: string;
}) {
  const { __ } = useI18n();
  const displayLabel = label ?? __("Gap");
  const autoId = useId();
  const inputId = id ?? autoId;
  const matchedStep = pxToTwStep(value, TW_GAP_STEPS);
  const [unitMode, setUnitMode] = useState<'tw' | 'px'>(() => (matchedStep !== null ? 'tw' : 'px'));

  useEffect(() => {
    if (pxToTwStep(value, TW_GAP_STEPS) === null) setUnitMode('px');
  }, [value]);

  const twIndex = matchedStep !== null ? TW_GAP_STEPS.indexOf(matchedStep as (typeof TW_GAP_STEPS)[number]) : 0;

  return (
    <div className="space-y-1.5">
      <div className="flex items-center justify-between gap-2">
        <div className="flex min-w-0 items-center gap-1.5">
          <label htmlFor={inputId} className="text-xs font-semibold text-zinc-800">{displayLabel}</label>
          <ResponsiveDot info={responsiveInfo} />
        </div>
        <div className="flex items-center gap-1.5">
          <span className="font-mono text-[11px] text-zinc-500">
            {unitMode === 'tw' && matchedStep !== null ? `${value}px` : `${value}px`}
          </span>
          <div className="inline-flex rounded border border-zinc-200 bg-zinc-100/80 p-0.5">
            {(['tw', 'px'] as const).map(mode => (
              <button
                key={mode}
                type="button"
                disabled={disabled}
                aria-pressed={unitMode === mode}
                data-testid={testIdPrefix ? `${testIdPrefix}-unit-${mode}` : undefined}
                onClick={() => {
                  if (mode === 'tw' && matchedStep === null) {
                    const nearest = TW_GAP_STEPS.reduce((best, step) =>
                      Math.abs(step * 4 - value) < Math.abs(best * 4 - value) ? step : best,
                    );
                    onChange(nearest * 4);
                  }
                  setUnitMode(mode);
                }}
                className={'rounded px-1.5 py-0.5 text-[10px] font-semibold transition-colors ' +
                  (unitMode === mode ? 'bg-sky-600 text-white' : 'text-zinc-600 hover:text-zinc-900')}
              >
                {mode === 'tw' ? __('Presets') : __('Custom px')}
              </button>
            ))}
          </div>
        </div>
      </div>

      {unitMode === 'tw' ? (
        <div className="flex items-center gap-2">
          <input
            type="range"
            min={0}
            max={TW_GAP_STEPS.length - 1}
            step={1}
            value={twIndex >= 0 ? twIndex : 0}
            disabled={disabled}
            aria-label={`${label ?? __("Gap")} (Tailwind)`}
            onChange={e => {
              const step = TW_GAP_STEPS[Number(e.target.value)];
              if (step !== undefined) onChange(step * 4);
            }}
            className="h-1.5 min-w-0 flex-1 cursor-pointer accent-sky-600"
          />
          <select
            id={inputId}
            disabled={disabled}
            value={matchedStep !== null ? String(matchedStep) : ''}
            onChange={e => {
              const step = Number(e.target.value);
              if (Number.isFinite(step)) onChange(step * 4);
            }}
            className="h-7 rounded-md border border-zinc-300 bg-white px-1.5 font-mono text-xs text-zinc-900 focus-visible:outline-2 focus-visible:outline-sky-600"
          >
            {TW_GAP_STEPS.map(step => (
              <option key={step} value={String(step)}>
                {({ 0: __('None'), 1: 'XS', 2: 'S', 4: 'M', 6: 'L', 8: 'XL' } as Record<number, string>)[step] ?? `${step * 4}px`}
              </option>
            ))}
          </select>
        </div>
      ) : (
        <div className="flex items-center gap-2">
          <input
            id={inputId}
            type="number"
            min={0}
            max={64}
            step={1}
            disabled={disabled}
            value={value}
            onChange={e => {
              const n = Number(e.target.value);
              if (Number.isFinite(n)) onChange(Math.min(64, Math.max(0, Math.round(n))));
            }}
            className="h-7 w-24 rounded-md border border-zinc-300 bg-white px-2 font-mono text-xs text-zinc-900 tabular-nums focus-visible:outline-2 focus-visible:outline-sky-600"
          />
          <span className="text-[11px] text-zinc-500">{__("Custom px")}</span>
        </div>
      )}
    </div>
  );
}

export function SegmentedButtonsControl({
  label, readout, badge, value, options, disabled = false, variant = 'studio', responsiveInfo, onChange, onReset, resetLabel, testIdPrefix,
}: {
  label: string;
  readout?: string;
  badge?: string;
  value: string;
  options: Array<{ value: string; label: string; title?: string }>;
  disabled?: boolean;
  variant?: FieldSurfaceVariant;
  responsiveInfo?: ResponsiveDotInfo;
  onChange: (val: string) => void;
  onReset?: () => void;
  resetLabel?: string;
  testIdPrefix?: string;
}) {
  const { __ } = useI18n();
  const isAdmin = variant === 'admin';
  const colsClass = options.length <= 2
    ? 'grid-cols-2'
    : options.length === 3
      ? 'grid-cols-3'
      : options.length === 4
        ? 'grid-cols-4'
        : options.length <= 6
          ? 'grid-cols-6'
          : 'grid-cols-4';
  return (
    <div className={FIELD_CONTROL_GRID_CLASS}>
      <div className="flex min-w-0 items-center gap-1.5">
        <span className={fieldLabelTextClass(variant)}>
          {label}
          {badge && <span className="ml-1 font-normal text-zinc-500">{badge}</span>}
        </span>
        <ResponsiveDot info={responsiveInfo} />
      </div>
      {(readout || onReset) && (
        <div className="flex items-center justify-end gap-1.5">
          {readout && <span className="font-mono text-[11px] text-zinc-500">{readout}</span>}
          {onReset && (
            <button type="button" disabled={disabled} className={RESET_BTN_CLASS} onClick={onReset}>
              {resetLabel ?? __("Default")}
            </button>
          )}
        </div>
      )}
      <div className={`col-span-full grid ${colsClass} gap-1 rounded-md border border-zinc-200 bg-zinc-100/80 p-0.5`} role="group" aria-label={label}>
        {options.map(opt => {
          const active = value === opt.value;
          return (
            <button
              key={opt.value}
              type="button"
              disabled={disabled}
              aria-pressed={active}
              title={opt.title ?? opt.label}
              data-testid={testIdPrefix ? `${testIdPrefix}-${opt.value}` : undefined}
              onClick={() => onChange(opt.value)}
              className={
                (isAdmin
                  ? 'truncate rounded px-2 py-1.5 text-xs font-medium transition-colors focus-visible:outline-2 focus-visible:outline-od-accent disabled:opacity-45 '
                  : 'truncate rounded px-1.5 py-1 text-[11px] font-medium transition-colors disabled:opacity-45 ') +
                (active
                  ? (isAdmin ? 'bg-od-accent font-semibold text-white shadow-xs' : 'bg-sky-600 font-semibold text-white shadow-xs')
                  : 'text-zinc-600 hover:bg-white/80 hover:text-zinc-900')
              }
            >
              {metadataLabel(opt, 'label', opt.label)}
            </button>
          );
        })}
      </div>
    </div>
  );
}

