import { formatSiteDateTime } from '../../i18n/format.ts';
import { useI18n } from '../../i18n/index.tsx';
import { formatUtcToSiteLocal } from './quickEditDates.ts';

export function EntrySiteDate({ value }: { value?: string | null }) {
  const { bootstrap } = useI18n();
  const zone = bootstrap.timezone || 'UTC';
  const tooltip = value ? `${formatUtcToSiteLocal(value, zone).replace('T', ' ')} (${zone})` : '';
  return (
    <time dateTime={value ?? undefined} title={tooltip}>
      {value
        ? formatSiteDateTime(value, {
            timeZone: zone,
            dateFormat: bootstrap.date_format,
            timeFormat: bootstrap.time_format,
            locale: bootstrap.effective_locale,
          })
        : '—'}
    </time>
  );
}
