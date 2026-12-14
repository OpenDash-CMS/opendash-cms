import {ThemeWizard} from './ThemeWizard.tsx';
import {ThemeQuality} from './ThemeQuality.tsx';
import React, { useEffect, useRef, useState } from 'react';
import { ApiClientError } from '../../api/client.ts';
import {
  activateThemeRevision,
  getThemes,
  installTheme,
  isV1ThemeInstall,
  type ThemeOptionCompatWarning,
  type ThemesSummary,
} from '../../api/themes.ts';
import {
  ADMIN_CHECKBOX_CLASS,
  AdminAlert,
  AdminButton,
  AdminPageHeader,
  AdminSubPanel,
  AdminTabPanel,
  AdminTabs,
} from '../../components/AdminPrimitives.tsx';
import { UploadFileButton } from '../../components/UploadFileButton.tsx';
import { useI18n } from '../../i18n/index.tsx';
import { InstalledThemesTab } from './InstalledThemesTab.tsx';
import { ThemeOptionsAndFunctionsTab } from './ThemeOptionsAndFunctionsTab.tsx';
import { ThemeBlueprintImportSection } from './ThemeBlueprintImportSection.tsx';
import { ThemeTemplateOverridesTab } from './ThemeTemplateOverridesTab.tsx';

export type ThemesWorkspaceTab = 'installed' | 'options' | 'import' | 'overrides';

function normalizeThemesTab(tab?: string): ThemesWorkspaceTab {
  if (tab === 'options' || tab === 'import' || tab === 'overrides') return tab;
  return 'installed';
}

interface Props {
  guard: import('../../shell/useAdminDirtyNavigation.ts').ThemeGuard;
  owner: string;
  admin: boolean;
  mode?: 'list' | 'install';
  initialTab?: string;
  csrfToken: string | null;
  devTheme?: string | null;
  themeRevision?: number;
  onApiError: (error: unknown, fallback: string) => void;
  onInstalled: () => void;
  onActivated: () => void;
  onBlueprintApplied?: () => void;
  onTemplateOverrideReset?: () => void;
  onNavigateHash?: (hash: string) => void;
}

