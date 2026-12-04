import { metadataLabel } from '../../i18n/metadata.ts';
import React, { useState } from 'react';
import { __, useI18n } from '../../i18n/index.tsx';
import type { UiDraftValue, UiNode } from './declarativeSchema.ts';
export const PluginNumberField: React.FC<{ id: string; label: string; value: UiDraftValue | undefined; disabled: boolean; onChange: (value: number | '') => void }> = ({ id, label, value, disabled, onChange }) => {
  useI18n();
  const [error, setError] = useState('');
  return <label className="flex flex-col gap-1 text-sm" htmlFor={id}>
    <span>{label}</span>
    <input id={id} type="number" step="any" className="rounded border border-zinc-300 px-3 py-2" disabled={disabled}
      value={typeof value === 'number' ? value : ''} aria-invalid={Boolean(error)} aria-describedby={error ? `${id}-error` : undefined}
      onChange={event => {
        if (event.target.validity.badInput || (event.target.value !== '' && !Number.isFinite(event.target.valueAsNumber))) {
          setError(__("Enter a finite number.")); return;
        }
        setError('');
        onChange(event.target.value === '' ? '' : event.target.valueAsNumber);
      }} />
    {error && <span id={`${id}-error`} role="alert" className="text-xs text-rose-700">{error}</span>}
  </label>;
};

export const PluginNodeTabs: React.FC<{ node: UiNode; prefix: string; render: (node: UiNode) => React.ReactNode }> = ({ node, prefix, render }) => {
  const children = node.children ?? [];
  const [activeId, setActiveId] = useState(children[0]?.id ?? '');
  const active = children.find(child => child.id === activeId) ?? children[0];
  return <section className="space-y-3">
    {node.label && <h4 className="text-sm font-semibold">{metadataLabel(node, 'label', node.label)}</h4>}
    <div role="tablist" aria-label={node.label ?? node.id} className="flex flex-wrap gap-2 border-b border-zinc-200 pb-2">
      {children.map(child => <button key={child.id} type="button" role="tab" aria-selected={active?.id === child.id}
        id={`${prefix}-${node.id}-tab-${child.id}`} aria-controls={`${prefix}-${node.id}-panel-${child.id}`}
        onClick={() => setActiveId(child.id)} className={`rounded px-3 py-1 text-xs ${active?.id === child.id ? 'bg-od-accent text-white' : 'border border-zinc-300'}`}>
        {child.label ?? child.id}
      </button>)}
    </div>
    {active && <div role="tabpanel" id={`${prefix}-${node.id}-panel-${active.id}`} aria-labelledby={`${prefix}-${node.id}-tab-${active.id}`}>{render(active)}</div>}
  </section>;
};
