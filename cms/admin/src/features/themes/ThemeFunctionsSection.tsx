import React, { useEffect, useRef, useState } from 'react';
import {
  getActiveThemeFunctionsLogs,
  getActiveThemeFunctionsSettings,
  runActiveThemeAction,
  saveActiveThemeFunctionsSettings,
  type ThemeFunctionLogItem,
  type ThemeFunctionsSettingsSnapshot,
} from '../../api/themes.ts';
import { AdminAlert, AdminBadge, AdminButton, AdminSubPanel } from '../../components/AdminPrimitives.tsx';
import { enumLabel } from '../../i18n/enumLabels.ts';
import { formatSiteDateTime } from '../../i18n/format.ts';
import { useI18n } from '../../i18n/index.tsx';
import { buildOwnerOptionsSubmitPayload, OwnerOptionsForm } from '../shared/OwnerOptionsForm.tsx';

export interface ThemeFunctionsSectionProps {
  csrfToken: string | null;
  devTheme?: string | null;
  reloadEpoch: number;
  onApiError: (error: unknown, fallback: string) => void;
  onLoadedState?: (hasFunctions: boolean) => void;
}

export const ThemeFunctionsSection: React.FC<ThemeFunctionsSectionProps> = ({
  csrfToken, devTheme = null, reloadEpoch, onApiError, onLoadedState,
}) => {
  const { __ } = useI18n();
  const [fnSettings, setFnSettings] = useState<ThemeFunctionsSettingsSnapshot | null>(null);
  const [fnDraft, setFnDraft] = useState<Record<string, unknown>>({});
  const [fnSaving, setFnSaving] = useState(false);
  const [fnNotice, setFnNotice] = useState('');
  const [fnError, setFnError] = useState('');
  const [fnLogs, setFnLogs] = useState<ThemeFunctionLogItem[]>([]);
  const [runningActionId, setRunningActionId] = useState<string | null>(null);
  const [actionOutput, setActionOutput] = useState<string>('');
  const onErrorRef = useRef(onApiError);
  onErrorRef.current = onApiError;
  const onLoadedRef = useRef(onLoadedState);
  onLoadedRef.current = onLoadedState;
  const mounted = useRef(true);

  const loadThemeFunctions = async () => {
    try {
      const [settings, logsResp] = await Promise.all([
        getActiveThemeFunctionsSettings(),
        getActiveThemeFunctionsLogs(50),
      ]);
      if (!mounted.current) return;
      setFnSettings(settings);
      setFnDraft(settings.values);
      setFnLogs(logsResp.items);
      onLoadedRef.current?.(Boolean(settings.has_functions));
    } catch {
      if (mounted.current) {
        setFnSettings(null);
        setFnLogs([]);
        onLoadedRef.current?.(false);
      }
    }
  };

  useEffect(() => {
    mounted.current = true;
    void loadThemeFunctions();
    return () => { mounted.current = false; };
  }, [reloadEpoch]);

  const handleSaveThemeFunctions = async () => {
    if (!fnSettings || !fnSettings.has_functions || !csrfToken || fnSaving) return;
    setFnSaving(true);
    setFnError('');
    setFnNotice('');
    try {
      const payload = buildOwnerOptionsSubmitPayload(fnSettings.fields, fnDraft);
      const saved = await saveActiveThemeFunctionsSettings(payload, fnSettings.version, csrfToken);
      if (mounted.current) {
        setFnSettings(saved);
        setFnDraft(saved.values);
        setFnNotice(__("Theme Functions settings saved."));
      }
    } catch (cause) {
      if (mounted.current) {
        setFnError(cause instanceof Error ? cause.message : __("Could not save Theme Functions settings."));
      }
      onErrorRef.current(cause, __("Could not save Theme Functions settings."));
    } finally {
      if (mounted.current) setFnSaving(false);
    }
  };

  // Refresh logs independently so unsaved settings stay in the current form.
  const reloadLogs = async () => {
    try {
      const result = await getActiveThemeFunctionsLogs(50);
      if (mounted.current) setFnLogs(result.items);
    } catch (cause) {
      if (mounted.current) onErrorRef.current(cause, __("Reload logs"));
    }
  };

  const handleRunThemeAction = async (actionId: string) => {
    if (!csrfToken || runningActionId) return;
    setRunningActionId(actionId);
    setFnError('');
    try {
      const result = await runActiveThemeAction(actionId, {}, csrfToken);
      if (mounted.current) setActionOutput(JSON.stringify(result, null, 2));
      const logsResp = await getActiveThemeFunctionsLogs(50);
      if (mounted.current) setFnLogs(logsResp.items);
    } catch (cause) {
      if (mounted.current) {
        setFnError(cause instanceof Error ? cause.message : __("Could not execute theme action."));
      }
      onErrorRef.current(cause, __("Could not execute theme action."));
    } finally {
      if (mounted.current) setRunningActionId(null);
    }
  };

  if (!fnSettings?.has_functions) return null;

  return (
    <AdminSubPanel as="section" divider={false} className="space-y-4" aria-label={__("Theme Functions")} data-testid="theme-functions-section">
      <div className="flex flex-wrap items-start justify-between gap-2">
        <div>
          <div className="flex flex-wrap items-center gap-2">
            <h3 className="text-base font-semibold text-zinc-950">{__("Theme Functions")}</h3>
            {fnSettings.theme_id && <AdminBadge tone="neutral">{fnSettings.theme_id}</AdminBadge>}
            {devTheme && devTheme === fnSettings.theme_id && <AdminBadge tone="warning">{__("DEV MODE")}</AdminBadge>}
          </div>
          <p className="mt-0.5 text-xs text-zinc-600">
            {__("Configure settings, secrets, actions, and recent execution logs for the active theme's functions.js.")}
          </p>
        </div>
        <AdminButton variant="secondary" size="sm" disabled={fnSaving || Boolean(runningActionId)} onClick={() => void reloadLogs()}>
          {__("Reload logs")}
        </AdminButton>
      </div>
      {fnSettings.fields.length > 0 && (
        <OwnerOptionsForm
          ownerKind="theme_functions" ownerId={fnSettings.theme_id ?? 'active'}
          title={__("Theme Functions settings")} fields={fnSettings.fields}
          values={fnDraft} savedValues={fnSettings.values} version={fnSettings.version}
          csrfToken={csrfToken} saving={fnSaving} notice={fnNotice} error={fnError}
          embedded hideVersionBadge testId="theme-functions-settings-form"
          onChange={(next) => { setFnDraft(next); setFnNotice(''); setFnError(''); }}
          onDiscard={() => { setFnDraft({ ...fnSettings.values }); setFnNotice(''); setFnError(''); }}
          onSubmit={() => { void handleSaveThemeFunctions(); }}
          onApiError={onApiError}
        />
      )}
      {fnSettings.fields.length === 0 && fnError && <AdminAlert tone="error">{fnError}</AdminAlert>}
      {fnSettings.actions.length > 0 && (
        <div className="space-y-2 border-t border-zinc-200/80 pt-3" data-testid="theme-functions-actions">
          <h4 className="text-sm font-semibold text-zinc-900">{__("Theme actions")}</h4>
          <div className="flex flex-wrap gap-2">
            {fnSettings.actions.map(action => (
              <AdminButton key={action.id} variant="secondary" size="sm" disabled={!csrfToken || Boolean(runningActionId)} onClick={() => void handleRunThemeAction(action.id)}>
                <span>{runningActionId === action.id ? __("Running…") : (action.title || action.id)}</span>
                <AdminBadge tone="neutral">{enumLabel(action.required_role)}</AdminBadge>
              </AdminButton>
            ))}
          </div>
          {actionOutput && (
            <div className="space-y-1">
              <p className="text-xs font-medium text-zinc-700">{__("Last action output")}</p>
              <pre className="max-h-48 overflow-auto rounded-lg border border-zinc-200 bg-zinc-50 p-2.5 font-mono text-xs text-zinc-800">{actionOutput}</pre>
            </div>
          )}
        </div>
      )}
      <div className="space-y-2 border-t border-zinc-200/80 pt-3" data-testid="theme-functions-logs">
        <h4 className="text-sm font-semibold text-zinc-900">{__("Recent Theme Functions logs")}</h4>
        {fnLogs.length === 0 ? (
          <p className="text-xs text-zinc-500">{__("No Theme Functions logs recorded yet.")}</p>
        ) : (
          <ul className="list-none space-y-1.5 pl-0 text-xs">
            {fnLogs.map(log => {
              const levelLabel = log.level === 'error'
                ? __('Error')
                : log.level === 'warn'
                  ? enumLabel('warning')
                  : enumLabel(log.level);
              return (
                <li key={log.id} className="flex flex-wrap items-baseline gap-2 rounded-md border border-zinc-200/70 bg-zinc-50/70 px-2.5 py-1.5">
                  <AdminBadge tone={log.level === 'error' ? 'danger' : log.level === 'warn' ? 'warning' : 'neutral'}>{levelLabel}</AdminBadge>
                  <span className="font-mono text-[11px] text-zinc-500">{formatSiteDateTime(log.created_at)}</span>
                  <span className="break-words text-zinc-800">{log.message}</span>
                </li>
              );
            })}
          </ul>
        )}
      </div>
    </AdminSubPanel>
  );
};
