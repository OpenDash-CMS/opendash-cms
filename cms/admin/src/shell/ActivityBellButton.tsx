import React, { useCallback, useEffect, useRef, useState } from 'react';
import { listActivityLogs, type ActivityLogItem } from '../api/activity.ts';
import { AdminButton } from '../components/AdminPrimitives.tsx';
import {
  describeActivityAction,
  formatRelativeTime,
  targetHrefForActivity,
} from '../features/dashboard/DashboardActivityCard.tsx';
import { formatSiteDateTime } from '../i18n/format.ts';
import { useI18n } from '../i18n/index.tsx';

interface ActivityBellButtonProps {
  userId: number;
  isAdmin: boolean;
  currentHash: string;
  onNavigateHash: (hash: string) => void;
}

export interface ActivityWatermarkState {
  lastSeenId: number;
  readIds: number[];
}

const STORAGE_PREFIX = 'od_activity_last_seen_id:';
const MAX_READ_IDS = 50;

function pruneReadIds(lastSeenId: number, readIds: readonly number[]): number[] {
  const seen = new Set<number>();
  const kept: number[] = [];
  for (const id of readIds) {
    if (Number.isInteger(id) && id > lastSeenId && !seen.has(id)) { seen.add(id); kept.push(id); }
  }
  return kept.slice(-MAX_READ_IDS);
}

export function parseActivityWatermark(raw: string | null): ActivityWatermarkState {
  if (!raw) return { lastSeenId: 0, readIds: [] };
  const trimmed = raw.trim();
  if (/^\d+$/.test(trimmed)) {
    const parsed = Number(trimmed);
    return { lastSeenId: Number.isSafeInteger(parsed) && parsed > 0 ? parsed : 0, readIds: [] };
  }
  try {
    const parsed = JSON.parse(trimmed) as { lastSeenId?: unknown; readIds?: unknown };
    const lastSeenId =
      typeof parsed?.lastSeenId === 'number' && Number.isSafeInteger(parsed.lastSeenId) && parsed.lastSeenId > 0
        ? parsed.lastSeenId : 0;
    const rawIds = Array.isArray(parsed?.readIds)
      ? parsed.readIds.filter((v): v is number => typeof v === 'number' && Number.isSafeInteger(v)) : [];
    return { lastSeenId, readIds: pruneReadIds(lastSeenId, rawIds) };
  } catch {
    return { lastSeenId: 0, readIds: [] };
  }
}

export function serializeActivityWatermark(state: ActivityWatermarkState): string {
  return JSON.stringify({ lastSeenId: state.lastSeenId, readIds: pruneReadIds(state.lastSeenId, state.readIds) });
}

export function isWatermarkItemUnread(itemId: number, state: ActivityWatermarkState): boolean {
  return itemId > state.lastSeenId && !state.readIds.includes(itemId);
}

export function markWatermarkItemRead(state: ActivityWatermarkState, itemId: number): ActivityWatermarkState {
  if (!isWatermarkItemUnread(itemId, state)) return state;
  return { lastSeenId: state.lastSeenId, readIds: pruneReadIds(state.lastSeenId, [...state.readIds, itemId]) };
}

export function markWatermarkAllRead(state: ActivityWatermarkState, maxItemId: number): ActivityWatermarkState {
  const nextLastSeen = Math.max(state.lastSeenId, Number.isSafeInteger(maxItemId) && maxItemId > 0 ? maxItemId : 0);
  return { lastSeenId: nextLastSeen, readIds: [] };
}

function readWatermark(userId: number): ActivityWatermarkState {
  try { return parseActivityWatermark(window.localStorage.getItem(`${STORAGE_PREFIX}${userId}`)); }
  catch { return { lastSeenId: 0, readIds: [] }; }
}

function writeWatermark(userId: number, state: ActivityWatermarkState): void {
  try { window.localStorage.setItem(`${STORAGE_PREFIX}${userId}`, serializeActivityWatermark(state)); }
  catch { /* Ignore storage quota/privacy mode errors. */ }
}

