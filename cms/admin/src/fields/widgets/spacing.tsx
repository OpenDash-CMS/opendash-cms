import { SpacingInput } from '../controls/SpacingInput.tsx';
import { metadataLabel } from '../../i18n/metadata.ts';
import {
  FIELD_CONTROL_GRID_CLASS,
  fieldLabelTextClass,
  type FieldSurfaceVariant,
} from '../fieldControlTheme.ts';
import {
  hasMixedDefinedValues,
  patchSpacingBox,
  SPACING_SIDES,
  type SpacingSide,
} from '../spacingEdges.ts';
import { useI18n } from '../../i18n/index.tsx';
import { useEffect, useState } from 'react';
import type { SpacingValue } from '../types.ts';
import { TW_PADDING_STEPS, TW_MARGIN_STEPS, pxToTwStep, ResponsiveDot, type ResponsiveDotInfo } from './shared.tsx';
export function SpacingBoxControl({
  label, propPrefix = 'p', value, fallbackValue, min = 0, max = 256, unit = 'px',
  allowTailwind = true, disabled = false, variant = 'studio', responsiveInfo, onChange, testIdPrefix,
}: {
  label: string;
  propPrefix?: 'p' | 'm';
  badge?: string;
  value: SpacingValue | undefined;
  fallbackValue?: SpacingValue;
  min?: number;
  max?: number;
  unit?: string;
  allowTailwind?: boolean;
  disabled?: boolean;
  variant?: FieldSurfaceVariant;
  responsiveInfo?: ResponsiveDotInfo;
  onChange: (next: SpacingValue | undefined) => void;
  onReset?: () => void;
  resetLabel?: string;
  testIdPrefix?: string;
}) {
  const { __ } = useI18n();
  const isAdmin = variant === 'admin';
  const baseSteps = min < 0 ? TW_MARGIN_STEPS : TW_PADDING_STEPS;
  const twSteps = baseSteps.filter(step => step * 4 >= min && step * 4 <= max);
  const allowTw = allowTailwind && unit === 'px' && twSteps.length > 0;

  const numOrUndef = (v: number | null | undefined): number | undefined =>
    typeof v === 'number' && Number.isFinite(v) ? v : undefined;
  const ownT = numOrUndef(value?.top);
  const ownR = numOrUndef(value?.right);
  const ownB = numOrUndef(value?.bottom);
  const ownL = numOrUndef(value?.left);

  const fbT = numOrUndef(fallbackValue?.top);
  const fbR = numOrUndef(fallbackValue?.right);
  const fbB = numOrUndef(fallbackValue?.bottom);
  const fbL = numOrUndef(fallbackValue?.left);

  const dispT = ownT ?? fbT;
  const dispR = ownR ?? fbR;
  const dispB = ownB ?? fbB;
  const dispL = ownL ?? fbL;

  const ownDefined = [ownT, ownR, ownB, ownL].filter((n): n is number => typeof n === 'number');
  const dispDefined = [dispT, dispR, dispB, dispL].filter((n): n is number => typeof n === 'number');
  const allAligned = ownDefined.every(n => pxToTwStep(n, twSteps) !== null)
    && dispDefined.every(n => pxToTwStep(n, twSteps) !== null);

  type SpacingMode = 'equal' | 'xy' | 'sides';
  const inferMode = (): SpacingMode => {
    if (dispDefined.length === 0) return 'sides';
    if (dispT !== undefined && dispT === dispR && dispR === dispB && dispB === dispL) return 'equal';
    if (dispT === dispB && dispL === dispR && (dispT !== undefined || dispL !== undefined)) return 'xy';
    return 'sides';
  };

  const [mode, setMode] = useState<SpacingMode>(inferMode);
  const [unitMode, setUnitMode] = useState<'tw' | 'px'>(() => (allowTw && allAligned ? 'tw' : 'px'));

  useEffect(() => {
    if (!allowTw || !allAligned) setUnitMode('px');
  }, [allowTw, allAligned]);

  const shapeSig = `${ownT ?? ''},${ownR ?? ''},${ownB ?? ''},${ownL ?? ''}|${dispT ?? ''},${dispR ?? ''},${dispB ?? ''},${dispL ?? ''}`;
  useEffect(() => {
    setMode(inferMode());
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [shapeSig]);

  const patchSides = (patch: Partial<Record<SpacingSide, number | undefined>>) => {
    const clamped: Partial<Record<SpacingSide, number | undefined>> = {};
    for (const side of SPACING_SIDES) {
      if (!Object.prototype.hasOwnProperty.call(patch, side)) continue;
      const v = patch[side];
      clamped[side] = v === undefined ? undefined : Math.min(max, Math.max(min, v));
    }
    onChange(patchSpacingBox(value, clamped));
  };

  const renderTwOrPxField = (
    ariaLabel: string,
    currentPx: number | undefined,
    inheritedPx: number | undefined,
    mixed: boolean,
    onUpdatePx: (nextPx: number | undefined) => void,
    sideTestId?: string,
    pxClassOverride?: string,
  ) => {
    if (unitMode === 'tw' && allowTw) {
      const matched = currentPx !== undefined ? pxToTwStep(currentPx, twSteps) : null;
      const fallbackMatched = currentPx === undefined && inheritedPx !== undefined ? pxToTwStep(inheritedPx, twSteps) : null;
      return (
        <select
          aria-label={ariaLabel}
          disabled={disabled}
          data-testid={sideTestId}
          value={!mixed && matched !== null ? String(matched) : ''}
          onChange={e => {
            if (e.target.value === '') {
              onUpdatePx(undefined);
              return;
            }
            const step = Number(e.target.value);
            if (Number.isFinite(step)) onUpdatePx(step * 4);
          }}
          className={
            isAdmin
              ? 'h-9 w-full rounded-md border border-zinc-300 bg-white px-2 font-mono text-sm text-zinc-900 focus-visible:outline-2 focus-visible:outline-od-accent'
              : 'h-8 w-full rounded border border-zinc-300 bg-white px-1 font-mono text-xs text-zinc-900 focus-visible:outline-2 focus-visible:outline-od-accent'
          }
        >
          {matched === null && (
            currentPx !== undefined && !mixed
              ? <option value="">{currentPx}px</option>
              : <option value="">
                  {mixed
                    ? __('Mixed')
                    : fallbackMatched !== null
                      ? ({ 0: __('None'), 1: 'XS', 2: 'S', 4: 'M', 6: 'L', 8: 'XL' } as Record<number, string>)[fallbackMatched] ?? `${fallbackMatched * 4}px`
                      : inheritedPx ?? '—'}
                </option>
          )}
          {twSteps.map(step => (
            <option key={step} value={String(step)}>
              {({ 0: __('None'), 1: 'XS', 2: 'S', 4: 'M', 6: 'L', 8: 'XL' } as Record<number, string>)[step] ?? `${step * 4}px`}
            </option>
          ))}
        </select>
      );
    }
    const placeholder = mixed ? __('Mixed') : inheritedPx !== undefined ? String(inheritedPx) : '—';
    return (
      <SpacingInput value={mixed ? undefined : currentPx} placeholder={placeholder}
        min={min} max={max} unit={unit} disabled={disabled}
        label={ariaLabel} testId={sideTestId} update={onUpdatePx}
        className={
          pxClassOverride
            ?? (isAdmin
              ? 'h-9 w-full rounded-md border border-zinc-300 bg-white px-2 text-center font-mono text-sm text-zinc-900 tabular-nums focus-visible:outline-2 focus-visible:outline-od-accent'
              : 'h-8 w-full rounded border border-zinc-300 bg-white px-1 text-center font-mono text-xs text-zinc-900 tabular-nums focus-visible:outline-2 focus-visible:outline-od-accent')
        }
      />
    );
  };

  return (
    <div className={`${FIELD_CONTROL_GRID_CLASS} od-spacing min-w-0 max-w-full`} data-testid={testIdPrefix}>
      <div className="flex min-w-0 items-center gap-1.5">
        <span className={fieldLabelTextClass(variant)}>{label}</span>
        <ResponsiveDot info={responsiveInfo} />
      </div>
      <div className="od-spacing-modes col-span-full flex min-w-0 flex-wrap items-center gap-2">
        <div className="inline-flex max-w-full flex-wrap rounded border border-zinc-200 bg-zinc-100/80 p-0.5">
          {([
            { id: 'equal', label: __("Equal") },
            { id: 'xy', label: 'X · Y' },
            { id: 'sides', label: __("4 sides") },
          ] as const).map(opt => (
            <button
              key={opt.id}
              type="button"
              disabled={disabled}
              aria-pressed={mode === opt.id}
              data-testid={testIdPrefix ? `${testIdPrefix}-mode-${opt.id}` : undefined}
              onClick={() => setMode(opt.id)}
              className={'rounded px-1.5 py-0.5 text-xs font-medium transition-colors ' +
                (mode === opt.id
                  ? 'bg-od-accent font-semibold text-white'
                  : 'text-zinc-600 hover:text-zinc-900')}
            >
              {metadataLabel(opt, 'label', opt.label)}
            </button>
          ))}
        </div>
        {allowTw && (
          <div className="inline-flex rounded border border-zinc-200 bg-zinc-100/80 p-0.5">
            {(['tw', 'px'] as const).map(u => (
              <button
                key={u}
                type="button"
                disabled={disabled}
                aria-pressed={unitMode === u}
                data-testid={testIdPrefix ? `${testIdPrefix}-unit-${u}` : undefined}
                onClick={() => setUnitMode(u)}
                className={'rounded px-1.5 py-0.5 text-xs font-semibold transition-colors ' +
                  (unitMode === u
                    ? 'bg-od-accent text-white'
                    : 'text-zinc-600 hover:text-zinc-900')}
              >
                {u === 'tw' ? __('Presets') : __('Custom px')}
              </button>
            ))}
          </div>
        )}
      </div>

      <div className="col-span-full min-w-0">
        {mode === 'equal' && (() => {
          const allMixed = hasMixedDefinedValues([ownT, ownR, ownB, ownL]);
          const fbMixed = hasMixedDefinedValues([fbT, fbR, fbB, fbL]);
          return (
            <label className="flex items-center gap-2">
              <span className="shrink-0 text-[11px] text-zinc-500">
                {__("4 sides ({{unit}}):", { unit: unitMode === 'tw' && allowTw ? `${propPrefix}-*` : unit })}
              </span>
              <div className="min-w-0 flex-1">
                {renderTwOrPxField(
                  __("{{label}} all four sides", { label }),
                  ownT,
                  fbMixed ? undefined : fbT,
                  allMixed || (ownDefined.length === 0 && fbMixed),
                  v => patchSides({ top: v, right: v, bottom: v, left: v }),
                  testIdPrefix ? `${testIdPrefix}-all` : undefined,
                )}
              </div>
            </label>
          );
        })()}

      {mode === 'xy' && (() => {
        const xMixed = hasMixedDefinedValues([ownL, ownR]);
        const yMixed = hasMixedDefinedValues([ownT, ownB]);
        const fbXMixed = hasMixedDefinedValues([fbL, fbR]);
        const fbYMixed = hasMixedDefinedValues([fbT, fbB]);
        return (
          <div className="grid grid-cols-2 gap-2">
            <label className="space-y-0.5">
              <span className="block text-xs text-zinc-500">
                {__("Horizontal ({{unit}})", { unit: unitMode === 'tw' && allowTw ? `${propPrefix}x-*` : unit })}
              </span>
              {renderTwOrPxField(
                __("{{label}} horizontal", { label }),
                ownL,
                fbXMixed ? undefined : fbL,
                xMixed || (ownL === undefined && ownR === undefined && fbXMixed),
                v => patchSides({ left: v, right: v }),
                testIdPrefix ? `${testIdPrefix}-x` : undefined,
              )}
            </label>
            <label className="space-y-0.5">
              <span className="block text-xs text-zinc-500">
                {__("Vertical ({{unit}})", { unit: unitMode === 'tw' && allowTw ? `${propPrefix}y-*` : unit })}
              </span>
              {renderTwOrPxField(
                __("{{label}} vertical", { label }),
                ownT,
                fbYMixed ? undefined : fbT,
                yMixed || (ownT === undefined && ownB === undefined && fbYMixed),
                v => patchSides({ top: v, bottom: v }),
                testIdPrefix ? `${testIdPrefix}-y` : undefined,
              )}
            </label>
          </div>
        );
      })()}

      {mode === 'sides' && (() => {
        const sides = [
          { key: 'top', label: __("Top"), val: ownT, fb: fbT },
          { key: 'right', label: __("Right"), val: ownR, fb: fbR },
          { key: 'bottom', label: __("Bottom"), val: ownB, fb: fbB },
          { key: 'left', label: __("Left"), val: ownL, fb: fbL },
        ] as const;
        const showJoinedStrip = !isAdmin && (unitMode === 'px' || !allowTw);
        if (showJoinedStrip) {
          return (
            <div className="grid grid-cols-4 gap-0">
              {sides.map((side, index) => {
                const edgeCls =
                  index === 0
                    ? 'rounded-l rounded-r-none'
                    : index === sides.length - 1
                      ? 'rounded-l-none rounded-r border-l-0'
                      : 'rounded-none border-l-0';
                const stripInputCls = `relative h-8 w-full border border-zinc-300 bg-white px-0.5 text-center font-mono text-xs text-zinc-900 tabular-nums focus:z-10 focus-visible:outline-2 focus-visible:outline-od-accent ${edgeCls}`;
                return (
                  <label key={side.key} className="min-w-0 space-y-0.5 text-center">
                    <span className="block truncate text-[10px] font-medium text-zinc-500">
                      {metadataLabel(side, 'label', side.label)}
                    </span>
                    {renderTwOrPxField(
                      `${label} ${side.label}`,
                      side.val,
                      side.fb,
                      false,
                      v => patchSides({ [side.key]: v }),
                      testIdPrefix ? `${testIdPrefix}-${side.key}` : undefined,
                      stripInputCls,
                    )}
                  </label>
                );
              })}
            </div>
          );
        }
        return (
          <div className="grid grid-cols-2 gap-1.5">
            {sides.map(side => (
              <label key={side.key} className="space-y-0.5 text-center">
                <span className="block text-xs text-zinc-500">{metadataLabel(side, 'label', side.label)}</span>
                {renderTwOrPxField(
                  `${label} ${side.label}`,
                  side.val,
                  side.fb,
                  false,
                  v => patchSides({ [side.key]: v }),
                  testIdPrefix ? `${testIdPrefix}-${side.key}` : undefined,
                )}
              </label>
            ))}
          </div>
        );
      })()}
      {ownDefined.length > 0 && (
        <div className="mt-1.5 flex justify-end">
          <button
            type="button"
            disabled={disabled}
            data-testid={testIdPrefix ? `${testIdPrefix}-clear` : undefined}
            onClick={() => onChange(undefined)}
            className="text-[11px] font-medium text-zinc-500 underline hover:text-zinc-800 disabled:opacity-40"
          >
            {__("Clear")}
          </button>
        </div>
      )}
      </div>
    </div>
  );
}
