import { useMemo, useState } from 'react';
import type {
  GeneralSettingsDraft,
  SiteDateFormat,
  SiteTimeFormat,
  TimezoneCatalog,
} from '../../api/settings.ts';
import { ADMIN_CONTROL_CLASS, AdminSubPanel } from '../../components/AdminPrimitives.tsx';
import { formatSiteDateTime } from '../../i18n/format.ts';
import { __, N__ } from '../../i18n/index.tsx';

const WINTER_SAMPLE = new Date('2026-01-15T14:30:05Z');
const SUMMER_SAMPLE = new Date('2026-07-15T14:30:05Z');

const DATE_FORMAT_OPTIONS: ReadonlyArray<{ value: SiteDateFormat; label: string }> = [
  { value: 'dmy_slash', label: N__('DD/MM/YYYY (03/12/2026)') },
  { value: 'dmy_dot', label: N__('DD.MM.YYYY (03.12.2026)') },
  { value: 'mdy_slash', label: N__('MM/DD/YYYY (12/03/2026)') },
  { value: 'iso_date', label: N__('YYYY-MM-DD (2026-12-03)') },
  { value: 'mdy_long', label: N__('Full date (December 3, 2026)') },
  { value: 'short_month', label: N__('Short month (Dec 3, 2026)') },
];

const TIME_FORMAT_OPTIONS: ReadonlyArray<{ value: SiteTimeFormat; label: string }> = [
  { value: 'h24', label: N__('24-hour (14:30)') },
  { value: 'h12', label: N__('12-hour (2:30 PM)') },
  { value: 'h24_seconds', label: N__('24-hour with seconds (14:30:05)') },
];

/** Filter IANA timezones case-insensitively while always retaining the active timezone. */
export function filterTimezoneOptions(
  items: readonly string[],
  query: string,
  currentTimezone: string,
): string[] {
  const needle = query.trim().toLowerCase();
  if (!needle) return [...items];
  const matched = items.filter((tz) => tz.toLowerCase().includes(needle));
  if (currentTimezone && items.includes(currentTimezone) && !matched.includes(currentTimezone)) {
    return [currentTimezone, ...matched];
  }
  return matched;
}

interface Props {
  draft: GeneralSettingsDraft;
  catalog: TimezoneCatalog;
  isSecondaryLocale: boolean;
  saving: boolean;
  uiLocale: string;
  onChange: (patch: Partial<GeneralSettingsDraft>) => void;
}

export function GeneralDateTimeFields({
  draft,
  catalog,
  isSecondaryLocale,
  saving,
  uiLocale,
  onChange,
}: Props) {
  const [tzFilter, setTzFilter] = useState('');
  const hasLegacyTimezone = !catalog.items.includes(draft.timezone);
  const filteredTimezones = useMemo(
    () => filterTimezoneOptions(catalog.items, tzFilter, draft.timezone),
    [catalog.items, tzFilter, draft.timezone],
  );
  const dateFormat = draft.date_format ?? 'dmy_slash';
  const timeFormat = draft.time_format ?? 'h24';

  const preview = useMemo(() => {
    const overrides = {
      timeZone: draft.timezone,
      dateFormat,
      timeFormat,
      locale: uiLocale,
    };
    return {
      winter: formatSiteDateTime(WINTER_SAMPLE, overrides),
      summer: formatSiteDateTime(SUMMER_SAMPLE, overrides),
    };
  }, [draft.timezone, dateFormat, timeFormat, uiLocale]);

  return (
    <>
      <div className="max-w-3xl space-y-2">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <label htmlFor="od-timezone" className="block text-sm font-medium text-zinc-800">
            {__('Time zone')}
          </label>
          <span className="text-xs text-zinc-500">
            {__('{{shown}} / {{total}} time zones', {
              shown: filteredTimezones.length,
              total: catalog.items.length,
            })}
          </span>
        </div>
        <input
          type="search"
          aria-label={__('Filter time zones')}
          data-testid="timezone-search-input"
          className={ADMIN_CONTROL_CLASS}
          placeholder={__('Search region or city (e.g. Ho_Chi_Minh, UTC, Tokyo)…')}
          value={tzFilter}
          disabled={isSecondaryLocale || saving}
          onChange={(event) => setTzFilter(event.target.value)}
        />
        <select
          id="od-timezone"
          name="timezone"
          className={ADMIN_CONTROL_CLASS}
          value={draft.timezone}
          disabled={isSecondaryLocale || saving}
          aria-describedby="od-timezone-help"
          onChange={(event) => onChange({ timezone: event.target.value })}
        >
          {hasLegacyTimezone && (
            <option value={draft.timezone}>
              {__('{{timezone}} (saved time zone)', { timezone: draft.timezone })}
            </option>
          )}
          {filteredTimezones.map((timezone) => (
            <option key={timezone} value={timezone}>{timezone}</option>
          ))}
        </select>
        <p id="od-timezone-help" className="text-xs text-zinc-500">
          {isSecondaryLocale
            ? __('The time zone applies to the entire website and can only be edited in the default language.')
            : __('IANA tzdb catalog {{version}}; timestamps are still stored in UTC.', { version: catalog.version })}
        </p>
      </div>

      <div className="max-w-3xl">
        <label htmlFor="od-date-format" className="mb-1 block text-sm font-medium text-zinc-800">
          {__('Date format')}
        </label>
        <select
          id="od-date-format"
          name="date_format"
          data-testid="date-format-select"
          className={ADMIN_CONTROL_CLASS}
          value={dateFormat}
          disabled={isSecondaryLocale || saving}
          aria-describedby="od-date-format-help"
          onChange={(event) => onChange({ date_format: event.target.value as SiteDateFormat })}
        >
          {DATE_FORMAT_OPTIONS.map((opt) => (
            <option key={opt.value} value={opt.value}>{__(opt.label)}</option>
          ))}
        </select>
        <p id="od-date-format-help" className="mt-1 text-xs text-zinc-500">
          {isSecondaryLocale
            ? __('Date format applies to the entire website and can only be edited in the default language.')
            : __('Applies to dates displayed across both Admin and supported public pages.')}
        </p>
      </div>

      <div className="max-w-3xl">
        <label htmlFor="od-time-format" className="mb-1 block text-sm font-medium text-zinc-800">
          {__('Time format')}
        </label>
        <select
          id="od-time-format"
          name="time_format"
          data-testid="time-format-select"
          className={ADMIN_CONTROL_CLASS}
          value={timeFormat}
          disabled={isSecondaryLocale || saving}
          aria-describedby="od-time-format-help"
          onChange={(event) => onChange({ time_format: event.target.value as SiteTimeFormat })}
        >
          {TIME_FORMAT_OPTIONS.map((opt) => (
            <option key={opt.value} value={opt.value}>{__(opt.label)}</option>
          ))}
        </select>
        <p id="od-time-format-help" className="mt-1 text-xs text-zinc-500">
          {isSecondaryLocale
            ? __('Time format applies to the entire website and can only be edited in the default language.')
            : __('Applies to times displayed across both Admin and supported public pages.')}
        </p>
      </div>

      <AdminSubPanel className="max-w-3xl text-sm text-zinc-700" data-testid="timezone-preview">
        <h3 className="text-xs font-semibold uppercase tracking-wider text-zinc-500">
          {__('Local time examples')}
        </h3>
        <p className="mt-1.5">{__('Winter (January 15, 2026): {{time}}', { time: preview.winter })}</p>
        <p className="mt-1">{__('Summer (July 15, 2026): {{time}}', { time: preview.summer })}</p>
      </AdminSubPanel>
    </>
  );
}
