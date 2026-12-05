import React, { useCallback, useEffect, useState } from 'react';
import { listActivityLogs, type ActivityLogItem } from '../../api/activity.ts';
import { AdminBadge, AdminButton } from '../../components/AdminPrimitives.tsx';
import { useI18n } from '../../i18n/index.tsx';
import { formatSiteDateTime } from '../../i18n/format.ts';
import { describeActivityAction, targetHrefForActivity } from '../dashboard/DashboardActivityCard.tsx';

interface ActivityHistoryPageProps {
  onApiError: (error: unknown, fallback: string) => void;
}

const PAGE_SIZE = 25;

export const ActivityHistoryPage: React.FC<ActivityHistoryPageProps> = ({ onApiError }) => {
  const { __ } = useI18n();
  const [items, setItems] = useState<ActivityLogItem[]>([]);
  const [total, setTotal] = useState(0);
  const [offset, setOffset] = useState(0);
  const [actorType, setActorType] = useState('');
  const [category, setCategory] = useState('');
  const [q, setQ] = useState('');
  const [loading, setLoading] = useState(false);

  const load = useCallback(
    async (signal?: AbortSignal) => {
      setLoading(true);
      try {
        const res = await listActivityLogs(
          {
            limit: PAGE_SIZE,
            offset,
            actor_type: actorType || undefined,
            category: category || undefined,
            q: q.trim() || undefined,
          },
          signal,
        );
        if (!signal?.aborted) {
          setItems(res.items);
          setTotal(res.total);
        }
      } catch (err) {
        if (!signal?.aborted) {
          onApiError(err, __('Could not load activity history.'));
        }
      } finally {
        if (!signal?.aborted) setLoading(false);
      }
    },
    [offset, actorType, category, q, onApiError, __],
  );

  useEffect(() => {
    const controller = new AbortController();
    void load(controller.signal);
    return () => controller.abort();
  }, [load]);

  const totalPages = Math.max(1, Math.ceil(total / PAGE_SIZE));
  const currentPage = Math.floor(offset / PAGE_SIZE) + 1;

  return (
    <section className="space-y-4" aria-labelledby="activity-history-heading">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <p className="text-xs font-semibold uppercase tracking-widest text-od-accent">{__('Utilities')}</p>
          <h2 id="activity-history-heading" className="mt-1 text-2xl font-bold tracking-tight text-zinc-950">
            {__('Activity History')}
          </h2>
          <p className="mt-1 text-sm text-zinc-600">
            {__('Audit log of User sign-ins, content edits, and AI Agent actions (retained 90 days / 10,000 entries).')}
          </p>
        </div>
        <AdminButton variant="secondary" size="sm" loading={loading} onClick={() => void load()}>
          {__('Refresh')}
        </AdminButton>
      </div>

      <div className="flex flex-wrap items-center gap-2">
        <input
          type="search"
          value={q}
          onChange={(e) => {
            setOffset(0);
            setQ(e.target.value);
          }}
          placeholder={__('Search user, action, or title...')}
          aria-label={__('Search activity')}
          className="h-9 w-full rounded-md border border-zinc-300 bg-white px-3 text-sm text-zinc-900 placeholder:text-zinc-400 focus:border-od-accent focus:outline-none sm:w-64"
        />
        <select
          value={actorType}
          onChange={(e) => {
            setOffset(0);
            setActorType(e.target.value);
          }}
          aria-label={__('Filter by actor')}
          className="h-9 rounded-md border border-zinc-300 bg-white px-2.5 text-sm text-zinc-900 focus:border-od-accent focus:outline-none"
        >
          <option value="">{__('All actors')}</option>
          <option value="user">{__('User')}</option>
          <option value="agent">{__('Agent')}</option>
          <option value="anonymous">{__('Anonymous')}</option>
        </select>
        <select
          value={category}
          onChange={(e) => {
            setOffset(0);
            setCategory(e.target.value);
          }}
          aria-label={__('Filter by category')}
          className="h-9 rounded-md border border-zinc-300 bg-white px-2.5 text-sm text-zinc-900 focus:border-od-accent focus:outline-none"
        >
          <option value="">{__('All categories')}</option>
          <option value="auth">{__('Access')}</option>
          <option value="content">{__('Content')}</option>
          <option value="studio">{__('Studio')}</option>
          <option value="media">{__('Media')}</option>
          <option value="settings">{__('Settings')}</option>
          <option value="system">{__('System')}</option>
        </select>
      </div>

      {items.length === 0 ? (
        <div className="rounded-xl border border-dashed border-zinc-200 bg-zinc-50/50 px-4 py-10 text-center text-sm text-zinc-500">
          {loading ? __('Loading…') : __('No activity recorded yet.')}
        </div>
      ) : (
        <div className="w-full overflow-x-auto rounded-xl border border-zinc-200 bg-white">
          <table className="w-full min-w-[680px] text-left text-xs">
            <thead className="border-b border-zinc-200 bg-zinc-50 font-semibold uppercase tracking-wider text-zinc-600">
              <tr>
                <th className="whitespace-nowrap px-3 py-2">{__('Time')}</th>
                <th className="whitespace-nowrap px-3 py-2">{__('Actor')}</th>
                <th className="whitespace-nowrap px-3 py-2">{__('Action')}</th>
                <th className="whitespace-nowrap px-3 py-2">{__('Target')}</th>
                <th className="whitespace-nowrap px-3 py-2">{__('Status')}</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-zinc-100">
              {items.map((item) => {
                const href = targetHrefForActivity(item);
                const actorBadge =
                  item.actor_type === 'agent'
                    ? item.channel === 'mcp'
                      ? __('Agent (MCP)')
                      : __('Agent (API)')
                    : item.actor_type === 'anonymous'
                      ? __('Anonymous')
                      : __('User');
                return (
                  <tr key={item.id} className="hover:bg-zinc-50/70">
                    <td className="whitespace-nowrap px-3 py-2 font-mono text-zinc-600">
                      <time dateTime={item.created_at}>{formatSiteDateTime(item.created_at)}</time>
                    </td>
                    <td className="px-3 py-2">
                      <div className="flex items-center gap-1.5">
                        <AdminBadge tone={item.actor_type === 'agent' ? 'success' : 'neutral'}>
                          {actorBadge}
                        </AdminBadge>
                        <span className="font-medium text-zinc-900">{item.actor_label}</span>
                      </div>
                    </td>
                    <td className="px-3 py-2 text-zinc-700">{describeActivityAction(item, __)}</td>
                    <td className="px-3 py-2">
                      {item.target_title ? (
                        href ? (
                          <a
                            href={href}
                            className="font-medium text-zinc-900 underline decoration-zinc-300 underline-offset-2 transition-colors hover:text-od-accent hover:decoration-od-accent focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent"
                          >
                            {item.target_title}
                          </a>
                        ) : (
                          <span className="font-medium text-zinc-800">{item.target_title}</span>
                        )
                      ) : (
                        <span className="text-zinc-400">—</span>
                      )}
                    </td>
                    <td className="px-3 py-2">
                      <AdminBadge tone={item.outcome === 'ok' ? 'success' : 'warning'}>
                        {String(item.http_status)}
                      </AdminBadge>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      )}

      <div className="flex items-center justify-between text-xs text-zinc-600">
        <span>
          {__('Page')} {currentPage} / {totalPages} ({total})
        </span>
        <div className="flex gap-2">
          <AdminButton
            variant="secondary"
            size="sm"
            disabled={offset === 0 || loading}
            onClick={() => setOffset((o) => Math.max(0, o - PAGE_SIZE))}
          >
            {__('Previous')}
          </AdminButton>
          <AdminButton
            variant="secondary"
            size="sm"
            disabled={offset + PAGE_SIZE >= total || loading}
            onClick={() => setOffset((o) => o + PAGE_SIZE)}
          >
            {__('Next')}
          </AdminButton>
        </div>
      </div>
    </section>
  );
};
