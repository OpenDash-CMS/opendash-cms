import { useEffect, useRef, useState } from 'react';
import {
  getTemplateOverrides, resetTemplateOverride, type TypedTemplateOverride,
} from '../../api/builder.ts';
import { ApiClientError } from '../../api/client.ts';
import { getLocalTemplateLibrary, type LocalTemplateLibrary } from '../../api/sections.ts';
import { getStudioTemplateDocument } from '../../api/studio.ts';
import { useAdminConfirm } from '../../components/AdminConfirmProvider.tsx';
import {
  ADMIN_TOOLBAR_INPUT_CLASS, AdminAlert, AdminButton, AdminEmptyState, AdminPageHeader,
  AdminSubPanel, AdminTabPanel, AdminTabs, type AdminAlertTone,
} from '../../components/AdminPrimitives.tsx';
import { __, _x, useI18n } from '../../i18n/index.tsx';
import type { AuthUser } from '../../types.ts';

type LibraryTabId = 'theme' | 'overrides';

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
  const [overrides, setOverrides] = useState<TypedTemplateOverride[]>([]);
  const [loading, setLoading] = useState(false);
  const [applying, setApplying] = useState<string | null>(null);
  const [search, setSearch] = useState('');
  const [notice, setNotice] = useState<{ tone: AdminAlertTone; text: string } | null>(null);
  const [activeTab, setActiveTab] = useState<LibraryTabId>('theme');
  const requestSeq = useRef(0);
  const currentAccount = user?.id ?? null;
  const currentRole = user?.role ?? null;
  const matches = (text: string) => text.toLocaleLowerCase().includes(search.trim().toLocaleLowerCase());

  const loadLibrary = () => {
    if (currentRole !== 'admin' || !csrfToken) return;
    const seq = ++requestSeq.current;
    setLoading(true);
    Promise.all([getLocalTemplateLibrary(), getTemplateOverrides()])
      .then(([data, rows]) => {
        if (seq !== requestSeq.current) return;
        setCatalog(data);
        setOverrides(rows.items);
      })
      .catch(error => {
        if (seq !== requestSeq.current) return;
        setNotice({ tone: 'error', text: error instanceof Error ? error.message : __("Could not load the template library.") });
        onApiError(error, __("Could not load the template library."));
      })
      .finally(() => { if (seq === requestSeq.current) setLoading(false); });
  };

  useEffect(() => {
    requestSeq.current += 1;
    setCatalog(null);
    setOverrides([]);
    setApplying(null);
    setNotice(null);
    if (currentRole !== 'admin' || !csrfToken) return;
    loadLibrary();
    return () => { requestSeq.current += 1; };
  }, [currentAccount, currentRole, csrfToken, themeRevision]);

  const resetSiteOverride = async (item: TypedTemplateOverride) => {
    if (!user || user.role !== 'admin' || !csrfToken || applying) return;
    const seq = requestSeq.current;
    const key = item.canonical_target_key;
    if (!(await confirmActionMessage(__("Reset site template “{{value1}}” to the next theme/core source? The customized layout will be removed and cannot be recovered.", { value1: key })))) {
      return;
    }
    setApplying(key);
    try {
      const snapshot = await getStudioTemplateDocument(key, '');
      if (seq !== requestSeq.current) return;
      if (snapshot.override_id !== item.id || snapshot.version !== item.version) {
        setNotice({ tone: 'error', text: __("Conflict 412: the server version changed; reset canceled. Reopen and compare.") });
        return;
      }
      const result = await resetTemplateOverride(item.id, item.version, csrfToken, snapshot.source_token);
      if (seq !== requestSeq.current) return;
      setNotice({
        tone: 'success',
        text: __("Reset {{value1}}. Effective source: {{value2}}.", { value1: result.canonical_target_key, value2: result.next_effective_source.label }),
      });
      setOverrides(rows => rows.filter(row => row.id !== item.id));
      onApplied();
    } catch (error) {
      if (seq !== requestSeq.current) return;
      if (error instanceof ApiClientError && error.status === 412) {
        setNotice({ tone: 'error', text: __("Conflict 412: the server version changed; reset canceled. Reopen and compare.") });
      } else {
        setNotice({ tone: 'error', text: error instanceof Error ? error.message : __("Could not reset the site template override.") });
        onApiError(error, __("Could not reset the site template override."));
      }
    } finally { if (seq === requestSeq.current) setApplying(null); }
  };

  if (!user || user.role !== 'admin' || !csrfToken) return null;
  const filteredTemplates = catalog ? catalog.theme_templates.filter(item => matches(item.role)) : [];
  const filteredOverrides = overrides.filter(item => matches(item.canonical_target_key));

  return (
    <main className="min-w-0 space-y-5" data-testid="local-template-library">
      <AdminPageHeader
        eyebrow={`${__("Appearance")} / ${__("Template library")}`}
        title={__("Template library")}
        description={__("Active-theme template roles and site template overrides. Manage reusable content blocks in Patterns.")}
        actions={
          <>
            <AdminButton variant="secondary" size="sm" onClick={() => onNavigateHash('#/patterns')}>
              {__("Open Patterns Hub")}
            </AdminButton>
            <AdminButton variant="secondary" size="sm" loading={loading} disabled={Boolean(applying)} onClick={loadLibrary}>
              {__("Reload library")}
            </AdminButton>
          </>
        }
      />

      <input
        type="search"
        aria-label={__("Search template library")}
        placeholder={__("Search templates and overrides…")}
        value={search}
        onChange={event => setSearch(event.target.value)}
        className={ADMIN_TOOLBAR_INPUT_CLASS}
      />

      {loading && <p role="status" className="text-xs text-zinc-500">{__("Loading library…")}</p>}
      {notice && <AdminAlert tone={notice.tone}>{notice.text}</AdminAlert>}

      {catalog && (
        <>
          <AdminTabs
            tabs={[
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

          <AdminTabPanel active={activeTab === 'theme'} id="template-library-panel-theme" labelledBy="template-library-tab-theme">
            <section className="space-y-3" aria-label={__("Local theme templates")}>
              <AdminSubPanel className="flex flex-wrap items-center justify-between gap-2">
                <h3 className="text-base font-semibold text-zinc-950">{_x("Active theme templates", "feature.library")}</h3>
                <p className="text-xs text-zinc-600">
                  {__("Theme: {{theme}} · {{state}}", { theme: catalog.active_theme_id ?? _x("None", "feature.library"), state: catalog.theme_state })}
                </p>
              </AdminSubPanel>
              {filteredTemplates.length > 0 ? (
                <div className="space-y-2.5">
                  {filteredTemplates.map(item => (
                    <article key={item.role} className="flex min-w-0 flex-wrap items-center justify-between gap-3 rounded-xl border border-zinc-200 bg-white p-4">
                      <div className="min-w-0">
                        <strong className="text-sm font-semibold text-zinc-950">{item.role}</strong>
                        <p className="break-all text-xs text-zinc-500">{__("From the active theme")}</p>
                        {item.reason && (
                          <p className="mt-0.5 text-xs text-amber-800">
                            {item.reason === 'manage_typed_template_overrides'
                              ? __("Manage templates through typed targets and Template Overrides.")
                              : item.reason}
                          </p>
                        )}
                      </div>
                      <AdminButton
                        variant="secondary"
                        size="sm"
                        onClick={() => onNavigateHash(`#/studio/templates/${encodeURIComponent(item.role)}`)}
                      >
                        {__("Customize in Studio")}
                      </AdminButton>
                    </article>
                  ))}
                </div>
              ) : (
                <AdminEmptyState
                  action={search.trim() ? (
                    <AdminButton variant="secondary" size="sm" onClick={() => setSearch('')}>
                      {__("Reset search")}
                    </AdminButton>
                  ) : undefined}
                >
                  {catalog.theme_templates.length === 0
                    ? __("This theme does not provide templates for this library. Your saved patterns are preserved.")
                    : __("No theme templates match your search.")}
                </AdminEmptyState>
              )}
            </section>
          </AdminTabPanel>

          <AdminTabPanel active={activeTab === 'overrides'} id="template-library-panel-overrides" labelledBy="template-library-tab-overrides">
            <section className="space-y-3" aria-label={__("Site template overrides")}>
              <AdminSubPanel className="space-y-1">
                <h3 className="text-base font-semibold text-zinc-950">{__("Site template overrides ({{count}})", { count: overrides.length })}</h3>
                <p className="text-xs text-zinc-600">
                  {__("Your customized layouts replace the theme defaults. Reset a layout to return to the theme design without changing other layouts.")}
                </p>
              </AdminSubPanel>
              {filteredOverrides.length > 0 ? (
                <div className="space-y-2.5">
                  {filteredOverrides.map(item => (
                    <article key={item.id} className="flex min-w-0 flex-wrap items-center justify-between gap-3 rounded-xl border border-zinc-200 bg-white p-4">
                      <div className="min-w-0">
                        <strong className="break-all text-sm font-semibold text-zinc-950">{item.canonical_target_key}</strong>
                        <p className="text-xs text-zinc-600">
                          {__("Version v{{version}} · {{source}}", { version: item.version, source: item.effective_source?.label ?? __("Site override") })}
                        </p>
                        <p className="break-all text-xs text-zinc-500">
                          {__("Original theme: {{theme}}", { theme: item.base_theme_id ?? __("Default") })}
                        </p>
                      </div>
                      <AdminButton
                        variant="danger"
                        size="sm"
                        loading={applying === item.canonical_target_key}
                        disabled={Boolean(applying) || loading}
                        onClick={() => void resetSiteOverride(item)}
                      >
                        {applying === item.canonical_target_key ? __("Resetting…") : __("Reset override")}
                      </AdminButton>
                    </article>
                  ))}
                </div>
              ) : (
                <AdminEmptyState
                  action={search.trim() ? (
                    <AdminButton variant="secondary" size="sm" onClick={() => setSearch('')}>
                      {__("Reset search")}
                    </AdminButton>
                  ) : undefined}
                >
                  {overrides.length === 0
                    ? __("No customized layouts. The website uses its theme defaults.")
                    : __("No site template overrides match your search.")}
                </AdminEmptyState>
              )}
            </section>
          </AdminTabPanel>
        </>
      )}
    </main>
  );
}
