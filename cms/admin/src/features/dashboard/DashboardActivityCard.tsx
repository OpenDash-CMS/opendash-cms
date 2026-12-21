import React, { useEffect, useState } from 'react';
import { listActivityLogs, type ActivityLogItem } from '../../api/activity.ts';
import { AdminBadge, AdminButton, AdminTabs } from '../../components/AdminPrimitives.tsx';
import { formatSiteDateTime } from '../../i18n/format.ts';
import { useI18n } from '../../i18n/index.tsx';
import { singleEditHashForEntry } from '../editor/singleEditHelpers.ts';

interface DashboardActivityCardProps {
  isAdmin: boolean;
  retryVersion: number;
  onApiError: (error: unknown, fallback: string) => void;
}

type QuickFilter = 'all' | 'user' | 'agent' | 'content' | 'auth';

export function targetHrefForActivity(item: ActivityLogItem): string | null {
  if (item.action === 'entry.delete') return null;
  if (item.category === 'content' && item.target_type && item.target_id && /^\d+$/.test(item.target_id)) {
    return singleEditHashForEntry(item.target_type, Number(item.target_id));
  }
  if (item.category === 'studio') return '#/studio';
  if (
    item.action === 'package.updated'
    || item.action === 'package.auto_updated'
    || item.action === 'package.rolled_back'
    || item.action === 'updates.policy_updated'
  ) {
    return '#/system/updates';
  }
  return null;
}

export function formatRelativeTime(
  iso: string,
  __: (msgid: string, params?: Record<string, string | number>) => string,
): string {
  const ts = Date.parse(iso);
  if (Number.isNaN(ts)) return iso;
  const diffSec = Math.max(0, Math.floor((Date.now() - ts) / 1000));
  if (diffSec < 60) return __('Just now');
  const diffMin = Math.floor(diffSec / 60);
  if (diffMin < 60) return __('{{count}}m ago', { count: diffMin }).replace('{{count}}', String(diffMin));
  const diffHr = Math.floor(diffMin / 60);
  if (diffHr < 24) return __('{{count}}h ago', { count: diffHr }).replace('{{count}}', String(diffHr));
  const diffDay = Math.floor(diffHr / 24);
  return __('{{count}}d ago', { count: diffDay }).replace('{{count}}', String(diffDay));
}

export function describeActivityAction(
  item: ActivityLogItem,
  __: (msgid: string) => string,
): string {
  switch (item.action) {
    case 'login': return __('signed in');
    case 'login_failed': return __('failed sign-in attempt');
    case 'logout': return __('signed out');
    case 'token.create': return __('created API token');
    case 'token.revoke': return __('revoked API token');
    case 'entry.create': return __('created draft');
    case 'entry.update': return __('updated');
    case 'entry.publish': return __('published');
    case 'entry.trash': return __('moved to trash');
    case 'entry.restore': return __('restored from trash');
    case 'entry.delete': return __('deleted');
    case 'media.upload': return __('uploaded media');
    case 'media.replace': return __('replaced media');
    case 'media.delete': return __('deleted media');
    case 'settings.update': return __('updated settings');
    case 'theme.activate': return __('activated theme');
    case 'plugin.enable': return __('enabled plugin');
    case 'plugin.disable': return __('disabled plugin');
    case 'user.create': return __('created user');
    case 'user.update': return __('updated user');
    case 'package.updated': return __('updated official package');
    case 'package.auto_updated': return __('auto-updated official package');
    case 'package.rolled_back': return __('rolled back official package');
    case 'updates.policy_updated': return __('updated Official Updates policy');
    default: return item.action.replace(/[._]+/g, ' ');
  }
}

