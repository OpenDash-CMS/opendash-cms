import React, { useCallback, useEffect, useState } from 'react';
import { listActivityLogs, type ActivityLogItem } from '../../api/activity.ts';
import {
  ADMIN_TOOLBAR_INPUT_CLASS,
  ADMIN_TOOLBAR_SELECT_CLASS,
  AdminBadge,
  AdminButton,
  AdminEmptyState,
  AdminPageHeader,
} from '../../components/AdminPrimitives.tsx';
import { useI18n } from '../../i18n/index.tsx';
import { formatSiteDateTime } from '../../i18n/format.ts';
import { describeActivityAction, targetHrefForActivity } from '../dashboard/DashboardActivityCard.tsx';
import { useOperationsSearch } from './useOperationsSearch.ts';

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
  const debouncedQ = useOperationsSearch(q);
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
            q: debouncedQ || undefined,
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
    [offset, actorType, category, debouncedQ, onApiError, __],
  );

  useEffect(() => {
    const controller = new AbortController();
    void load(controller.signal);
    return () => controller.abort();
  }, [load]);

  const totalPages = Math.max(1, Math.ceil(total / PAGE_SIZE));
  const currentPage = Math.floor(offset / PAGE_SIZE) + 1;
  const hasActiveFilters = Boolean(q || actorType || category);

  const resetFilters = () => {
    setOffset(0);
    setQ('');
    setActorType('');
    setCategory('');
  };

  return (
    <section className="space-y-4" aria-labelledby="activity-history-heading">
      <AdminPageHeader
        eyebrow={__('Utilities')}
        title={__('Activity History')}
        description={__('Audit log of User sign-ins, content edits, and AI Agent actions (retained 90 days / 10,000 entries).')}
        actions={
          <AdminButton variant="secondary" size="sm" loading={loading} onClick={() => void load()}>
            {__('Refresh')}
          </AdminButton>
        }
      />

      <div className="flex flex-wrap items-center gap-2">
        <input
          type="search"
          className={ADMIN_TOOLBAR_INPUT_CLASS}
          value={q}
          placeholder={__('Search user, action, or title...')}
          aria-label={__('Search activity')}
          onChange={(e) => {
            setOffset(0);
            setQ(e.target.value);
          }}
        />
        <select
          className={ADMIN_TOOLBAR_SELECT_CLASS}
          value={actorType}
          aria-label={__('Filter by actor')}
          onChange={(e) => {
            setOffset(0);
            setActorType(e.target.value);
          }}
        >
          <option value="">{__('All actors')}</option>
          <option value="user">{__('User')}</option>
          <option value="agent">{__('Agent')}</option>
          <option value="anonymous">{__('Anonymous')}</option>
        </select>
        <select
          className={ADMIN_TOOLBAR_SELECT_CLASS}
          value={category}
          aria-label={__('Filter by category')}
          onChange={(e) => {
            setOffset(0);
            setCategory(e.target.value);
          }}
        >
          <option value="">{__('All categories')}</option>
          <option value="auth">{__('Access')}</option>
          <option value="content">{__('Content')}</option>
          <option value="studio">{__('Studio')}</option>
          <option value="media">{__('Media')}</option>
          <option value="settings">{__('Settings')}</option>
          <option value="system">{__('System')}</option>
        </select>
        {hasActiveFilters && (
          <AdminButton variant="ghost" size="sm" onClick={resetFilters} data-testid="activity-reset-filters-btn">
            {__('Reset filters')}
          </AdminButton>
        )}
      </div>

      {items.length === 0 ? (
        <AdminEmptyState
          action={
            hasActiveFilters ? (
              <AdminButton variant="secondary" size="sm" onClick={resetFilters}>
                {__('Reset filters')}
              </AdminButton>
            ) : undefined
          }
        >
          {loading ? __('Loading…') : hasActiveFilters ? __('No activity matches the active filters.') : __('No activity recorded yet.')}
        </AdminEmptyState>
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
                      <AdminBadge tone={item.http_status >= 500 ? 'danger' : item.outcome === 'ok' ? 'success' : 'warning'}>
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

      <div className="flex flex-wrap items-center justify-between gap-2 text-xs text-zinc-600">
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
