import { useMemo } from 'react';
import { __ } from '../i18n/index.tsx';
import type { AdminDesignTokensSnapshot, DesignTokenGroup, ThemeDesignTokens } from '../api/designTokens.ts';
import type { StudioStylesSection } from '../shell/studioRouter.ts';
import { AdminAlert, AdminButton } from '../components/AdminPrimitives.tsx';
import { lowContrast } from './commerceStyleTokens.ts';
import { StudioFlatMenuRow, StudioGroupSection } from './StudioFlatMenuList.tsx';
import {
  buildPalettePatchForKeys,
  getColorPalettePresets,
  getRadiusPresets,
  normalizeHexColor,
  TokenColorField,
  TokenDimensionField,
  TokenFontField,
} from './studioDesignTokenControls.tsx';

const COLOR_KEY_ORDER = [
  'primary',
  'accent',
  'primary-text',
  'surface',
  'surface_alt',
  'background',
  'text',
  'ink',
  'muted',
  'border',
  'danger',
];

function orderedKeys(
  baseMap: Record<string, string> | undefined,
  overrideMap: Record<string, string> | undefined,
  preferredOrder: readonly string[],
  fallbackKeys: readonly string[],
): string[] {
  const keys = new Set<string>([
    ...Object.keys(baseMap ?? {}),
    ...Object.keys(overrideMap ?? {}),
  ]);
  if (keys.size === 0) {
    for (const k of fallbackKeys) keys.add(k);
  }
  return Array.from(keys).sort((a, b) => {
    const ai = preferredOrder.indexOf(a);
    const bi = preferredOrder.indexOf(b);
    if (ai !== -1 && bi !== -1) return ai - bi;
    if (ai !== -1) return -1;
    if (bi !== -1) return 1;
    return a.localeCompare(b);
  });
}

