import { useEffect, useRef, useState } from 'react';
import { useI18n } from '../../i18n/index.tsx';
import { AdminButton, ADMIN_CONTROL_CLASS } from '../../components/AdminPrimitives.tsx';
import { metadata, openImage, type MediaInfo } from '../../api/performanceMedia.ts';

type Item = {
  kind: 'image' | 'poster' | 'video';
  path: string;
  name: string;
  loading: string;
  role: string;
  revision: string;
  occurrence: number;
  hero: boolean;
  source: string;
  missing: boolean;
};
function mediaPath(raw: string, base: string) {
  if (raw && !raw.startsWith('//') && !raw.includes('\\'))
    try {
      const u = new URL(raw, base);
      if (
        u.origin === location.origin &&
        !u.username &&
        !u.password &&
        !u.hash &&
        (/^\/uploads\/[a-zA-Z0-9._/-]+$/.test(u.pathname) ||
          /^\/media\/[a-f0-9]{64}\/file$/.test(u.pathname)) &&
        !u.pathname.includes('//') &&
        u.pathname.length <= 256
      )
        return u.pathname;
    } catch {
      /* Unresolvable sources have no library metadata. */
    }
  return '';
}
export function inventory(elements: Element[], url: string) {
  const rows: Item[] = [];
  let total = 0,
    occurrence = 0;
  for (const el of elements) {
    const image = el.tagName === 'IMG';
    const attr = (name: string) => el.getAttribute(name) || '';
    const role = attr('data-od-role');
    const index = role === 'image' ? occurrence++ : -1;
    function add(kind: Item['kind'], raw: string, loading: string) {
      if (++total > 100) return;
      const path = mediaPath(raw, url);
      rows.push({
        kind,
        path,
        name: path.split('/').pop() || '',
        loading,
        role,
        occurrence: index,
        revision: attr('data-od-revision'),
        hero: attr('data-od-hero') === '1',
        source: attr('data-od-loading-source'),
        missing: image && (!attr('width') || !attr('height')),
      });
    }
    if (image) add('image', attr('src'), attr('loading') || 'auto');
    else {
      add(
        'video',
        attr('src') || attr('data-src') || el.querySelector('source')?.getAttribute('src') || '',
        attr('preload') || 'auto',
      );
      const poster = attr('data-od-poster') || attr('poster');
      if (poster) add('poster', poster, attr('data-od-poster') ? 'lazy' : 'auto');
    }
  }
  return { rows, total, url };
}

