import React, { useEffect, useState } from 'react';
import { ApiClientError } from '../../api/client.ts';
import {
  getAdminRowActions,
  runEntryProviderAction,
  type AdminRowActionView,
} from '../../api/content.ts';
import { AdminButton, AdminLinkButton } from '../../components/AdminPrimitives.tsx';
import { __ } from '../../i18n/index.tsx';
import type { PluginLifecycleConfirmation } from '../../types.ts';
import { readableEntryTableError } from './EntryListColumns.tsx';
import type { EntryTableRow } from './types.ts';

export type { AdminRowActionView };

export function useEntryRowActions(
  typeKey: string,
  rows: Array<{ id: number }> | undefined,
  isTrashView: boolean,
  revision: number,
  locale?: string | null,
): Record<string, AdminRowActionView[]> {
  const [map, setMap] = useState<Record<string, AdminRowActionView[]>>({});
  const idsKey = rows ? rows.map((r) => r.id).slice(0, 100).join(',') : '';

  useEffect(() => {
    if (isTrashView || !idsKey) {
      setMap({});
      return;
    }
    const ids = idsKey
      .split(',')
      .map((s) => Number.parseInt(s, 10))
      .filter((n) => Number.isFinite(n) && n > 0);
    if (ids.length === 0) {
      setMap({});
      return;
    }
    const controller = new AbortController();
    void getAdminRowActions(typeKey, ids, locale, controller.signal)
      .then((res) => {
        if (!controller.signal.aborted) {
          setMap(res.items_by_entry_id ?? {});
        }
      })
      .catch(() => {
        if (!controller.signal.aborted) {
          setMap({});
        }
      });
    return () => controller.abort();
  }, [typeKey, idsKey, isTrashView, revision, locale]);

  return map;
}

export interface EntryRowActionExecParams {
  typeKey: string;
  row: EntryTableRow;
  action: AdminRowActionView;
  csrfToken: string | null;
  scope: string;
  scopeRef: React.MutableRefObject<string>;
  aliveRef: React.MutableRefObject<boolean>;
  providerBusyRef: React.MutableRefObject<boolean>;
  setProviderBusy: (busy: boolean) => void;
  setProviderNotice: (msg: string) => void;
  setPendingProviderConfirmation: (
    next: { pluginId: string; actionId: string; rowId: number; confirmation: PluginLifecycleConfirmation } | null,
  ) => void;
  confirmActionMessage: (msg: string) => Promise<boolean>;
  onSuccessRefresh: () => void;
  onApiError: (err: unknown, fallback: string) => void;
}

export async function executeEntryRowAction(p: EntryRowActionExecParams): Promise<void> {
  if (
    p.providerBusyRef.current ||
    !p.csrfToken ||
    p.action.kind !== 'action' ||
    !p.action.action_id ||
    p.action.owner_kind !== 'plugin'
  ) {
    return;
  }
  const prompt =
    p.action.confirm_message ||
    __("Run action {{value1}} for {{value2}} (#{{value3}})? This action may change data.", {
      value1: p.action.label,
      value2: p.row.title,
      value3: p.row.id,
    });
  if (!(await p.confirmActionMessage(prompt))) return;

  p.providerBusyRef.current = true;
  p.setProviderBusy(true);
  p.setProviderNotice('');
  p.setPendingProviderConfirmation(null);
  try {
    const res = await runEntryProviderAction(
      p.typeKey,
      { ...p.row, version: p.action.entry_version },
      p.action.owner_id,
      p.action.action_id,
      p.csrfToken,
    );
    if (!p.aliveRef.current || p.scopeRef.current !== p.scope) return;
    p.setProviderNotice(
      res.success
        ? __("Action completed for #{{value1}}.", { value1: p.row.id })
        : __("The action failed."),
    );
    p.onSuccessRefresh();
  } catch (cause) {
    if (!p.aliveRef.current || p.scopeRef.current !== p.scope) return;
    if (cause instanceof ApiClientError && cause.confirmation) {
      p.setPendingProviderConfirmation({
        pluginId: p.action.owner_id,
        actionId: p.action.action_id,
        rowId: p.row.id,
        confirmation: cause.confirmation,
      });
    } else {
      p.setProviderNotice(`#${p.row.id}: ${readableEntryTableError(cause)}`);
      if (cause instanceof ApiClientError && cause.status === 401) {
        p.onApiError(cause, __("Your session expired while running the action."));
      }
    }
  } finally {
    p.providerBusyRef.current = false;
    if (p.aliveRef.current) p.setProviderBusy(false);
  }
}

export interface EntryRowActionsCellProps {
  items?: AdminRowActionView[];
  busy: boolean;
  compact: boolean;
  onNavigateHash: (hash: string) => void;
  onRunAction: (action: AdminRowActionView) => void;
}

export const EntryRowActionsCell: React.FC<EntryRowActionsCellProps> = ({
  items,
  busy,
  compact,
  onNavigateHash,
  onRunAction,
}) => {
  if (!items || items.length === 0) return null;

  return (
    <>
      {items.map((item, idx) => {
        const key = `${item.owner_kind}-${item.owner_id}-${item.id}-${idx}`;
        if (item.kind === 'link' && item.href) {
          if (item.href.startsWith('#/')) {
            return compact ? (
              <React.Fragment key={key}>
                <span className="text-zinc-300" aria-hidden="true">·</span>
                <AdminLinkButton
                  type="button"
                  tone={item.tone}
                  disabled={busy}
                  onClick={() => onNavigateHash(item.href ?? '#/dashboard')}
                >
                  {item.label}
                </AdminLinkButton>
              </React.Fragment>
            ) : (
              <AdminButton
                key={key}
                type="button"
                size="sm"
                variant={item.tone === 'danger' ? 'danger' : 'secondary'}
                disabled={busy}
                onClick={() => onNavigateHash(item.href ?? '#/dashboard')}
              >
                {item.label}
              </AdminButton>
            );
          }
          return compact ? (
            <React.Fragment key={key}>
              <span className="text-zinc-300" aria-hidden="true">·</span>
              <a href={item.href} className="font-medium text-zinc-700 hover:text-zinc-950 hover:underline">
                {item.label}
              </a>
            </React.Fragment>
          ) : (
            <a
              key={key}
              href={item.href}
              className="inline-flex min-h-8 items-center rounded-md border border-zinc-200 bg-white px-2.5 text-xs font-medium text-zinc-700 no-underline hover:bg-zinc-50"
            >
              {item.label}
            </a>
          );
        }

        if (compact) {
          return (
            <React.Fragment key={key}>
              <span className="text-zinc-300" aria-hidden="true">·</span>
              <AdminLinkButton
                type="button"
                tone={item.tone}
                disabled={busy}
                data-testid={`row-ext-action-${item.owner_id}-${item.id}`}
                onClick={() => onRunAction(item)}
              >
                {item.label}
              </AdminLinkButton>
            </React.Fragment>
          );
        }
        return (
          <AdminButton
            key={key}
            type="button"
            size="sm"
            variant={item.tone === 'danger' ? 'danger' : 'secondary'}
            disabled={busy}
            data-testid={`row-ext-action-${item.owner_id}-${item.id}`}
            onClick={() => onRunAction(item)}
          >
            {item.label}
          </AdminButton>
        );
      })}
    </>
  );
};
