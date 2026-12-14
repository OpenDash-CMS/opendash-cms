import { useEffect, useState } from 'react';
import { __ } from '../i18n/index.tsx';
import {
  getNewTermEffectiveConfig, listEffectiveTaxonomies, listTaxonomyDefinitions,
  type EffectiveTermEditorConfig,
} from '../api/taxonomy.ts';

const fields = ['taxonomy_key', 'field_key', 'title_key', 'body_key', 'link_key'];
export const accordionControls = new Set(['source', ...fields]);

type Choice = { key: string; label: string };
type Props = {
  values: Record<string, unknown>;
  typeKey?: string;
  change: (values: Record<string, unknown>) => void;
};

export function AccordionBindingFields({ values, typeKey, change }: Props) {
  const bound = values.source === 'term_repeater';
  const read = (k: string) => typeof values[k] === 'string' ? values[k] : '';
  const kind = read('taxonomy_key');
  const key = read('field_key');
  const [types, setTypes] = useState<{ type: string; choices: Choice[] }>();
  const [config, setConfig] = useState<EffectiveTermEditorConfig>();
  const [failed, setFailed] = useState(false);
  const choices = types?.type === typeKey ? types?.choices : undefined;
  const eligible = choices?.some(t => t.key === kind) ?? false;
  useEffect(() => {
    setTypes(undefined);
    setFailed(false);
    if (!bound || !typeKey) return;
    const controller = new AbortController();
    const signal = controller.signal;
    Promise.all([listEffectiveTaxonomies(typeKey, signal), listTaxonomyDefinitions(signal)])
      .then(([allowed, all]) => {
        if (!signal.aborted) setTypes({ type: typeKey, choices: all.filter(t => allowed.includes(t.key) && t.public) });
      }).catch(() => { if (!signal.aborted) setFailed(true); });
    return () => controller.abort();
  }, [bound, typeKey]);
  useEffect(() => {
    setConfig(undefined);
    if (!bound || !eligible) return;
    setFailed(false);
    const controller = new AbortController();
    getNewTermEffectiveConfig(kind, controller.signal).then(value => {
      if (controller.signal.aborted) return;
      if (value.binding_sources === undefined) setFailed(true);
      else setConfig(value);
    }).catch(() => { if (!controller.signal.aborted) setFailed(true); });
    return () => controller.abort();
  }, [bound, eligible, kind, typeKey]);

  const active = eligible && config?.taxonomy.key === kind ? config : undefined;
  const sources = active?.binding_sources;
  const defs = active?.groups.flatMap(g => g.fields) ?? [];
  const repeaters = defs.filter(field => Object.hasOwn(sources ?? {}, field.key));
  const children = repeaters.find(r => r.key === key)?.fields ?? [];
  const compatible = (...types: string[]) =>
    children.filter(child => types.includes(sources?.[key]?.[child.key] ?? ''));

  function choose(name: string, value: string) {
    const next = { ...values, [name]: value };
    if (name === 'taxonomy_key' || name === 'field_key') {
      for (const dependent of fields.slice(fields.indexOf(name) + 1)) delete next[dependent];
    }
    change(next);
  }

  function select(name: string, title: string, options: Choice[], disabled = false) {
    const value = name === 'source' ? (bound ? 'term_repeater' : 'manual') : read(name);
    const missing = value && !options.some(o => o.key === value);
    return <label className="block text-xs font-medium">
      {title}
      <select value={value} disabled={disabled} data-testid={'accordion-' + name}
        className="mt-1 w-full rounded border border-zinc-300 bg-white p-2 disabled:opacity-60"
        onChange={event => choose(name, event.target.value)}>
        {name !== 'source' && <option value="">{name === 'link_key' ? __('None') : __('Select')}</option>}
        {missing && <option disabled value={value}>{value}</option>}
        {options.map(o => <option key={o.key} value={o.key}>{o.label}</option>)}
      </select>
      {missing && !disabled && <span role="alert" className="text-amber-800">{__('This mapping is no longer available.')}</span>}
    </label>;
  }
  return <div className="space-y-3">
    {select('source', __('Question source'), [
      { key: 'manual', label: __('Manual') },
      { key: 'term_repeater', label: __('Category Repeater') },
    ])}
    {bound && <>
      <p className="text-xs text-zinc-600">{__('Edit the questions on the first linked category. Your manual items are kept.')}</p>
      {(!typeKey || failed) && <p role="status" className="text-xs text-amber-800">
        {__('No public source is available in this context. Saved mappings are retained.')}
      </p>}
      {select('taxonomy_key', __('Taxonomy'), choices ?? [], !choices)}
      {select('field_key', __('Repeater field'), repeaters, !sources)}
      {active && !repeaters.length && <p role="status" className="text-xs">{__('Add a public Repeater to this taxonomy first.')}</p>}
      {select('title_key', __('Question field'), compatible('text'), !sources?.[key])}
      {select('body_key', __('Answer field'), compatible('text', 'textarea'), !sources?.[key])}
      {select('link_key', __('Link field'), compatible('link'), !sources?.[key])}
    </>}
  </div>;
}
