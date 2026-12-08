import React from 'react';
import { AdminTabs } from '../../components/AdminPrimitives.tsx';
import { useI18n } from '../../i18n/index.tsx';
import type { AuthUser } from '../../types.ts';
import { SystemStatus } from '../system/SystemStatus.tsx';
import { ActivityHistoryPage } from './ActivityHistoryPage.tsx';
import { BackupToolsPanel } from './BackupToolsPanel.tsx';
import { ReconcilePanel } from './ReconcilePanel.tsx';
import { RedirectsToolsPanel } from './RedirectsToolsPanel.tsx';
import { SearchIndexToolsPanel } from './SearchIndexToolsPanel.tsx';
import { UpdatesCenterPage } from '../updates/UpdatesCenterPage.tsx';
import { AdminAlert, AdminPageHeader } from '../../components/AdminPrimitives.tsx';

const HubPublisherPage = React.lazy(() =>
  import('../hub/HubPublisherPage.tsx').then((m) => ({
    default: m.HubPublisherPage,
  })),
);

interface AdminToolsOutletProps {
  sub: string;
  user: AuthUser | null;
  siteInstanceId: string;
  csrfToken: string | null;
  onApiError: (error: unknown, fallback: string) => void;
  scopedTaxonomyApiError: (error: unknown, fallback: string) => void;
  onToolsDirtyChange: (dirty: boolean) => void;
  onNavigateHash: (hash: string) => void;
  onPackagesChanged?: () => void;
}

const UTILITY_TAB_IDS = new Set([
  'activity',
  'backup',
  'search',
  'media-reconcile',
  'health',
  'updates',
]);

export const AdminToolsOutlet: React.FC<AdminToolsOutletProps> = ({
  sub,
  user,
  siteInstanceId,
  csrfToken,
  onApiError,
  scopedTaxonomyApiError,
  onToolsDirtyChange,
  onNavigateHash,
  onPackagesChanged,
}) => {
  const { __ } = useI18n();
  const isUtilityTab = UTILITY_TAB_IDS.has(sub);
  const utilityTabs = [
    { id: 'activity', label: __('Activity history') },
    { id: 'backup', label: __('Backup & restore') },
    { id: 'search', label: __('Search index') },
    { id: 'media-reconcile', label: __('Media reconciliation') },
    { id: 'health', label: __('System health') },
    { id: 'updates', label: __('Official updates') },
  ];

  const renderPanel = () => {
    if (sub === 'backup') {
      return (
        <BackupToolsPanel
          csrfToken={csrfToken}
          onBackupError={(error) => onApiError(error, __("Encrypted backup failed."))}
          onRestoreError={(error) => onApiError(error, __("Restore or safe mode failed."))}
        />
      );
    }
    if (sub === 'media-reconcile') {
      return (
        <ReconcilePanel
          csrfToken={csrfToken}
          onApiError={(error) => onApiError(error, __("Media reconciliation or quarantine cleanup failed."))}
        />
      );
    }
    if (sub === 'redirects' || sub === '404-log') {
      return (
        <RedirectsToolsPanel
          key={`${siteInstanceId}:${user?.id ?? 'guest'}`}
          initialTab={sub === '404-log' ? 'not-found' : 'redirects'}
          user={user}
          siteInstanceId={siteInstanceId}
          csrfToken={csrfToken}
          onApiError={(error) => scopedTaxonomyApiError(error, __("Redirects & 404 operation failed"))}
          onDirtyChange={onToolsDirtyChange}
          onNavigateHash={onNavigateHash}
        />
      );
    }
    if (sub === 'search') {
      return (
        <SearchIndexToolsPanel
          csrfToken={csrfToken}
          onApiError={(error) => onApiError(error, __("Could not rebuild search index."))}
        />
      );
    }
    if (sub === 'activity') {
      return <ActivityHistoryPage onApiError={onApiError} />;
    }
    if (sub === 'health') {
      return <SystemStatus csrfToken={csrfToken} />;
    }
    if (sub === 'updates') {
      return <UpdatesCenterPage csrfToken={csrfToken} onApiError={onApiError} onPackagesChanged={onPackagesChanged} />;
    }
    if (sub === 'hub-publisher') {
      if (!user?.hub_mode_enabled) {
        return (
          <section className="space-y-4">
            <AdminPageHeader title={__('Hub Publisher')} />
            <AdminAlert tone="warning">
              {__('Hub Publisher is only available when Official Hub mode is enabled.')}
            </AdminAlert>
          </section>
        );
      }
      return (
        <React.Suspense fallback={null}>
          <HubPublisherPage
            csrfToken={csrfToken}
            onApiError={onApiError}
            onNavigateHash={onNavigateHash}
          />
        </React.Suspense>
      );
    }
    return null;
  };

  return (
    <div className="min-w-0">
      {isUtilityTab && (
        <nav aria-label={__('Utilities navigation')} className="mb-5">
          <AdminTabs
            tabs={utilityTabs}
            activeId={sub}
            onChange={(id) => onNavigateHash(`#/tools/${id}`)}
            ariaLabel={__('Utilities')}
            testId="utilities-subnav-tabs"
            idPrefix="utilities-nav"
            wrap
          />
        </nav>
      )}
      {renderPanel()}
    </div>
  );
};