export const ActivityBellButton: React.FC<ActivityBellButtonProps> = ({ userId, isAdmin, currentHash, onNavigateHash }) => {
  const { __ } = useI18n();
  const [open, setOpen] = useState(false);
  const [items, setItems] = useState<ActivityLogItem[]>([]);
  const [total, setTotal] = useState(0);
  const [loading, setLoading] = useState(false);
  const [watermark, setWatermark] = useState<ActivityWatermarkState>(() => readWatermark(userId));
  const [mobileTop, setMobileTop] = useState(64);
  const containerRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => { setWatermark(readWatermark(userId)); }, [userId]);

  const fetchLatest = useCallback((signal?: AbortSignal) => {
    setLoading(true);
    void listActivityLogs({ limit: 20 }, signal)
      .then((res) => { if (!signal?.aborted) { setItems(res.items); setTotal(res.total); } })
      .catch(() => { /* Silent in topbar; dedicated Activity History handles full errors. */ })
      .finally(() => { if (!signal?.aborted) setLoading(false); });
  }, []);

  useEffect(() => {
    const controller = new AbortController();
    fetchLatest(controller.signal);
    const timer = window.setInterval(() => { if (!document.hidden) fetchLatest(); }, 60_000);
    return () => { controller.abort(); window.clearInterval(timer); };
  }, [fetchLatest, userId, currentHash]);

  useEffect(() => {
    if (!open) return;
    const updateAnchor = () => {
      const rect = containerRef.current?.getBoundingClientRect();
      if (rect) setMobileTop(Math.min(Math.max(Math.round(rect.bottom + 8), 48), window.innerHeight - 240));
    };
    updateAnchor();
    const onPointerDown = (event: PointerEvent) => {
      if (containerRef.current && !containerRef.current.contains(event.target as Node)) setOpen(false);
    };
    const onKeyDown = (event: KeyboardEvent) => { if (event.key === 'Escape') setOpen(false); };
    window.addEventListener('pointerdown', onPointerDown);
    window.addEventListener('keydown', onKeyDown);
    window.addEventListener('resize', updateAnchor);
    return () => {
      window.removeEventListener('pointerdown', onPointerDown);
      window.removeEventListener('keydown', onKeyDown);
      window.removeEventListener('resize', updateAnchor);
    };
  }, [open]);

  const displayedItems = items.slice(0, 20);
  const unreadCount = displayedItems.filter((item) => isWatermarkItemUnread(item.id, watermark)).length;
  const badgeLabel = unreadCount >= 20 && total > 20 ? '20+' : String(unreadCount);
  const maxItemId = items.reduce((max, item) => Math.max(max, item.id), watermark.lastSeenId);

  const markItemRead = (itemId: number) => {
    setWatermark((prev) => {
      const next = markWatermarkItemRead(prev, itemId);
      if (next !== prev) writeWatermark(userId, next);
      return next;
    });
  };
  const markAllRead = () => {
    setWatermark((prev) => {
      if (maxItemId <= prev.lastSeenId && prev.readIds.length === 0) return prev;
      const next = markWatermarkAllRead(prev, maxItemId);
      writeWatermark(userId, next);
      return next;
    });
  };
  const bellAriaLabel = unreadCount > 0
    ? __('Activity notifications ({{count}} unread)', { count: unreadCount })
    : __('Activity notifications');

  return (
    <div ref={containerRef} className="relative">
      <AdminButton
        type="button" variant="secondary" size="sm" data-testid="topbar-activity-bell"
        aria-label={bellAriaLabel} aria-expanded={open}
        onClick={() => { const next = !open; setOpen(next); if (next) fetchLatest(); }}
        className="relative h-9 w-9 !px-0 text-zinc-600 hover:text-zinc-900"
      >
        <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" strokeWidth="1.9" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
          <path d="M18 8A6 6 0 0 0 6 8c0 7-3 9-3 9h18s-3-2-3-9" /><path d="M13.73 21a2 2 0 0 1-3.46 0" />
        </svg>
        {unreadCount > 0 && (
          <span data-testid="topbar-activity-badge" className="absolute -top-1 -right-1 flex h-4 min-w-[16px] items-center justify-center rounded-full bg-rose-600 px-1 text-[10px] font-bold leading-none text-white">
            {badgeLabel}
          </span>
        )}
      </AdminButton>

      {open && (
        <div role="dialog" aria-label={__('Recent activity')} data-testid="activity-bell-popover"
          style={{ ['--od-bell-top' as string]: `${mobileTop}px` }}
          className="fixed inset-x-3 top-[var(--od-bell-top)] z-50 rounded-xl border border-zinc-200 bg-white shadow-lg sm:absolute sm:inset-x-auto sm:right-0 sm:top-full sm:z-40 sm:mt-2 sm:w-96">
          <div className="flex items-center justify-between gap-2 border-b border-zinc-200 px-3.5 py-2.5">
            <span className="text-xs font-semibold text-zinc-950">{__('Activity history')}</span>
            <div className="flex items-center gap-1.5">
              {unreadCount > 0 && (
                <AdminButton type="button" variant="ghost" size="sm" data-testid="activity-mark-all-read"
                  onClick={markAllRead} className="h-7 px-2 text-xs text-od-accent hover:text-od-accent-hover">
                  {__('Mark all read')}
                </AdminButton>
              )}
              {isAdmin && (
                <a href="#/tools/activity" data-testid="activity-bell-view-all"
                  onClick={(e) => { e.preventDefault(); setOpen(false); onNavigateHash('#/tools/activity'); }}
                  className="rounded px-1.5 py-1 text-xs font-medium text-zinc-600 hover:text-zinc-950 hover:underline">
                  {__('View all')}
                </a>
              )}
            </div>
          </div>

          <div className="max-h-80 divide-y divide-zinc-100 overflow-y-auto">
            {loading && displayedItems.length === 0 ? (
              <p className="m-0 px-3.5 py-4 text-xs text-zinc-500">{__('Loading…')}</p>
            ) : displayedItems.length === 0 ? (
              <p className="m-0 px-3.5 py-4 text-xs text-zinc-500">{__('No activity recorded yet.')}</p>
            ) : (
              displayedItems.map((item) => {
                const unread = isWatermarkItemUnread(item.id, watermark);
                const href = targetHrefForActivity(item);
                const summary = `${item.actor_label} ${describeActivityAction(item, __)}${item.target_title ? `: ${item.target_title}` : ''}`;
                return (
                  <div key={item.id} data-activity-id={item.id} data-activity-unread={unread ? 'true' : 'false'}
                    className={`flex items-start gap-2.5 px-3.5 py-2.5 text-xs ${unread ? 'bg-od-accent-soft/60' : ''}`}>
                    <span aria-hidden="true" className={`mt-1.5 h-2 w-2 shrink-0 rounded-full ${unread ? 'bg-od-accent' : 'bg-transparent'}`} />
                    <div className="min-w-0 flex-1">
                      {href ? (
                        <a href={href} onClick={(e) => { e.preventDefault(); markItemRead(item.id); setOpen(false); onNavigateHash(href); }}
                          className="block truncate font-medium text-zinc-900 hover:text-od-accent hover:underline">
                          {summary}
                        </a>
                      ) : (
                        <span className="block truncate font-medium text-zinc-800">{summary}</span>
                      )}
                      <span className="text-[11px] text-zinc-500" title={formatSiteDateTime(item.created_at)}>
                        {formatRelativeTime(item.created_at, __)}
                      </span>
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
