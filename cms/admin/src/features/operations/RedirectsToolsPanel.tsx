import React from 'react';
import {
  AdminPageHeader,
  AdminTabPanel,
  AdminTabs,
} from '../../components/AdminPrimitives.tsx';
import { useI18n } from '../../i18n/index.tsx';
import type { AuthUser } from '../../types.ts';
import { ManualRedirectsPanel } from './ManualRedirectsPanel.tsx';
import { NotFoundLogPanel } from './NotFoundLogPanel.tsx';

export interface RedirectsToolsPanelProps {
  initialTab: 'redirects' | 'not-found';
  user: AuthUser | null;
  siteInstanceId: string;
  csrfToken: string | null;
  onApiError: (error: unknown) => void;
  onDirtyChange: (dirty: boolean) => void;
  onNavigateHash: (hash: string) => void;
}

export function RedirectsToolsPanel({
  initialTab,
  user,
  siteInstanceId,
  csrfToken,
  onApiError,
  onDirtyChange,
  onNavigateHash,
}: RedirectsToolsPanelProps) {
  const { __ } = useI18n();
  const [redirectsRefreshRevision, setRedirectsRefreshRevision] = React.useState(0);
  const [notFoundRefreshRevision, setNotFoundRefreshRevision] = React.useState(0);
  const [manualDirty, setManualDirty] = React.useState(false);
  const [notFoundDirty, setNotFoundDirty] = React.useState(false);

  React.useEffect(() => {
    onDirtyChange(manualDirty || notFoundDirty);
  }, [manualDirty, notFoundDirty, onDirtyChange]);

  const handleTabChange = (nextTab: 'redirects' | 'not-found') => {
    onNavigateHash(nextTab === 'not-found' ? '#/tools/404-log' : '#/tools/redirects');
  };

  return (
    <section className="space-y-4" data-testid="redirects-tools-panel">
      <AdminPageHeader
        eyebrow={<>{__('Site Tools')} / {__('Redirects & 404')}</>}
        title={__('Redirects & 404')}
        description={__('Manage manual 301/302 redirect rules, bulk CSV migration, and grouped 404 URLs.')}
        actions={
          <a
            href="#/settings/seo"
            data-testid="redirects-seo-link"
            className="inline-flex h-8 items-center rounded-md border border-zinc-300 bg-white px-2.5 text-xs font-medium text-zinc-800 no-underline transition-colors hover:border-zinc-400 hover:bg-zinc-50 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent"
          >
            {__('SEO settings')}
          </a>
        }
      />

      <AdminTabs<'redirects' | 'not-found'>
        tabs={[
          { id: 'redirects', label: __('Redirects (301/302)'), dirty: manualDirty },
          { id: 'not-found', label: __('404 Log'), dirty: notFoundDirty },
        ]}
        activeId={initialTab}
        onChange={handleTabChange}
        ariaLabel={__('Redirects and 404 views')}
        testId="redirects-tools-tabs"
        idPrefix="redirects-tools"
        wrap
      />

      <AdminTabPanel
        active={initialTab === 'redirects'}
        id="redirects-tools-panel-redirects"
        labelledBy="redirects-tools-tab-redirects"
      >
        <ManualRedirectsPanel
          user={user}
          siteInstanceId={siteInstanceId}
          csrfToken={csrfToken}
          refreshRevision={redirectsRefreshRevision}
          initialTab={initialTab}
          onResolved404={() => setNotFoundRefreshRevision((v) => v + 1)}
          onDirtyChange={setManualDirty}
          onApiError={onApiError}
        />
      </AdminTabPanel>

      <AdminTabPanel
        active={initialTab === 'not-found'}
        id="redirects-tools-panel-not-found"
        labelledBy="redirects-tools-tab-not-found"
      >
        <NotFoundLogPanel
          user={user}
          siteInstanceId={siteInstanceId}
          csrfToken={csrfToken}
          refreshRevision={notFoundRefreshRevision}
          initialTab={initialTab}
          onCreatedRedirect={() => setRedirectsRefreshRevision((v) => v + 1)}
          onNavigateHash={onNavigateHash}
          onDirtyChange={setNotFoundDirty}
          onApiError={onApiError}
        />
      </AdminTabPanel>
    </section>
  );
}
