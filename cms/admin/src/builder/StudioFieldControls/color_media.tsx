import { usePendingInput } from '../../fields/usePendingInput.ts';
import { metadataLabel } from '../../i18n/metadata.ts';
import { ADMIN_CONTROL_CLASS, AdminButton } from '../../components/AdminPrimitives.tsx';
import {
  FIELD_CONTROL_GRID_CLASS,
  fieldLabelTextClass,
  type FieldSurfaceVariant,
} from '../../fields/fieldControlTheme.ts';
import { StudioThemeColors } from '../../studio/StudioThemeColors.tsx';
import { useI18n } from '../../i18n/index.tsx';
import { useContext, useEffect, useId, useState, type ReactNode } from 'react';
import { mediaThumbnailUrl } from '../../api/media.ts';
import type { MediaFieldKind } from '../../fields/types.ts';
import { RESET_BTN_CLASS } from './shared.tsx';
export function ColorSwatchControl({
  id, label, value, disabled = false, variant = 'studio', testId, footer, allowAlpha = true, onChange,
}: {
  id?: string;
  label: string;
  value: string;
  disabled?: boolean;
  variant?: FieldSurfaceVariant;
  testId?: string;
  footer?: ReactNode;
  allowAlpha?: boolean;
  onChange: (next: string) => void;
}) {
  const { __, _x } = useI18n();
  const themeColors = useContext(StudioThemeColors);
  const HEX_SWATCHES = [
    ...themeColors,
    { value: 'transparent', title: __("Transparent (transparent)") },
    { value: '#0f172a', title: __("Dark gray (#0f172a)") },
    { value: '#ffffff', title: __("White (#ffffff)") },
    { value: '#f8fafc', title: __("Light gray (#f8fafc)") },
    { value: '#0284c7', title: __("Primary blue (#0284c7)") },
    { value: '#e11d48', title: __("Accent red (#e11d48)") },
  ].filter((swatch, index, all) => all.findIndex(item => item.value.toLowerCase() === swatch.value.toLowerCase()) === index);

  const TOKEN_SWATCHES = [
    { value: 'var(--od-token-primary)', label: _x("Primary", "builder.studio_field_controls") },
    { value: 'var(--od-token-accent)', label: __("Accent") },
    { value: 'var(--od-token-surface)', label: __("Surface") },
    { value: 'var(--od-token-surface-alt)', label: __("Surface Alt") },
    { value: 'var(--od-token-text)', label: _x("Text", "builder.studio_field_controls") },
    { value: 'var(--od-token-contrast)', label: _x("Contrast", "builder.studio_field_controls") },
    { value: 'var(--od-token-contrast-text)', label: _x("Contrast Text", "builder.studio_field_controls") },
  ];
  const autoId = useId();
  const inputId = id ?? autoId;
  const [typedColor, setTypedColor] = useState(value);
  const [invalidColor, setInvalidColor] = useState(false);
  const draft = usePendingInput(invalidColor, () => { setTypedColor(value); setInvalidColor(false); });
  useEffect(() => { setTypedColor(value); setInvalidColor(false); }, [value]);
  const alpha = allowAlpha && /^#[0-9a-f]{8}$/i.test(value) ? value.slice(7) : '';
  const hexValue = /^#[0-9a-f]{3}$/i.test(value) ? '#' + [...value.slice(1)].map(c => c+c).join('')
    : /^#[0-9a-f]{6}([0-9a-f]{2})?$/i.test(value) ? value.slice(0,7) : (themeColors.find(color => /^#[0-9a-fA-F]{6}$/.test(color.value))?.value ?? '#000000');
  const [showTokens, setShowTokens] = useState(value.startsWith('var(--od-token-'));
  const isAdmin = variant === 'admin';
  const actionBtnClass = isAdmin
    ? 'rounded px-2 py-1 text-xs font-medium text-zinc-600 hover:bg-zinc-100 hover:text-zinc-900 focus-visible:outline-2 focus-visible:outline-od-accent disabled:opacity-40'
    : RESET_BTN_CLASS;

  return (
    <div className={FIELD_CONTROL_GRID_CLASS} data-testid={testId}>
      <label htmlFor={inputId} className={fieldLabelTextClass(variant)}>{label}</label>
      <div className="flex items-center justify-end gap-1.5">
        <button
          type="button"
          disabled={disabled}
          onClick={() => setShowTokens(v => !v)}
          className={actionBtnClass}
        >
          {showTokens ? __("Hide tokens") : __("Theme tokens")}
        </button>
        {value && (
          <button type="button" disabled={disabled} className={actionBtnClass} onClick={() => onChange('')}>
            {__("Clear")}
          </button>
        )}
      </div>

      <div className="col-span-full space-y-1.5">
        {!value && <p className="text-[11px] text-zinc-500">{__("Inherited from the theme or parent block")}</p>}
        <div className="flex flex-wrap gap-2">
          {HEX_SWATCHES.map(swatch => {
            const isTrans = swatch.value === 'transparent';
            const selected = value.toLowerCase() === swatch.value.toLowerCase();
            return (
              <button
                key={swatch.value}
                type="button"
                disabled={disabled}
                title={metadataLabel(swatch, 'title', swatch.title)}
                aria-label={metadataLabel(swatch, 'title', swatch.title)}
                aria-pressed={selected}
                onClick={() => onChange(/^#[0-9a-f]{6}$/i.test(swatch.value) ? swatch.value + alpha : swatch.value)}
                style={isTrans ? {
                  backgroundImage: 'linear-gradient(135deg, transparent 43%, #ef4444 45%, #ef4444 55%, transparent 57%)',
                } : { backgroundColor: swatch.value }}
                className={'h-8 w-8 shrink-0 rounded-full border transition-transform hover:scale-105 disabled:opacity-45 ' +
                  (selected
                    ? (isAdmin ? 'border-2 border-od-accent ring-2 ring-od-accent/25' : 'border-2 border-sky-600 ring-2 ring-sky-200')
                    : 'border-zinc-300 bg-white')}
              />
            );
          })}

          <label className="relative flex h-8 w-8 shrink-0 cursor-pointer items-center justify-center overflow-hidden rounded-full border border-zinc-300" style={{ backgroundColor: hexValue }} title={__("Choose any color")}>
            <input
              type="color"
              value={hexValue}
              disabled={disabled}
              aria-label={__("Choose color for {{label}}", { label })}
              onChange={e => onChange(e.target.value + alpha)}
              className="absolute inset-0 h-full w-full cursor-pointer border-0 bg-transparent p-0 opacity-0"
            />
          </label>
        </div>

        <input
          id={inputId}
          type="text"
          {...draft}
          value={typedColor}
          disabled={disabled}
          aria-invalid={invalidColor}
          placeholder={__("#hex or var(--od-token-...)")}
          onChange={e => {
            const next = e.target.value; setTypedColor(next);
            const valid = (allowAlpha || !/^#[0-9a-f]{8}$/i.test(next)) && /^(?:|transparent|#[0-9a-f]{3}|#[0-9a-f]{6}|#[0-9a-f]{8}|var\(--od-token-[a-z0-9-]+\))$/i.test(next);
            setInvalidColor(!valid); if (valid) onChange(next);
          }}
          className={
            isAdmin
              ? `${ADMIN_CONTROL_CLASS} font-mono`
              : 'h-8 w-full min-w-0 rounded-md border border-zinc-300 bg-white px-2.5 font-mono text-xs text-zinc-800 focus-visible:outline-2 focus-visible:outline-sky-600'
          }
        />

        {invalidColor && <p role="alert" className="text-xs text-rose-700">{__('Invalid color. Press Escape to revert.')}
          <button type="button" data-revert-field="" onClick={() => { setTypedColor(value); setInvalidColor(false); }} className="underline">{__('Undo')}</button>
        </p>}
        {showTokens && (
          <div className="flex flex-wrap gap-1 pt-0.5">
            {TOKEN_SWATCHES.map(tok => {
              const active = value === tok.value;
              return (
                <button
                  key={tok.value}
                  type="button"
                  disabled={disabled}
                  onClick={() => onChange(tok.value)}
                  className={'rounded border px-2 py-0.5 text-[11px] font-medium ' +
                    (active
                      ? (isAdmin ? 'border-od-accent bg-od-accent-soft text-od-accent' : 'border-sky-500 bg-sky-50 text-sky-800')
                      : 'border-zinc-200 bg-zinc-50 text-zinc-700 hover:bg-zinc-100')}
                >
                  {metadataLabel(tok, 'label', tok.label)}
                </button>
              );
            })}
          </div>
        )}
        {footer}
      </div>
    </div>
  );
}

export function MediaCardControl({
  id, label, value, acceptKind, disabled = false, variant = 'studio', onPick, onClear, testId,
  focalPoint, onFocalPointChange,
}: {
  id?: string;
  label: string;
  value: string;
  acceptKind: MediaFieldKind;
  disabled?: boolean;
  variant?: FieldSurfaceVariant;
  onPick: () => void;
  onClear: () => void;
  testId?: string;
  focalPoint?: { x: number; y: number };
  onFocalPointChange?: (next: { x: number; y: number }) => void;
}) {
  const { __, _x } = useI18n();
  const [imgBroken, setImgBroken] = useState(false);
  useEffect(() => setImgBroken(false), [value]);

  const isAdmin = variant === 'admin';
  const showImageThumb = Boolean(value) && acceptKind !== 'video' && !imgBroken;
  const kindText = acceptKind === 'video' ? __("MP4 video") : __("Image");

  return (
    <div className={FIELD_CONTROL_GRID_CLASS} data-testid={testId}>
      <span className={fieldLabelTextClass(variant)}>{label}</span>
      <div className="col-span-full flex items-center gap-2.5 rounded-lg border border-zinc-200 bg-zinc-50/70 p-2">
        {value ? (
          showImageThumb ? (
            <div
              className={`relative h-11 w-14 shrink-0 overflow-hidden rounded border border-zinc-200 bg-white ${onFocalPointChange ? 'cursor-crosshair' : ''}`}
              onPointerDown={e => {
                if (!onFocalPointChange || disabled) return;
                const rect = e.currentTarget.getBoundingClientRect();
                const update = (clientX: number, clientY: number) => {
                  const x = Math.round(Math.min(100, Math.max(0, ((clientX - rect.left) / rect.width) * 100)));
                  const y = Math.round(Math.min(100, Math.max(0, ((clientY - rect.top) / rect.height) * 100)));
                  onFocalPointChange({ x, y });
                };
                update(e.clientX, e.clientY);
                const onMove = (ev: PointerEvent) => update(ev.clientX, ev.clientY);
                const onUp = () => {
                  window.removeEventListener('pointermove', onMove);
                  window.removeEventListener('pointerup', onUp);
                };
                window.addEventListener('pointermove', onMove);
                window.addEventListener('pointerup', onUp);
              }}
            >
              <img
                src={mediaThumbnailUrl(value)}
                alt=""
                onError={() => setImgBroken(true)}
                style={focalPoint ? { objectPosition: `${focalPoint.x}% ${focalPoint.y}%` } : undefined}
                className="h-full w-full object-cover"
              />
              {focalPoint && (
                <span
                  aria-hidden="true"
                  style={{ left: `${focalPoint.x}%`, top: `${focalPoint.y}%` }}
                  className={`pointer-events-none absolute h-2.5 w-2.5 -translate-x-1/2 -translate-y-1/2 rounded-full border border-white shadow ${isAdmin ? 'bg-od-accent' : 'bg-sky-600'}`}
                />
              )}
            </div>
          ) : (
            <div className="flex h-11 w-14 shrink-0 items-center justify-center rounded border border-zinc-200 bg-zinc-200/80 text-[10px] font-semibold uppercase text-zinc-700">
              {acceptKind === 'video' ? 'MP4' : _x("Media", "builder.studio_field_controls")}
            </div>
          )
        ) : (
          <div className="flex h-11 w-14 shrink-0 items-center justify-center rounded border border-dashed border-zinc-300 bg-white text-[10px] text-zinc-400">
            {__("Empty")}
          </div>
        )}
        <div className="min-w-0 flex-1">
          <p className="truncate text-xs font-medium text-zinc-800" title={value && !/^[0-9a-f]{64}$/i.test(value) ? value : undefined}>
            {value ? __("{{kind}} selected", { kind: kindText }) : __("No {{kind}} selected", { kind: kindText.toLowerCase() })}
          </p>
          <div className="mt-1 flex flex-wrap gap-1.5">
            {isAdmin ? (
              <>
                <AdminButton id={id} size="sm" variant="secondary" disabled={disabled} onClick={onPick}>
                  {value ? __("Change") : __("Choose {{kind}}", { kind: kindText.toLowerCase() })}
                </AdminButton>
                {value && (
                  <AdminButton size="sm" variant="danger" disabled={disabled} onClick={onClear}>
                    {__("Clear")}
                  </AdminButton>
                )}
              </>
            ) : (
              <>
                <button
                  id={id}
                  type="button"
                  disabled={disabled}
                  onClick={onPick}
                  className="rounded border border-zinc-300 bg-white px-2 py-0.5 text-[11px] font-medium text-zinc-700 hover:bg-zinc-100 disabled:opacity-45"
                >
                  {value ? __("Change") : __("Choose {{kind}}", { kind: kindText.toLowerCase() })}
                </button>
                {value && (
                  <button
                    type="button"
                    disabled={disabled}
                    onClick={onClear}
                    className="rounded border border-zinc-200 bg-white px-2 py-0.5 text-[11px] text-rose-700 hover:bg-rose-50 disabled:opacity-45"
                  >
                    {__("Clear")}
                  </button>
                )}
              </>
            )}
          </div>
        </div>
      </div>
    </div>
  );
}

