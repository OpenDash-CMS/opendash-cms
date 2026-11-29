/** Formats SQLite canonical UTC `"YYYY-MM-DD HH:MM:SS"` into `YYYY-MM-DDTHH:mm:ss` in `timeZone`. */
export function formatUtcToSiteLocal(
  utcSql: string | null | undefined,
  timeZone: string,
): string {
  if (!utcSql) return '';
  const trimmed = utcSql.trim();
  if (!trimmed) return '';
  const iso = trimmed.includes('T')
    ? (trimmed.endsWith('Z') ? trimmed : `${trimmed}Z`)
    : `${trimmed.replace(' ', 'T')}Z`;
  const parsed = new Date(iso);
  if (Number.isNaN(parsed.getTime())) return '';
  try {
    const parts = new Intl.DateTimeFormat('en-CA', {
      timeZone,
      year: 'numeric',
      month: '2-digit',
      day: '2-digit',
      hour: '2-digit',
      minute: '2-digit',
      second: '2-digit',
      hourCycle: 'h23',
    }).formatToParts(parsed);
    const get = (type: string) => parts.find(p => p.type === type)?.value ?? '';
    const y = get('year');
    const m = get('month');
    const d = get('day');
    const rawH = get('hour');
    const h = rawH === '24' ? '00' : rawH;
    const min = get('minute');
    const sec = get('second');
    if (!y || !m || !d || !h || !min || !sec) return '';
    return `${y}-${m}-${d}T${h}:${min}:${sec}`;
  } catch {
    return '';
  }
}

