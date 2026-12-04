import { metadataLabel } from '../../i18n/metadata.ts';
import React, { useEffect, useState } from 'react';
import { getDashboardWidgets, type EffectiveDashboardWidget } from '../../api/dashboard.ts';
import { requestJson } from '../../api/client.ts';
import { AdminBadge, AdminButton } from '../../components/AdminPrimitives.tsx';
import { useI18n } from '../../i18n/index.tsx';
interface WidgetPayload {
  value?: string | number;
  label?: string;
  tone?: 'neutral' | 'success' | 'warning';
  items?: Array<{ title: string; subtitle?: string; href?: string }>;
  status?: 'ok' | 'warn' | 'error';
  message?: string;
}

export const DashboardWidgetsSection: React.FC<{
  retryVersion: number;
  csrfToken?: string | null;
}> = ({ retryVersion, csrfToken }) => {
  const { __ } = useI18n();
  const [widgets, setWidgets] = useState<EffectiveDashboardWidget[]>([]);
  const [dataMap, setDataMap] = useState<Record<string, WidgetPayload>>({});
  const [busyKey, setBusyKey] = useState<string | null>(null);

  useEffect(() => {
    const controller = new AbortController();
    getDashboardWidgets(controller.signal)
      .then((res) => {
        setWidgets(res.items);
        for (const w of res.items) {
          if (w.route_path) {
            const key = `${w.owner_id}:${w.local_key}`;
            requestJson<WidgetPayload>(w.route_path, {
              signal: controller.signal,
              defaultErrorMessage: __('Could not load widget data.'),
            })
              .then((payload) => setDataMap((prev) => ({ ...prev, [key]: payload })))
              .catch(() => {});
          }
        }
      })
      .catch(() => {});
    return () => controller.abort();
  }, [retryVersion, __]);

  if (widgets.length === 0) return null;

  const runAction = async (w: EffectiveDashboardWidget) => {
    if (!w.action_id || !csrfToken) return;
    const key = `${w.owner_id}:${w.local_key}`;
    setBusyKey(key);
    try {
      const res = await requestJson<{ data?: WidgetPayload }>(
        `/api/admin/plugins/${encodeURIComponent(w.owner_id)}/actions/${encodeURIComponent(w.action_id)}`,
        {
          method: 'POST',
          contentType: 'application/json',
          csrfToken,
          body: JSON.stringify({}),
          defaultErrorMessage: __('Could not run widget action.'),
        },
      );
      if (res.data) setDataMap((prev) => ({ ...prev, [key]: res.data! }));
    } finally {
      setBusyKey(null);
    }
  };

  return (
    <div className="space-y-3 pt-2" data-testid="dashboard-plugin-widgets">
      <h3 className="text-sm font-semibold text-zinc-900">{__('Plugin Widgets')}</h3>
      <div className="grid min-w-0 grid-cols-1 gap-3 md:grid-cols-2 xl:grid-cols-3">
        {widgets.map((w) => {
          const key = `${w.owner_id}:${w.local_key}`;
          const payload = dataMap[key];
          return (
            <article key={key} className="min-w-0 space-y-2 rounded-xl border border-zinc-200 bg-white p-4">
              <div className="flex items-start justify-between gap-2">
                <div>
                  <h4 className="text-sm font-semibold text-zinc-950">{metadataLabel(w, 'title', w.title)}</h4>
                  {w.description && <p className="text-xs text-zinc-500">{metadataLabel(w, 'description', w.description)}</p>}
                </div>
                <AdminBadge tone="neutral">{w.owner_id}</AdminBadge>
              </div>
              {w.kind === 'stat' && payload && (
                <p className="text-2xl font-semibold tabular-nums text-zinc-950">
                  {payload.value ?? '—'}
                  {payload.label && <span className="ml-2 text-xs font-normal text-zinc-500">{metadataLabel(payload, 'label', payload.label)}</span>}
                </p>
              )}
              {w.kind === 'status' && payload && (
                <AdminBadge tone={payload.status === 'ok' ? 'success' : 'warning'}>
                  {payload.message ?? payload.status ?? 'ok'}
                </AdminBadge>
              )}
              {w.kind === 'list' && payload?.items && (
                <ul className="space-y-1 text-xs text-zinc-700">
                  {payload.items.slice(0, 5).map((item, idx) => (
                    <li key={idx} className="truncate">{metadataLabel(item, 'title', item.title)}</li>
                  ))}
                </ul>
              )}
              {w.kind === 'action' && w.action_id && (
                <AdminButton
                  size="sm"
                  variant="secondary"
                  disabled={busyKey === key || !csrfToken}
                  onClick={() => void runAction(w)}
                >
                  {busyKey === key ? __('Running...') : __('Run')}
                </AdminButton>
              )}
            </article>
          );
        })}
      </div>
    </div>
  );
};
