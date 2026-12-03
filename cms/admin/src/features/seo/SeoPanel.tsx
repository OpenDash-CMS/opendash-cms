import { useCallback, useEffect, useState } from 'react';
import { __ } from '../../i18n/index.tsx';
import { HomeSeoPanel, type SeoPanelProps } from './HomeSeoPanel.tsx';
import { MetadataDefaults } from './MetadataDefaults.tsx';
import { SitemapSettings } from './SitemapSettings.tsx';
export function SeoPanel(props: SeoPanelProps) {
  const [tab, setTab] = useState('home'); const [dirty, setDirty] = useState({ home: false, metadata: false, sitemap: false });
  const homeDirty = useCallback((value: boolean) => setDirty(old => old.home === value ? old : { ...old, home: value }), []);
  const metadataDirty = useCallback((value: boolean) => setDirty(old => old.metadata === value ? old : { ...old, metadata: value }), []);
  const sitemapDirty = useCallback((value: boolean) => setDirty(old => old.sitemap === value ? old : { ...old, sitemap: value }), []);
  useEffect(() => { props.onDirtyChange?.(Object.values(dirty).some(Boolean)); }, [dirty, props.onDirtyChange]);
  return <div className="space-y-5"><div role="tablist" aria-label={__('SEO settings')} className="flex gap-4 border-b pb-3">{[['home', __('Homepage')], ['metadata', __('Metadata defaults')], ['sitemap', __('Sitemaps')]].map(([key, label]) => <button key={key} type="button" role="tab" aria-selected={tab === key} onClick={() => setTab(key)}>{label}{dirty[key as keyof typeof dirty] ? ' *' : ''}</button>)}</div>
    <div hidden={tab !== 'home'} role="tabpanel"><HomeSeoPanel {...props} onDirtyChange={homeDirty} /></div>
    <div hidden={tab !== 'metadata'} role="tabpanel"><MetadataDefaults {...props} onDirtyChange={metadataDirty} /></div>
    <div hidden={tab !== 'sitemap'} role="tabpanel" className="space-y-8"><MetadataDefaults {...props} sitemapOnly onDirtyChange={sitemapDirty} /><SitemapSettings csrfToken={props.csrfToken} onApiError={props.onApiError} /></div>
  </div>;
}
