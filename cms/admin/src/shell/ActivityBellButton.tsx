import React, { useCallback, useEffect, useRef, useState } from 'react';
import { listActivityLogs, type ActivityLogItem } from '../api/activity.ts';
import {
  describeActivityAction,
  formatRelativeTime,
  targetHrefForActivity,
} from '../features/dashboard/DashboardActivityCard.tsx';
import { useI18n } from '../i18n/index.tsx';
import { formatSiteDateTime } from '../i18n/format.ts';

interface ActivityBellButtonProps {
  userId: number;
  isAdmin: boolean;
  currentHash: string;
  onNavigateHash: (hash: string) => void;
}

const STORAGE_PREFIX = 'od_activity_last_seen_id:';

function readLastSeenId(userId: number): number {
  try {
    const raw = window.localStorage.getItem(`${STORAGE_PREFIX}${userId}`);
    const parsed = raw ? Number(raw) : 0;
    return Number.isFinite(parsed) && parsed > 0 ? parsed : 0;
  } catch {
    return 0;
  }
}

function writeLastSeenId(userId: number, id: number): void {
  try {
    window.localStorage.setItem(`${STORAGE_PREFIX}${userId}`, String(id));
  } catch {
    // Ignore storage quota/privacy mode errors.
  }
}

export const ActivityBellButton: React.FC<ActivityBellButtonProps> = ({
  userId,
  isAdmin,
  currentHash,
  onNavigateHash,
}) => {
  const { __ } = useI18n();
  const [open, setOpen] = useState(false);
  const [items, setItems] = useState<ActivityLogItem[]>([]);
  const [total, setTotal] = useState(0);
  const [loading, setLoading] = useState(false);
  const [lastSeenId, setLastSeenId] = useState<number>(() => readLastSeenId(userId));
  const containerRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    setLastSeenId(readLastSeenId(userId));
  }, [userId]);

  const fetchLatest = useCallback((signal?: AbortSignal) => {
    setLoading(true);
    void listActivityLogs({ limit: 20 }, signal)
      .then((res) => {
        if (signal?.aborted) return;
        setItems(res.items);
        setTotal(res.total);
      })
      .catch(() => {
        // Silent in topbar; dedicated Activity History handles full errors.
      })
      .finally(() => {
        if (!signal?.aborted) setLoading(false);
      });
  }, []);

  useEffect(() => {
    const controller = new AbortController();
    fetchLatest(controller.signal);
    const timer = window.setInterval(() => {
      if (!document.hidden) fetchLatest();
    }, 60_000);
    return () => {
      controller.abort();
      window.clearInterval(timer);
    };
  }, [fetchLatest, userId, currentHash]);

  useEffect(() => {
    if (!open) return;
    const onPointerDown = (event: PointerEvent) => {
      if (containerRef.current && !containerRef.current.contains(event.target as Node)) {
        setOpen(false);
      }
    };
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'Escape') setOpen(false);
    };
    window.addEventListener('pointerdown', onPointerDown);
    window.addEventListener('keydown', onKeyDown);
    return () => {
      window.removeEventListener('pointerdown', onPointerDown);
      window.removeEventListener('keydown', onKeyDown);
    };
  }, [open]);

  const unreadCount = items.filter((item) => item.id > lastSeenId).length;
  const badgeLabel = unreadCount >= 20 && total > 20 ? '20+' : String(unreadCount);
  const maxItemId = items.reduce((max, item) => Math.max(max, item.id), lastSeenId);

  const markAllRead = () => {
    if (maxItemId > lastSeenId) {
      writeLastSeenId(userId, maxItemId);
      setLastSeenId(maxItemId);
    }
  };

  return (
    <div ref={containerRef} className="relative">
      <button
        type="button"
        data-testid="topbar-activity-bell"
        aria-label={__('Activity notifications')}
        aria-expanded={open}
        onClick={() => {
          const next = !open;
          setOpen(next);
          if (next) fetchLatest();
        }}
        className="relative inline-flex h-8 w-8 items-center justify-center rounded-md border border-zinc-300 bg-white text-zinc-600 transition-colors hover:border-zinc-400 hover:bg-zinc-50 hover:text-zinc-900 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent"
      >
        <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" strokeWidth="1.9" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
          <path d="M18 8A6 6 0 0 0 6 8c0 7-3 9-3 9h18s-3-2-3-9" />
          <path d="M13.73 21a2 2 0 0 1-3.46 0" />
        </svg>
        {unreadCount > 0 && (
          <span
            data-testid="topbar-activity-badge"
            className="absolute -top-1 -right-1 flex h-4 min-w-[16px] items-center justify-center rounded-full bg-rose-600 px-1 text-[10px] font-bold leading-none text-white"
          >
            {badgeLabel}
          </span>
        )}
      </button>

      {open && (
        <div
          role="dialog"
          aria-label={__('Recent activity')}
          className="fixed inset-x-3 top-16 z-50 rounded-xl border border-zinc-200 bg-white shadow-lg sm:absolute sm:inset-x-auto sm:right-0 sm:top-full sm:z-40 sm:mt-2 sm:w-96"
        >
          <div className="flex items-center justify-between gap-2 border-b border-zinc-200 px-3.5 py-2.5">
            <span className="text-xs font-semibold text-zinc-950">{__('Activity history')}</span>
            <div className="flex items-center gap-2.5">
              {unreadCount > 0 && (
                <button
                  type="button"
                  onClick={markAllRead}
                  className="text-xs font-medium text-od-accent hover:underline"
                >
                  {__('Mark all read')}
                </button>
              )}
              {isAdmin && (
                <a
                  href="#/tools/activity"
                  onClick={(e) => {
                    e.preventDefault();
                    markAllRead();
                    setOpen(false);
                    onNavigateHash('#/tools/activity');
                  }}
                  className="text-xs font-medium text-zinc-600 hover:text-zinc-950 hover:underline"
                >
                  {__('View all')}
                </a>
              )}
            </div>
          </div>

          <div className="max-h-80 overflow-y-auto divide-y divide-zinc-100">
            {loading && items.length === 0 ? (
              <p className="m-0 px-3.5 py-4 text-xs text-zinc-500">{__('Loading…')}</p>
            ) : items.length === 0 ? (
              <p className="m-0 px-3.5 py-4 text-xs text-zinc-500">{__('No activity recorded yet.')}</p>
            ) : (
              items.slice(0, 8).map((item) => {
                const unread = item.id > lastSeenId;
                const href = targetHrefForActivity(item);
                const summary = `${item.actor_label} ${describeActivityAction(item, __)}${item.target_title ? `: ${item.target_title}` : ''}`;
                return (
                  <div
                    key={item.id}
                    className={`flex items-start gap-2.5 px-3.5 py-2.5 text-xs ${unread ? 'bg-od-accent-soft/60' : ''}`}
                  >
                    <span
                      aria-hidden="true"
                      className={`mt-1.5 h-2 w-2 shrink-0 rounded-full ${unread ? 'bg-od-accent' : 'bg-transparent'}`}
                    />
                    <div className="min-w-0 flex-1">
                      {href ? (
                        <a
                          href={href}
                          onClick={(e) => {
                            e.preventDefault();
                            markAllRead();
                            setOpen(false);
                            onNavigateHash(href);
                          }}
                          className="block truncate font-medium text-zinc-900 hover:text-od-accent hover:underline"
                        >
                          {summary}
                        </a>
                      ) : (
                        <span className="block truncate font-medium text-zinc-800">{summary}</span>
                      )}
                      <span className="text-[11px] text-zinc-500" title={formatSiteDateTime(item.created_at)}>{formatRelativeTime(item.created_at, __)}</span>
                    </div>
                  </div>
                );
              })
            )}
          </div>
        </div>
      )}
    </div>
  );
};
