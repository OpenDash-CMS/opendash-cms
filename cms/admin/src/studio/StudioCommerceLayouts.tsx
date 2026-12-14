import { StudioCommerceStyles } from './StudioCommerceStyles.tsx';
import { useState } from 'react';
import { __ } from '../i18n/index.tsx';
import { AdminAlert, AdminButton } from '../components/AdminPrimitives.tsx';
import { ModalDialog, ModalDialogHeader } from '../components/ModalDialog.tsx';
import { form, groups, layoutPaths, routes, type LayoutNode } from './commerceLayout.ts';
import type { useCommerceLayout } from './useCommerceLayout.ts';

type Model = ReturnType<typeof useCommerceLayout>;

function labels(): Record<string, string> {
  return {
    cart: __('Cart'), checkout: __('Checkout'), account: __('My account'),
    'account-orders': __('My orders'), 'order-lookup': __('Order tracking'),
    'order-received': __('Order confirmation'), 'download-claim': __('Download claim'),
    'core/stack': __('Stack'), 'core/row': __('Row') + ' · ' + __('2 columns'), 'core/column': __('Column'),
    [form]: __('Checkout form'), 'core/cart-items': __('Cart items'),
    'core/cart-coupon': __('Coupon'), 'core/cart-summary': __('Cart summary'),
    'core/checkout-contact': __('Contact details'), 'core/checkout-address': __('Address'),
    'core/shipping-methods': __('Shipping methods'), 'core/payment-methods': __('Payment methods'),
    'core/checkout-summary': __('Order summary'), 'core/checkout-submit': __('Place order'),
    'core/customer-account': __('Customer account'), 'core/customer-addresses': __('Addresses'),
    'core/customer-orders': __('Orders'), 'core/customer-downloads': __('Downloads'),
    'core/order-tracking': __('Order tracking'), 'core/order-confirmation': __('Order confirmation'),
  };
}

function ordered(nodes: LayoutNode[], name: Record<string, string>, model: Model) {
  return <ol className="m-0 list-none space-y-1 border-l border-zinc-200 pl-3">
    {nodes.map(n => <li key={n.id}>
      {n.block_id === form ? <strong className="block py-1">{name[form]}</strong> :
        <AdminButton size="sm" variant={model.file?.step.selected === n.id ? 'primary' : 'ghost'}
          data-testid={'layout-node-' + n.id} aria-pressed={model.file?.step.selected === n.id}
          disabled={model.busy} onClick={() => model.pick(n.id)}>{name[n.block_id]}</AdminButton>}
      {n.children?.length ? ordered(n.children, name, model) : null}
    </li>)}
  </ol>;
}

function diagram(nodes: LayoutNode[], name: Record<string, string>, selected: string) {
  return nodes.map(n => <div key={n.id} className={'min-w-0 rounded-lg border p-2 ' +
    (selected === n.id ? 'border-blue-500 bg-blue-50' : 'border-zinc-200 bg-white')}>
    <span className="text-xs font-medium">{name[n.block_id]}</span>
    {n.children?.length ? <div className={n.block_id === 'core/row' ? 'mt-2 grid gap-2 md:grid-cols-2' : 'mt-2 grid gap-2'}>
      {diagram(n.children, name, selected)}
    </div> : null}
  </div>);
}

function position(nodes: LayoutNode[], selected: string): { node: LayoutNode; index: number; remaining: number } | undefined {
  for (const [index, node] of nodes.entries()) {
    if (node.id === selected) return { node, index, remaining: nodes.length - index };
    const child = node.children && position(node.children, selected);
    if (child) return child;
  }
}

function Controls({ model }: { model: Model }) {
  const [count, setCount] = useState(1);
  const [group, setGroup] = useState(groups[0]);
  const file = model.file!;
  const { node, index, remaining } = position(file.step.doc.blocks, file.step.selected)!;
  const name = labels();
  const disabled = model.readOnly || model.busy;
  const options = groups.map(g => <option key={g} value={g}>{name[g]}</option>);
  return <div className="flex flex-wrap items-center gap-2 rounded-lg border border-zinc-200 p-2 text-sm">
    <strong>{name[node.block_id]}</strong>
    <AdminButton size="sm" data-testid="layout-up" disabled={disabled || index === 0} onClick={() => model.edit('up')}>{__('Move up')}</AdminButton>
    <AdminButton size="sm" data-testid="layout-down" disabled={disabled || remaining === 1} onClick={() => model.edit('down')}>{__('Move down')}</AdminButton>
    {groups.includes(node.block_id) && <>
      <select aria-label={__('Group type')} className="rounded border p-1" disabled={disabled} value={node.block_id}
        data-testid="layout-type" onChange={event => model.edit('type', event.target.value)}>{options}</select>
      <AdminButton size="sm" disabled={disabled} onClick={() => model.edit('ungroup')}>{__('Ungroup')}</AdminButton>
    </>}
    <div className="flex w-full flex-wrap items-center gap-2">
      <label>{__('Group from selection')} <select className="rounded border p-1" disabled={disabled}
        data-testid="layout-count" value={Math.min(count, remaining)} onChange={event => setCount(Number(event.target.value))}>
        {Array.from({ length: remaining }, (_, i) => <option key={i} value={i + 1}>{i + 1}</option>)}
      </select></label>
      <select aria-label={__('New group type')} className="rounded border p-1" disabled={disabled} value={group}
        onChange={event => setGroup(event.target.value)}>{options}</select>
      <AdminButton size="sm" data-testid="layout-wrap" disabled={disabled} onClick={() => model.edit('wrap', group, Math.min(count, remaining))}>{__('Wrap in group')}</AdminButton>
    </div>
  </div>;
}

