import React, { useEffect, useState } from 'react';
import { useI18n } from '../../i18n/index.tsx';
import { getPluginLogs, type PluginLogEntry } from '../../api/plugins.ts';
import { AdminAlert, AdminBadge, AdminButton } from '../../components/AdminPrimitives.tsx';
import type { PluginSummary } from '../../types.ts';

interface PluginLogsTabProps {
  plugins: PluginSummary[];
  selectedPluginId: string;
  onSelectPluginId: (id: string) => void;
}

export const PluginLogsTab: React.FC<PluginLogsTabProps> = ({
  plugins,
  selectedPluginId,
  onSelectPluginId,
}) => {
  const { __ } = useI18n();
  const [items, setItems] = useState<PluginLogEntry[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState('');
  const [reloadTick, setReloadTick] = useState(0);

  const targetId = selectedPluginId || plugins[0]?.id || '';

  useEffect(() => {
    if (!targetId) {
      setItems([]);
      return;
    }
    const controller = new AbortController();
    setLoading(true);
    setError('');
    getPluginLogs(targetId, 50, controller.signal)
      .then(res => setItems(res.items))
      .catch(err => {
        if (!controller.signal.aborted) {
          setError(err instanceof Error ? err.message : __("Could not load plugin logs."));
        }
      })
      .finally(() => {
        if (!controller.signal.aborted) setLoading(false);
      });
    return () => controller.abort();
  }, [targetId, reloadTick, __]);

  return (
    <section className="space-y-3" aria-labelledby="plugin-logs-heading" data-testid="plugin-logs-tab">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex flex-wrap items-center gap-2">
          <h3 id="plugin-logs-heading" className="text-sm font-semibold text-zinc-950">
            {__("Plugin execution logs")}
          </h3>
          {plugins.length > 0 && (
            <select
              aria-label={__("Select plugin for logs")}
              value={targetId}
              onChange={e => onSelectPluginId(e.target.value)}
              className="h-8 rounded-md border border-zinc-300 bg-white px-2.5 text-xs text-zinc-800 focus:border-od-accent focus:outline-none"
            >
              {plugins.map(p => (
                <option key={p.id} value={p.id}>
                  {p.name} ({p.id})
                </option>
              ))}
            </select>
          )}
        </div>
        <AdminButton
          variant="secondary"
          size="sm"
          loading={loading}
          disabled={!targetId}
          onClick={() => setReloadTick(n => n + 1)}
        >
          {__("Reload logs")}
        </AdminButton>
      </div>

      {!targetId && (
        <div className="rounded-xl border border-dashed border-zinc-200 bg-zinc-50/50 px-4 py-8 text-center text-sm text-zinc-500">
          {__("No plugins installed.")}
        </div>
      )}
      {loading && <p role="status" className="text-xs text-zinc-500">{__("Loading plugin logs…")}</p>}
      {error && <AdminAlert tone="error">{error}</AdminAlert>}
      {!loading && targetId && !error && items.length === 0 && (
        <div className="rounded-xl border border-dashed border-zinc-200 bg-zinc-50/50 px-4 py-8 text-center text-sm text-zinc-500">
          {__("No log entries recorded for this plugin yet.")}
        </div>
      )}
      {items.length > 0 && (
        <ul className="space-y-2">
          {items.map(item => (
            <li key={item.id} className="rounded-lg border border-zinc-200 bg-white p-3 text-xs">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="flex items-center gap-2">
                  <AdminBadge tone={item.level === 'error' ? 'danger' : item.level === 'warn' ? 'warning' : 'neutral'}>
                    {item.level}
                  </AdminBadge>
                  <span className="font-mono text-[11px] text-zinc-500">{item.correlation_id}</span>
                </div>
                <span className="font-mono text-[11px] text-zinc-400">{item.created_at}</span>
              </div>
              <p className="mt-1.5 break-words text-zinc-800">{item.message}</p>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
};
