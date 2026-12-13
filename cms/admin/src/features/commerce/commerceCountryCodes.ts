import type { ShippingZoneInput } from '../../api/commerce.ts';

export type ShippingZoneDraft = ShippingZoneInput & {
  countriesInput: string;
};

export function parseCountryCodes(raw: string): string[] {
  const seen = new Set<string>();
  const codes: string[] = [];
  for (const part of raw.split(',')) {
    const code = part.trim().toUpperCase();
    if (!code || seen.has(code)) continue;
    seen.add(code);
    codes.push(code);
  }
  return codes.length > 0 ? codes : ['*'];
}

export function formatCountryCodes(codes: readonly string[]): string {
  const normalized = codes.map((c) => c.trim().toUpperCase()).filter(Boolean);
  return normalized.length > 0 ? normalized.join(', ') : '*';
}

const SHIPPING_RATE_INPUT_KEYS = [
  'id',
  'label',
  'kind',
  'amount_minor',
  'min_subtotal_minor',
  'min_weight_grams',
  'max_weight_grams',
  'active',
] as const;

function toShippingRateInput(
  rate: ShippingZoneInput['rates'][number],
): ShippingZoneInput['rates'][number] {
  const out: Record<string, unknown> = {};
  const src = rate as unknown as Record<string, unknown>;
  for (const key of SHIPPING_RATE_INPUT_KEYS) {
    if (src[key] !== undefined) out[key] = src[key];
  }
  return out as unknown as ShippingZoneInput['rates'][number];
}

export function toShippingZoneDrafts(zones: readonly ShippingZoneInput[]): ShippingZoneDraft[] {
  return zones.map((z) => ({
    id: z.id,
    name: z.name,
    countries: [...z.countries],
    countriesInput: z.countries.join(', '),
    active: z.active,
    rates: z.rates.map(toShippingRateInput),
  }));
}

export function toShippingZonePayload(drafts: readonly ShippingZoneDraft[]): ShippingZoneInput[] {
  return drafts.map(({ countriesInput, ...zone }) => ({
    id: zone.id,
    name: zone.name,
    countries: parseCountryCodes(countriesInput),
    active: zone.active,
    rates: zone.rates.map(toShippingRateInput),
  }));
}
