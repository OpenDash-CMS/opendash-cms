import { parseColorHexAlpha } from '../fields/colorFormat.ts';

export function normalizeHexColor(value: string | undefined): string | null {
  if (!value) return null;
  const parsed = parseColorHexAlpha(value.trim());
  return parsed ? parsed.rgbHex.toUpperCase() : null;
}
