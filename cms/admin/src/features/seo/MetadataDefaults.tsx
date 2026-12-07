import { useCallback, useEffect, useState } from 'react';
import { listContentTypes } from '../../api/content.ts';
import {
  EMPTY_ADMIN_LOCALE_STATE,
  type AdminLocaleState,
} from '../../api/locales.ts';
import {
  getSeoProfiles,
  previewSeoProfile,
  saveSeoProfile,
  type SeoProfile,
  type SeoProfiles,
} from '../../api/seoAuthoring.ts';
import { listTaxonomyDefinitions } from '../../api/taxonomy.ts';
import { useAdminConfirm } from '../../components/AdminConfirmProvider.tsx';
import {
  ADMIN_CONTROL_CLASS,
  AdminAlert,
  AdminButton,
} from '../../components/AdminPrimitives.tsx';
import { useAdminSaveShortcut } from '../../components/useAdminSaveShortcut.ts';
import { __ } from '../../i18n/index.tsx';
import { metadataLabel } from '../../i18n/metadata.ts';
import { RobotsFields } from './RobotsFields.tsx';

const blank = (locale: string, kind = 'site', key = ''): SeoProfile => ({
  scope_kind: kind,
  scope_key: key,
  locale,
  title_template: null,
  description_template: null,
  include_in_sitemap: null,
  robots: {},
});

