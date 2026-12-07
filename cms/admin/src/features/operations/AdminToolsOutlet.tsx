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

const UTILITY_TABS = [
  { id: 'activity', label: 'Activity history' },
  { id: 'backup', label: 'Backup & restore' },
  { id: 'search', label: 'Search index' },
  { id: 'media-reconcile', label: 'Media reconciliation' },
  { id: 'health', label: 'System health' },
  { id: 'updates', label: 'Official updates' },
] as const;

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
  const isUtilityTab = UTILITY_TABS.some((tab) => tab.id === sub);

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
    return null;
  };

  return (
    <div className="min-w-0">
      {isUtilityTab && (
        <nav aria-label={__('Utilities navigation')} className="mb-5">
          <AdminTabs
            tabs={UTILITY_TABS.map((tab) => ({ id: tab.id, label: __(tab.label) }))}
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