export const ThemesPanel: React.FC<Props> = ({
  owner, admin, guard,
  mode = 'list',
  initialTab,
  csrfToken,
  devTheme = null,
  themeRevision = 0,
  onApiError,
  onInstalled,
  onActivated,
  onBlueprintApplied,
  onTemplateOverrideReset,
  onNavigateHash,
}) => {
  const { __, _x } = useI18n();
  const [data, setData] = useState<ThemesSummary | null>(null);
  const [activeTab, setActiveTab] = useState<ThemesWorkspaceTab>(() => normalizeThemesTab(initialTab));
  const [installed,setInstalled]=useState<string|null>(null);
  const [installAndActivate, setInstallAndActivate] = useState(false);
  const [selectedFile, setSelectedFile] = useState<File | null>(null);
  const [busy, setBusy] = useState(false);
  const [activatingRevisionId, setActivatingRevisionId] = useState<string | null>(null);
  const [selectedRevisionId, setSelectedRevisionId] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState('');
  const [notice, setNotice] = useState('');
  const [optionWarnings, setOptionWarnings] = useState<ThemeOptionCompatWarning[]>([]);
  const [fnReloadEpoch, setFnReloadEpoch] = useState(0);
  const onErrorRef = useRef(onApiError);
  onErrorRef.current = onApiError;
  const mounted = useRef(true);

  useEffect(() => {
    setActiveTab(normalizeThemesTab(initialTab));
  }, [initialTab]);

  const refresh = async (): Promise<boolean> => {
    setLoading(true);
    setError('');
    try {
      const result = await getThemes();
      if (mounted.current) {
        setData(result);
        setFnReloadEpoch(value => value + 1);
      }
      return mounted.current;
    } catch (cause) {
      if (mounted.current) {
        setError(cause instanceof Error ? cause.message : _x('Could not load themes.', 'feature.themes'));
        onErrorRef.current(cause, _x('Could not load themes.', 'feature.themes'));
      }
      return false;
    } finally {
      if (mounted.current) setLoading(false);
    }
  };

  useEffect(() => {
    mounted.current = true;
    void refresh();
    return () => {
      mounted.current = false;
    };
  }, [themeRevision]);

  useEffect(() => {
    setNotice('');
    setError('');
    setSelectedFile(null);setInstalled(null);setInstallAndActivate(false);
  }, [mode]);

  const handleUploadSubmit = async (event: React.FormEvent) => {
    event.preventDefault();
    const file = selectedFile;
    if (!file || !csrfToken || busy) return;
    setBusy(true);
    setError('');
    setNotice('');
    let activationFailed = false;
    try {
      const item = await installTheme(file, csrfToken);
      if (isV1ThemeInstall(item)) {
        setInstalled(item.revision_id);
        setSelectedRevisionId(item.revision_id);
        setNotice(__('Installed {{theme}} {{version}}.', { theme: item.theme_id, version: item.version }));
        if (installAndActivate) {
          try {
            const latest = data ?? await getThemes();
            const selection = await activateThemeRevision(item.revision_id, latest.selection.version, csrfToken);
            setOptionWarnings(selection.option_warnings ?? []);
            setSelectedRevisionId(null);
            setNotice(__('Theme installed and activated.'));
            onActivated();
          } catch (cause) {
            activationFailed = true;
            onErrorRef.current(cause, __('Could not activate the installed theme.'));
          }
        }
      }
      onInstalled();
      await refresh();
      if (activationFailed) {
        setError(
          __(
            'Theme installed, but activation failed. The installed version is retained; retry activation or choose it from Installed themes.',
          ),
        );
      }
    } catch (cause) {
      await refresh();
      setError(cause instanceof Error ? cause.message : __('Could not install the theme.'));
      onErrorRef.current(cause, __('Could not install the theme.'));
    } finally {
      setSelectedFile(null);
      setBusy(false);
    }
  };

  const activateRevision = async (revisionId: string) => {
    if (!csrfToken || !data || busy || !revisionId) return;
    if (!data.revisions.some(rev => rev.source_format === 'v1' && rev.revision_id === revisionId)) return;
    setBusy(true);
    setActivatingRevisionId(revisionId);
    setError('');
    setNotice('');
    try {
      const sel = await activateThemeRevision(revisionId, data.selection.version, csrfToken);
      setOptionWarnings(sel.option_warnings ?? []);
      const reloaded = await refresh();
      if (reloaded) setSelectedRevisionId(null);
      onActivated();
      if (reloaded) {
        setNotice(__('Activated the selected theme. Content, menus and saved options were retained.'));
      } else {
        setError(__('Activation was requested but server status could not be refreshed. The selected theme is retained.'));
      }
    } catch (cause) {
      const stale = cause instanceof ApiClientError && cause.status === 412;
      setError(
        stale
          ? __('The theme changed in another tab (412). The selected theme is retained. Reload to see the latest version before retrying.')
          : cause instanceof Error
            ? cause.message
            : __('Could not activate the theme.'),
      );
      onErrorRef.current(cause, __('Could not activate the theme.'));
    } finally {
      setBusy(false);
      setActivatingRevisionId(null);
    }
  };

  const v1Revisions = data?.revisions.filter(revision => revision.source_format === 'v1') ?? [];
  const activeThemeKey = data?.selection.source_format === 'v1' ? data.selection.theme_id : null;

  return (
    <section
      className="min-w-0 space-y-5"
      aria-label={mode === 'install' ? __('Install new theme') : __('Installed themes')}
      data-testid="themes-panel"
    >
      <AdminPageHeader
        eyebrow={__('Appearance / Themes')}
        title={mode === 'install' ? __('Install new theme') : __('Themes')}
        description={
          mode === 'install'
            ? __('Upload a Theme v1 ZIP package. Activating a theme does not change blocks, fields or data saved in the builder.')
            : __('Activating a theme does not change blocks, fields or data saved in the builder.')
        }
        actions={
          mode === 'install' ? (
            <a
              href="#/appearance/themes"
              data-testid="themes-installed-link"
              className="inline-flex h-8 items-center rounded-md border border-zinc-300 bg-white px-3 text-xs font-medium text-zinc-800 no-underline transition-colors hover:border-zinc-400 hover:bg-zinc-50 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent"
            >
              {__('Installed themes')}
            </a>
          ) : (
            <>
              <a
                href="#/appearance/themes/install"
                data-testid="themes-install-link"
                className="inline-flex h-8 items-center rounded-md bg-od-accent px-3 text-xs font-medium text-white no-underline transition-colors hover:bg-od-accent-hover focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent"
              >
                {__('Install new theme')}
              </a>
              <AdminButton variant="secondary" size="sm" loading={loading} onClick={() => void refresh()} disabled={busy}>
                {__('Reload list')}
              </AdminButton>
            </>
          )
        }
      />

      {mode === 'install' && (
        <AdminSubPanel divider={false} className="space-y-4">
          <div>
            <span className="block text-sm font-semibold text-zinc-900">1 · {__('Install theme from ZIP')}</span>
            <span className="mt-0.5 block text-xs text-zinc-600">
              {__('Upload a theme ZIP package. Your website content and saved options are preserved.')}
            </span>
          </div>
          <form onSubmit={event => void handleUploadSubmit(event)} className="space-y-4">
            <label className="flex flex-col gap-1.5 text-xs font-medium text-zinc-700" htmlFor="theme-zip-input">
              <span>{__('Theme ZIP package')}</span>
              <UploadFileButton
                id="theme-zip-input"
                testId="themes-upload"
                appearance="field"
                accept=".zip,application/zip"
                disabled={!csrfToken || busy}
                buttonLabel={__('Choose theme ZIP')}
                selectedFileName={selectedFile?.name ?? null}
                ariaLabel={__('Install theme from ZIP')}
                onChange={event => {setSelectedFile(event.target.files?.[0] ?? null);setInstalled(null);setSelectedRevisionId(null);setNotice('');setError('')}}
              />
            </label>
            <label className="flex items-center gap-2 text-sm text-zinc-800">
              <input
                type="checkbox"
                className={ADMIN_CHECKBOX_CLASS}
                checked={installAndActivate}
                disabled={busy}
                onChange={event => setInstallAndActivate(event.target.checked)}
              />
              {__('Activate after installation')} · {__('Changes the public website immediately.')}
            </label>
            <div>
              <AdminButton
                type="submit"
                variant="primary"
                size="md"
                data-testid="themes-upload-submit"
                loading={busy}
                disabled={!selectedFile || !csrfToken || busy}
              >
                {busy ? __('Uploading…') : __('Upload theme')}
              </AdminButton>
            </div>
          </form>
        </AdminSubPanel>
      )}

      {mode==='install' && csrfToken && data && !busy && data.revisions.filter(r=>r.revision_id===installed).map(r=>
        <AdminSubPanel key={r.revision_id+data.selection.version} className="space-y-3">
          <strong>2 · {__('Activation')} · {r.theme_id} · {r.version}</strong>
          <p className="break-all text-sm">{r.revision_id} · {__('Active theme:')} {data.selection.revision_id??__('No theme')}</p>
          <ThemeQuality theme={r} token={csrfToken}/>
          {data.selection.revision_id===r.revision_id ? <>
            <p className="text-sm">3 · {__('The theme is active. You can finish here or preview optional sample content.')}</p>
            <ThemeWizard theme={r} token={csrfToken} version={data.selection.version} refresh={()=>{void refresh();onBlueprintApplied?.()}}/>
          </> : <p>{__('You can keep this theme installed without activating it. Activation changes the public website.')}</p>}
          <AdminButton onClick={()=>{setInstalled(null);setSelectedRevisionId(null);setNotice('')}}>{__('Finish')}</AdminButton>
        </AdminSubPanel>)}
      {notice && (
        <AdminAlert tone="success">
          <span>{notice}</span>
          {mode === 'install' && (
            <>
              {' '}
              <a
                href="#/appearance/themes"
                className="font-semibold underline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent"
              >
                {__('Installed themes')}
              </a>
            </>
          )}
        </AdminAlert>
      )}
      {optionWarnings.length > 0 && (
        <AdminAlert tone="warning">
          {__('Theme option warnings:')}{' '}
          {optionWarnings.map(w => `${w.key} (${w.scope}): ${w.reason}`).join('; ')}
        </AdminAlert>
      )}
      {error && <AdminAlert tone="error">{error}</AdminAlert>}

      {mode === 'install' &&
        selectedRevisionId &&
        data?.revisions.some(rev => rev.revision_id === selectedRevisionId && data.selection.revision_id !== rev.revision_id) && (
          <AdminButton
            variant="primary"
            size="md"
            loading={busy}
            disabled={loading}
            onClick={() => void activateRevision(selectedRevisionId)}
          >
            {__('Activate installed theme')}
          </AdminButton>
        )}

      {mode === 'list' && (
        <div className="space-y-4">
          <AdminTabs
            tabs={[
              { id: 'installed', label: __('Installed themes') },
              { id: 'options', label: __('Theme options & functions') },
              { id: 'import', label: __('Blueprint import') },
              { id: 'overrides', label: __('Template overrides') },
            ]}
            activeId={activeTab}
            onChange={tab => {
              if (tab !== activeTab) guard.leave(() => setActiveTab(tab));
            }}
            ariaLabel={__('Themes workspace sections')}
            testId="themes-workspace-tabs"
            idPrefix="themes-workspace"
            wrap
          />

          <AdminTabPanel
            active={activeTab === 'installed'}
            id="themes-workspace-panel-installed"
            labelledBy="themes-workspace-tab-installed"
          >
            {loading && <p role="status" className="text-sm text-zinc-600">{__('Loading themes…')}</p>}
            {!loading && data && (
              <InstalledThemesTab
                data={data}
                v1Revisions={v1Revisions}
                devTheme={devTheme}
                csrfToken={csrfToken}
                loading={loading}
                busy={busy}
                activatingRevisionId={activatingRevisionId}
                onActivate={revisionId => void activateRevision(revisionId)}
                onRefresh={() => {
                  setNotice('');
                  void refresh();
                }}
                onError={cause => setError(cause instanceof Error ? cause.message : __('Could not delete the theme.'))}
              />
            )}
          </AdminTabPanel>

          <AdminTabPanel
            active={activeTab === 'options'}
            id="themes-workspace-panel-options"
            labelledBy="themes-workspace-tab-options"
          >
            {activeTab === 'options' && <ThemeOptionsAndFunctionsTab
              key={activeThemeKey} owner={owner} admin={admin} guard={guard}
              activeThemeKey={activeThemeKey}
              csrfToken={csrfToken}
              devTheme={devTheme}
              reloadEpoch={fnReloadEpoch}
              onOptionsSaved={onActivated}
              onSelectInstalledTab={() => guard.leave(() => setActiveTab('installed'))}
              onApiError={onApiError}
            />}
          </AdminTabPanel>

          <AdminTabPanel
            active={activeTab === 'import'}
            id="themes-workspace-panel-import"
            labelledBy="themes-workspace-tab-import"
          >
            <ThemeBlueprintImportSection
              csrfToken={csrfToken}
              activeThemeId={activeThemeKey}
              onBlueprintApplied={() => {
                if (onBlueprintApplied) onBlueprintApplied();
                else void refresh();
              }}
              onApiError={onApiError}
            />
          </AdminTabPanel>

          <AdminTabPanel
            active={activeTab === 'overrides'}
            id="themes-workspace-panel-overrides"
            labelledBy="themes-workspace-tab-overrides"
          >
            <ThemeTemplateOverridesTab
              active={mode === 'list' && activeTab === 'overrides'}
              csrfToken={csrfToken}
              themeRevision={themeRevision}
              onNavigateHash={onNavigateHash}
              onApiError={onApiError}
              onResetComplete={() => {
                if (onTemplateOverrideReset) onTemplateOverrideReset();
                else void refresh();
              }}
            />
          </AdminTabPanel>
        </div>
      )}
    </section>
  );
};
