import React from 'react';
import type { PluginSummary } from '../../types.ts';
import { ADMIN_CONTROL_CLASS, AdminAlert, AdminButton } from '../../components/AdminPrimitives.tsx';
import { __, useI18n } from '../../i18n/index.tsx';

export const PluginDeveloperConsole: React.FC<{
  plugins: readonly PluginSummary[]; selected?: PluginSummary; input: string; output: string; busy: boolean;
  onSelect: (id: string) => void; onInputChange: (value: string) => void; onRun: () => void;
}> = ({ plugins, selected, input, output, busy, onSelect, onInputChange, onRun }) => {
  useI18n();
  return <section className="max-w-2xl space-y-3" aria-labelledby="plugin-run-heading">
    <h3 id="plugin-run-heading" className="text-sm font-semibold text-zinc-950">{__("Developer Console (JSON)")}</h3>
    <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
      <span>{__("Select a plugin")}</span>
      <select className={ADMIN_CONTROL_CLASS} value={selected?.id ?? ''} disabled={busy}
        onChange={e => onSelect(e.target.value)}>
        <option value="">{__("Select a plugin")}</option>
        {plugins.map(plugin => <option key={plugin.id} value={plugin.id}>{plugin.name} ({plugin.id})</option>)}
      </select>
    </label>
    {selected && !selected.enabled && (
      <AdminAlert tone="warning">{__("The plugin is disabled. You can re-enable it after reviewing its permissions.")}</AdminAlert>
    )}
    <label htmlFor="plugin-input-json" className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
      <span>{__("JSON payload")}</span>
      <textarea
        id="plugin-input-json"
        rows={5}
        className="w-full min-w-0 rounded-md border border-zinc-300 bg-white p-2.5 font-mono text-xs text-zinc-900 placeholder:text-zinc-400 focus:border-od-accent focus:outline-none focus-visible:outline-2 focus-visible:outline-od-accent disabled:bg-zinc-100 disabled:opacity-60"
        value={input}
        disabled={busy}
        onChange={e => onInputChange(e.target.value)}
      />
    </label>
    <AdminButton id="btn-run-plugin" variant="primary" loading={busy} disabled={!selected?.enabled} onClick={onRun}>{__("Run plugin")}</AdminButton>
    {output && <pre id="plugin-output" className="max-h-64 overflow-auto whitespace-pre-wrap break-all rounded-lg border border-zinc-200 bg-zinc-50 p-3 text-xs">{output}</pre>}
  </section>;
};
