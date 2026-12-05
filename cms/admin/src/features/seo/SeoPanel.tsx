import { useCallback, useEffect, useState } from 'react';
import { __ } from '../../i18n/index.tsx';
import { AdminTabPanel, AdminTabs } from '../../components/AdminPrimitives.tsx';
import { HomeSeoPanel, type SeoPanelProps } from './HomeSeoPanel.tsx';
import { MetadataDefaults } from './MetadataDefaults.tsx';
import { SitemapSettings } from './SitemapSettings.tsx';
type SeoTabId = 'home' | 'metadata' | 'sitemap';

export function SeoPanel(props: SeoPanelProps) {
  const [tab, setTab] = useState<SeoTabId>('home');
  const [dirty, setDirty] = useState({ home: false, metadata: false, sitemap: false });
  const homeDirty = useCallback((value: boolean) => setDirty(old => old.home === value ? old : { ...old, home: value }), []);
  const metadataDirty = useCallback((value: boolean) => setDirty(old => old.metadata === value ? old : { ...old, metadata: value }), []);
  const sitemapDirty = useCallback((value: boolean) => setDirty(old => old.sitemap === value ? old : { ...old, sitemap: value }), []);
  useEffect(() => { props.onDirtyChange?.(Object.values(dirty).some(Boolean)); }, [dirty, props.onDirtyChange]);
  return (
    <div className="space-y-5">
      <header>
        <p className="text-xs font-semibold uppercase tracking-widest text-od-accent">{__('Site Tools')} / {__('SEO')}</p>
        <h2 className="mt-1 text-2xl font-bold tracking-tight text-zinc-950">{__('SEO settings')}</h2>
      </header>
      <AdminTabs
        tabs={[
          { id: 'home', label: __('Homepage'), dirty: dirty.home },
          { id: 'metadata', label: __('Metadata defaults'), dirty: dirty.metadata },
          { id: 'sitemap', label: __('Sitemaps'), dirty: dirty.sitemap },
        ]}
        activeId={tab}
        onChange={setTab}
        ariaLabel={__('SEO settings')}
        testId="seo-settings-tabs"
        idPrefix="seo-settings"
        wrap
      />
      <AdminTabPanel active={tab === 'home'} id="seo-settings-panel-home" labelledBy="seo-settings-tab-home">
        <HomeSeoPanel {...props} onDirtyChange={homeDirty} />
      </AdminTabPanel>
      <AdminTabPanel active={tab === 'metadata'} id="seo-settings-panel-metadata" labelledBy="seo-settings-tab-metadata">
        <MetadataDefaults {...props} onDirtyChange={metadataDirty} />
      </AdminTabPanel>
      <AdminTabPanel active={tab === 'sitemap'} id="seo-settings-panel-sitemap" labelledBy="seo-settings-tab-sitemap" className="space-y-8">
        <MetadataDefaults {...props} sitemapOnly onDirtyChange={sitemapDirty} />
        <SitemapSettings csrfToken={props.csrfToken} onApiError={props.onApiError} />
      </AdminTabPanel>
    </div>
  );
}
