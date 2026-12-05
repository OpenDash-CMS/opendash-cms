import { metadataLabel } from '../../i18n/metadata.ts';
import { previewContentTypeBase } from './permalinkDraftPreviewModel.ts';
import { useEffect, useState } from 'react';
import { getPublicSiteSettings, type PermalinkSettingsDraft } from '../../api/settings.ts';
import type { OwnedContentTypeWithSettings } from '../../api/content.ts';
import type { TaxonomyDefinition } from '../../api/taxonomy.ts';
import { useI18n } from '../../i18n/index.tsx';
/** Explicitly illustrative: the canonical public_url remains server-owned. */
export function PermalinkDraftPreview({ draft, types, taxonomies, onApiError }: {
  draft: PermalinkSettingsDraft; types: OwnedContentTypeWithSettings[]; taxonomies: TaxonomyDefinition[];
  onApiError?: (reason: unknown) => void;
}) {
  const { __ } = useI18n();
  const [origin, setOrigin] = useState('');
  useEffect(() => {
    let active = true;
    void getPublicSiteSettings().then(site => { if (active) setOrigin(site.public_origin ?? ''); })
      .catch(reason => { if (active) onApiError?.(reason); });
    return () => { active = false; };
  }, []);
  const examples: Array<{key:string;label:string;path:string|null}> = [{ key: 'post', label: __("Post URLs"), path: draft.post_structure.replaceAll('%postname%', 'sample-post').replaceAll('%post_id%', '123').replaceAll('%category%', 'news') }];
  for (const type of types) {
    const key = type.descriptor.key;
    const base=previewContentTypeBase(key,type.owner.kind,draft.content_type_bases,type.provider_rewrite_base);
    examples.push({key:`cpt-${key}`,label:type.descriptor.label,path:base===null?null:`/${base}/sample-entry`});
  }
  for (const taxonomy of taxonomies) {
    const override = draft.taxonomy_bases[taxonomy.key];
    const base = Object.prototype.hasOwnProperty.call(draft.taxonomy_bases, taxonomy.key) ? override ?? taxonomy.key : taxonomy.rewrite_base ?? taxonomy.key;
    examples.push({ key: `taxonomy-${taxonomy.key}`, label: taxonomy.label, path: `/${base}/sample-term` });
  }
  return (
    <div className="space-y-2 rounded-xl border border-zinc-200 bg-zinc-50 p-4" data-testid="permalink-live-preview" aria-live="polite">
      <h3 className="text-xs font-semibold uppercase tracking-wider text-zinc-500">{__("URL preview (unsaved example)")}</h3>
      {examples.map(example => (
        <p key={example.key} className="break-all text-sm">
          <span className="mr-2 font-medium text-zinc-800">{metadataLabel(example, 'label', example.label)}:</span>
          <code className="rounded border border-zinc-200 bg-white px-1.5 py-0.5 font-mono text-xs text-zinc-800">
            {example.path === null ? __("Provider default (resolved by the server when saved)") : `${origin}${example.path}`}
          </code>
        </p>
      ))}
      <p className="text-xs text-zinc-500">{__("Illustrative path only. The server validates conflicts when saving.")}</p>
    </div>
  );
}
