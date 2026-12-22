import { useEffect, useRef, useState } from 'react';
import { useI18n } from '../../i18n/index.tsx';
import { AdminButton, AdminAlert, ADMIN_CONTROL_CLASS } from '../../components/AdminPrimitives.tsx';
import { useAdminConfirm } from '../../components/AdminConfirmProvider.tsx';
import { ApiClientError } from '../../api/client.ts';
import {
  mediaPerformance,
  type MediaSnapshot,
  type MediaOptions,
  type MediaTab,
} from '../../api/performance.ts';

type Draft = { option_revision?: number; settings: MediaOptions; revision: number };
export const mediaDrafts = new Map<string, Draft>();
export interface PanelProps {
  scope: string;
  csrf: string | null;
  dirty: (value: boolean) => void;
  onError: (e: unknown, msg: string) => void;
}
export function MediaPerformance({ tab, scope, csrf, dirty, onError }: PanelProps & { tab: MediaTab }) {
  const { __ } = useI18n();
  const confirm = useAdminConfirm();
  const key = scope + ':' + tab;
  const [snapshot, setSnapshot] = useState<MediaSnapshot>();
  const [draft, setDraft] = useState(() => mediaDrafts.get(key));
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const [notice, setNotice] = useState('');
  const active = useRef<AbortController | null>(null);
  const last = useRef(onError);
  last.current = onError;
  function edit(next?: Draft) {
    if (next) mediaDrafts.set(key, next);
    else mediaDrafts.delete(key);
    setDraft(next);
    dirty(!!next);
    setNotice('');
  }
  async function run(save = false) {
    if (active.current) return;
    const c = new AbortController();
    active.current = c;
    setBusy(true);
    setError('');
    setNotice('');
    try {
      const next = await mediaPerformance(
        tab,
        c.signal,
        save && draft && csrf ? { ...draft, csrfToken: csrf } : undefined,
      );
      if (c.signal.aborted) return;
      setSnapshot(next);
      if (save) {
        edit();
        setNotice(__('Settings saved.'));
      }
    } catch (e) {
      if (c.signal.aborted) return;
      if (e instanceof ApiClientError && e.status === 401) last.current(e, __('Your session has expired.'));
      else if (e instanceof ApiClientError && e.status === 412) {
        try {
          const current = await mediaPerformance(tab, c.signal);
          if (!c.signal.aborted) setSnapshot(current);
        } catch (err) {
          if (!c.signal.aborted) {
            setSnapshot(undefined);
            if (err instanceof ApiClientError && err.status === 401)
              last.current(err, __('Your session has expired.'));
          }
        }
        if (!c.signal.aborted) setError(__('Review the latest settings before saving again.'));
      } else {
        setError(__('Media settings are unavailable.'));
        setSnapshot(undefined);
      }
    } finally {
      if (!c.signal.aborted) {
        active.current = null;
        setBusy(false);
      }
    }
  }
  useEffect(() => {
    void run();
    return () => {
      active.current?.abort();
      active.current = null;
    };
  }, []);
  const controls: Record<string, [string, string]> =
    tab === 'images'
      ? {
          lazy: [__('Lazy load images'), __('Load offscreen images as visitors scroll closer.')],
          hero: [__('Prioritize the main image'), __('Load the first eligible hero image early.')],
          ...(snapshot?.options
            ? {
                smart: [
                  __('Smart image priority'),
                  __('Consider the first featured card, visible slide or product cover.'),
                ] as [string, string],
              }
            : {}),
          bg: [
            __('Lazy load background images'),
            __('Defer supported backgrounds outside the first section.'),
          ],
          responsive: [__('Responsive images'), __('Choose a size that fits the screen and layout.')],
          webp: [__('Serve WebP images'), __('Use smaller WebP variants when available.')],
          dimensions: [__('Reserve image space'), __('Add known dimensions to reduce layout shifts.')],
        }
      : {
          video: [__('Lazy load videos'), __('Show a poster and load videos near the screen.')],
          ...(snapshot?.options
            ? {
                poster: [__('Defer video posters'), __('Load eligible posters near the screen.')] as [
                  string,
                  string,
                ],
              }
            : {}),
          background: [__('Lazy load background videos'), __('Wait until the section is near the screen.')],
          pause: [__('Pause offscreen backgrounds'), __('Videos played by visitors keep playing.')],
          mobile: [__('Disable backgrounds on mobile'), __('Show a still image on small screens.')],
          motion: [
            __('Respect reduced motion'),
            __('Skip video downloads for reduced motion. Autoplay stays off even if downloads are allowed.'),
          ],
          iframe: [__('Lazy load iframes'), __('Defer supported offscreen embeds.')],
          click: [
            __('Click to play YouTube and Vimeo'),
            __('Wait for a click before loading the external player.'),
          ],
        };
  const values = draft?.settings ?? snapshot?.settings;
  const conflict =
    draft && (draft.revision !== snapshot?.revision || draft.option_revision !== snapshot?.option_revision);
  const locked = busy || !csrf || !snapshot?.can_edit;
  function update(field: string, value: MediaOptions[string]) {
    if (!snapshot || !values) return;
    const settings = { ...values, [field]: value };
    edit(
      !conflict && JSON.stringify(settings) === JSON.stringify(snapshot.settings)
        ? undefined
        : {
            settings,
            option_revision: draft ? draft.option_revision : snapshot.option_revision,
            revision: draft?.revision ?? snapshot.revision,
          },
    );
  }
  const invalid =
    values?.exclude.findIndex(
      (line) => !!line.trim() && !/^(img|iframe|video|[.#][A-Za-z_][A-Za-z0-9_-]{0,62})$/.test(line.trim()),
    ) ?? -1;
  const tooMany = new Set(values?.exclude.map((x) => x.trim()).filter(Boolean)).size > 32;
  function group(title: string, start: number, end?: number) {
    return (
      <section className="rounded-lg border border-zinc-200 bg-white px-4 sm:px-5">
        <h2 className="py-4 text-base font-semibold">{title}</h2>
        {Object.entries(controls)
          .slice(start, end)
          .map(([name, [label, help]]) => (
            <div className="flex items-center justify-between gap-4 border-t border-zinc-100 py-3" key={name}>
              <div>
                <strong className="font-medium">{label}</strong>
                <p id={'help-' + name} className="mt-1 text-xs text-zinc-600">
                  {help}
                </p>
              </div>
              <AdminButton
                type="button"
                role="switch"
                aria-label={label}
                aria-describedby={'help-' + name}
                aria-checked={!!values?.[name]}
                variant="ghost"
                className="!h-11 !w-11 shrink-0 !p-0"
                disabled={
                  locked || (name === 'smart' && !values?.hero) || (name === 'poster' && !values?.video)
                }
                onClick={() => update(name, !values?.[name])}
              >
                <span
                  className={
                    'flex h-5 w-9 items-center rounded-full px-1 ' +
                    (values?.[name] ? 'justify-end bg-od-accent' : 'bg-zinc-400')
                  }
                >
                  <span className="h-3.5 w-3.5 rounded-full bg-white" />
                </span>
              </AdminButton>
            </div>
          ))}
      </section>
    );
  }
  const image = tab === 'images',
    split = image ? 3 : 5,
    choice = image ? 'decode' : 'preload';
  const labels: Record<string, string> = {
    auto: __('Auto'),
    async: __('Async'),
    metadata: __('Metadata'),
    none: __('None'),
  };
  return (
    <div className="space-y-4 text-sm">
      <div aria-live="polite">
        {error && (
          <AdminAlert tone="error">
            {error}{' '}
            <AdminButton variant="secondary" onClick={() => void run()} disabled={busy}>
              {__('Retry')}
            </AdminButton>
          </AdminAlert>
        )}
        {notice && <AdminAlert tone="success">{notice}</AdminAlert>}
        {busy && __('Loading…')}
      </div>
      {values && snapshot && (
        <>
          {!snapshot.can_edit && (
            <AdminAlert tone="warning">{__('Performance changes are paused.')}</AdminAlert>
          )}
          <div className="grid items-start gap-5 min-[1121px]:grid-cols-[minmax(0,1fr)_306px]">
            <div className="space-y-4">
              {group(image ? __('Image loading') : __('Video playback'), 0, split)}
              {group(image ? __('Image delivery') : __('Embedded content'), split)}
              <details
                className="rounded-lg border border-zinc-200 bg-white p-4"
                open={invalid >= 0 || tooMany || undefined}
              >
                <summary className="cursor-pointer font-semibold">{__('Advanced settings')}</summary>
                <label className="my-4 flex items-center justify-between">
                  {image ? __('Image decoding') : __('Video preload')}
                  <select
                    className={ADMIN_CONTROL_CLASS + ' max-w-40'}
                    disabled={locked}
                    value={String(values[choice])}
                    onChange={(e) => update(choice, e.target.value)}
                  >
                    {(image ? ['auto', 'async'] : ['auto', 'metadata', 'none']).map((v) => (
                      <option key={v} value={v}>
                        {labels[v]}
                      </option>
                    ))}
                  </select>
                </label>
                <label>
                  {__('Exclude media')}
                  <p className="text-xs text-zinc-600">
                    {__(
                      'One selector per line, up to 32. Use img, video, iframe, .class or #id. Excluded media keeps its original behavior.',
                    )}
                  </p>
                  <textarea
                    className={ADMIN_CONTROL_CLASS + ' mt-2 min-h-24 w-full'}
                    disabled={locked}
                    value={values.exclude.join('\n')}
                    onChange={(e) => update('exclude', e.target.value.split('\n'))}
                  />
                </label>
                {(invalid >= 0 || tooMany) && (
                  <AdminAlert tone="error">
                    {tooMany
                      ? __('Too many selectors.')
                      : __('Invalid selector on line {{line}}.', { line: invalid + 1 })}
                  </AdminAlert>
                )}
              </details>
            </div>
            <Preview image={image} values={values} />
          </div>
          {conflict && (
            <AdminAlert tone="warning">
              {__('Current settings')}
              <ul>
                {Object.entries(snapshot.settings)
                  .filter(([k, v]) => JSON.stringify(v) !== JSON.stringify(values[k]))
                  .map(([k, v]) => (
                    <li key={k}>
                      {controls[k]?.[0] ??
                        (k === 'exclude'
                          ? __('Exclude media')
                          : image
                            ? __('Image decoding')
                            : __('Video preload'))}{' '}
                      —{' '}
                      {Array.isArray(v)
                        ? v.join(', ') || __('None')
                        : typeof v === 'boolean'
                          ? v
                            ? __('On')
                            : __('Off')
                          : labels[v]}
                    </li>
                  ))}
              </ul>
              <AdminButton
                variant="secondary"
                onClick={() => {
                  edit({ ...draft, option_revision: snapshot.option_revision, revision: snapshot.revision });
                  setError('');
                }}
                disabled={locked}
              >
                {__('Keep my changes')}
              </AdminButton>
            </AdminAlert>
          )}
          <div className="sticky bottom-0 flex flex-wrap items-center gap-2 border-t border-zinc-200 bg-white py-3">
            <AdminButton
              variant="secondary"
              disabled={locked}
              onClick={async () => {
                if ((await confirm(__('Restore defaults for this tab?'))) && snapshot)
                  edit({
                    settings: snapshot.defaults,
                    option_revision: draft ? draft.option_revision : snapshot.option_revision,
                    revision: draft?.revision ?? snapshot.revision,
                  });
              }}
            >
              {__('Restore defaults')}
            </AdminButton>
            <span className="flex-1" />
            {draft && (
              <AdminButton
                variant="secondary"
                disabled={busy}
                onClick={() => {
                  edit();
                  setError('');
                }}
              >
                {__('Discard')}
              </AdminButton>
            )}
            <AdminButton
              disabled={locked || !draft || !!conflict || invalid >= 0 || tooMany}
              onClick={() => void run(true)}
            >
              {__('Save settings')}
            </AdminButton>
          </div>
        </>
      )}
    </div>
  );
}
function Preview({ image, values: v }: { image: boolean; values: MediaOptions }) {
  const { __ } = useI18n();
  return (
    <section className="rounded-lg border border-zinc-200 bg-white p-4 text-xs text-zinc-600">
      <h2 className="mb-4 flex justify-between text-sm font-semibold text-zinc-900">
        {__('Loading preview')}
        <span className="font-normal">{__('Example')}</span>
      </h2>
      <div className="mx-auto max-w-xs overflow-hidden rounded-lg border border-zinc-200 p-3">
        {[0, 1].map((n) => (
          <div key={n}>
            {n === 1 && (
              <div className="my-3 border-y border-dashed border-blue-300 bg-blue-50 text-center text-blue-700">
                {__('First screen')}
              </div>
            )}
            <div className="relative overflow-hidden rounded-md bg-blue-100">
              <svg viewBox="0 0 240 90" aria-hidden="true">
                <circle cx="175" cy="26" r="16" fill="#fef3c7" />
                <path d="M0 80L60 30 120 70 155 50 240 90H0Z" fill={n ? '#68b6a8' : '#80a4de'} />
                <path d="M0 66Q70 100 145 68T240 52V100H0Z" fill={n ? '#287a76' : '#395d9e'} />
              </svg>
              <span className="absolute left-2 top-2 rounded bg-white px-2 py-1">
                {n
                  ? (image ? v.lazy : v.video)
                    ? __('On scroll')
                    : __('Normal')
                  : image
                    ? v.hero
                      ? __('High priority')
                      : __('Normal')
                    : v.click
                      ? __('Click to play')
                      : __('Player loads')}
              </span>
            </div>
          </div>
        ))}
      </div>
      <p className="my-3">
        {image
          ? (v.webp ? __('WebP when smaller') : __('Original format')) +
            ' · ' +
            (v.responsive ? __('Responsive') : __('Default size'))
          : v.mobile
            ? __('Still image only')
            : v.background
              ? __('Load near the screen')
              : __('Load immediately')}
      </p>
      {image && v.smart !== undefined && <PriorityExample active={!!v.hero && !!v.smart} />}
      {!image && v.poster !== undefined && (
        <p className="mb-2">
          {v.video && v.poster && v.preload !== 'none'
            ? __('Poster loads near the screen.')
            : __('Browser handles the poster.')}
        </p>
      )}
      <p>{__('Applies to public pages. Individual block settings take priority.')}</p>
    </section>
  );
}

function PriorityExample({ active }: { active: boolean }) {
  const { __ } = useI18n();
  const [context, choose] = useState('card');
  const [override, change] = useState('auto');
  return (
    <div className="mb-3 space-y-2 rounded-md bg-zinc-50 p-3">
      <label className="block">
        {__('Example')}
        <select
          className={ADMIN_CONTROL_CLASS}
          value={context}
          onChange={(e) => {
            choose(e.target.value);
            change('auto');
          }}
        >
          <option value="card">{__('Featured card')}</option>
          <option value="slide">{__('First slide')}</option>
          <option value="product">{__('Product cover')}</option>
        </select>
      </label>
      <label className="block">
        {__('Studio override')}
        <select className={ADMIN_CONTROL_CLASS} value={override} onChange={(e) => change(e.target.value)}>
          <option value="auto">{__('Auto')}</option>
          <option value="high">{__('Eager · High')}</option>
          <option value="lazy">{__('Lazy')}</option>
        </select>
      </label>
      <output>
        {override === 'lazy' ? __('Lazy') : override === 'high' || active ? __('Eager · High') : __('Normal')}
      </output>
    </div>
  );
}
