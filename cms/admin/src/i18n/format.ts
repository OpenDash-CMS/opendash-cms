import { getEffectiveBcp47 } from './index.tsx';

export function formatDateTime(
  value: Date | string | number,
  options?: Intl.DateTimeFormatOptions,
): string {
  return new Intl.DateTimeFormat(getEffectiveBcp47(), options).format(
    value instanceof Date ? value : new Date(value),
  );
}

export function formatSiteDateTime(
  value: Date | string | number,
  timeZone?: string | null,
  options?: Intl.DateTimeFormatOptions,
): string {
  const date = value instanceof Date ? value : new Date(value);
  if (Number.isNaN(date.getTime())) return String(value);
  const fmtOptions: Intl.DateTimeFormatOptions = {
    dateStyle: 'medium',
    timeStyle: 'short',
    ...(timeZone ? { timeZone } : {}),
    ...options,
  };
  try {
    return new Intl.DateTimeFormat(getEffectiveBcp47(), fmtOptions).format(date);
  } catch {
    return formatDateTime(date, { dateStyle: 'medium', timeStyle: 'short' });
  }
}

export function formatNumber(value: number, options?: Intl.NumberFormatOptions): string {
  return new Intl.NumberFormat(getEffectiveBcp47(), options).format(value);
}
