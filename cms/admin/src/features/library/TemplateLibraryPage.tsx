import { metadataLabel } from '../../i18n/metadata.ts';
import { getStudioTemplateDocument } from '../../api/studio.ts';
import { useAdminConfirm } from '../../components/AdminConfirmProvider.tsx';
import { __, _x, useI18n } from '../../i18n/index.tsx';
import { useEffect, useRef, useState } from 'react';
import type { AuthUser } from '../../types.ts';
import { ApiClientError } from '../../api/client.ts';
import {
  getTemplateOverrides, resetTemplateOverride, type TypedTemplateOverride,
} from '../../api/builder.ts';
import { getLocalTemplateLibrary, type LocalTemplateLibrary } from '../../api/sections.ts';
import { listPatterns, type PatternRecord } from '../../api/patterns.ts';
import { AdminAlert, AdminButton, AdminTabPanel, AdminTabs } from '../../components/AdminPrimitives.tsx';
type LibraryTabId = 'patterns' | 'theme' | 'overrides';

interface Props {
  user: AuthUser | null;
  csrfToken: string | null;
  themeRevision: number;
  onNavigateHash: (hash: string) => void;
  onApiError: (cause: unknown, fallback: string) => void;
  onApplied: () => void;
}

export function TemplateLibraryPage({ user, csrfToken, themeRevision, onNavigateHash, onApiError, onApplied }: Props) {
  const confirmActionMessage = useAdminConfirm();
  useI18n();
  const [catalog, setCatalog] = useState<LocalTemplateLibrary | null>(null);
  const [patterns, setPatterns] = useState<PatternRecord[]>([]);
  const [overrides, setOverrides] = useState<TypedTemplateOverride[]>([]);
  const [loading, setLoading] = useState(false);
  const [applying, setApplying] = useState<string | null>(null);
  const [search, setSearch] = useState('');
  const matches = (text: string) => text.toLocaleLowerCase().includes(search.trim().toLocaleLowerCase());
  const [notice, setNotice] = useState('');
  const [activeTab, setActiveTab] = useState<LibraryTabId>('patterns');
  const requestSeq = useRef(0);
  const currentAccount = user?.id ?? null;
  const currentRole = user?.role ?? null;

  const refresh = () => {
    if (currentRole !== 'admin' || !csrfToken) return;
    const seq = ++requestSeq.current;
    setLoading(true);
    Promise.all([getLocalTemplateLibrary(), getTemplateOverrides(), listPatterns()]).then(([data, rows, patternList]) => {
      if (seq === requestSeq.current) {
        setCatalog(data);
        setOverrides(rows.items);
        setPatterns(patternList.items);
      }
    }).catch(error => {
      if (seq === requestSeq.current) onApiError(error, __("Could not load the template library."));
    }).finally(() => { if (seq === requestSeq.current) setLoading(false); });
  };

  useEffect(() => {
    requestSeq.current += 1;
    setCatalog(null);
    setPatterns([]);
    setOverrides([]);
    setApplying(null);
    if (currentRole !== 'admin' || !csrfToken) return;
    const seq = ++requestSeq.current;
    setLoading(true);
    Promise.all([getLocalTemplateLibrary(), getTemplateOverrides(), listPatterns()]).then(([data, rows, patternList]) => {
      if (seq === requestSeq.current) {
        setCatalog(data);
        setOverrides(rows.items);
        setPatterns(patternList.items);
      }
    }).catch(error => {
      if (seq === requestSeq.current) onApiError(error, __("Could not load the template library."));
    }).finally(() => { if (seq === requestSeq.current) setLoading(false); });
    return () => { requestSeq.current += 1; };
  }, [currentAccount, currentRole, csrfToken, themeRevision]);

  // Only reset the confirmed site-owned row. Never translate a theme role into
  // a global write: the typed row ID and If-Match make the operation specific
  // and protect another editor's concurrent modifications.
  const resetSiteOverride = async (item: TypedTemplateOverride) => {
    if (!user || user.role !== 'admin' || !csrfToken || applying) return;
    const seq = requestSeq.current;
    const key = item.canonical_target_key;
    if (!(await confirmActionMessage(__("Reset site template “{{value1}}” to the next theme/core source? The customized layout will be removed and cannot be recovered.", { value1: key })))) return;
    setApplying(key);
    try {
      const snapshot = await getStudioTemplateDocument(key, '');
      if (seq !== requestSeq.current) return;
      if (snapshot.override_id !== item.id || snapshot.version !== item.version) {
        setNotice(__("Conflict 412: the server version changed; reset canceled. Reopen and compare."));
        return;
      }
      const result = await resetTemplateOverride(item.id, item.version, csrfToken, snapshot.source_token);
      if (seq !== requestSeq.current) return;
      setNotice(__("Reset {{value1}}. Effective source: {{value2}}.", { value1: result.canonical_target_key, value2: result.next_effective_source.label }));
      setOverrides(rows => rows.filter(row => row.id !== item.id));
      onApplied();
    } catch (error) {
      if (seq !== requestSeq.current) return;
      if (error instanceof ApiClientError && error.status === 412) {
        setNotice(__("Conflict 412: the server version changed; reset canceled. Reopen and compare."));
      } else onApiError(error, __("Could not reset the site template override."));
    } finally { if (seq === requestSeq.current) setApplying(null); }
  };

  if (!user || user.role !== 'admin' || !csrfToken) return null;
  return <main className="od-admin-card min-w-0 space-y-5" data-testid="local-template-library">
    <header className="flex flex-wrap items-center justify-between gap-3">
      <div>
        <p className="text-xs font-semibold uppercase tracking-widest text-od-accent">{__("Appearance")} / {__("Template library")}</p>
        <h2 className="mt-1 text-2xl font-bold tracking-tight text-zinc-950">{__("Local template library")}</h2>
        <p className="mt-1 text-sm text-zinc-600">{__("Shared site patterns and template roles of the active theme.")}</p>
      </div>
      <AdminButton variant="secondary" size="sm" loading={loading} disabled={!!applying} onClick={refresh}>{__("Reload library")}</AdminButton>
    </header>
    <input type="search" aria-label={__('Search template library')} placeholder={__('Search templates and patterns…')} value={search} onChange={event => setSearch(event.target.value)} className="h-9 w-full rounded-md border border-zinc-300 bg-white px-3 text-sm text-zinc-900 focus-visible:outline-2 focus-visible:outline-od-accent" />
    {loading && <p role="status" className="text-xs text-zinc-500">{__("Loading library…")}</p>}
    {notice && <AdminAlert tone="info">{notice}</AdminAlert>}
    {catalog && <>
      <AdminTabs
        tabs={[
          { id: 'patterns', label: __("Synced patterns"), badge: patterns.length },
          { id: 'theme', label: __("Theme templates"), badge: catalog.theme_templates.length },
          { id: 'overrides', label: __("Site overrides"), badge: overrides.length },
        ]}
        activeId={activeTab}
        onChange={setActiveTab}
        ariaLabel={__("Template library sections")}
        testId="template-library-tabs"
        idPrefix="template-library"
        wrap
      />
      <AdminTabPanel
        active={activeTab === 'patterns'}
        id="template-library-panel-patterns"
        labelledBy="template-library-tab-patterns"
      >
        <section className="space-y-3" aria-label={__("Local patterns")}>
          <h3 className="text-base font-semibold text-zinc-950">{__("Synced patterns ({{count}})", { count: patterns.length })}</h3>
          <p className="text-sm text-zinc-600">{__("Add a Reusable Pattern block from Visual Builder and choose a pattern. Editing the original updates every reference.")}</p>
          {patterns.length > 0 && <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
            {patterns.filter(item => matches(item.title)).map(item => <article key={item.id} className="min-w-0 rounded-xl border border-zinc-200 bg-zinc-50/40 p-3.5">
              <h4 className="break-words text-sm font-semibold text-zinc-950">{metadataLabel(item, 'title', item.title)}</h4>
              <p className="mt-1 break-words text-xs text-zinc-500">
                {__("#{{id}} · {{slug}} · {{count}} content references", { id: item.id, slug: item.slug, count: item.referencing_count })}
              </p>
              <div className="mt-3">
                <AdminButton variant="secondary" size="sm" onClick={() => onNavigateHash(`#/patterns/${item.id}/edit`)}>{__("Open pattern")}</AdminButton>
              </div>
            </article>)}
          </div>}
          {!patterns.length && <p className="rounded-xl border border-dashed border-zinc-300 bg-zinc-50/40 p-6 text-center text-sm text-zinc-500">{__("No synced patterns.")}</p>}
          <AdminButton variant="primary" size="md" onClick={() => onNavigateHash('#/patterns/new')}>{_x("Create pattern", "feature.library")}</AdminButton>
        </section>
      </AdminTabPanel>
      <AdminTabPanel
        active={activeTab === 'theme'}
        id="template-library-panel-theme"
        labelledBy="template-library-tab-theme"
      >
        <section className="space-y-3" aria-label={__("Local theme templates")}>
          <h3 className="text-base font-semibold text-zinc-950">{_x("Active theme templates", "feature.library")}</h3>
          <p className="text-sm text-zinc-600">
            {__("Theme: {{theme}} · {{state}}", { theme: catalog.active_theme_id ?? _x("None", "feature.library"), state: catalog.theme_state })}
          </p>
          {catalog.theme_templates.length > 0 && <div className="space-y-2.5">
            {catalog.theme_templates.filter(item => matches(item.role)).map(item => <article key={item.role} className="flex min-w-0 flex-wrap items-center justify-between gap-3 rounded-xl border border-zinc-200 bg-zinc-50/40 p-3.5">
              <div className="min-w-0"><strong className="text-sm font-semibold text-zinc-950">{item.role}</strong>
                <p className="break-all text-xs text-zinc-500">
                  {__("From the active theme")}
                </p>
                {item.reason && <p className="mt-0.5 text-xs text-amber-800">{item.reason === "manage_typed_template_overrides" ? __("Manage templates through typed targets and Template Overrides.") : item.reason}</p>}
              </div>
              <AdminButton
                variant="secondary"
                size="sm"
                onClick={() => onNavigateHash(`#/studio/templates/${encodeURIComponent(item.role)}`)}
              >
                {__("Customize in Studio")}
              </AdminButton>
            </article>)}
          </div>}
          {!catalog.theme_templates.length && <p className="rounded-xl border border-dashed border-zinc-300 bg-zinc-50/40 p-6 text-center text-sm text-zinc-500">{__("This theme does not provide templates for this library. Your saved patterns are preserved.")}</p>}
        </section>
      </AdminTabPanel>
      <AdminTabPanel
        active={activeTab === 'overrides'}
        id="template-library-panel-overrides"
        labelledBy="template-library-tab-overrides"
      >
        <section className="space-y-3" aria-label={__("Site template overrides")}>
          <h3 className="text-base font-semibold text-zinc-950">{__("Site template overrides ({{count}})", { count: overrides.length })}</h3>
          <p className="text-sm text-zinc-600">{__("Your customized layouts replace the theme defaults. Reset a layout to return to the theme design without changing other layouts.")}</p>
          {overrides.length > 0 && <div className="space-y-2.5">
            {overrides.filter(item => matches(item.canonical_target_key)).map(item => <article key={item.id} className="flex min-w-0 flex-wrap items-center justify-between gap-3 rounded-xl border border-zinc-200 bg-zinc-50/40 p-3.5">
              <div className="min-w-0">
                <strong className="break-all text-sm font-semibold text-zinc-950">{item.canonical_target_key}</strong>
                <p className="text-xs text-zinc-600">
                  {__("Version v{{version}} · {{source}}", { version: item.version, source: item.effective_source?.label ?? __("Site override") })}
                </p>
                <p className="break-all text-xs text-zinc-500">
                  {__("Original theme: {{theme}}", { theme: item.base_theme_id ?? __("Default") })}
                </p>
              </div>
              <AdminButton variant="danger" size="sm" loading={applying === item.canonical_target_key} disabled={!!applying || loading} onClick={() => void resetSiteOverride(item)}>
                {applying === item.canonical_target_key ? __("Resetting…") : __("Reset override")}
              </AdminButton>
            </article>)}
          </div>}
          {!overrides.length && <p className="rounded-xl border border-dashed border-zinc-300 bg-zinc-50/40 p-6 text-center text-sm text-zinc-500">{__("No customized layouts. The website uses its theme defaults.")}</p>}
        </section>
      </AdminTabPanel>
    </>}
  </main>;
}
