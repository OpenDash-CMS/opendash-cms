import { useMemo } from 'react';
import { __ } from '../i18n/index.tsx';
import type { DesignTokenGroup, ThemeDesignTokens } from '../api/designTokens.ts';
import { ADMIN_CONTROL_CLASS, AdminButton } from '../components/AdminPrimitives.tsx';

export interface ColorPalettePreset {
  id: string;
  caption: string;
  colors: Record<string, string>;
}

export function getColorPalettePresets(): readonly ColorPalettePreset[] {
  return [
    {
      id: 'modern-slate',
      caption: __('Modern Slate'),
      colors: {
        primary: '#0F172A',
        'primary-text': '#FFFFFF',
        accent: '#2563EB',
        surface: '#FFFFFF',
        surface_alt: '#F8FAFC',
        text: '#0F172A',
        ink: '#0F172A',
        muted: '#475569',
        border: '#E2E8F0',
      },
    },
    {
      id: 'editorial-warm',
      caption: __('Editorial Warm'),
      colors: {
        primary: '#1C1917',
        'primary-text': '#FAFAF9',
        accent: '#B45309',
        surface: '#FFFBF7',
        surface_alt: '#F5EFE6',
        text: '#1C1917',
        ink: '#1C1917',
        muted: '#57534E',
        border: '#E7E5E4',
      },
    },
    {
      id: 'forest-craft',
      caption: __('Forest Craft'),
      colors: {
        primary: '#064E3B',
        'primary-text': '#FFFFFF',
        accent: '#0D9488',
        surface: '#FFFFFF',
        surface_alt: '#F0FDF4',
        text: '#0F172A',
        ink: '#0F172A',
        muted: '#475569',
        border: '#DCFCE7',
      },
    },
    {
      id: 'nordic-minimal',
      caption: __('Nordic Minimal'),
      colors: {
        primary: '#18181B',
        'primary-text': '#FFFFFF',
        accent: '#0284C7',
        surface: '#FAFAFA',
        surface_alt: '#F4F4F5',
        text: '#18181B',
        ink: '#18181B',
        muted: '#52525B',
        border: '#E4E4E7',
      },
    },
  ];
}

export const FONT_PRESETS: ReadonlyArray<{ id: string; fontName: string; value: string }> = [
  {
    id: 'system',
    fontName: 'System UI',
    value: 'system-ui, -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif',
  },
  {
    id: 'inter',
    fontName: 'Inter',
    value: '"Inter", system-ui, -apple-system, sans-serif',
  },
  {
    id: 'be-vietnam-pro',
    fontName: 'Be Vietnam Pro',
    value: '"Be Vietnam Pro", system-ui, -apple-system, sans-serif',
  },
  {
    id: 'plus-jakarta',
    fontName: 'Plus Jakarta Sans',
    value: '"Plus Jakarta Sans", system-ui, -apple-system, sans-serif',
  },
  {
    id: 'merriweather',
    fontName: 'Merriweather',
    value: '"Merriweather", Georgia, Cambria, serif',
  },
  {
    id: 'jetbrains-mono',
    fontName: 'JetBrains Mono',
    value: '"JetBrains Mono", ui-monospace, SFMono-Regular, monospace',
  },
];

export function getRadiusPresets(): ReadonlyArray<{
  id: string;
  caption: string;
  values: Record<string, string>;
}> {
  return [
    { id: 'sharp', caption: __('Sharp'), values: { sm: '0px', md: '0px', lg: '0px', button: '0px', card: '0px' } },
    { id: 'subtle', caption: __('Subtle'), values: { sm: '4px', md: '6px', lg: '8px', button: '4px', card: '8px' } },
    { id: 'rounded', caption: __('Rounded'), values: { sm: '6px', md: '8px', lg: '12px', button: '8px', card: '12px' } },
    { id: 'soft', caption: __('Soft'), values: { sm: '8px', md: '12px', lg: '16px', button: '12px', card: '16px' } },
    { id: 'pill', caption: __('Pill'), values: { sm: '999px', md: '999px', lg: '20px', button: '999px', card: '16px' } },
  ];
}

