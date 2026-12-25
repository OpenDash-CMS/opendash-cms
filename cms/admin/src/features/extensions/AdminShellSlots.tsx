import React, { useEffect, useState } from 'react';
import {
  getAdminUiSlots,
  type AdminNoticeView,
  type AdminShellSlotPosition,
  type AdminShellSlotView,
  type AdminUiSlotsResponse,
} from '../../api/auth.ts';
import { ApiClientError } from '../../api/client.ts';
import { runPluginAction } from '../../api/plugins.ts';
import {
  AdminAlert,
  AdminBadge,
  AdminButton,
  AdminLinkButton,
} from '../../components/AdminPrimitives.tsx';
import { useI18n } from '../../i18n/index.tsx';
import type { PluginLifecycleConfirmation as PluginLifecycleConfirmationDto } from '../../types.ts';
import { PluginLifecycleConfirmation } from '../plugins/PluginLifecycleConfirmation.tsx';

export const CANONICAL_ADMIN_SLOT_VIEWS = new Set([
  'dashboard',
  'posts',
  'pages',
  'cpt',
  'media',
  'contact',
  'taxonomy',
  'themes',
  'patterns',
  'commerce',
  'plugins',
  'users',
  'profile',
  'tools',
  'system',
  'content-structure',
  'options-page',
  'plugin-page',
  'settings',
]);

const EMPTY_UI_SLOTS: AdminUiSlotsResponse = { notices: [], shell_slots: [] };

export function useAdminUiSlots(
  enabled: boolean,
  view: string,
  typeKey?: string | null,
): AdminUiSlotsResponse {
  const [data, setData] = useState<AdminUiSlotsResponse>(EMPTY_UI_SLOTS);
  const canonical = CANONICAL_ADMIN_SLOT_VIEWS.has(view);

  useEffect(() => {
    if (!enabled || !canonical) {
      setData(EMPTY_UI_SLOTS);
      return;
    }
    const controller = new AbortController();
    void getAdminUiSlots(view, view === 'cpt' ? typeKey : undefined, controller.signal)
      .then((res) => {
        if (!controller.signal.aborted) {
          setData({
            notices: Array.isArray(res.notices) ? res.notices : [],
            shell_slots: Array.isArray(res.shell_slots) ? res.shell_slots : [],
          });
        }
      })
      .catch(() => {
        if (!controller.signal.aborted) {
          setData(EMPTY_UI_SLOTS);
        }
      });
    return () => controller.abort();
  }, [enabled, canonical, view, typeKey]);

  return data;
}

export function buildNoticeDismissKey(
  siteInstanceId: string,
  userId: number,
  notice: Pick<AdminNoticeView, 'owner_kind' | 'owner_id' | 'id'>,
): string {
  return `od:notice-dismissed:${siteInstanceId}:${userId}:${notice.owner_kind}:${notice.owner_id}:${notice.id}`;
}

function readDismissedState(key: string): boolean {
  try {
    return typeof window !== 'undefined' && window.localStorage?.getItem(key) === '1';
  } catch {
    return false;
  }
}

function writeDismissedState(key: string): void {
  try {
    if (typeof window !== 'undefined' && window.localStorage) {
      window.localStorage.setItem(key, '1');
    }
  } catch {
    // Ignore storage quota or private-mode failures.
  }
}

export interface AdminShellBadgeSlotsProps {
  slots: AdminShellSlotView[];
  position: AdminShellSlotPosition;
  onNavigateHash: (hash: string) => void;
}

export const AdminShellBadgeSlots: React.FC<AdminShellBadgeSlotsProps> = ({
  slots,
  position,
  onNavigateHash,
}) => {
  const matching = slots.filter((slot) => slot.position === position);
  if (matching.length === 0) return null;

  return (
    <div
      className={
        position === 'sidebar_footer'
          ? 'mt-1.5 flex flex-wrap items-center gap-1.5'
          : 'flex min-w-0 max-w-full flex-wrap items-center gap-1.5'
      }
      data-testid={`admin-shell-slots-${position}`}
    >
      {matching.map((slot, idx) => {
        const badge = (
          <AdminBadge tone={slot.tone} className="max-w-full truncate">
            {slot.label}
          </AdminBadge>
        );
        const key = `${slot.owner_kind}-${slot.owner_id}-${slot.id}-${idx}`;
        if (!slot.href) {
          return (
            <span key={key} title={slot.tooltip ?? undefined} className="min-w-0 max-w-full">
              {badge}
            </span>
          );
        }
        if (slot.href.startsWith('#/')) {
          return (
            <AdminLinkButton
              key={key}
              type="button"
              tone="unstyled"
              title={slot.tooltip ?? undefined}
              className="min-w-0 max-w-full"
              onClick={() => onNavigateHash(slot.href ?? '#/dashboard')}
            >
              {badge}
            </AdminLinkButton>
          );
        }
        return (
          <a key={key} href={slot.href} title={slot.tooltip ?? undefined} className="min-w-0 max-w-full no-underline">
            {badge}
          </a>
        );
      })}
    </div>
  );
};

