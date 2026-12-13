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

export function toShippingZoneDrafts(zones: readonly ShippingZoneInput[]): ShippingZoneDraft[] {
  return zones.map((z) => ({
    id: z.id,
    name: z.name,
    countries: [...z.countries],
    countriesInput: z.countries.join(', '),
    active: z.active,
    rates: z.rates.map((r) => ({ ...r })),
  }));
}

export function toShippingZonePayload(drafts: readonly ShippingZoneDraft[]): ShippingZoneInput[] {
  return drafts.map(({ countriesInput, ...zone }) => ({
    ...zone,
    countries: parseCountryCodes(countriesInput),
    rates: zone.rates.map((r) => ({ ...r })),
  }));
}
