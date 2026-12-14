import { __ } from '../../i18n/index.tsx';
import { AdminAlert, AdminButton, ADMIN_CONTROL_CLASS } from '../../components/AdminPrimitives.tsx';
import { binding, isRadius, lowContrast, normalized, styleKeys, type StyleKey } from './commerceStyleTokens.ts';
import type { useCommerceStyles } from './useCommerceStyles.ts';

type Model = ReturnType<typeof useCommerceStyles>;
const sample = {primary:'#2563EB', 'primary-text':'#FFFFFF', text:'#0F172A', surface:'#FFFFFF', card:'8px', button:'4px'};

import { useStoreStyleScope, type Scope } from './useStoreStyleScope.ts';

export function StoreStyles(props: Scope) {
  const {model, error, notice, busy, source} = useStoreStyleScope(props);
  return <section data-testid="store-style-panel" className="space-y-4 rounded-lg border border-zinc-200 p-4" aria-busy={busy}>
    <h3 className="m-0 font-semibold">{__('Store styles')}</h3>
    {error && <AdminAlert tone="error">{error}</AdminAlert>}
    {notice && <div role="status" data-testid="styles-status">{notice}</div>}
    {!model.file && !busy && <>
      <p>{source && !source.enabled ? __('Commerce is disabled.') :
        __('Store styles require an active folder theme with an editable theme.json and enabled Commerce.')}</p>
      {props.admin && <AdminButton size="sm" onClick={model.load}>{__('Reload')}</AdminButton>}
    </>}
    <StyleControls model={model} />
  </section>;
}

function StyleControls({model}: {model: Model}) {
  const {file, busy, locked} = model;
  if (!file) return null;
  const {changes, tokens} = file;
  const names: Record<StyleKey,string> = {
    primary: __('Button background'), 'primary-text': __('Button text'),
    surface: __('Card background'), text: __('Card text'),
    button: __('Button radius'), card: __('Card radius'),
  };
  const preview = {...sample};
  const controls = styleKeys.map(key => {
    const {original, alias, fallback} = binding(tokens, key);
    const change = changes[key];
    const canonical = change === undefined ? original : change ?? undefined;
    const value = canonical ?? fallback;
    const valid = normalized(key, value);
    const radius = isRadius(key);
    const invalid = typeof change === 'string' && !valid;
    const custom = !valid && value !== undefined && !invalid;
    if (valid) preview[key] = valid;
    const id = 'store-style-' + key;
    const base = valid ?? sample[key];
    return <div key={key} className="min-w-0 space-y-1.5">
      <label htmlFor={id} className="font-medium">{names[key]}{radius && ' (px)'}</label>
      <div className="flex items-center gap-2">
        {!radius && <input type="color" className="h-9 w-10 shrink-0 cursor-pointer rounded border border-zinc-300 p-1"
          disabled={locked || custom} aria-label={__('Choose color') + ' · ' + names[key]}
          value={base} onChange={e => model.edit(key, e.target.value)} />}
        <input id={id} data-testid={id} type="text" inputMode={radius ? 'numeric' : 'text'}
          className={ADMIN_CONTROL_CLASS + ' min-w-0 flex-1 font-mono'} disabled={locked} readOnly={custom}
          aria-invalid={invalid} maxLength={radius ? 2 : 7} placeholder={radius ? '0–48' : '#RRGGBB'}
          value={custom ? value : (radius ? (change ?? valid ?? '').replace(/px$/, '') : change ?? valid ?? '')}
          onChange={e => model.edit(key, e.target.value + (radius ? 'px' : ''))} />
        <AdminButton size="sm" variant="ghost" disabled={locked || canonical === undefined}
          data-testid={'style-reset-' + key} aria-label={__('Reset') + ' · ' + names[key]}
          onClick={() => model.edit(key,null)}>{__('Reset')}</AdminButton>
      </div>
      {invalid && <p role="alert" className="text-xs text-rose-700">{radius ? __('Enter a whole number from 0 to 48.') : __('Use six hex digits after #.')}</p>}
      <div className="flex flex-wrap items-center gap-2 text-xs text-zinc-600">
        {custom && <AdminButton size="sm" disabled={locked} onClick={() => model.edit(key,base)}>{__('Replace custom value')}</AdminButton>}
        {fallback !== undefined && <span>{__('Fallback key')} · {alias}</span>}
        {!valid && <span>{__('Sample value')} · {base}</span>}
        {change !== undefined && <AdminButton size="sm" variant="ghost" disabled={locked}
          onClick={() => model.edit(key)}>{__('Undo')}</AdminButton>}
      </div>
    </div>;
  });
  const warn = lowContrast(preview.primary, preview['primary-text']) || lowContrast(preview.surface, preview.text);
  return <div className="space-y-4" data-testid="store-styles">
    <div className="flex flex-wrap items-center gap-2">
      <AdminButton size="sm" disabled={busy} onClick={model.load} data-testid="styles-reload">{__('Reload')}</AdminButton>
      <AdminButton className="ml-auto" variant="primary" disabled={!model.canSave}
        data-testid="styles-save" onClick={model.save}>{__('Save theme file')}</AdminButton>
    </div>
    <p>{__('These theme defaults can change other pages in every language. Site settings or custom CSS may override them. A canonical color key takes precedence over a site alias.')}</p>
    {file.pending && <AdminAlert tone="warning">
      {__('Save unconfirmed. Verify the file before making further edits.')}
      <AdminButton size="sm" className="ml-2" disabled={busy} data-testid="styles-check" onClick={model.check}>{__('Check saved file')}</AdminButton>
    </AdminAlert>}
    {file.saved && <a className="font-medium underline" href="/shop" target="_blank" rel="noopener noreferrer">{__('View store')}</a>}
    <div className="grid items-start gap-5 md:grid-cols-2">
      <div className="space-y-3">{controls}</div>
      <div className="space-y-3 rounded-lg bg-zinc-100 p-4">
        <h4 className="m-0 font-semibold">{__('Illustrative sample')}</h4>
        <div data-testid="style-sample" className="space-y-3 p-5 shadow-sm"
          style={{backgroundColor:preview.surface,color:preview.text,borderRadius:preview.card}}>
          <div className="flex flex-wrap justify-between gap-2 font-medium">
            <span>{__('Sample product')}</span><span>{new Intl.NumberFormat(undefined,{style:'currency',currency:'USD'}).format(24)}</span>
          </div>
          <div className="p-2 text-center font-medium"
            style={{backgroundColor:preview.primary,color:preview['primary-text'],borderRadius:preview.button}}>
            {__('Add to cart')}
          </div>
        </div>
        {warn && <AdminAlert tone="warning">{__('Sample contrast is below 4.5 to 1. Choose colors with more contrast.')}</AdminAlert>}
      </div>
    </div>
    {model.dirty && <details><summary className="cursor-pointer">{__('Copy unsaved styles')}</summary>
      <textarea className="mt-2 h-32 w-full rounded border p-2 font-mono text-xs" readOnly
        aria-label={__('Changed style keys')} value={JSON.stringify(changes,null,2)} onFocus={e => e.target.select()} />
    </details>}
  </div>;
}
