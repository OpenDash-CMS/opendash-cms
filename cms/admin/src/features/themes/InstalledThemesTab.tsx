import React from 'react';
import { isThemeAssetPath } from '../../api/themeAssetUrl.ts';
import type { ThemeRevisionSummary, ThemesSummary } from '../../api/themes.ts';
import { AdminAlert, AdminBadge, AdminButton, AdminEmptyState, AdminSubPanel } from '../../components/AdminPrimitives.tsx';
import { formatSiteDate } from '../../i18n/format.ts';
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
            href="#/tools/updates"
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
              {__('Install theme')}
            </a>
          }
        >
          {__('No themes yet. Install a ZIP to get started.')}
        </AdminEmptyState>
      ) : (
        <section className="space-y-3" aria-label={__('Themes')} data-testid="theme-v1-revisions">
          <ul className="grid min-w-0 list-none grid-cols-1 gap-3 pl-0 sm:grid-cols-2">
            {v1Revisions.map(revision => {
              const isActive = data.selection.revision_id === revision.revision_id;
              const isActivating = activatingRevisionId === revision.revision_id;
              const cardClass = isActive
                ? 'flex h-full flex-col justify-between space-y-3 rounded-xl border border-od-accent bg-od-accent-soft/25 p-4'
                : 'flex h-full flex-col justify-between space-y-3 rounded-xl border border-zinc-200 bg-zinc-50/50 p-4';
              const primaryAction = isActive ? (
                <a
                  href="#/studio"
                  data-testid={`customize-theme-${revision.theme_id}`}
                  className="inline-flex h-8 items-center justify-center rounded-md bg-od-accent px-2.5 text-xs font-medium text-white no-underline transition-colors hover:bg-od-accent-hover focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent"
                >
                  {__('Customize')}
                </a>
              ) : !revision.load_error ? (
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
                        <div className="break-all font-semibold text-zinc-950">
                          {revision.name || revision.theme_id}
                        </div>
                        <div className="flex shrink-0 items-center gap-1.5">
                          {revision.source_kind === 'folder' && (
                            <AdminBadge tone="neutral">{__('Folder')}</AdminBadge>
                          )}
                          {isActive && (
                            <AdminBadge tone="success">{_x('Active', 'feature.themes')}</AdminBadge>
                          )}
                        </div>
                      </div>
                      <p className="break-all font-mono text-xs text-zinc-500">
                        {__('Version {{version}}', {
                          version: revision.display_version ?? revision.version,
                        })}
                      </p>
                      {revision.description && (
                        <p className="text-sm text-zinc-600">
                          {metadataLabel(revision, 'description', revision.description)}
                        </p>
                      )}
                      {revision.created_at && (
                        <p className="text-xs text-zinc-500">
                          {__('Installed: {{date}}', { date: formatSiteDate(revision.created_at) })}
                        </p>
                      )}
                      {revision.load_error && (
                        <AdminAlert tone="error">{revision.load_error.message}</AdminAlert>
                      )}
                    </div>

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

      {data.selection.source_format === 'v1' && (
        <AdminSubPanel
          as="section"
          aria-label={__('Edit theme templates')}
          className="flex flex-wrap items-center justify-between gap-3 text-sm"
        >
          <p className="text-zinc-700">
            {__('To edit header, footer, single or archive, open the visual builder and select the appropriate role.')}
          </p>
          <a
            href="#/studio"
            className="inline-flex h-8 items-center rounded-md border border-zinc-300 bg-white px-3 text-xs font-medium text-zinc-800 no-underline transition-colors hover:border-zinc-400 hover:bg-zinc-50 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent"
          >
            {__('Open visual builder')}
          </a>
        </AdminSubPanel>
      )}
    </div>
  );
};
