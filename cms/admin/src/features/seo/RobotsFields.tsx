import type { RobotsPolicy } from '../../api/seoAuthoring.ts';
import { __ } from '../../i18n/index.tsx';
export function RobotsFields({ value, onChange, includeNoindex = false, disabled = false }: { value: RobotsPolicy; onChange: (value: RobotsPolicy) => void; includeNoindex?: boolean; disabled?: boolean }) {
  return <fieldset disabled={disabled} className="space-y-2 rounded border p-3">
    <legend>{__('Advanced robots')}</legend>
    {(includeNoindex ? ['noindex', 'nofollow', 'nosnippet'] as const : ['nofollow', 'nosnippet'] as const).map(key => <label key={key} className="flex gap-2"><input type="checkbox" checked={value[key] === true} onChange={e => { const next = { ...value }; if (e.target.checked) next[key] = true; else delete next[key]; onChange(next); }} />{key}</label>)}
    <label className="flex flex-col gap-1">{__('Maximum image preview')}<select className="rounded border p-2" value={value.max_image_preview ?? ''} onChange={e => { const next = { ...value }; if (e.target.value) next.max_image_preview = e.target.value as RobotsPolicy['max_image_preview']; else delete next.max_image_preview; onChange(next); }}><option value="">{__('Use default')}</option><option value="none">{__('None')}</option><option value="standard">{__('Standard')}</option><option value="large">{__('Large')}</option></select></label>
    <p className="text-xs text-zinc-500">{__('Inherited restrictions still apply.')}</p>
    <button type="button" className="underline" onClick={() => onChange({})}>{__('Use default')}</button>
  </fieldset>;
}
