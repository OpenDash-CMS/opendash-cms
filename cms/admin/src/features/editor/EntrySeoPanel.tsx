import { useState } from 'react';
import { useI18n } from '../../i18n/index.tsx';
import { MediaPicker } from '../media/MediaPicker.tsx';
import { mediaThumbnailUrl } from '../../api/media.ts';
export function EntrySeoPanel({ title, description, image, canonical, noindex, csrfToken, onChange, onError }: {
  title: string; description: string; image: string; canonical: string; noindex: boolean; csrfToken: string | null;
  onChange: (patch: { title?: string; description?: string; og_image_id?: string; canonical_url?: string; noindex?: boolean }) => void;
  onError: (error: unknown, fallback: string) => void;
}) {
  const { __ } = useI18n(); const [picker, setPicker] = useState(false);
  return <div className="space-y-3">
    <label className="block text-sm">{__('SEO title')}<input className="mt-1 w-full rounded border p-2" value={title} onChange={event => onChange({ title: event.target.value })} /><span>{title.length}/60</span></label>
    <label className="block text-sm">{__('SEO description')}<textarea className="mt-1 w-full rounded border p-2" value={description} onChange={event => onChange({ description: event.target.value })} /><span>{description.length}/160</span></label>
    <label className="block text-sm">{__('Canonical URL')}<input type="url" className="mt-1 w-full rounded border p-2" value={canonical} onChange={event => onChange({ canonical_url: event.target.value })} /></label>
    <div>{image && <img src={mediaThumbnailUrl(image)} alt="" className="mb-2 max-h-24" />}<button type="button" onClick={() => setPicker(true)}>{__('Choose social image')}</button>{image && <button type="button" onClick={() => onChange({ og_image_id: '' })}>{__('Remove image')}</button>}</div>
    <label className="flex items-center gap-2"><input type="checkbox" checked={noindex} onChange={event => onChange({ noindex: event.target.checked })} />{__('Prevent indexing (noindex)')}</label>
    <div className="rounded border bg-zinc-50 p-3" aria-label={__('Search result preview')}><p className="text-sm text-green-800">{canonical || location.origin}</p><p className="text-lg text-blue-700">{title || __('SEO title')}</p><p className="text-sm text-zinc-600">{description || __('SEO description')}</p></div>
    {picker && <MediaPicker mode="image" selectedIds={image ? [image] : []} csrfToken={csrfToken} onError={onError} onClose={() => setPicker(false)} onApply={ids => { onChange({ og_image_id: ids[0] ?? '' }); setPicker(false); }} />}
  </div>;
}
