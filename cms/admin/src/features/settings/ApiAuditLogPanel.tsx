import React, { useCallback, useEffect, useState } from 'react';
import { listApiAuditLogs, type ApiAuditEntry } from '../../api/auth.ts';
import { AdminBadge, AdminButton, AdminEmptyState } from '../../components/AdminPrimitives.tsx';
import { useI18n } from '../../i18n/index.tsx';

interface ApiAuditLogPanelProps {
  onApiError: (error: unknown, fallback: string) => void;
}

const RELATED_LINK_CLASS =
  'inline-flex items-center rounded-md border border-zinc-200 bg-zinc-50 px-2.5 py-1 text-xs font-medium text-zinc-700 no-underline ' +
  'transition-colors hover:border-zinc-300 hover:bg-zinc-100 hover:text-zinc-950 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent';

export const ApiAuditLogPanel: React.FC<ApiAuditLogPanelProps> = ({ onApiError }) => {
  const { __ } = useI18n();
  const [items, setItems] = useState<ApiAuditEntry[]>([]);
  const [loading, setLoading] = useState(false);

  const refresh = useCallback(async () => {
    setLoading(true);
    try {
      const res = await listApiAuditLogs(50);
      setItems(res.items);
    } catch (error) {
      onApiError(error, __('Could not load API audit logs.'));
    } finally {
      setLoading(false);
    }
  }, [onApiError, __]);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  return (
    <div className="space-y-2 pt-2">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <h4 className="text-sm font-semibold text-zinc-900">{__('Recent AI & API Activity')}</h4>
        <div className="flex flex-wrap items-center gap-2">
          <a
            href="#/tools/activity"
            data-testid="api-audit-full-history-link"
            className={RELATED_LINK_CLASS}
          >
            {__('Full activity history')}
          </a>
          <AdminButton variant="secondary" size="sm" loading={loading} onClick={() => void refresh()}>
            {__('Refresh')}
          </AdminButton>
        </div>
      </div>
      {items.length === 0 ? (
        <AdminEmptyState>
          {loading ? __('Loading…') : __('No AI or API write activity recorded yet.')}
        </AdminEmptyState>
      ) : (
        <div className="w-full overflow-x-auto rounded-xl border border-zinc-200 bg-white">
          <table className="w-full min-w-[640px] text-left text-xs">
            <thead className="border-b border-zinc-200 bg-zinc-50 font-semibold uppercase tracking-wider text-zinc-600">
              <tr>
                <th className="whitespace-nowrap px-3 py-2">{__('Token')}</th>
                <th className="whitespace-nowrap px-3 py-2">{__('Method')}</th>
                <th className="whitespace-nowrap px-3 py-2">{__('Target')}</th>
                <th className="whitespace-nowrap px-3 py-2">{__('Status')}</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-zinc-100">
              {items.map((entry, idx) => (
                <tr key={`${entry.timestamp}-${entry.token_id}-${idx}`} className="hover:bg-zinc-50/70">
                  <td className="px-3 py-2 font-mono text-zinc-700">{entry.token_prefix}...</td>
                  <td className="px-3 py-2 font-medium text-zinc-900">{entry.method}</td>
                  <td className="px-3 py-2 font-mono text-zinc-700">{entry.target}</td>
                  <td className="px-3 py-2">
                    <AdminBadge tone={entry.outcome === 'ok' ? 'success' : 'neutral'}>
                      {String(entry.status)}
                    </AdminBadge>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </div>
  );
};
