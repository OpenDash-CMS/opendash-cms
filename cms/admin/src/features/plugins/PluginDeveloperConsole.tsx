import React from 'react';
import type { PluginSummary } from '../../types.ts';
import { AdminButton } from '../../components/AdminPrimitives.tsx';
import { __, useI18n } from '../../i18n/index.tsx';

export const PluginDeveloperConsole: React.FC<{
  plugins: readonly PluginSummary[]; selected?: PluginSummary; input: string; output: string; busy: boolean;
  onSelect: (id: string) => void; onInputChange: (value: string) => void; onRun: () => void;
}> = ({ plugins, selected, input, output, busy, onSelect, onInputChange, onRun }) => {
  useI18n();
  return <section className="max-w-2xl space-y-3" aria-labelledby="plugin-run-heading">
    <h3 id="plugin-run-heading" className="text-sm font-semibold">{__("Developer Console (JSON)")}</h3>
    <label className="flex flex-col gap-1 text-xs font-medium">
      <span>{__("Select a plugin")}</span>
      <select className="h-9 rounded-md border border-zinc-300 bg-white px-2.5 text-sm text-zinc-900 focus:border-od-accent focus:outline-none" value={selected?.id ?? ''} disabled={busy}
        onChange={e => onSelect(e.target.value)}>
        <option value="">{__("Select a plugin")}</option>
        {plugins.map(plugin => <option key={plugin.id} value={plugin.id}>{plugin.name} ({plugin.id})</option>)}
      </select>
    </label>
    {selected && !selected.enabled && <p className="text-xs text-amber-800">{__("The plugin is disabled. You can re-enable it after reviewing its permissions.")}</p>}
    <label htmlFor="plugin-input-json" className="flex flex-col gap-1 text-xs font-medium">
      <span>{__("JSON payload")}</span>
      <textarea id="plugin-input-json" rows={5} className="rounded-md border border-zinc-300 bg-white p-2.5 font-mono text-xs text-zinc-900 focus:border-od-accent focus:outline-none"
        value={input} onChange={e => onInputChange(e.target.value)} disabled={busy} />
    </label>
    <AdminButton id="btn-run-plugin" variant="primary" loading={busy} disabled={!selected?.enabled} onClick={onRun}>{__("Run plugin")}</AdminButton>
    {output && <pre id="plugin-output" className="max-h-64 overflow-auto whitespace-pre-wrap break-all rounded bg-zinc-100 p-3 text-xs">{output}</pre>}
  </section>;
};