export const DashboardActivityCard: React.FC<DashboardActivityCardProps> = ({
  isAdmin,
  retryVersion,
  onApiError,
}) => {
  const { __ } = useI18n();
  const [filter, setFilter] = useState<QuickFilter>('all');
  const [items, setItems] = useState<ActivityLogItem[]>([]);
  const [loading, setLoading] = useState(true);
  const [localRefresh, setLocalRefresh] = useState(0);

  useEffect(() => {
    const controller = new AbortController();
    setLoading(true);
    const params =
      filter === 'user' || filter === 'agent'
        ? { limit: 10, actor_type: filter }
        : filter === 'content' || filter === 'auth'
          ? { limit: 10, category: filter }
          : { limit: 10 };

    void listActivityLogs(params, controller.signal)
      .then((res) => {
        if (!controller.signal.aborted) setItems(res.items);
      })
      .catch((err) => {
        if (!controller.signal.aborted) {
          onApiError(err, __('Could not load activity history.'));
        }
      })
      .finally(() => {
        if (!controller.signal.aborted) setLoading(false);
      });
    return () => controller.abort();
  }, [filter, retryVersion, localRefresh, onApiError, __]);

  const filters: { id: QuickFilter; label: string }[] = isAdmin
    ? [
        { id: 'all', label: __('All') },
        { id: 'user', label: __('User') },
        { id: 'agent', label: __('Agent') },
        { id: 'content', label: __('Content') },
        { id: 'auth', label: __('Access') },
      ]
    : [
        { id: 'all', label: __('All') },
        { id: 'user', label: __('User') },
        { id: 'agent', label: __('Agent') },
      ];

  return (
    <section className="rounded-xl border border-zinc-200 bg-white p-4" aria-labelledby="dashboard-activity-heading">
      <div className="flex flex-wrap items-center justify-between gap-2 pb-3">
        <div>
          <h3 id="dashboard-activity-heading" className="text-sm font-semibold text-zinc-950">
            {__('Activity History')}
          </h3>
          <p className="text-xs text-zinc-500">
            {__('Recent sign-ins, content edits, and AI Agent actions.')}
          </p>
        </div>
        <div className="flex items-center gap-2">
          <AdminButton variant="secondary" size="sm" loading={loading} disabled={loading} onClick={() => setLocalRefresh((v) => v + 1)}>
            {__('Refresh')}
          </AdminButton>
          {isAdmin && (
            <a
              href="#/tools/activity"
              className="rounded text-xs font-medium text-od-accent hover:underline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent"
            >
              {__('View all history →')}
            </a>
          )}
        </div>
      </div>

      <AdminTabs wrap tabs={filters} activeId={filter} onChange={setFilter} ariaLabel={__('Filter activity')} className="mb-3" />

      {loading && items.length === 0 ? (
        <p className="py-6 text-center text-xs text-zinc-500">{__('Loading…')}</p>
      ) : items.length === 0 ? (
        <p className="py-6 text-center text-xs text-zinc-500">{__('No activity recorded yet.')}</p>
      ) : (
        <ul className="m-0 list-none divide-y divide-zinc-100 p-0">
          {items.map((item) => {
            const href = targetHrefForActivity(item);
            const actorBadge =
              item.actor_type === 'agent'
                ? item.channel === 'mcp' ? __('Agent (MCP)') : __('Agent (API)')
                : item.actor_type === 'anonymous' ? __('Anonymous') : __('User');
            return (
              <li key={item.id} className="flex flex-wrap items-center justify-between gap-2 py-2.5 text-xs">
                <div className="flex min-w-0 flex-wrap items-center gap-1.5">
                  <AdminBadge tone={item.actor_type === 'agent' ? 'success' : 'neutral'}>{actorBadge}</AdminBadge>
                  <span className="font-medium text-zinc-900">{item.actor_label}</span>
                  <span className="text-zinc-600">{describeActivityAction(item, __)}</span>
                  {item.target_title &&
                    (href ? (
                      <a href={href} className="truncate font-medium text-zinc-900 underline decoration-zinc-300 underline-offset-2 hover:decoration-zinc-900">
                        {item.target_title}
                      </a>
                    ) : (
                      <span className="truncate font-medium text-zinc-800">{item.target_title}</span>
                    ))}
                  {item.locale && (
                    <span className="rounded bg-zinc-100 px-1.5 py-0.5 text-[11px] text-zinc-600">{item.locale}</span>
                  )}
                </div>
                <div className="flex items-center gap-2 text-zinc-500">
                  {item.outcome !== 'ok' && <AdminBadge tone="warning">{String(item.http_status)}</AdminBadge>}
                  <time dateTime={item.created_at} title={formatSiteDateTime(item.created_at)}>
                    {formatRelativeTime(item.created_at, __)}
                  </time>
                </div>
              </li>
            );
          })}
        </ul>
      )}
    </section>
  );
};