export function MetadataDefaults({
  csrfToken,
  onApiError,
  localeState = EMPTY_ADMIN_LOCALE_STATE,
  onDirtyChange,
  sitemapOnly = false,
  active = true,
}: {
  csrfToken: string | null;
  onApiError: (error: unknown) => void;
  localeState?: AdminLocaleState;
  onDirtyChange?: (dirty: boolean) => void;
  sitemapOnly?: boolean;
  active?: boolean;
}) {
  const confirm = useAdminConfirm();
  const [snapshot, setSnapshot] = useState<SeoProfiles | null>(null);
  const [profile, setProfile] = useState<SeoProfile>(blank(localeState.defaultLocale?.code ?? ''));
  const [baseline, setBaseline] = useState('');
  const [types, setTypes] = useState<Array<{ key: string; label: string }>>([]);
  const [taxonomies, setTaxonomies] = useState<Array<{ key: string; label: string }>>([]);
  const [busy, setBusy] = useState(false);
  const [status, setStatus] = useState('');
  const [statusTone, setStatusTone] = useState<'success' | 'error'>('success');
  const [sample, setSample] = useState('');
  const [excerpt, setExcerpt] = useState('');
  const [preview, setPreview] = useState<{
    title: string | null;
    description: string | null;
    title_truncated: boolean;
    description_truncated: boolean;
  } | null>(null);

  const dirty = baseline !== '' && JSON.stringify(profile) !== baseline;
  useEffect(() => { onDirtyChange?.(dirty); }, [dirty, onDirtyChange]);
  useEffect(() => () => { onDirtyChange?.(false); }, [onDirtyChange]);

  useEffect(() => {
    void Promise.all([listContentTypes(), listTaxonomyDefinitions()]).then(([nextTypes, nextTaxa]) => {
      setTypes(
        nextTypes
          .filter((t) => !['pattern', 'section'].includes(t.descriptor.key))
          .map((t) => ({ key: t.descriptor.key, label: t.descriptor.label })),
      );
      setTaxonomies(nextTaxa.map((t) => ({ key: t.key, label: t.label })));
    }).catch(onApiError);
  }, []);

  async function load(locale?: string) {
    setBusy(true);
    try {
      const value = await getSeoProfiles(locale);
      setSnapshot(value);
      const next =
        value.profiles.find(
          (p) => p.scope_kind === profile.scope_kind && p.scope_key === profile.scope_key,
        ) ?? blank(value.locale, profile.scope_kind, profile.scope_key);
      setProfile(next);
      setBaseline(JSON.stringify(next));
      setStatus('');
    } catch (e) {
      onApiError(e);
    } finally {
      setBusy(false);
    }
  }

  useEffect(() => {
    void load(localeState.defaultLocale?.code);
  }, [localeState.defaultLocale?.code]);

  async function select(kind: string, key: string, locale = profile.locale) {
    if (dirty && !(await confirm(__('Discard unsaved changes?')))) return;
    if (locale !== profile.locale) {
      setBusy(true);
      try {
        const value = await getSeoProfiles(locale);
        setSnapshot(value);
        const next =
          value.profiles.find((p) => p.scope_kind === kind && p.scope_key === key) ??
          blank(value.locale, kind, key);
        setProfile(next);
        setBaseline(JSON.stringify(next));
      } catch (e) {
        onApiError(e);
      } finally {
        setBusy(false);
      }
    } else {
      const next =
        snapshot?.profiles.find((p) => p.scope_kind === kind && p.scope_key === key) ??
        blank(locale, kind, key);
      setProfile(next);
      setBaseline(JSON.stringify(next));
    }
    setPreview(null);
    setStatus('');
  }

  const save = useCallback(
    async (remove = false) => {
      if (!csrfToken || !snapshot || busy) return;
      setBusy(true);
      try {
        const next = await saveSeoProfile(profile, snapshot.settings_version, csrfToken, remove);
        setSnapshot(next);
        const saved =
          next.profiles.find(
            (p) => p.scope_kind === profile.scope_kind && p.scope_key === profile.scope_key,
          ) ?? blank(next.locale, profile.scope_kind, profile.scope_key);
        setProfile(saved);
        setBaseline(JSON.stringify(saved));
        setStatusTone('success');
        setStatus(__('Metadata defaults saved.'));
      } catch (e) {
        setStatusTone('error');
        setStatus(__('Settings changed or could not be saved. Your draft has been retained.'));
        onApiError(e);
      } finally {
        setBusy(false);
      }
    },
    [busy, csrfToken, onApiError, profile, snapshot],
  );

  const handleDiscard = async () => {
    if (!dirty || !baseline || busy) return;
    if (!(await confirm(__('Discard unsaved changes?')))) return;
    try {
      setProfile(JSON.parse(baseline) as SeoProfile);
    } catch {
      await load(profile.locale);
    }
    setPreview(null);
    setStatus('');
  };

  useAdminSaveShortcut(
    Boolean(active && !sitemapOnly && dirty && !busy && csrfToken && snapshot),
    () => { void save(); },
  );

  const options = profile.scope_kind === 'taxonomy' ? taxonomies : types;
  return (
    <fieldset disabled={busy} className="m-0 min-w-0 border-0 p-0">
      <section className="w-full max-w-3xl space-y-4" aria-label={sitemapOnly ? __('Sitemap inclusion') : __('Metadata defaults')}>
        <div>
          <h3 className="text-base font-semibold text-zinc-950">
            {sitemapOnly ? __('Sitemap inclusion') : __('Metadata defaults')}
          </h3>
          <p className="mt-0.5 text-sm text-zinc-600">
            {__('Defaults are inherited. Existing manual metadata remains unchanged.')}
          </p>
        </div>
        <div className="grid gap-3 sm:grid-cols-3">
          <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
            <span>{__('Locale')}</span>
            <select
              className={ADMIN_CONTROL_CLASS}
              value={profile.locale}
              disabled={busy}
              onChange={(e) => void select(profile.scope_kind, profile.scope_key, e.target.value)}
            >
              {localeState.allLocales.map((l) => (
                <option key={l.code} value={l.code}>{metadataLabel(l, 'label', l.label)}</option>
              ))}
            </select>
          </label>
          <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
            <span>{__('Scope')}</span>
            <select
              className={ADMIN_CONTROL_CLASS}
              value={profile.scope_kind}
              disabled={busy}
              onChange={(e) => {
                const kind = e.target.value;
                void select(
                  kind,
                  ['site', 'home'].includes(kind)
                    ? ''
                    : (kind === 'taxonomy' ? taxonomies[0]?.key : types[0]?.key) ?? '',
                );
              }}
            >
              <option value="site">{__('Site')}</option>
              <option value="home">{__('Homepage')}</option>
              <option value="cpt_single">{__('Content single')}</option>
              <option value="cpt_archive">{__('Content archive')}</option>
              <option value="taxonomy">{__('Taxonomy')}</option>
            </select>
          </label>
          {!['site', 'home'].includes(profile.scope_kind) && (
            <div className="flex flex-col justify-end">
              <select
                aria-label={__('Content type or taxonomy')}
                disabled={busy}
                className={ADMIN_CONTROL_CLASS}
                value={profile.scope_key}
                onChange={(e) => void select(profile.scope_kind, e.target.value)}
              >
                {options.map((v) => (
                  <option key={v.key} value={v.key}>{metadataLabel(v, 'label', v.label)}</option>
                ))}
              </select>
            </div>
          )}
        </div>
        {!sitemapOnly && (
          <>
            <label className="block text-xs font-medium text-zinc-700">
              <span>{__('Title template')}</span>
              <input
                className={`${ADMIN_CONTROL_CLASS} mt-1`}
                maxLength={512}
                value={profile.title_template ?? ''}
                onChange={(e) => setProfile((p) => ({ ...p, title_template: e.target.value || null }))}
              />
            </label>
            <label className="block text-xs font-medium text-zinc-700">
              <span>{__('Description template')}</span>
              <textarea
                rows={2}
                className="mt-1 w-full rounded-md border border-zinc-300 bg-white px-3 py-2 text-sm text-zinc-900 focus-visible:outline-2 focus-visible:outline-od-accent disabled:opacity-50"
                maxLength={512}
                value={profile.description_template ?? ''}
                onChange={(e) => setProfile((p) => ({ ...p, description_template: e.target.value || null }))}
              />
            </label>
            <p className="rounded-md border border-zinc-200 bg-zinc-50 px-2.5 py-1.5 font-mono text-xs text-zinc-600">
              {'{title}, {site_name}, {excerpt}, {type_name}, {page}'}
              {profile.scope_kind === 'taxonomy' ? ', {term_name}' : ''}
            </p>
            <RobotsFields
              value={profile.robots}
              includeNoindex
              onChange={(robots) => setProfile((p) => ({ ...p, robots }))}
            />
            <details className="rounded-xl border border-zinc-200 bg-zinc-50/50 p-3.5">
              <summary className="cursor-pointer text-xs font-semibold text-zinc-800">
                {__('Preview with sample content')}
              </summary>
              <div className="mt-3 space-y-2.5">
                <input
                  aria-label={__('Sample title')}
                  className={ADMIN_CONTROL_CLASS}
                  value={sample}
                  onChange={(e) => setSample(e.target.value)}
                />
                <textarea
                  aria-label={__('Sample excerpt')}
                  rows={2}
                  className="w-full rounded-md border border-zinc-300 bg-white px-3 py-2 text-sm text-zinc-900 focus-visible:outline-2 focus-visible:outline-od-accent"
                  value={excerpt}
                  onChange={(e) => setExcerpt(e.target.value)}
                />
                <AdminButton
                  type="button"
                  variant="secondary"
                  size="sm"
                  disabled={!csrfToken || busy}
                  onClick={async () => {
                    if (!csrfToken) return;
                    try {
                      setPreview(await previewSeoProfile(profile, sample, excerpt, csrfToken));
                    } catch (e) {
                      onApiError(e);
                    }
                  }}
                >
                  {__('Preview')}
                </AdminButton>
                {preview && (
                  <div className="space-y-1 rounded-lg border border-zinc-200 bg-white p-3">
                    <p className="text-lg font-medium text-od-accent">{metadataLabel(preview, 'title', preview.title)}</p>
                    <p className="text-sm text-zinc-600">{metadataLabel(preview, 'description', preview.description)}</p>
                    {(preview.title_truncated || preview.description_truncated) && (
                      <p role="status" className="text-xs text-amber-800">
                        {__('Expanded metadata was shortened to the title or description limit.')}
                      </p>
                    )}
                  </div>
                )}
              </div>
            </details>
          </>
        )}
        <label className="flex max-w-xs flex-col gap-1 text-xs font-medium text-zinc-700">
          <span>{__('Include in sitemap')}</span>
          <select
            className={ADMIN_CONTROL_CLASS}
            value={profile.include_in_sitemap === null ? '' : String(profile.include_in_sitemap)}
            onChange={(e) =>
              setProfile((p) => ({
                ...p,
                include_in_sitemap: e.target.value === '' ? null : e.target.value === 'true',
              }))
            }
          >
            <option value="">{__('Use default')}</option>
            <option value="true">{__('Include')}</option>
            <option value="false">{__('Exclude')}</option>
          </select>
        </label>
        <p className="text-xs text-zinc-500">
          {__('Sitemap inclusion never overrides publication, privacy, canonical or noindex restrictions.')}
        </p>
        {status && <AdminAlert tone={statusTone}>{status}</AdminAlert>}
        <div className="flex flex-wrap gap-2">
          <AdminButton
            type="button"
            variant="primary"
            size="md"
            loading={busy}
            disabled={!csrfToken || !dirty}
            onClick={() => void save()}
          >
            {__('Save defaults')}
          </AdminButton>
          <AdminButton
            type="button"
            variant="secondary"
            size="md"
            disabled={busy || !dirty}
            data-testid="metadata-defaults-discard-btn"
            onClick={() => void handleDiscard()}
          >
            {__('Discard changes')}
          </AdminButton>
          <AdminButton
            type="button"
            variant="secondary"
            size="md"
            disabled={busy || !csrfToken}
            onClick={async () => {
              if (await confirm(__('Delete this profile and inherit defaults?'))) await save(true);
            }}
          >
            {__('Use inherited defaults')}
          </AdminButton>
          <AdminButton
            type="button"
            variant="secondary"
            size="md"
            disabled={busy}
            onClick={async () => {
              if (!dirty || (await confirm(__('Discard unsaved changes?')))) await load(profile.locale);
            }}
          >
            {__('Reload')}
          </AdminButton>
        </div>
      </section>
    </fieldset>
  );
}
