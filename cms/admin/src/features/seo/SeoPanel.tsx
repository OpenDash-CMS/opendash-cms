import { useCallback, useEffect, useState } from 'react';
import {
  AdminPageHeader,
  AdminTabPanel,
  AdminTabs,
} from '../../components/AdminPrimitives.tsx';
import { __ } from '../../i18n/index.tsx';
import { HomeSeoPanel, type SeoPanelProps } from './HomeSeoPanel.tsx';
import { MetadataDefaults } from './MetadataDefaults.tsx';
import { SitemapSettings } from './SitemapSettings.tsx';

type SeoTabId = 'home' | 'metadata' | 'sitemap';

export function SeoPanel(props: SeoPanelProps) {
  const [tab, setTab] = useState<SeoTabId>('home');
  const [dirty, setDirty] = useState({ home: false, metadata: false });
  const homeDirty = useCallback(
    (value: boolean) => setDirty((old) => (old.home === value ? old : { ...old, home: value })),
    [],
  );
  const metadataDirty = useCallback(
    (value: boolean) => setDirty((old) => (old.metadata === value ? old : { ...old, metadata: value })),
    [],
  );
  useEffect(() => {
    props.onDirtyChange?.(dirty.home || dirty.metadata);
  }, [dirty, props.onDirtyChange]);

  return (
    <div className="space-y-5">
      <AdminPageHeader
        eyebrow={<>{__('Site Tools')} / {__('SEO')}</>}
        title={__('SEO settings')}
        actions={
          <a
            href="#/tools/redirects"
            data-testid="seo-redirects-link"
            className="inline-flex h-8 items-center rounded-md border border-zinc-300 bg-white px-2.5 text-xs font-medium text-zinc-800 no-underline transition-colors hover:border-zinc-400 hover:bg-zinc-50 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent"
          >
            {__('Redirects & 404')}
          </a>
        }
      />
      <AdminTabs
        tabs={[
          { id: 'home', label: __('Homepage'), dirty: dirty.home },
          { id: 'metadata', label: __('Metadata defaults'), dirty: dirty.metadata },
          { id: 'sitemap', label: __('Sitemaps') },
        ]}
        activeId={tab}
        onChange={setTab}
        ariaLabel={__('SEO settings')}
        testId="seo-settings-tabs"
        idPrefix="seo-settings"
        wrap
      />
      <AdminTabPanel active={tab === 'home'} id="seo-settings-panel-home" labelledBy="seo-settings-tab-home">
        <HomeSeoPanel {...props} active={tab === 'home'} onDirtyChange={homeDirty} />
      </AdminTabPanel>
      <AdminTabPanel active={tab === 'metadata'} id="seo-settings-panel-metadata" labelledBy="seo-settings-tab-metadata">
        <MetadataDefaults {...props} active={tab === 'metadata'} onDirtyChange={metadataDirty} />
      </AdminTabPanel>
      <AdminTabPanel active={tab === 'sitemap'} id="seo-settings-panel-sitemap" labelledBy="seo-settings-tab-sitemap" className="space-y-6">
        <SitemapSettings
          csrfToken={props.csrfToken}
          localeState={props.localeState}
          active={tab === 'sitemap'}
          onApiError={props.onApiError}
          onOpenMetadataDefaults={() => setTab('metadata')}
        />
      </AdminTabPanel>
    </div>
  );
}