export function StudioCommerceLayouts({ model, locale }: { model: Model; locale: string }) {
  const { source, file, busy, readOnly } = model;
  if (!model.open || !model.available) return null;
  const name = labels();
  const close = () => void model.leave(true);
  return <ModalDialog title={__('Commerce layouts')} testId="commerce-layouts" onClose={close} busy={busy}
    maxWidthClass="w-[min(66rem,calc(100vw-2rem))]">
    <ModalDialogHeader title={model.styles.file ? __('Store styles') : file ? name[file.route] : __('Commerce layouts')} busy={busy} onClose={close} />
    <div className="space-y-3 text-sm">
      {model.error && <AdminAlert tone="error" role="alert">{model.error}</AdminAlert>}
      {(model.notice || busy) && <p data-testid="layout-status" role="status">{model.notice || __('Loading…')}</p>}
      {source && <>
        <p className="m-0 break-all font-mono text-xs">{source.list.theme_id} · {locale} {file?.path}</p>
        {file?.creating && <AdminAlert tone="warning">
          {file.creating.local ? __('Only this language will use the new layout.') : __('All languages without a localized layout will use this file.')}
          {file.creating.html && ' '+__('The new layout will take priority over custom HTML. The original HTML will be kept.')}
        </AdminAlert>}
        {file && layoutPaths(file.route, locale, source.list.files).shared === file.path &&
          <p>{__('Edit an existing theme file. Shared layouts apply to every language without its own file.')}</p>}
        {!source.enabled && <AdminAlert tone="warning">{__('Commerce is disabled.')}</AdminAlert>}
        {(!source.list.editable || !source.list.is_active || (file && !busy && readOnly)) &&
          <AdminAlert tone="warning">{__('Read only')} {source.list.readonly_reason}</AdminAlert>}
        {model.styles.file ? <StudioCommerceStyles model={model.styles} back={() => void model.leave(false)} /> : !file ? <>
          <AdminButton data-testid="styles-open" disabled={busy || !model.styles.available}
            onClick={() => model.styles.load()}>{__('Store styles')}</AdminButton>
          {!model.styles.available && <p>{__('Store styles require an active folder theme with an editable theme.json and enabled Commerce.')}</p>}
          <p>{__('Open an existing file or start from the default layout. Nothing changes until you save.')}</p>
          {source.enabled && !source.list.commerce_create && <p>{__('Creating layouts requires an active, writable folder theme.')}</p>}
          <ul className="m-0 list-none divide-y divide-zinc-200 p-0">
            {routes.map(route => {
              const { effective, localized } = layoutPaths(route, locale, source.list.files);
              return <li className="flex flex-wrap items-center justify-between gap-2 py-3" key={route}>
                <div className="min-w-0"><strong>{name[route]}</strong>
                  <p className="my-1 break-all text-xs text-zinc-600">{effective ?? __('No editable JSON layout for this language.')}</p>
                </div>
                {effective && <AdminButton size="sm" data-testid={'layout-open-' + route} disabled={busy}
                  onClick={() => model.select(route, effective)}>{localized ? __('Open localized layout') : __('Open shared layout')}</AdminButton>}
                {model.target(source,route,false) && <AdminButton size="sm" disabled={busy}
                  data-testid={'layout-create-'+route} onClick={()=>model.create(route,false)}>{__('Create from default layout')}</AdminButton>}
                {model.target(source,route,true) && <AdminButton size="sm" disabled={busy}
                  data-testid={'layout-local-'+route} onClick={()=>model.create(route,true)}>{__('Create for this language')} · {locale}</AdminButton>}
              </li>;
            })}
          </ul>
        </> : <>
          <div className="flex flex-wrap items-center gap-2">
            <AdminButton size="sm" disabled={busy} data-testid="layout-back" onClick={() => void model.leave(false)}>{__('All layouts')}</AdminButton>
            <AdminButton size="sm" disabled={busy || readOnly || !file.past.length} data-testid="layout-undo" onClick={() => model.history(false)}>{__('Undo')}</AdminButton>
            <AdminButton size="sm" disabled={busy || readOnly || !file.future.length} data-testid="layout-redo" onClick={() => model.history(true)}>{__('Redo')}</AdminButton>
            <AdminButton variant="primary" className="ml-auto" data-testid="layout-save" disabled={!model.canSave} onClick={model.save}>{__('Save theme file')}</AdminButton>
          </div>
          <p>{__('Saving changes the live theme file. The diagram shows structure only. The server controls prices and totals.')}</p>
          <Controls key={file.step.selected} model={model} />
          <div className="grid gap-4 md:grid-cols-[minmax(0,2fr)_minmax(0,3fr)]">
            <div className="min-w-0 overflow-x-auto"><h4 className="mb-2 mt-0 font-semibold">{__('Components')}</h4>
              {ordered(file.step.doc.blocks, name, model)}
            </div>
            <div className="space-y-2 overflow-x-auto rounded-lg bg-zinc-50 p-3" data-testid="layout-diagram">
              {diagram(file.step.doc.blocks, name, file.step.selected)}
            </div>
          </div>
          {model.dirty && <details><summary className="cursor-pointer">{__('Copy unsaved layout')}</summary>
            <textarea className="mt-2 h-36 w-full rounded border p-2 font-mono text-xs" readOnly aria-label={__('Unsaved layout JSON')}
              onFocus={e => e.target.select()} value={JSON.stringify(file.step.doc, null, 2)} />
          </details>}
        </>}
      </>}
    </div>
  </ModalDialog>;
}