export interface AdminNoticeSlotsProps {
  notices: AdminNoticeView[];
  siteInstanceId: string;
  userId: number;
  view: string;
  csrfToken: string | null;
  onNavigateHash: (hash: string) => void;
  onApiError?: (err: unknown, fallback: string) => void;
}

export const AdminNoticeSlots: React.FC<AdminNoticeSlotsProps> = ({
  notices,
  siteInstanceId,
  userId,
  view,
  csrfToken,
  onNavigateHash,
  onApiError,
}) => {
  const { __ } = useI18n();
  const [dismissedKeys, setDismissedKeys] = useState<Record<string, boolean>>({});
  const [busyKey, setBusyKey] = useState<string | null>(null);
  const [actionResult, setActionResult] = useState<{ key: string; message: string; isError: boolean } | null>(null);
  const [pendingConfirm, setPendingConfirm] = useState<{
    pluginId: string;
    actionId: string;
    noticeKey: string;
    confirmation: PluginLifecycleConfirmationDto;
  } | null>(null);

  const visible = notices.filter((n) => {
    const key = buildNoticeDismissKey(siteInstanceId, userId, n);
    return !dismissedKeys[key] && !readDismissedState(key);
  });

  if (visible.length === 0 && !pendingConfirm) return null;

  const runAction = async (notice: AdminNoticeView, key: string) => {
    if (!csrfToken || !notice.action_id || notice.owner_kind !== 'plugin' || busyKey) return;
    setBusyKey(key);
    setActionResult(null);
    setPendingConfirm(null);
    try {
      const res = await runPluginAction(
        notice.owner_id,
        notice.action_id,
        { source: 'admin_notice', notice_id: notice.id, view },
        csrfToken,
      );
      setActionResult({
        key,
        message: res.success ? __("Notice action completed.") : (res.error ?? __("Could not execute the plugin action.")),
        isError: !res.success,
      });
    } catch (err) {
      if (err instanceof ApiClientError && err.confirmation) {
        setPendingConfirm({
          pluginId: notice.owner_id,
          actionId: notice.action_id,
          noticeKey: key,
          confirmation: err.confirmation,
        });
      } else if (onApiError) {
        onApiError(err, __("Could not execute the plugin action."));
      }
    } finally {
      setBusyKey(null);
    }
  };

  return (
    <div className="mb-4 flex flex-col gap-2.5" data-testid="admin-notice-slots">
      {pendingConfirm && csrfToken && (
        <PluginLifecycleConfirmation
          pluginId={pendingConfirm.pluginId}
          actionId={pendingConfirm.actionId}
          confirmation={pendingConfirm.confirmation}
          csrfToken={csrfToken}
          onResolved={() => {
            setActionResult({ key: pendingConfirm.noticeKey, message: __("Notice action completed."), isError: false });
            setPendingConfirm(null);
          }}
          onCancelled={() => setPendingConfirm(null)}
          onFailed={(message) => {
            setActionResult({ key: pendingConfirm.noticeKey, message, isError: true });
            setPendingConfirm(null);
          }}
        />
      )}
      {visible.map((notice) => {
        const key = buildNoticeDismissKey(siteInstanceId, userId, notice);
        return (
          <AdminAlert
            key={key}
            tone={notice.tone}
            data-testid={`admin-notice-${notice.owner_id}-${notice.id}`}
            className="flex flex-wrap items-start justify-between gap-3"
          >
            <div className="min-w-0 flex-1 space-y-1">
              {notice.title && <div className="font-semibold text-zinc-900">{notice.title}</div>}
              <p className="break-words">{notice.message}</p>
              {actionResult?.key === key && (
                <p className={actionResult.isError ? 'text-xs text-rose-700' : 'text-xs text-emerald-700'}>
                  {actionResult.message}
                </p>
              )}
            </div>
            <div className="flex flex-wrap items-center gap-2">
              {notice.link &&
                (notice.link.href.startsWith('#/') ? (
                  <AdminButton
                    type="button"
                    size="sm"
                    variant="secondary"
                    onClick={() => onNavigateHash(notice.link?.href ?? '#/dashboard')}
                  >
                    {notice.link.label}
                  </AdminButton>
                ) : (
                  <a
                    href={notice.link.href}
                    className="inline-flex h-8 items-center rounded-md border border-zinc-300 bg-white px-2.5 text-xs font-medium text-zinc-800 no-underline hover:bg-zinc-50"
                  >
                    {notice.link.label}
                  </a>
                ))}
              {notice.owner_kind === 'plugin' && notice.action_id && csrfToken && (
                <AdminButton
                  type="button"
                  size="sm"
                  variant="secondary"
                  loading={busyKey === key}
                  onClick={() => void runAction(notice, key)}
                >
                  {notice.action_label || __("Run action")}
                </AdminButton>
              )}
              {notice.dismissible && (
                <AdminButton
                  type="button"
                  size="sm"
                  variant="ghost"
                  aria-label={__("Dismiss notice")}
                  onClick={() => {
                    writeDismissedState(key);
                    setDismissedKeys((prev) => ({ ...prev, [key]: true }));
                  }}
                >
                  {__("Dismiss")}
                </AdminButton>
              )}
            </div>
          </AdminAlert>
        );
      })}
    </div>
  );
};
