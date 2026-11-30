import React, { useEffect, useRef, useState } from 'react';
import { ApiClientError } from '../../api/client.ts';
import { invokePluginAction } from '../../api/plugins.ts';
import { AdminAlert, AdminButton } from '../../components/AdminPrimitives.tsx';
import { __, useI18n } from '../../i18n/index.tsx';
import type { PluginLifecycleConfirmation as Confirmation } from '../../types.ts';
import { parseUiDataResponse, type UiNode, type UiRow } from './declarativeSchema.ts';
import { PluginLifecycleConfirmation } from './PluginLifecycleConfirmation.tsx';

export const PluginDataNode: React.FC<{
  node: UiNode; pluginId: string; csrfToken: string | null; onUnauthorized: () => void;
}> = ({ node, pluginId, csrfToken, onUnauthorized }) => {
  useI18n();
  const [rows, setRows] = useState<UiRow[]>(node.rows ?? []);
  const [total, setTotal] = useState<number | undefined>(node.data_action ? undefined : node.rows?.length ?? 0);
  const [offset, setOffset] = useState(0);
  const [loaded, setLoaded] = useState(!node.data_action);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const [confirmation, setConfirmation] = useState<{ value: Confirmation; offset: number } | null>(null);
  const request = useRef<AbortController | null>(null);
  const pageSize = node.page_size ?? 20;
  useEffect(() => () => request.current?.abort(), []);
  const apply = (data: unknown, nextOffset: number) => {
    const parsed = parseUiDataResponse(data);
    setRows(parsed.rows);
    setTotal(parsed.total);
    setOffset(nextOffset);
    setLoaded(true);
    setError('');
  };
  const load = async (nextOffset: number) => {
    if (!node.data_action || !csrfToken || request.current) return;
    const controller = new AbortController();
    request.current = controller;
    setBusy(true);
    setError('');
    setConfirmation(null);
    const timer = window.setTimeout(() => controller.abort(), 10000);
    try {
      const data = await invokePluginAction(pluginId, node.data_action, { limit: pageSize, offset: nextOffset }, csrfToken, controller.signal);
      if (!controller.signal.aborted) apply(data, nextOffset);
    } catch (cause) {
      if (cause instanceof ApiClientError && cause.status === 401) {
        onUnauthorized();
        setError(__("Your session has expired (401). The draft is retained."));
      } else if (cause instanceof ApiClientError && cause.confirmation) {
        setConfirmation({ value: cause.confirmation, offset: nextOffset });
      } else {
        setError(cause instanceof Error ? cause.message : __("Could not load plugin data."));
      }
    } finally {
      window.clearTimeout(timer);
      if (request.current === controller) request.current = null;
      setBusy(false);
    }
  };
  const visibleRows = node.data_action ? rows : rows.slice(offset, offset + pageSize);
  const columns = node.columns?.length ? node.columns : [...new Set(visibleRows.flatMap(row => Object.keys(row)))];
  const canNext = loaded && (total !== undefined ? offset + visibleRows.length < total : visibleRows.length >= pageSize);
  const changePage = (nextOffset: number) => node.data_action ? void load(nextOffset) : setOffset(nextOffset);
  const valueText = (value: UiRow[string] | undefined) => value === null || value === undefined ? '—'
    : typeof value === 'boolean' ? value ? __("Yes") : __("No") : String(value);
  return <section className="space-y-3 rounded-lg border border-zinc-200 p-3" aria-label={node.label ?? node.id}>
    <div className="flex items-center justify-between gap-2">
      <h4 className="text-sm font-semibold">{node.label ?? node.id}</h4>
      {node.data_action && <AdminButton type="button" variant="secondary" size="sm" disabled={!csrfToken || busy || Boolean(confirmation)}
        onClick={() => void load(0)}>{busy ? __("Loading…") : __("Load data")}</AdminButton>}
    </div>
    {error && <AdminAlert tone="error">{error}</AdminAlert>}
    {node.kind === 'table' ? <div className="overflow-x-auto"><table className="w-full text-left text-xs">
      <thead><tr>{columns.map(column => <th key={column} className="border-b p-2">{column}</th>)}</tr></thead>
      <tbody>{visibleRows.map((row, index) => <tr key={index}>{columns.map(column => <td key={column} className="border-b p-2">{valueText(row[column])}</td>)}</tr>)}</tbody>
    </table></div> : <ul className="space-y-2">{visibleRows.map((row, index) => <li key={index} className="rounded border border-zinc-200 p-2">
      <dl>{columns.map(column => <div key={column} className="flex flex-wrap gap-2 text-xs"><dt className="font-semibold">{column}</dt><dd>{valueText(row[column])}</dd></div>)}</dl>
    </li>)}</ul>}
    {loaded && visibleRows.length === 0 && <p className="text-xs text-zinc-500">{__("No records found.")}</p>}
    <div className="flex items-center gap-2 text-xs">
      <AdminButton type="button" size="sm" variant="secondary" disabled={busy || Boolean(confirmation) || offset === 0}
        onClick={() => changePage(Math.max(0, offset - pageSize))}>{__("Previous")}</AdminButton>
      <span aria-live="polite">{loaded && visibleRows.length ? `${offset + 1}–${offset + visibleRows.length}${total === undefined ? '' : ` / ${total}`}` : '0'}</span>
      <AdminButton type="button" size="sm" variant="secondary" disabled={busy || Boolean(confirmation) || !canNext}
        onClick={() => changePage(offset + pageSize)}>{__("Next")}</AdminButton>
    </div>
    {confirmation && node.data_action && <PluginLifecycleConfirmation pluginId={pluginId} actionId={node.data_action}
      confirmation={confirmation.value} csrfToken={csrfToken} onUnauthorized={onUnauthorized}
      onResolved={result => {
        const nextOffset = confirmation.offset;
        setConfirmation(null);
        try { apply(result, nextOffset); } catch (cause) { setError(cause instanceof Error ? cause.message : __("Could not load plugin data.")); }
      }}
      onCancelled={() => setConfirmation(null)} onFailed={message => { setConfirmation(null); setError(message); }} />}
  </section>;
};
