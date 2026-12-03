import {
  getEffectiveBcp47,
  getSiteDateFormat,
  getSiteTimeFormat,
  getSiteTimezone,
  getUiLocale,
} from './index.tsx';

export interface SiteDateTimeOverrides {
  timeZone?: string | null;
  dateFormat?: string | null;
  timeFormat?: string | null;
  locale?: string | null;
}

function formatMonthName(month: number, locale: string, style: 'long' | 'short'): string {
  const bcp47 = isViLocale(locale) ? 'vi-VN' : 'en-US';
  return new Intl.DateTimeFormat(bcp47, { month: style, timeZone: 'UTC' }).format(
    new Date(Date.UTC(2026, month - 1, 15)),
  );
}

export function parseSiteTimestamp(value: Date | string | number): Date | null {
  if (value instanceof Date) {
    return Number.isNaN(value.getTime()) ? null : value;
  }
  if (typeof value === 'number') {
    const parsed = new Date(value);
    return Number.isNaN(parsed.getTime()) ? null : parsed;
  }
  const trimmed = value.trim();
  if (!trimmed) return null;
  // SQLite CURRENT_TIMESTAMP uses UTC with a space rather than an ISO T/Z.
  const normalized = /^\d{4}-\d{2}-\d{2} \d{2}:\d{2}:\d{2}(\.\d+)?$/.test(trimmed)
    ? `${trimmed.replace(' ', 'T')}Z`
    : trimmed;
  const parsed = new Date(normalized);
  return Number.isNaN(parsed.getTime()) ? null : parsed;
}

interface ZonedParts {
  year: number;
  month: number;
  day: number;
  hour: number;
  minute: number;
  second: number;
}

function extractZonedParts(date: Date, timeZone: string): ZonedParts {
  const formatter = new Intl.DateTimeFormat('en-US', {
    timeZone,
    year: 'numeric',
    month: 'numeric',
    day: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
    second: '2-digit',
    hourCycle: 'h23',
  });
  const map: Record<string, number> = {};
  for (const part of formatter.formatToParts(date)) {
    if (part.type !== 'literal') {
      map[part.type] = Number.parseInt(part.value, 10);
    }
  }
  return {
    year: map.year ?? date.getUTCFullYear(),
    month: map.month ?? date.getUTCMonth() + 1,
    day: map.day ?? date.getUTCDate(),
    hour: (map.hour ?? date.getUTCHours()) % 24,
    minute: map.minute ?? date.getUTCMinutes(),
    second: map.second ?? date.getUTCSeconds(),
  };
}

function safeZonedParts(date: Date, timeZone: string): ZonedParts {
  try {
    return extractZonedParts(date, timeZone);
  } catch {
    return extractZonedParts(date, 'UTC');
  }
}

function pad2(n: number): string {
  return String(n).padStart(2, '0');
}

function pad4(n: number): string {
  return String(n).padStart(4, '0');
}

function isViLocale(locale: string): boolean {
  const lower = locale.trim().toLowerCase();
  return lower === 'vi' || lower.startsWith('vi-');
}

function formatDateParts(parts: ZonedParts, preset: string, locale: string): string {
  const { year, month, day } = parts;
  const vi = isViLocale(locale);
  switch (preset) {
    case 'dmy_dot':
      return `${pad2(day)}.${pad2(month)}.${pad4(year)}`;
    case 'mdy_slash':
      return `${pad2(month)}/${pad2(day)}/${pad4(year)}`;
    case 'iso_date':
      return `${pad4(year)}-${pad2(month)}-${pad2(day)}`;
    case 'mdy_long': {
      const m = formatMonthName(month, locale, 'long');
      return vi ? `${day} ${m}, ${pad4(year)}` : `${m} ${day}, ${pad4(year)}`;
    }
    case 'short_month': {
      const m = formatMonthName(month, locale, 'short');
      return vi ? `${day} ${m}, ${pad4(year)}` : `${m} ${day}, ${pad4(year)}`;
    }
    case 'dmy_slash':
    default:
      return `${pad2(day)}/${pad2(month)}/${pad4(year)}`;
  }
}

function formatTimeParts(parts: ZonedParts, preset: string): string {
  const { hour, minute, second } = parts;
  switch (preset) {
    case 'h12': {
      const period = hour >= 12 ? 'PM' : 'AM';
      const hour12 = hour % 12 === 0 ? 12 : hour % 12;
      return `${hour12}:${pad2(minute)} ${period}`;
    }
    case 'h24_seconds':
      return `${pad2(hour)}:${pad2(minute)}:${pad2(second)}`;
    case 'h24':
    default:
      return `${pad2(hour)}:${pad2(minute)}`;
  }
}

export function formatDateTime(
  value: Date | string | number,
  options?: Intl.DateTimeFormatOptions,
): string {
  const date = parseSiteTimestamp(value);
  if (!date) return String(value);
  return new Intl.DateTimeFormat(getEffectiveBcp47(), options).format(date);
}

export function formatSiteDate(
  value: Date | string | number,
  overrides?: SiteDateTimeOverrides,
): string {
  const date = parseSiteTimestamp(value);
  if (!date) return String(value);
  const timeZone = overrides?.timeZone?.trim() || getSiteTimezone();
  const dateFormat = overrides?.dateFormat?.trim() || getSiteDateFormat();
  const locale = overrides?.locale?.trim() || getUiLocale();
  return formatDateParts(safeZonedParts(date, timeZone), dateFormat, locale);
}

export function formatSiteTime(
  value: Date | string | number,
  overrides?: SiteDateTimeOverrides,
): string {
  const date = parseSiteTimestamp(value);
  if (!date) return String(value);
  const timeZone = overrides?.timeZone?.trim() || getSiteTimezone();
  const timeFormat = overrides?.timeFormat?.trim() || getSiteTimeFormat();
  return formatTimeParts(safeZonedParts(date, timeZone), timeFormat);
}

export function formatSiteDateTime(
  value: Date | string | number,
  timeZoneOrOverrides?: string | null | SiteDateTimeOverrides,
  options?: Intl.DateTimeFormatOptions,
): string {
  const date = parseSiteTimestamp(value);
  if (!date) return String(value);
  if (options) {
    const tz = typeof timeZoneOrOverrides === 'string'
      ? timeZoneOrOverrides
      : timeZoneOrOverrides?.timeZone;
    const fmtOptions: Intl.DateTimeFormatOptions = {
      ...(tz ? { timeZone: tz } : {}),
      ...options,
    };
    try {
      return new Intl.DateTimeFormat(getEffectiveBcp47(), fmtOptions).format(date);
    } catch {
      return formatDateTime(date, options);
    }
  }
  const overrides: SiteDateTimeOverrides | undefined =
    typeof timeZoneOrOverrides === 'string' || timeZoneOrOverrides === null
      ? { timeZone: timeZoneOrOverrides }
      : timeZoneOrOverrides;
  const timeZone = overrides?.timeZone?.trim() || getSiteTimezone();
  const dateFormat = overrides?.dateFormat?.trim() || getSiteDateFormat();
  const timeFormat = overrides?.timeFormat?.trim() || getSiteTimeFormat();
  const locale = overrides?.locale?.trim() || getUiLocale();
  const parts = safeZonedParts(date, timeZone);
  return `${formatDateParts(parts, dateFormat, locale)} ${formatTimeParts(parts, timeFormat)}`;
}

export function formatNumber(value: number, options?: Intl.NumberFormatOptions): string {
  return new Intl.NumberFormat(getEffectiveBcp47(), options).format(value);
}