export function MediaInventory({ data, csrf }: { data: ReturnType<typeof inventory>; csrf: string | null }) {
  const { __ } = useI18n();
  const [info, setInfo] = useState<Record<string, MediaInfo>>({});
  const [filter, setFilter] = useState('all');
  const [message, setMessage] = useState('');
  const [loading, setLoading] = useState(false);
  const list = useRef<HTMLDivElement>(null);
  const alive = useRef(false);
  useEffect(() => {
    const c = new AbortController();
    alive.current = true;
    setInfo({});
    setFilter('all');
    setMessage('');
    const paths = [...new Set(data.rows.map((row) => row.path).filter(Boolean))];
    setLoading(false);
    if (paths.length && csrf) {
      setLoading(true);
      void metadata(paths, csrf, c.signal)
        .then((result) => {
          if (!c.signal.aborted) setInfo(result);
        })
        .catch(() => {
          if (!c.signal.aborted) setMessage(__('Media details unavailable.'));
        })
        .finally(() => {
          if (!c.signal.aborted) setLoading(false);
        });
    }
    return () => {
      alive.current = false;
      c.abort();
    };
  }, [data, csrf]);
  const large = (row: Item) => row.kind !== 'video' && info[row.path]?.bytes > 300000;
  const big = data.rows.filter(large);
  const unknown = data.rows.filter((row) => !info[row.path]).length;
  const visible = data.rows.filter(
    (row) =>
      filter === 'all' ||
      (filter === 'unknown' ? !info[row.path] : filter === 'large'
        ? large(row)
        : filter === 'video'
          ? row.kind === 'video'
          : row.kind === 'image' && row.loading === 'lazy'),
  );
  const hero = data.rows.find((row) => row.hero);
  const early = data.rows.find((row) => row.kind === 'poster' && row.loading === 'auto');
  const title = (row: Item) => info[row.path]?.filename || row.name || __('Unknown source');
  async function studio(row: Item) {
    if (!csrf) return;
    try {
      if (
        await openImage(
          {
            path: new URL(data.url).pathname,
            occurrence: row.occurrence,
            media_path: row.path,
            revision: row.revision,
            role: row.role,
          },
          csrf,
        )
      )
        return;
    } catch {
      /* Keep the report available on conflicts. */
    }
    if (alive.current)
      setMessage(__('Could not match this image to the current block. Review image settings.'));
  }
  return (
    <section className="min-w-0 space-y-3 rounded-lg border border-zinc-200 p-4">
      {hero && (
        <p className="break-words">
          {hero.loading === 'lazy' ? __('Main image is lazy loaded') : __('Main image candidate')} ·{' '}
          {title(hero)}
          {hero.source === 'explicit' && ' · ' + __('Studio override')}
        </p>
      )}
      {early && (
        <p>
          {__('Poster may load early')} · {title(early)}
        </p>
      )}
      {!!big.length && (
        <div className="flex flex-wrap items-center justify-between gap-2 rounded-lg bg-amber-50 p-3 text-amber-900">
          <span>
            {__('Originals over 300 KB')} · {big.length}
          </span>
          <AdminButton
            type="button"
            variant="secondary"
            onClick={() => {
              setFilter('large');
              list.current?.focus();
              list.current?.scrollIntoView({ block: 'nearest' });
            }}
          >
            {__('View files')}
          </AdminButton>
        </div>
      )}
      <div ref={list} tabIndex={-1} className="flex flex-wrap items-center justify-between gap-2">
        <h3 className="font-semibold">
          {__('Media inventory')} · {data.rows.length}/{data.total}
        </h3>
        <select
          aria-label={__('Filter media')}
          value={filter}
          className={ADMIN_CONTROL_CLASS + ' max-w-full'}
          onChange={(e) => setFilter(e.target.value)}
        >
          <option value="all">{__('All media')}</option>
          <option value="large">{__('Originals over 300 KB')}</option>
          <option value="video">{__('Videos')}</option>
          <option value="unknown">{__('Unknown size')}</option>
          <option value="lazy">{__('Lazy images')}</option>
        </select>
      </div>
      <div role="status" className="text-xs text-zinc-600">
        <p>{__('Source sizes describe library originals. The browser may download smaller files.')}</p>
        {data.total > 100 && <p>{__('Filters cover the first 100 items only.')}</p>}
        {loading ? __('Reading media details…') : __('Unknown sizes') + ' · ' + unknown}
        {message && <p>{message}</p>}
      </div>
      {!visible.length && !loading && <p>{data.total ? __('No matching files.') : __('No media found.')}</p>}
      <div className="divide-y divide-zinc-200">
        {visible.map((row, i) => {
          const f = info[row.path];
          const v = f?.variant;
          return (
            <details key={filter + i} className="group py-3">
              <summary className="grid cursor-pointer grid-cols-[auto_minmax(0,1fr)] items-center gap-3 lg:grid-cols-[auto_minmax(0,1fr)_1fr_1fr_auto]">
                {f?.thumb && /^\/media\/[a-f0-9]{64}\/thumbnail\?v=\d+$/.test(f.thumb) ? (
                  <img alt="" loading="lazy" onError={() => setInfo(prev => ({ ...prev, [row.path]: {...prev[row.path], thumb: undefined} }))} src={f.thumb} className="h-10 w-14 rounded object-cover" />
                ) : (
                  <span className="flex h-10 w-14 items-center justify-center rounded bg-zinc-100 text-xs">
                    {row.kind === 'video' ? __('Video') : row.kind === 'poster' ? __('Poster') : __('Image')}
                  </span>
                )}
                <span className="min-w-0 break-all font-medium">{title(row)}
                  <small className="block text-zinc-600">{row.kind === 'image' ? __('Image') : row.kind === 'poster' ? __('Poster') : __('Video')}
                  {row.hero && ' · ' + __('Main image candidate')}</small>
                </span>
                <span className="col-span-2 text-xs lg:col-span-1">{__('Original')} · {f ? (f.bytes/1000).toFixed(1)+' KB' : '—'}
                  <small className="block text-zinc-600">{f?.width && f.height ? f.width+' × '+f.height : ''}</small>
                </span>
                <span className="col-span-2 text-xs lg:col-span-1">{__('Available variant')} · {v ? (v.bytes/1000).toFixed(1)+' KB' : '—'}
                  <small className="block text-zinc-600">{v ? v.format.toUpperCase()+' · '+v.width+' px' : !row.path ? __('External or unknown source') : f ? __('No variant') : __('Unknown size')}</small>
                </span>
                <span className="text-xs text-zinc-600">{row.loading} ▾</span>
              </summary>
              <div className="mt-3 space-y-2 rounded-lg bg-zinc-50 p-3">
                <p>
                  {__('Dimensions')} · {f?.width && f.height ? f.width + ' × ' + f.height : '—'} ·{' '}
                  {f?.mime || '—'}
                </p>
                <p>
                  {__('Source size')} · {f ? f.bytes + ' B' : '—'}
                </p>
                <p>{__('Library metadata only. The browser may choose another file.')}</p>
                {v && <p>{__('Available variant')} · {v.bytes + ' B'} · {v.width} × {v.height}</p>}
                {row.missing && <p>{__('Missing dimensions')}</p>}
                {row.hero && (
                  <p>
                    {__('Main image candidate')} · {row.source}
                  </p>
                )}
                <a
                  className="underline"
                  href={'#/settings/performance?tab=' + (row.kind === 'image' ? 'images' : 'videos')}
                >
                  {row.kind === 'image' ? __('Review priority') : __('Review video')}
                </a>
                {f &&
                  row.role === 'image' &&
                  row.revision &&
                  row.kind === 'image' &&
                  matchMedia('(min-width: 1024px)').matches && (
                    <AdminButton
                      className="ml-3"
                      variant="secondary"
                      type="button"
                      onClick={() => void studio(row)}
                    >
                      {__('Open Studio')}
                    </AdminButton>
                  )}
              </div>
            </details>
          );
        })}
      </div>
    </section>
  );
}