export function humanizeTokenKey(key: string): string {
  const labels: Record<string, string> = {
    primary: __('Primary color'),
    'primary-text': __('Button text'),
    primary_text: __('Button text'),
    accent: __('Accent color'),
    surface: __('Surface / background'),
    surface_alt: __('Secondary surface'),
    background: __('Page background'),
    text: __('Body text'),
    ink: __('Body text'),
    muted: __('Muted text'),
    border: __('Border color'),
    danger: __('Alert / sale color'),
    sans: __('Body font'),
    body: __('Body font'),
    display: __('Display font'),
    heading: __('Heading font'),
    mono: __('Monospace font'),
    sm: __('Small radius'),
    md: __('Medium radius'),
    lg: __('Large radius'),
    button: __('Button radius'),
    card: __('Card radius'),
    container_boxed: __('Container max width'),
    'container-boxed': __('Container max width'),
    container_gutter: __('Horizontal gutter'),
    'container-gutter': __('Horizontal gutter'),
    section_y: __('Section vertical spacing'),
    'card-gap': __('Product grid gap'),
  };
  return labels[key] ?? key.replace(/[-_]+/g, ' ').replace(/\b\w/g, ch => ch.toUpperCase());
}

export function normalizeHexColor(value: string | undefined): string | null {
  if (!value) return null;
  const trimmed = value.trim();
  if (/^#[0-9a-f]{6}$/i.test(trimmed)) return trimmed.toUpperCase();
  if (/^#[0-9a-f]{3}$/i.test(trimmed)) {
    const [r, g, b] = trimmed.slice(1).split('');
    return `#${r}${r}${g}${g}${b}${b}`.toUpperCase();
  }
  return null;
}

export function TokenColorField({
  tokenKey,
  label,
  value,
  baseValue,
  isOverridden,
  onChange,
}: {
  tokenKey: string;
  label?: string;
  value: string;
  baseValue?: string;
  isOverridden: boolean;
  onChange: (nextValue: string | null) => void;
}) {
  const swatchHex = normalizeHexColor(value) ?? normalizeHexColor(baseValue) ?? '#0F172A';
  const testId = `design-token-color-${tokenKey}`;
  return (
    <div className="space-y-1.5 border-b border-zinc-100 py-3 last:border-b-0">
      <div className="flex items-center justify-between gap-2">
        <label htmlFor={testId} className="text-xs font-medium text-zinc-800">
          {label ?? humanizeTokenKey(tokenKey)}
        </label>
        {isOverridden ? (
          <AdminButton
            size="sm"
            variant="ghost"
            onClick={() => onChange(null)}
            data-testid={`design-token-reset-colors-${tokenKey}`}
          >
            {__('Reset')}
          </AdminButton>
        ) : baseValue ? (
          <span className="text-[11px] text-zinc-400">{__('Theme default')}</span>
        ) : null}
      </div>
      <div className="flex items-center gap-2">
        <input
          type="color"
          aria-label={__('Choose color') + ' · ' + (label ?? humanizeTokenKey(tokenKey))}
          value={swatchHex}
          onChange={e => onChange(e.target.value.toUpperCase())}
          className="h-9 w-10 shrink-0 cursor-pointer rounded border border-zinc-300 bg-white p-0.5"
        />
        <input
          id={testId}
          data-testid={testId}
          type="text"
          value={value}
          placeholder={baseValue ?? '#0F172A'}
          onChange={e => onChange(e.target.value)}
          className={`${ADMIN_CONTROL_CLASS} min-w-0 flex-1 font-mono text-xs`}
        />
      </div>
    </div>
  );
}

export function TokenFontField({
  tokenKey,
  value,
  baseValue,
  isOverridden,
  onChange,
}: {
  tokenKey: string;
  value: string;
  baseValue?: string;
  isOverridden: boolean;
  onChange: (nextValue: string | null) => void;
}) {
  const matchedPreset = useMemo(
    () => FONT_PRESETS.find(preset => preset.value.toLowerCase() === value.trim().toLowerCase())?.id ?? 'custom',
    [value],
  );
  const inputId = `design-token-font-${tokenKey}`;
  return (
    <div className="space-y-2 border-b border-zinc-100 py-3 last:border-b-0">
      <div className="flex items-center justify-between gap-2">
        <label htmlFor={`${inputId}-preset`} className="text-xs font-medium text-zinc-800">
          {humanizeTokenKey(tokenKey)}
        </label>
        {isOverridden ? (
          <AdminButton size="sm" variant="ghost" onClick={() => onChange(null)}>
            {__('Reset')}
          </AdminButton>
        ) : null}
      </div>
      <select
        id={`${inputId}-preset`}
        className={ADMIN_CONTROL_CLASS}
        value={matchedPreset}
        onChange={e => {
          const picked = FONT_PRESETS.find(p => p.id === e.target.value);
          if (picked) onChange(picked.value);
        }}
      >
        {FONT_PRESETS.map(preset => (
          <option key={preset.id} value={preset.id}>{preset.fontName}</option>
        ))}
        <option value="custom">{__('Custom font stack')}</option>
      </select>
      <input
        id={inputId}
        data-testid={inputId}
        type="text"
        value={value}
        placeholder={baseValue ?? 'system-ui, sans-serif'}
        onChange={e => onChange(e.target.value)}
        className={`${ADMIN_CONTROL_CLASS} font-mono text-xs`}
      />
    </div>
  );
}

export function TokenDimensionField({
  group,
  tokenKey,
  value,
  baseValue,
  isOverridden,
  hintValue,
  onChange,
}: {
  group: Extract<DesignTokenGroup, 'radii' | 'spacing'>;
  tokenKey: string;
  value: string;
  baseValue?: string;
  isOverridden: boolean;
  hintValue?: string;
  onChange: (nextValue: string | null) => void;
}) {
  const inputId = `design-token-${group}-${tokenKey}`;
  return (
    <div className="space-y-1.5 border-b border-zinc-100 py-3 last:border-b-0">
      <div className="flex items-center justify-between gap-2">
        <label htmlFor={inputId} className="text-xs font-medium text-zinc-800">
          {humanizeTokenKey(tokenKey)}
        </label>
        {isOverridden ? (
          <AdminButton size="sm" variant="ghost" onClick={() => onChange(null)}>
            {__('Reset')}
          </AdminButton>
        ) : baseValue ? (
          <span className="text-[11px] text-zinc-400">{baseValue}</span>
        ) : null}
      </div>
      <input
        id={inputId}
        data-testid={inputId}
        type="text"
        value={value}
        placeholder={hintValue ?? baseValue ?? ''}
        onChange={e => onChange(e.target.value)}
        className={`${ADMIN_CONTROL_CLASS} font-mono text-xs`}
      />
    </div>
  );
}

export function buildPalettePatchForKeys(
  targetKeys: string[],
  presetColors: Record<string, string>,
): ThemeDesignTokens {
  const colors: Record<string, string> = {};
  for (const key of targetKeys) {
    if (presetColors[key]) {
      colors[key] = presetColors[key];
    }
  }
  return Object.keys(colors).length > 0 ? { colors } : {};
}

export function lowContrast(a: string, b: string): boolean {
  const luminance = (hex: string) => {
    const [r, g, bCh] = [1, 3, 5].map(i => {
      const c = parseInt(hex.slice(i, i + 2), 16) / 255;
      return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
    });
    return 0.2126 * r + 0.7152 * g + 0.0722 * bCh;
  };
  const x = luminance(a);
  const y = luminance(b);
  return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05) < 4.5;
}
