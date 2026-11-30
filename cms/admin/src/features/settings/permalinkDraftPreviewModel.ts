/** Provider defaults stay separate from sparse, explicit site choices. */
export function previewContentTypeBase(
  key: string,
  ownerKind: string,
  bases: Record<string, string | null | undefined>,
  providerBase?: string | null,
): string | null {
  if (Object.prototype.hasOwnProperty.call(bases, key)) return bases[key] ?? key;
  if (providerBase !== undefined) return providerBase ?? key;
  // Older DTOs cannot distinguish a missing default from an unknown one.
  return ownerKind === 'user' || ownerKind === 'core' ? key : null;
}
