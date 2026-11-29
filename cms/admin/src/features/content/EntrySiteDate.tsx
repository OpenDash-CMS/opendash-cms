import { useEffect, useState } from 'react';
import { getSiteContext as getGeneralSettings } from '../../api/dashboard.ts';
import { formatUtcToSiteLocal } from './quickEditDates.ts';
let timezone: Promise<string> | undefined;
export function EntrySiteDate({ value }: { value?: string | null }) {
  const [zone, setZone] = useState<string | null>(null);
  useEffect(() => { let live = true; timezone ??= getGeneralSettings().then(settings => settings.timezone).catch(() => { timezone = undefined; return 'UTC'; }); void timezone.then(zone => { if (live) setZone(zone); }); return () => { live = false; }; }, []);
  return <time dateTime={value ?? undefined} title={zone ?? ''}>{zone && value ? `${formatUtcToSiteLocal(value, zone).replace('T', ' ')} ${zone}` : '—'}</time>;
}