export function StudioDesignTokensPanel({
  mode,
  section,
  saved,
  overrideDraft,
  effectiveDraft,
  loading,
  error,
  onSetToken,
  onPatchTokens,
  onNavigateHash,
}: {
  mode: 'global' | 'commerce';
  section?: StudioStylesSection;
  saved: AdminDesignTokensSnapshot | null;
  overrideDraft: ThemeDesignTokens;
  effectiveDraft: ThemeDesignTokens;
  loading: boolean;
  error: string | null;
  onSetToken: (group: DesignTokenGroup, key: string, value: string | null) => void;
  onPatchTokens: (patch: ThemeDesignTokens) => void;
  onNavigateHash: (hash: string) => void;
}) {
  const base = saved?.base_tokens ?? {};

  const colorKeys = useMemo(
    () => orderedKeys(base.colors, overrideDraft.colors, COLOR_KEY_ORDER, ['primary', 'accent', 'surface', 'text', 'muted']),
    [base.colors, overrideDraft.colors],
  );
  const fontKeys = useMemo(
    () => orderedKeys(base.fonts, overrideDraft.fonts, ['sans', 'body', 'display', 'heading', 'mono'], ['sans', 'display']),
    [base.fonts, overrideDraft.fonts],
  );
  const radiiKeys = useMemo(
    () => orderedKeys(base.radii, overrideDraft.radii, ['sm', 'md', 'lg', 'button', 'card'], ['sm', 'md', 'lg']),
    [base.radii, overrideDraft.radii],
  );
  const spacingKeys = useMemo(
    () => orderedKeys(base.spacing, overrideDraft.spacing, ['container_boxed', 'container_gutter', 'section_y', 'card-gap'], ['container_boxed', 'section_y']),
    [base.spacing, overrideDraft.spacing],
  );

  const primaryHex = normalizeHexColor(effectiveDraft.colors?.primary);
  const buttonTextHex = normalizeHexColor(
    effectiveDraft.colors?.['primary-text'] ?? effectiveDraft.colors?.primary_text ?? '#FFFFFF',
  );
  const surfaceHex = normalizeHexColor(effectiveDraft.colors?.surface ?? effectiveDraft.colors?.background);
  const textHex = normalizeHexColor(effectiveDraft.colors?.text ?? effectiveDraft.colors?.ink);

  const hasContrastWarning = Boolean(
    (primaryHex && buttonTextHex && lowContrast(primaryHex, buttonTextHex))
    || (surfaceHex && textHex && lowContrast(surfaceHex, textHex)),
  );

  if (loading && !saved) {
    return <p className="p-4 text-sm text-zinc-500">{__('Loading theme styles...')}</p>;
  }
  if (error && !saved) {
    return (
      <div className="p-4">
        <AdminAlert tone="error">{error}</AdminAlert>
      </div>
    );
  }

  if (mode === 'commerce') {
    const storeColorFields: Array<{ key: string; caption: string; fallback: string }> = [
      { key: 'primary', caption: __('Button background'), fallback: '#0F172A' },
      { key: 'primary-text', caption: __('Button text'), fallback: '#FFFFFF' },
      { key: 'surface', caption: __('Card background'), fallback: '#FFFFFF' },
      { key: 'text', caption: __('Card text'), fallback: '#0F172A' },
    ];
    const storeRadiiFields: Array<{ key: string; hint: string }> = [
      { key: 'button', hint: '8px' },
      { key: 'card', hint: '12px' },
    ];

    return (
      <div className="space-y-4 p-4" data-testid="studio-panel-commerce-styles">
        <p className="text-xs leading-relaxed text-zinc-500">
          {__('Changes preview live in your store and save for the active theme. Theme file remains untouched unless you apply overrides via the menu.')}
        </p>

        {hasContrastWarning ? (
          <AdminAlert tone="warning">
            {__('Contrast between button/text and background is below 4.5:1. Consider choosing higher-contrast colors.')}
          </AdminAlert>
        ) : null}

        <div className="divide-y divide-zinc-100 bg-white">
          {storeColorFields.map(item => {
            const baseVal = base.colors?.[item.key]
              ?? (item.key === 'text' ? base.colors?.ink : undefined)
              ?? (item.key === 'primary-text' ? base.colors?.primary_text : undefined)
              ?? item.fallback;
            const currentVal = effectiveDraft.colors?.[item.key] ?? baseVal;
            const isOverridden = Boolean(overrideDraft.colors && Object.prototype.hasOwnProperty.call(overrideDraft.colors, item.key));
            return (
              <TokenColorField
                key={item.key}
                tokenKey={item.key}
                label={item.caption}
                value={currentVal}
                baseValue={baseVal}
                isOverridden={isOverridden}
                onChange={next => onSetToken('colors', item.key, next)}
              />
            );
          })}
          {storeRadiiFields.map(item => {
            const baseVal = base.radii?.[item.key]
              ?? (item.key === 'button' ? base.radii?.md : base.radii?.lg)
              ?? item.hint;
            const currentVal = effectiveDraft.radii?.[item.key] ?? baseVal;
            const isOverridden = Boolean(overrideDraft.radii && Object.prototype.hasOwnProperty.call(overrideDraft.radii, item.key));
            return (
              <TokenDimensionField
                key={item.key}
                group="radii"
                tokenKey={item.key}
                value={currentVal}
                baseValue={baseVal}
                hintValue={item.hint}
                isOverridden={isOverridden}
                onChange={next => onSetToken('radii', item.key, next)}
              />
            );
          })}
        </div>
      </div>
    );
  }

  const palettePresets = getColorPalettePresets();
  const radiusPresets = getRadiusPresets();

  if (!section) {
    const swatches = ['primary', 'accent', 'surface', 'text', 'ink']
      .map(key => normalizeHexColor(effectiveDraft.colors?.[key]))
      .filter((hex): hex is string => Boolean(hex))
      .filter((hex, idx, arr) => arr.indexOf(hex) === idx)
      .slice(0, 4);

    return (
      <div className="pb-6" data-testid="studio-panel-styles-index">
        <StudioGroupSection>
          <StudioFlatMenuRow
            title={__('Colors')}
            swatches={swatches}
            dirty={Boolean(overrideDraft.colors && Object.keys(overrideDraft.colors).length > 0)}
            testId="studio-styles-nav-colors"
            onClick={() => onNavigateHash('#/studio/styles/colors')}
          />
          <StudioFlatMenuRow
            title={__('Typography')}
            dirty={Boolean(overrideDraft.fonts && Object.keys(overrideDraft.fonts).length > 0)}
            testId="studio-styles-nav-typography"
            onClick={() => onNavigateHash('#/studio/styles/typography')}
          />
          <StudioFlatMenuRow
            title={__('Corners & layout')}
            dirty={Boolean(
              (overrideDraft.radii && Object.keys(overrideDraft.radii).length > 0)
              || (overrideDraft.spacing && Object.keys(overrideDraft.spacing).length > 0),
            )}
            testId="studio-styles-nav-layout"
            onClick={() => onNavigateHash('#/studio/styles/layout')}
          />
        </StudioGroupSection>

        <div className="mt-5 px-4">
          <div className="mb-2 text-[11px] font-semibold uppercase tracking-wider text-zinc-500">
            {__('Quick color palettes')}
          </div>
          <div className="grid grid-cols-2 gap-2">
            {palettePresets.map(preset => (
              <button
                key={preset.id}
                type="button"
                data-testid={`design-palette-preset-${preset.id}`}
                onClick={() => onPatchTokens(buildPalettePatchForKeys(colorKeys, preset.colors))}
                className="flex flex-col gap-1.5 rounded border border-zinc-200 bg-white px-3 py-2 text-left transition-colors hover:border-od-accent hover:bg-zinc-50"
              >
                <span className="flex items-center gap-1">
                  {[preset.colors.primary, preset.colors.accent, preset.colors.surface, preset.colors.text].map((hex, i) => (
                    <span
                      key={`${preset.id}-${i}`}
                      className="h-3.5 w-3.5 rounded-full border border-zinc-300"
                      style={{ backgroundColor: hex }}
                    />
                  ))}
                </span>
                <span className="text-xs font-medium text-zinc-800">{preset.caption}</span>
              </button>
            ))}
          </div>
        </div>
      </div>
    );
  }

  if (section === 'colors') {
    return (
      <div className="space-y-3 p-4" data-testid="studio-panel-styles-colors">
        {hasContrastWarning ? (
          <AdminAlert tone="warning">
            {__('Contrast between foreground and background colors is below 4.5:1.')}
          </AdminAlert>
        ) : null}
        <div className="flex flex-wrap gap-1.5 pb-1">
          {palettePresets.map(preset => (
            <AdminButton
              key={preset.id}
              size="sm"
              onClick={() => onPatchTokens(buildPalettePatchForKeys(colorKeys, preset.colors))}
            >
              {preset.caption}
            </AdminButton>
          ))}
        </div>
        <div className="divide-y divide-zinc-100">
          {colorKeys.map(key => {
            const baseVal = base.colors?.[key];
            const currentVal = effectiveDraft.colors?.[key] ?? '';
            const isOverridden = Boolean(overrideDraft.colors && Object.prototype.hasOwnProperty.call(overrideDraft.colors, key));
            return (
              <TokenColorField
                key={key}
                tokenKey={key}
                value={currentVal}
                baseValue={baseVal}
                isOverridden={isOverridden}
                onChange={next => onSetToken('colors', key, next)}
              />
            );
          })}
        </div>
      </div>
    );
  }

  if (section === 'typography') {
    return (
      <div className="p-4" data-testid="studio-panel-styles-typography">
        <div className="divide-y divide-zinc-100">
          {fontKeys.map(key => {
            const baseVal = base.fonts?.[key];
            const currentVal = effectiveDraft.fonts?.[key] ?? '';
            const isOverridden = Boolean(overrideDraft.fonts && Object.prototype.hasOwnProperty.call(overrideDraft.fonts, key));
            return (
              <TokenFontField
                key={key}
                tokenKey={key}
                value={currentVal}
                baseValue={baseVal}
                isOverridden={isOverridden}
                onChange={next => onSetToken('fonts', key, next)}
              />
            );
          })}
        </div>
      </div>
    );
  }

  return (
    <div className="space-y-4 p-4" data-testid="studio-panel-styles-layout">
      <div>
        <div className="mb-2 text-[11px] font-semibold uppercase tracking-wider text-zinc-500">
          {__('Corner radius presets')}
        </div>
        <div className="flex flex-wrap gap-1.5">
          {radiusPresets.map(preset => (
            <AdminButton
              key={preset.id}
              size="sm"
              onClick={() => {
                const patchRadii: Record<string, string> = {};
                for (const k of radiiKeys) {
                  if (preset.values[k]) patchRadii[k] = preset.values[k];
                }
                if (Object.keys(patchRadii).length > 0) {
                  onPatchTokens({ radii: patchRadii });
                }
              }}
            >
              {preset.caption}
            </AdminButton>
          ))}
        </div>
      </div>

      <div>
        <div className="mb-1 text-[11px] font-semibold uppercase tracking-wider text-zinc-500">
          {__('Corner radii')}
        </div>
        <div className="divide-y divide-zinc-100">
          {radiiKeys.map(key => {
            const baseVal = base.radii?.[key];
            const currentVal = effectiveDraft.radii?.[key] ?? '';
            const isOverridden = Boolean(overrideDraft.radii && Object.prototype.hasOwnProperty.call(overrideDraft.radii, key));
            return (
              <TokenDimensionField
                key={key}
                group="radii"
                tokenKey={key}
                value={currentVal}
                baseValue={baseVal}
                isOverridden={isOverridden}
                onChange={next => onSetToken('radii', key, next)}
              />
            );
          })}
        </div>
      </div>

      <div>
        <div className="mb-1 text-[11px] font-semibold uppercase tracking-wider text-zinc-500">
          {__('Container & spacing')}
        </div>
        <div className="divide-y divide-zinc-100">
          {spacingKeys.map(key => {
            const baseVal = base.spacing?.[key];
            const currentVal = effectiveDraft.spacing?.[key] ?? '';
            const isOverridden = Boolean(overrideDraft.spacing && Object.prototype.hasOwnProperty.call(overrideDraft.spacing, key));
            return (
              <TokenDimensionField
                key={key}
                group="spacing"
                tokenKey={key}
                value={currentVal}
                baseValue={baseVal}
                isOverridden={isOverridden}
                onChange={next => onSetToken('spacing', key, next)}
              />
            );
          })}
        </div>
      </div>
    </div>
  );
}
