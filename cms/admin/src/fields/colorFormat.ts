export const ALLOWED_COLOR_TOKENS = [
  'var(--od-token-primary)',
  'var(--od-token-accent)',
  'var(--od-token-surface)',
  'var(--od-token-surface-alt)',
  'var(--od-token-muted)',
  'var(--od-token-text)',
  'var(--od-token-border)',
  'var(--od-token-contrast)',
  'var(--od-token-contrast-text)',
] as const;

const MAX_COLOR_CHARS = 48;

interface ParsedRgbChannels {
  r: number;
  g: number;
  b: number;
  alpha: number;
  hasAlphaFn: boolean;
}

function parseRgbChannels(raw: string): ParsedRgbChannels | null {
  if (raw.length > MAX_COLOR_CHARS || !raw.endsWith(')')) {
    return null;
  }
  const lowerPrefix = raw.slice(0, 5).toLowerCase();
  let hasAlphaFn = false;
  let body = '';
  if (lowerPrefix.startsWith('rgb(')) {
    body = raw.slice(4, -1);
  } else if (lowerPrefix === 'rgba(') {
    hasAlphaFn = true;
    body = raw.slice(5, -1);
  } else {
    return null;
  }

  const parts = body.split(',');
  if (parts.length !== (hasAlphaFn ? 4 : 3)) {
    return null;
  }

  const channels: number[] = [];
  for (let i = 0; i < 3; i++) {
    const trimmed = parts[i].replace(/^ +| +$/g, '');
    if (!/^\d{1,3}$/.test(trimmed)) {
      return null;
    }
    const n = Number(trimmed);
    if (n > 255) {
      return null;
    }
    channels.push(n);
  }

  let alpha = 255;
  if (hasAlphaFn) {
    const alphaRaw = parts[3].replace(/^ +| +$/g, '');
    if (!/^(?:0|1|0\.\d{1,4}|1\.0{1,4}|\.\d{1,4})$/.test(alphaRaw)) {
      return null;
    }
    alpha = Math.min(255, Math.max(0, Math.round(Number(alphaRaw) * 255)));
  }

  return { r: channels[0], g: channels[1], b: channels[2], alpha, hasAlphaFn };
}

function toHexByte(n: number): string {
  return n.toString(16).padStart(2, '0');
}

export function parseColorHexAlpha(raw: string): { rgbHex: string; alpha: number } | null {
  if (/^#[0-9a-fA-F]{6}$/.test(raw)) {
    return { rgbHex: raw.toLowerCase(), alpha: 255 };
  }
  if (/^#[0-9a-fA-F]{8}$/.test(raw)) {
    return {
      rgbHex: raw.slice(0, 7).toLowerCase(),
      alpha: Number.parseInt(raw.slice(7, 9), 16),
    };
  }
  if (/^#[0-9a-fA-F]{3}$/.test(raw)) {
    const r = raw[1];
    const g = raw[2];
    const b = raw[3];
    return { rgbHex: `#${r}${r}${g}${g}${b}${b}`.toLowerCase(), alpha: 255 };
  }
  const rgb = parseRgbChannels(raw);
  if (!rgb) {
    return null;
  }
  return {
    rgbHex: `#${toHexByte(rgb.r)}${toHexByte(rgb.g)}${toHexByte(rgb.b)}`,
    alpha: rgb.alpha,
  };
}

export function isValidColorInput(raw: string, allowAlpha: boolean): boolean {
  if (raw === '' || raw === 'transparent' || raw === 'currentColor') {
    return true;
  }
  if ((ALLOWED_COLOR_TOKENS as readonly string[]).includes(raw)) {
    return true;
  }
  if (/^#(?:[0-9a-f]{3}|[0-9a-f]{6})$/i.test(raw)) {
    return true;
  }
  if (/^#[0-9a-f]{8}$/i.test(raw)) {
    return allowAlpha;
  }
  const rgb = parseRgbChannels(raw);
  if (!rgb) {
    return false;
  }
  return rgb.hasAlphaFn ? allowAlpha : true;
}
