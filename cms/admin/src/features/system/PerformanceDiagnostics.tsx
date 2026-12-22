import { inventory, MediaInventory } from './MediaInventory.tsx';
import { useEffect, useRef, useState } from 'react';
import { useI18n } from '../../i18n/index.tsx';
import { AdminButton, AdminAlert, ADMIN_CONTROL_CLASS } from '../../components/AdminPrimitives.tsx';
import { getPublicSiteSettings } from '../../api/settings.ts';
import { cacheReasons, detailLabel } from './cacheReasons.ts';
import type { PageCacheBypass } from '../../api/operations.ts';
import { inspectPublicPage, requestJson } from '../../api/client.ts';
import type { PanelProps } from './MediaPerformance.tsx';

const reserved =
  /^(?:admin|builder|api|auth|assets|uploads|media|theme|themes|p|preview|robots\.txt|sitemap\.xml|sitemaps|\.well-known)$/i;
function validPath(path: string) {
  let parts = path.split('/').slice(1);
  if (parts.at(-1) === '') parts.pop();
  return parts.every((part, index) => {
    const segment = decodeURIComponent(part);
    return (
      /^[\p{Letter}\p{Number}\p{Mark}._~-]+$/u.test(segment) &&
      segment !== '.' &&
      segment !== '..' &&
      (index > 0 || !reserved.test(segment))
    );
  });
}
export function diagnosticURL(value: string, origin: string) {
  try {
    const match = /^https?:\/\/([^/?#\\@%]+)(\/[^?#\\]*)?$/i.exec(value);
    if (!match || value.length > 2048 || /[\s\x00-\x1f\x7f]/.test(value) || !validPath(match[2] || '/'))
      return;
    const parsed = new URL(value);
    if (parsed.origin === location.origin && parsed.origin === origin && validPath(parsed.pathname))
      return parsed.href;
  } catch {
    return;
  }
}

type Guest = { state: 'cached' | 'not_cached' | 'warming' | 'disabled' | 'bypass' | 'unavailable'; detail?: string; reason?: PageCacheBypass };
function analyze(html: string, bytes: number, url: string, guest: Guest, time: string) {
  const fragment = document.implementation.createHTMLDocument('').createElement('template');
  fragment.innerHTML = html;
  const all = (q: string) =>
    Array.from(fragment.content.querySelectorAll(q)).filter((n) => !n.closest('noscript'));
  const images = all('img');
  const lazy = (el: Element) => el.getAttribute('loading')?.toLowerCase() === 'lazy';
  const hero = images.find(
    (n) =>
      n.getAttribute('data-od-hero') === '1' &&
      ['explicit', 'auto', 'excluded'].includes(n.getAttribute('data-od-loading-source') || ''),
  );
  const source = hero && lazy(hero) ? hero.getAttribute('data-od-loading-source') : null;
  let direct = 0,
    deferred = 0,
    triggers = 0,
    players = 0;
  for (const n of all('iframe[src],button[data-od-player],button[data-od-embed-trigger]')) {
    try {
      const src =
        n.getAttribute('src') || n.getAttribute('data-od-player') || n.getAttribute('data-od-embed-src');
      if (!src) continue;
      const target = new URL(src, url);
      if (!['http:', 'https:'].includes(target.protocol) || target.origin === location.origin) continue;
      if (n.localName === 'button') triggers++;
      else if (lazy(n)) deferred++;
      else {
        direct++;
        if (
          (/^(?:www\.)?youtube(?:-nocookie)?\.com$/.test(target.hostname) &&
            target.pathname.startsWith('/embed/')) ||
          (target.hostname === 'player.vimeo.com' && target.pathname.startsWith('/video/'))
        )
          players++;
      }
    } catch {
      continue;
    }
  }
  return {
    media: inventory(all('img,video'), url),
    url,
    time, guest,
    bytes,
    images: images.length,
    lazy: images.filter(lazy).length,
    missing: images.filter(
      (n) => !['width', 'height'].every((k) => /^[1-9]\d*$/.test(n.getAttribute(k) || '')),
    ).length,
    videos: all('video').length,
    frames: all('iframe').length,
    styles: all('link[rel~="stylesheet" i][href]').length,
    scripts: all('script[src]').length,
    direct,
    deferred,
    triggers,
    players,
    source,
    marked: !!hero,
  };
}

export function PerformanceDiagnostics({
  onError,
  dirty,
  csrf,
}: {
  csrf: string | null;
  onError: PanelProps['onError'];
  dirty: boolean;
}) {
  const { __ } = useI18n();
  const [initial] = useState(() => new URLSearchParams(location.hash.split('?')[1]).get('path'));
  const [url, setURL] = useState(() =>
    initial && initial.startsWith('/') && diagnosticURL(location.origin + initial, location.origin)
      ? location.origin + initial
      : location.origin + '/',
  );
  const auto = useRef(false);
  const [origin, setOrigin] = useState('');
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<ReturnType<typeof analyze>>();
  const active = useRef<AbortController | null>(null);
  const last = useRef(onError);
  last.current = onError;
  const unavailable = __('Diagnostics require the public site and Admin to share an origin.');
  useEffect(() => {
    const c = new AbortController();
    getPublicSiteSettings(c.signal)
      .then((s) => {
        if (c.signal.aborted) return;
        if (!s.public_origin || new URL(s.public_origin).origin !== location.origin) setError(unavailable);
        else setOrigin(location.origin);
      })
      .catch((e) => {
        if (!c.signal.aborted) {
          setError(unavailable);
          last.current(e, unavailable);
        }
      });
    return () => {
      c.abort();
      active.current?.abort();
      active.current = null;
    };
  }, []);
  async function run() {
    const href = diagnosticURL(url, origin);
    setResult(undefined);
    if (!href) {
      setError(__('Enter a public page URL without a query or fragment.'));
      return;
    }
    active.current?.abort();
    const c = new AbortController();
    active.current = c;
    let timer: ReturnType<typeof setTimeout> | undefined;
    setBusy(true);
    setError('');
    try {
      const time = new Date().toLocaleString();
      const peek = new AbortController();
      c.signal.addEventListener('abort', () => peek.abort(), { once: true });
      timer = setTimeout(() => peek.abort(), 2000);
      const guest = await requestJson<Guest>(
        '/api/admin/settings/performance/guest-status?path=' + encodeURIComponent(new URL(href).pathname),
        { signal: peek.signal, defaultErrorMessage: __('Unavailable') },
      ).catch((): Guest => ({ state: 'unavailable' }));
      clearTimeout(timer);
      if (c.signal.aborted) return;
      timer = setTimeout(() => c.abort(), 5000);
      const { html, bytes } = await inspectPublicPage(href, c.signal);
      if (active.current === c && !c.signal.aborted) setResult(analyze(html, bytes, href, guest, time));
    } catch {
      if (active.current === c)
        setError(
          c.signal.aborted
            ? __('Page check timed out. Try again.')
            : __('Could not read this page. Use a direct HTML URL up to 2 MiB.'),
        );
    } finally {
      clearTimeout(timer);
      if (active.current === c) {
        setBusy(false);
        active.current = null;
      }
    }
  }
  useEffect(() => {
    if (initial && origin && !auto.current && url === origin + initial) {
      auto.current = true;
      void run();
    }
  }, [origin, initial, url]);
  const r = result;
  const states = { cached: __('Cached'), not_cached: __('Not cached'), warming: __('Warming up'),
    disabled: __('Disabled'), bypass: __('Bypassed'), unavailable: __('Unavailable') };
  return (
    <section className="space-y-4 rounded-lg border border-zinc-200 bg-white p-5 text-sm">
      <h2 className="text-lg font-semibold">{__('Check a public page')}</h2>
      <p>{__('Checks saved HTML only. This visit may appear in analytics and bypass the page cache.')}</p>
      {dirty && <AdminAlert tone="warning">{__('Unsaved changes are excluded.')}</AdminAlert>}
      <form
        className="flex flex-wrap items-end gap-3"
        onSubmit={(e) => {
          e.preventDefault();
          void run();
        }}
      >
        <label className="min-w-0 flex-auto">
          {__('Page URL')}
          <input
            className={ADMIN_CONTROL_CLASS}
            value={url}
            onChange={(e) => {
              active.current?.abort();
              active.current = null;
              setBusy(false);
              setResult(undefined);
              setError('');
              setURL(e.target.value);
            }}
          />
        </label>
        <AdminButton type="submit" disabled={!origin || busy}>
          {busy ? __('Checking…') : __('Analyze page')}
        </AdminButton>
      </form>
      <div aria-live="polite">
        {error && <AdminAlert tone="error">{error}</AdminAlert>}
        {r && (
          <div className="space-y-4" data-testid="media-report">
            <section className="space-y-2 rounded-lg border border-zinc-200 p-4" data-testid="guest-snapshot">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <h3 className="font-semibold">{__('Guest cache before analysis')}</h3>
                <span className="rounded bg-zinc-100 px-2 py-1">{states[r.guest.state] || __('Unavailable')}</span>
              </div>
              <p className="break-all">{r.url} · {r.time}</p>
              <p>{detailLabel(__, r.guest.detail) || (r.guest.reason && cacheReasons(__)[r.guest.reason])}</p>
              <a className="underline" href="#/settings/performance?tab=cache">{__('Cache')}</a>
            </section>
            <MediaInventory data={r.media} csrf={csrf} />
            <details><summary className="cursor-pointer font-semibold">{__('HTML details')}</summary>
            <dl className="grid grid-cols-2 gap-4 border-y border-zinc-200 py-4 md:grid-cols-4">
              {[
                [__('Decoded HTML bytes'), r.bytes],
                [__('Images'), r.images],
                [__('Lazy images'), r.lazy],
                [__('Missing dimensions'), r.missing],
                [__('Videos'), r.videos],
                [__('Iframes'), r.frames],
                [__('Stylesheets'), r.styles],
                [__('External scripts'), r.scripts],
                [__('External embeds'), r.direct + r.deferred + r.triggers],
                [__('Direct frames'), r.direct],
                [__('Lazy frames'), r.deferred],
                [__('Waiting for click'), r.triggers],
              ].map(([label, count]) => (
                <div key={label}>
                  <dt>{label}</dt>
                  <dd className="text-xl font-semibold">{count}</dd>
                </div>
              ))}
            </dl>
            {!r.marked && <p>{__('No Core hero marker found.')}</p>}
            <h3 className="font-semibold">{__('Recommendations')}</h3>
            {r.source && (
              <a className="block underline" href="#/settings/performance?tab=images">
                {r.source === 'explicit'
                  ? __('Review the lazy hero override in Studio.')
                  : r.source === 'excluded'
                    ? __('Review hero exclusions.')
                    : __('Review lazy loading on the main image.')}
              </a>
            )}
            {!!r.missing && (
              <a className="block underline" href="#/settings/performance?tab=images">
                {__('Check dimensions on images without reserved space.')}
              </a>
            )}
            {!!r.players && (
              <a className="block underline" href="#/settings/performance?tab=videos">
                {__('Consider click to play for direct players.')}
              </a>
            )}
            </details>
          </div>
        )}
      </div>
    </section>
  );
}
