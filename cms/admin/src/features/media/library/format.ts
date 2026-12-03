import { formatNumber, formatSiteDateTime } from '../../../i18n/format.ts';

export function formatMediaBytes(value: number): string {
  if (value < 1024) return `${formatNumber(value)} B`;
  if (value < 1024 * 1024) return `${formatNumber(value / 1024, { minimumFractionDigits: 1, maximumFractionDigits: 1 })} KiB`;
  return `${formatNumber(value / (1024 * 1024), { minimumFractionDigits: 2, maximumFractionDigits: 2 })} MiB`;
}

export function formatMediaDate(value: string): string {
  return formatSiteDateTime(value);
}
