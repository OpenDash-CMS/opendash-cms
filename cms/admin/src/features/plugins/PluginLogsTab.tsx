import React, { useEffect, useState } from 'react';
import { getPluginLogs, type PluginLogEntry } from '../../api/plugins.ts';
import {
  ADMIN_TOOLBAR_SELECT_CLASS,
  AdminAlert,
  AdminBadge,
  AdminButton,
  AdminEmptyState,
  AdminSubPanel,
} from '../../components/AdminPrimitives.tsx';
import { enumLabel } from '../../i18n/enumLabels.ts';
import { formatSiteDateTime } from '../../i18n/format.ts';
import { useI18n } from '../../i18n/index.tsx';
import type { PluginSummary } from '../../types.ts';
import { PluginCronJobsSection } from './PluginCronJobsSection.tsx';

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
  const [levelFilter, setLevelFilter] = useState<string>('');
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState('');
  const [reloadTick, setReloadTick] = useState(0);

  const targetPlugin = plugins.find(p => p.id === selectedPluginId) ?? plugins[0];
  const targetId = targetPlugin?.id ?? '';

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
          setError(err instanceof Error ? err.message : __('Could not load plugin logs.'));
        }
      })
      .finally(() => {
        if (!controller.signal.aborted) setLoading(false);
      });
    return () => controller.abort();
  }, [targetId, reloadTick, __]);

  const filteredItems = levelFilter
    ? items.filter(item => item.level.toLowerCase() === levelFilter)
    : items;

  return (
    <div className="space-y-5" data-testid="plugin-logs-tab">
      <AdminSubPanel as="section" divider={false} className="space-y-3" aria-labelledby="plugin-logs-heading">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex flex-wrap items-center gap-2">
            <h3 id="plugin-logs-heading" className="text-sm font-semibold text-zinc-950">
              {__('Plugin execution logs')}
            </h3>
            {plugins.length > 0 && (
              <select
                aria-label={__('Select plugin for logs')}
                className={ADMIN_TOOLBAR_SELECT_CLASS}
                value={targetId}
                onChange={e => onSelectPluginId(e.target.value)}
              >
                {plugins.map(p => (
                  <option key={p.id} value={p.id}>
                    {p.name} ({p.id})
                  </option>
                ))}
              </select>
            )}
            {targetId && (
              <select
                aria-label={__('Filter logs by level')}
                data-testid="plugin-logs-level-filter"
                className={ADMIN_TOOLBAR_SELECT_CLASS}
                value={levelFilter}
                onChange={e => setLevelFilter(e.target.value)}
              >
                <option value="">{__('All levels')}</option>
                <option value="info">{enumLabel('info')}</option>
                <option value="warn">{enumLabel('warning')}</option>
                <option value="error">{__('Error')}</option>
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
            {__('Reload logs')}
          </AdminButton>
        </div>

        {!targetId && <AdminEmptyState>{__('No plugins installed.')}</AdminEmptyState>}
        {loading && <p role="status" className="text-xs text-zinc-500">{__('Loading plugin logs…')}</p>}
        {error && <AdminAlert tone="error">{error}</AdminAlert>}
        {!loading && targetId && !error && filteredItems.length === 0 && (
          <AdminEmptyState className="py-6">
            {levelFilter
              ? __('No log entries match the selected level.')
              : __('No log entries recorded for this plugin yet.')}
          </AdminEmptyState>
        )}
        {filteredItems.length > 0 && (
          <ul className="list-none space-y-2 pl-0">
            {filteredItems.map(item => {
              const levelLabel = item.level === 'error'
                ? __('Error')
                : item.level === 'warn'
                  ? enumLabel('warning')
                  : enumLabel(item.level);
              return (
                <li key={item.id} className="rounded-lg border border-zinc-200 bg-zinc-50/70 p-3 text-xs">
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <div className="flex items-center gap-2">
                      <AdminBadge tone={item.level === 'error' ? 'danger' : item.level === 'warn' ? 'warning' : 'neutral'}>
                        {levelLabel}
                      </AdminBadge>
                      <span className="font-mono text-[11px] text-zinc-500">{item.correlation_id}</span>
                    </div>
                    <span className="font-mono text-[11px] text-zinc-500">{formatSiteDateTime(item.created_at)}</span>
                  </div>
                  <p className="mt-1.5 break-words text-zinc-800">{item.message}</p>
                </li>
              );
            })}
          </ul>
        )}
      </AdminSubPanel>

      {targetId && (
        <PluginCronJobsSection
          pluginId={targetId}
          hasCronPermission={Boolean(targetPlugin?.permissions?.cron)}
          reloadTick={reloadTick}
        />
      )}
    </div>
  );
};
