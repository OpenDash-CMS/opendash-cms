import { metadataLabel } from '../../i18n/metadata.ts';
import { useEffect, useState } from 'react';
import { __ } from '../../i18n/index.tsx';
import { useAdminConfirm } from '../../components/AdminConfirmProvider.tsx';
import { getSeoProfiles, saveSeoProfile, previewSeoProfile, type SeoProfile, type SeoProfiles } from '../../api/seoAuthoring.ts';
import { listContentTypes } from '../../api/content.ts';
import { listTaxonomyDefinitions } from '../../api/taxonomy.ts';
import { EMPTY_ADMIN_LOCALE_STATE, type AdminLocaleState } from '../../api/locales.ts';
import { RobotsFields } from './RobotsFields.tsx';
const blank = (locale: string, kind = 'site', key = ''): SeoProfile => ({ scope_kind: kind, scope_key: key, locale, title_template: null, description_template: null, include_in_sitemap: null, robots: {} });
export function MetadataDefaults({ csrfToken, onApiError, localeState = EMPTY_ADMIN_LOCALE_STATE, onDirtyChange, sitemapOnly = false }: { csrfToken: string | null; onApiError: (error: unknown) => void; localeState?: AdminLocaleState; onDirtyChange?: (dirty: boolean) => void; sitemapOnly?: boolean }) {
  const confirm = useAdminConfirm(); const [snapshot, setSnapshot] = useState<SeoProfiles | null>(null); const [profile, setProfile] = useState<SeoProfile>(blank(localeState.defaultLocale?.code ?? '')); const [baseline, setBaseline] = useState(''); const [types, setTypes] = useState<Array<{ key: string; label: string }>>([]); const [taxonomies, setTaxonomies] = useState<Array<{ key: string; label: string }>>([]); const [busy, setBusy] = useState(false); const [status, setStatus] = useState(''); const [sample, setSample] = useState(''); const [excerpt, setExcerpt] = useState(''); const [preview, setPreview] = useState<{ title: string | null; description: string | null; title_truncated: boolean; description_truncated: boolean } | null>(null);
  const dirty = baseline !== '' && JSON.stringify(profile) !== baseline;
  useEffect(() => { onDirtyChange?.(dirty); }, [dirty, onDirtyChange]);
  useEffect(() => { void Promise.all([listContentTypes(), listTaxonomyDefinitions()]).then(([types, taxa]) => { setTypes(types.filter(t => !['pattern', 'section'].includes(t.descriptor.key)).map(t => ({ key: t.descriptor.key, label: t.descriptor.label }))); setTaxonomies(taxa.map(t => ({ key: t.key, label: t.label }))); }).catch(onApiError); }, []);
  async function load(locale?: string) {
    setBusy(true); try { const value = await getSeoProfiles(locale); setSnapshot(value); const next = value.profiles.find(p => p.scope_kind === profile.scope_kind && p.scope_key === profile.scope_key) ?? blank(value.locale, profile.scope_kind, profile.scope_key); setProfile(next); setBaseline(JSON.stringify(next)); setStatus(''); } catch (e) { onApiError(e); } finally { setBusy(false); }
  }
  useEffect(() => { void load(localeState.defaultLocale?.code); }, [localeState.defaultLocale?.code]);
  async function select(kind: string, key: string, locale = profile.locale) {
    if (dirty && !await confirm(__('Discard unsaved changes?'))) return;
    if (locale !== profile.locale) { setBusy(true); try { const value = await getSeoProfiles(locale); setSnapshot(value); const next = value.profiles.find(p => p.scope_kind === kind && p.scope_key === key) ?? blank(value.locale, kind, key); setProfile(next); setBaseline(JSON.stringify(next)); } catch (e) { onApiError(e); } finally { setBusy(false); } }
    else { const next = snapshot?.profiles.find(p => p.scope_kind === kind && p.scope_key === key) ?? blank(locale, kind, key); setProfile(next); setBaseline(JSON.stringify(next)); }
    setPreview(null); setStatus('');
  }
  async function save(remove = false) {
    if (!csrfToken || !snapshot) return; setBusy(true);
    try { const next = await saveSeoProfile(profile, snapshot.settings_version, csrfToken, remove); setSnapshot(next); const saved = next.profiles.find(p => p.scope_kind === profile.scope_kind && p.scope_key === profile.scope_key) ?? blank(next.locale, profile.scope_kind, profile.scope_key); setProfile(saved); setBaseline(JSON.stringify(saved)); setStatus(__('Metadata defaults saved.')); }
    catch (e) { setStatus(__('Settings changed or could not be saved. Your draft has been retained.')); onApiError(e); } finally { setBusy(false); }
  }
  const options = profile.scope_kind === 'taxonomy' ? taxonomies : types;
  return <fieldset disabled={busy}><section className="max-w-3xl space-y-4" aria-label={sitemapOnly ? __('Sitemap inclusion') : __('Metadata defaults')}>
    <h2 className="font-semibold">{sitemapOnly ? __('Sitemap inclusion') : __('Metadata defaults')}</h2>
    <p className="text-sm text-zinc-600">{__('Defaults are inherited. Existing manual metadata remains unchanged.')}</p>
    <div className="flex flex-wrap gap-3"><label>{__('Locale')}<select className="ml-2 rounded border p-2" value={profile.locale} disabled={busy} onChange={e => void select(profile.scope_kind, profile.scope_key, e.target.value)}>{localeState.allLocales.map(l => <option key={l.code} value={l.code}>{metadataLabel(l, 'label', l.label)}</option>)}</select></label>
      <label>{__('Scope')}<select className="ml-2 rounded border p-2" value={profile.scope_kind} disabled={busy} onChange={e => { const kind = e.target.value; void select(kind, ['site', 'home'].includes(kind) ? '' : (kind === 'taxonomy' ? taxonomies[0]?.key : types[0]?.key) ?? ''); }}><option value="site">{__('Site')}</option><option value="home">{__('Homepage')}</option><option value="cpt_single">{__('Content single')}</option><option value="cpt_archive">{__('Content archive')}</option><option value="taxonomy">{__('Taxonomy')}</option></select></label>
      {!['site', 'home'].includes(profile.scope_kind) && <select aria-label={__('Content type or taxonomy')} disabled={busy} className="rounded border p-2" value={profile.scope_key} onChange={e => void select(profile.scope_kind, e.target.value)}>{options.map(v => <option key={v.key} value={v.key}>{metadataLabel(v, 'label', v.label)}</option>)}</select>}
    </div>
    {!sitemapOnly && <>
      <label className="block text-sm">{__('Title template')}<input className="mt-1 w-full rounded border p-2" maxLength={512} value={profile.title_template ?? ''} onChange={e => setProfile(p => ({ ...p, title_template: e.target.value || null }))} /></label>
      <label className="block text-sm">{__('Description template')}<textarea className="mt-1 w-full rounded border p-2" maxLength={512} value={profile.description_template ?? ''} onChange={e => setProfile(p => ({ ...p, description_template: e.target.value || null }))} /></label>
      <p className="text-xs">{'{title}, {site_name}, {excerpt}, {type_name}, {page}'}{profile.scope_kind === 'taxonomy' ? ', {term_name}' : ''}</p>
      <RobotsFields value={profile.robots} includeNoindex onChange={robots => setProfile(p => ({ ...p, robots }))} />
      <details><summary>{__('Preview with sample content')}</summary><div className="mt-2 space-y-2"><input aria-label={__('Sample title')} className="w-full rounded border p-2" value={sample} onChange={e => setSample(e.target.value)} /><textarea aria-label={__('Sample excerpt')} className="w-full rounded border p-2" value={excerpt} onChange={e => setExcerpt(e.target.value)} /><button type="button" disabled={!csrfToken || busy} onClick={async () => { if (!csrfToken) return; try { setPreview(await previewSeoProfile(profile, sample, excerpt, csrfToken)); } catch (e) { onApiError(e); } }}>{__('Preview')}</button>{preview && <div className="rounded border p-3"><p className="text-lg text-blue-700">{metadataLabel(preview, 'title', preview.title)}</p><p>{metadataLabel(preview, 'description', preview.description)}</p>{(preview.title_truncated || preview.description_truncated) && <p role="status" className="text-amber-800">{__("Expanded metadata was shortened to the title or description limit.")}</p>}</div>}</div></details>
    </>}
    <label className="block">{__('Include in sitemap')}<select className="ml-2 rounded border p-2" value={profile.include_in_sitemap === null ? '' : String(profile.include_in_sitemap)} onChange={e => setProfile(p => ({ ...p, include_in_sitemap: e.target.value === '' ? null : e.target.value === 'true' }))}><option value="">{__('Use default')}</option><option value="true">{__('Include')}</option><option value="false">{__('Exclude')}</option></select></label>
    <p className="text-xs">{__('Sitemap inclusion never overrides publication, privacy, canonical or noindex restrictions.')}</p>
    {status && <p role="status">{status}</p>}
    <div className="flex gap-3"><button type="button" disabled={busy || !csrfToken || !dirty} onClick={() => void save()}>{__('Save defaults')}</button><button type="button" disabled={busy || !csrfToken} onClick={async () => { if (await confirm(__('Delete this profile and inherit defaults?'))) await save(true); }}>{__('Use inherited defaults')}</button><button type="button" disabled={busy} onClick={async () => { if (!dirty || await confirm(__('Discard unsaved changes?'))) await load(profile.locale); }}>{__('Reload')}</button></div>
  </section></fieldset>;
}
