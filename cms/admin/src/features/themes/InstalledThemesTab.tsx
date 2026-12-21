import { ThemeWizard } from './ThemeWizard.tsx';
import { ThemeQuality } from "./ThemeQuality.tsx";
import React from 'react';
import { isThemeAssetPath } from '../../api/themeAssetUrl.ts';
import type { ThemeRevisionSummary, ThemesSummary } from '../../api/themes.ts';
import { AdminAlert, AdminBadge, AdminButton, AdminEmptyState } from '../../components/AdminPrimitives.tsx';
import { useI18n } from '../../i18n/index.tsx';
import { metadataLabel } from '../../i18n/metadata.ts';
import { ThemeRevisionActions } from './ThemeRevisionActions.tsx';

export interface InstalledThemesTabProps {
  data: ThemesSummary;
  v1Revisions: ThemeRevisionSummary[];
  devTheme: string | null;
  csrfToken: string | null;
  loading: boolean;
  busy: boolean;
  activatingRevisionId: string | null;
  onActivate: (revisionId: string) => void;
  onRefresh: () => void;
  onError: (cause: unknown) => void;
}

export const InstalledThemesTab: React.FC<InstalledThemesTabProps> = ({
  data,
  v1Revisions,
  devTheme,
  csrfToken,
  loading,
  busy,
  activatingRevisionId,
  onActivate,
  onRefresh,
  onError,
}) => {
  const { __, _x } = useI18n();

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-3 border-b border-zinc-200 pb-2.5">
        <p className="text-xs text-zinc-600" data-testid="active-theme">
          {__('Active theme:')}{' '}
          <strong className="font-semibold text-zinc-900">
            {data.selection.source_format === 'v1' ? data.selection.theme_id : __('No theme')}
          </strong>
        </p>
        <div className="flex flex-wrap items-center gap-3">
          <a
            href="#/system/updates"
            className="text-xs font-medium text-od-accent hover:underline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent"
          >
            {__('Official updates')}
          </a>
        </div>
      </div>

      {v1Revisions.length === 0 ? (
        <AdminEmptyState
          action={
            <a
              href="#/appearance/themes/install"
              className="inline-flex h-8 items-center rounded-md bg-od-accent px-3 text-xs font-medium text-white no-underline transition-colors hover:bg-od-accent-hover focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent"
            >
              {__('Install new theme')}
            </a>
          }
        >
          {__('No themes yet. Install a ZIP to get started.')}
        </AdminEmptyState>
      ) : (
        <section className="space-y-3" aria-label={__('Themes')} data-testid="theme-v1-revisions">
          <ul className="grid min-w-0 list-none grid-cols-1 gap-4 pl-0 sm:grid-cols-2 lg:grid-cols-3">
            {v1Revisions.map(revision => {
              const isActive = data.selection.revision_id === revision.revision_id;
              const isActivating = activatingRevisionId === revision.revision_id;
              const cardClass = isActive
                ? 'flex h-full flex-col justify-between gap-3 rounded-xl border border-od-accent bg-od-accent-soft/20 p-3.5'
                : 'flex h-full flex-col justify-between gap-3 rounded-xl border border-zinc-200 bg-white p-3.5';
              const primaryAction = !isActive && !revision.load_error ? (
                <AdminButton
                  variant="primary"
                  size="sm"
                  loading={isActivating}
                  disabled={!csrfToken || busy || loading}
                  onClick={() => onActivate(revision.revision_id)}
                  data-testid={`activate-theme-${revision.revision_id}`}
                >
                  {__('Activate')}
                </AdminButton>
              ) : null;

              return (
                <li
                  key={revision.revision_id}
                  data-theme-revision-id={revision.revision_id}
                  className="min-w-0 list-none"
                >
                  <div className={cardClass}>
                    <div className="space-y-2">
                      {isThemeAssetPath(revision.screenshot_url) && (
                        <img
                          src={revision.screenshot_url}
                          alt={__('Preview of {{theme}}', { theme: revision.name || revision.theme_id })}
                          loading="lazy"
                          className="aspect-video w-full rounded-lg border border-zinc-200 bg-zinc-100 object-cover object-top"
                        />
                      )}
                      <div className="flex items-start justify-between gap-2">
                        <div className="flex min-w-0 items-baseline gap-1.5">
                          <span className="truncate font-semibold text-zinc-950">
                            {revision.name || revision.theme_id}
                          </span>
                          <span className="shrink-0 font-mono text-xs text-zinc-500">
                            {__('v{{version}}', {
                              version: revision.display_version ?? revision.version,
                            })}
                          </span>
                        </div>
                        {isActive && (
                          <AdminBadge tone="success" className="shrink-0">
                            {_x('Active', 'feature.themes')}
                          </AdminBadge>
                        )}
                      </div>
                      {revision.description && (
                        <p className="line-clamp-2 text-xs leading-5 text-zinc-600">
                          {metadataLabel(revision, 'description', revision.description)}
                        </p>
                      )}
                      {revision.load_error && (
                        <AdminAlert tone="error">{revision.load_error.message}</AdminAlert>
                      )}
                    </div>

                    {csrfToken && <ThemeQuality key={data.selection.version} theme={revision} token={csrfToken}/>}
                    {isActive && csrfToken && !revision.load_error && <ThemeWizard key={'starter'+data.selection.version}
                      theme={revision} token={csrfToken} version={data.selection.version} refresh={onRefresh}/>}
                    <ThemeRevisionActions
                      revision={revision}
                      isActive={isActive}
                      isDevTheme={devTheme === revision.theme_id}
                      selectionVersion={data.selection.version}
                      csrfToken={csrfToken}
                      busy={busy}
                      primaryAction={primaryAction}
                      onDeleted={onRefresh}
                      onError={onError}
                    />
                  </div>
                </li>
              );
            })}
          </ul>
          <p className="text-xs text-zinc-500">
            {__('Installing a ZIP does not activate it automatically.')}
          </p>
        </section>
      )}
    </div>
  );
};
