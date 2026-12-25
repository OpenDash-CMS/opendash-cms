import React, { useCallback, useEffect, useId, useRef, useState } from 'react';
import {
  ADMIN_CONTROL_CLASS,
  AdminAlert,
  AdminBadge,
  AdminButton,
  AdminPageHeader,
  AdminSubPanel,
} from '../../components/AdminPrimitives.tsx';
import { ModalDialog, ModalDialogHeader } from '../../components/ModalDialog.tsx';
import { UploadFileButton } from '../../components/UploadFileButton.tsx';
import { useI18n } from '../../i18n/index.tsx';
import { formatNumber } from '../../i18n/format.ts';
import {
  cancelDataImportJob,
  computeImportProgressPercent,
  DEFAULT_WXR_RUN_OPTIONS,
  getDataImportJob,
  importStateBadgeTone,
  isActiveImportState,
  listDataImports,
  MAX_WXR_UPLOAD_BYTES,
  preflightWxrImport,
  rollbackDataImportJob,
  startDataImportJob,
  type DataImportJobDetailDto,
  type DataImportJobListItemDto,
  type DataImportLocaleDto,
  type ImportPhase,
  type WxrRunOptions,
} from '../../api/dataImport.ts';
import { DataImportHistoryTable, formatImportJobState } from './DataImportHistoryTable.tsx';
import { DataImportPreflightPanel } from './DataImportPreflightPanel.tsx';

interface DataImportPanelProps {
  csrfToken: string | null;
  onApiError: (error: unknown) => void;
}

function formatImportPhase(phase: ImportPhase, __: (msgid: string) => string): string {
  switch (phase) {
    case 'queued':
      return __('Queued');
    case 'terms':
      return __('Importing categories and tags');
    case 'entries':
      return __('Importing posts, pages, and media');
    case 'redirects':
      return __('Creating 301 redirects');
    case 'finalizing':
      return __('Finalizing search and route caches');
    case 'done':
      return __('Completed');
  }
}

export const DataImportPanel: React.FC<DataImportPanelProps> = ({ csrfToken, onApiError }) => {
  const { __ } = useI18n();
  const onErrorRef = useRef(onApiError);
  onErrorRef.current = onApiError;
  const rollbackModalTitleId = useId();

  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [locales, setLocales] = useState<DataImportLocaleDto[]>([]);
  const [targetLocale, setTargetLocale] = useState('en');
  const [sourceScope, setSourceScope] = useState('');
  const [selectedFileName, setSelectedFileName] = useState<string | null>(null);

  const [stagedJob, setStagedJob] = useState<DataImportJobDetailDto | null>(null);
  const [options, setOptions] = useState<WxrRunOptions>(DEFAULT_WXR_RUN_OPTIONS);
  const [activeJob, setActiveJob] = useState<DataImportJobListItemDto | null>(null);
  const [recentJobs, setRecentJobs] = useState<DataImportJobListItemDto[]>([]);
  const [inspectedJob, setInspectedJob] = useState<DataImportJobDetailDto | null>(null);
  const [rollbackTarget, setRollbackTarget] = useState<DataImportJobListItemDto | null>(null);

  const [notice, setNotice] = useState<string | null>(null);
  const [localError, setLocalError] = useState<string | null>(null);

  const loadImports = useCallback(async (signal?: AbortSignal) => {
    try {
      const data = await listDataImports(signal);
      setLocales(data.enabled_locales);
      setTargetLocale((prev) =>
        data.enabled_locales.some((l) => l.code === prev) ? prev : data.default_locale,
      );
      setActiveJob(data.active_job);
      setRecentJobs(data.recent_jobs);

      const stagedItem = data.recent_jobs.find((j) => j.state === 'staged');
      if (stagedItem) {
        const detail = await getDataImportJob(stagedItem.id, signal);
        setStagedJob(detail);
        setOptions(detail.options);
      } else {
        setStagedJob(null);
      }
    } catch (err) {
      if ((err as Error)?.name === 'AbortError') return;
      setLocalError(err instanceof Error ? err.message : __('Could not load data imports.'));
      onErrorRef.current(err);
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    const controller = new AbortController();
    void loadImports(controller.signal);
    return () => controller.abort();
  }, [loadImports]);

  const activeJobId = activeJob?.id ?? null;
  const activeJobState = activeJob?.state ?? null;

  useEffect(() => {
    if (!activeJobId || !activeJobState || !isActiveImportState(activeJobState)) {
      return;
    }
    let cancelled = false;
    const timer = window.setInterval(() => {
      void getDataImportJob(activeJobId)
        .then((detail) => {
          if (cancelled) return;
          if (isActiveImportState(detail.state)) {
            setActiveJob(detail);
            return;
          }
          setActiveJob(null);
          if (detail.state === 'succeeded') {
            setNotice(__('WordPress import finished successfully.'));
          } else if (detail.state === 'failed') {
            setLocalError(detail.error_message_display || detail.error_message || __('Data import failed.'));
          } else if (detail.state === 'cancelled') {
            setNotice(__('Import job cancelled.'));
          }
          void loadImports();
        })
        .catch((err) => {
          if (cancelled) return;
          setLocalError(err instanceof Error ? err.message : __('Lost connection while checking import status.'));
        });
    }, 1500);
    return () => {
      cancelled = true;
      window.clearInterval(timer);
    };
  }, [activeJobId, activeJobState, loadImports, __]);

  const hasActiveRun = Boolean(activeJob && isActiveImportState(activeJob.state));
  const uploadDisabled = busy || hasActiveRun || loading;

  const handleUploadWxr = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    e.target.value = '';
    if (!file || !csrfToken) return;
    if (file.size > MAX_WXR_UPLOAD_BYTES) {
      setLocalError(__('The WXR file exceeds the 64 MiB upload limit.'));
      return;
    }
    setBusy(true);
    setLocalError(null);
    setNotice(null);
    setSelectedFileName(file.name);
    try {
      const staged = await preflightWxrImport(csrfToken, file, {
        targetLocale,
        sourceScope: sourceScope.trim() || undefined,
      });
      setStagedJob(staged);
      setOptions(staged.options);
      setNotice(__('WXR export analyzed. Review counts and options below before starting import.'));
      await loadImports();
    } catch (err) {
      setLocalError(err instanceof Error ? err.message : __('Could not analyze the WXR export file.'));
      onErrorRef.current(err);
    } finally {
      setBusy(false);
    }
  };

  const handleStart = async () => {
    if (!csrfToken || !stagedJob || busy) return;
    setBusy(true);
    setLocalError(null);
    setNotice(null);
    try {
      const started = await startDataImportJob(csrfToken, stagedJob.id, stagedJob.version, options);
      setStagedJob(null);
      setActiveJob(started);
      await loadImports();
    } catch (err) {
      setLocalError(err instanceof Error ? err.message : __('Could not start the data import job.'));
      onErrorRef.current(err);
    } finally {
      setBusy(false);
    }
  };

  const handleDiscardStaged = async () => {
    if (!csrfToken || !stagedJob || busy) return;
    setBusy(true);
    setLocalError(null);
    try {
      await cancelDataImportJob(csrfToken, stagedJob.id, stagedJob.version);
      setStagedJob(null);
      setSelectedFileName(null);
      setNotice(__('Staged import discarded.'));
      await loadImports();
    } catch (err) {
      setLocalError(err instanceof Error ? err.message : __('Could not discard the staged import.'));
      onErrorRef.current(err);
    } finally {
      setBusy(false);
    }
  };

  const handleCancelRunning = async () => {
    if (!csrfToken || !activeJob || busy) return;
    setBusy(true);
    setLocalError(null);
    try {
      await cancelDataImportJob(csrfToken, activeJob.id, activeJob.version);
      setNotice(__('Cancellation requested for active import job.'));
      await loadImports();
    } catch (err) {
      setLocalError(err instanceof Error ? err.message : __('Could not cancel the active import job.'));
      onErrorRef.current(err);
    } finally {
      setBusy(false);
    }
  };

  const handleInspectWarnings = async (jobId: string) => {
    try {
      const detail = await getDataImportJob(jobId);
      setInspectedJob(detail);
    } catch (err) {
      onErrorRef.current(err);
    }
  };

  const handleConfirmRollback = async () => {
    if (!csrfToken || !rollbackTarget || busy) return;
    setBusy(true);
    setLocalError(null);
    setNotice(null);
    try {
      await rollbackDataImportJob(csrfToken, rollbackTarget.id, rollbackTarget.version);
      setRollbackTarget(null);
      setNotice(__('Import rolled back cleanly. Created entries, terms, and redirects were removed.'));
      await loadImports();
    } catch (err) {
      setLocalError(err instanceof Error ? err.message : __('Could not roll back the data import job.'));
      onErrorRef.current(err);
    } finally {
      setBusy(false);
    }
  };

  const progressPct = activeJob ? computeImportProgressPercent(activeJob.progress) : 0;

  return (
    <div className="space-y-6" data-testid="data-import-panel">
      <AdminPageHeader
        title={__('Data import')}
        actions={(
          <AdminButton
            variant="secondary"
            size="sm"
            disabled={busy}
            onClick={() => { void loadImports(); }}
          >
            {__('Refresh')}
          </AdminButton>
        )}
      />

      <p className="m-0 text-sm text-zinc-600">
        {__('Migrate content safely from WordPress WXR (1.0–1.2) exports with preflight preview, media sideloading, 301 redirects, and transactional rollback.')}
      </p>

      {notice && <AdminAlert tone="success">{notice}</AdminAlert>}
      {localError && <AdminAlert tone="error">{localError}</AdminAlert>}

      <AdminSubPanel as="section" divider={false} className="space-y-4">
        <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3">
          <div>
            <label htmlFor="data-import-locale" className="mb-1 block text-xs font-medium text-zinc-700">
              {__('Target site locale')}
            </label>
            <select
              id="data-import-locale"
              className={ADMIN_CONTROL_CLASS}
              disabled={uploadDisabled}
              value={targetLocale}
              data-testid="data-import-target-locale"
              onChange={(e) => setTargetLocale(e.target.value)}
            >
              {locales.map((loc) => {
                const locTag = `${loc.code} — ${loc.label}`;
                return (
                  <option key={loc.code} value={loc.code}>
                    {locTag}
                  </option>
                );
              })}
            </select>
          </div>

          <div>
            <label htmlFor="data-import-scope" className="mb-1 block text-xs font-medium text-zinc-700">
              {__('Source scope identifier (optional fallback)')}
            </label>
            <input
              id="data-import-scope"
              type="text"
              maxLength={255}
              className={ADMIN_CONTROL_CLASS}
              disabled={uploadDisabled}
              value={sourceScope}
              placeholder={__('https://example.com or legacy-blog')}
              data-testid="data-import-source-scope"
              onChange={(e) => setSourceScope(e.target.value)}
            />
          </div>

          <div>
            <label htmlFor="data-import-file-input" className="mb-1 block text-xs font-medium text-zinc-700">
              {__('WordPress WXR XML file (max 64 MiB)')}
            </label>
            <UploadFileButton
              id="data-import-file-input"
              accept=".xml,application/xml,text/xml"
              disabled={uploadDisabled}
              variant="primary"
              size="md"
              buttonLabel={__('Upload WordPress WXR (.xml)')}
              selectedFileName={selectedFileName}
              ariaLabel={__('Upload WordPress WXR (.xml)')}
              testId="data-import-file-input"
              onChange={(e) => { void handleUploadWxr(e); }}
            />
          </div>
        </div>
      </AdminSubPanel>

      {activeJob && (
        <AdminSubPanel as="section" className="space-y-3" data-testid="data-import-progress-panel">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div className="flex items-center gap-2">
              <h3 className="m-0 text-base font-semibold text-zinc-950">
                {__('Active import')}
              </h3>
              <AdminBadge tone={importStateBadgeTone(activeJob.state)}>
                {formatImportJobState(activeJob.state, __)}
              </AdminBadge>
            </div>
            <AdminButton
              variant="secondary"
              size="sm"
              disabled={busy}
              data-testid="data-import-cancel-btn"
              onClick={() => { void handleCancelRunning(); }}
            >
              {__('Cancel import')}
            </AdminButton>
          </div>

          <div className="text-sm text-zinc-700">
            {formatImportPhase(activeJob.progress.phase, __)}
            {' · '}
            {formatNumber(progressPct)}%
          </div>

          <div className="h-2 w-full overflow-hidden rounded-full bg-zinc-200">
            <div
              className="h-full bg-od-accent transition-all duration-300"
              style={{ width: `${progressPct}%` }}
            />
          </div>

          <div className="text-xs text-zinc-600">
            {__('Terms: {{done}}/{{total}} · Entries: {{edone}}/{{etotal}} · Media downloaded: {{media}} · Redirects: {{redir}}', {
              done: formatNumber(activeJob.progress.terms_done),
              total: formatNumber(activeJob.progress.terms_total),
              edone: formatNumber(activeJob.progress.entries_done),
              etotal: formatNumber(activeJob.progress.entries_total),
              media: formatNumber(activeJob.progress.media_downloaded),
              redir: formatNumber(activeJob.progress.redirects_created),
            })}
          </div>
        </AdminSubPanel>
      )}

      {stagedJob && !hasActiveRun && (
        <DataImportPreflightPanel
          job={stagedJob}
          options={options}
          busy={busy}
          onChangeOptions={setOptions}
          onStart={() => { void handleStart(); }}
          onDiscard={() => { void handleDiscardStaged(); }}
        />
      )}

      <DataImportHistoryTable
        jobs={recentJobs}
        busy={busy}
        inspectedJob={inspectedJob}
        onInspectWarnings={(jobId) => { void handleInspectWarnings(jobId); }}
        onCloseWarnings={() => setInspectedJob(null)}
        onRequestRollback={setRollbackTarget}
      />

      {rollbackTarget && (
        <ModalDialog
          testId="data-import-rollback-modal"
          ariaLabelledBy={rollbackModalTitleId}
          busy={busy}
          onClose={() => { if (!busy) setRollbackTarget(null); }}
        >
          <div className="flex w-full flex-col space-y-4">
            <ModalDialogHeader
              titleId={rollbackModalTitleId}
              title={__('Confirm import rollback')}
              busy={busy}
              onClose={() => { if (!busy) setRollbackTarget(null); }}
            />

            <p className="m-0 text-sm text-zinc-700">
              {__('This removes entries, taxonomy terms, and 301 redirects newly created by "{{file}}". Media files retained safely in uploads can still be managed from Media reconciliation.', {
                file: rollbackTarget.original_filename,
              })}
            </p>

            <div className="text-xs text-zinc-600">
              {__('Scope to remove: {{entries}} entries · {{terms}} terms · {{redirects}} redirects', {
                entries: formatNumber(rollbackTarget.rollback_created_counts.entries),
                terms: formatNumber(rollbackTarget.rollback_created_counts.terms),
                redirects: formatNumber(rollbackTarget.rollback_created_counts.redirects),
              })}
            </div>

            <div className="flex justify-end gap-2 border-t border-zinc-200 pt-3">
              <AdminButton
                variant="secondary"
                disabled={busy}
                onClick={() => setRollbackTarget(null)}
              >
                {__('Keep imported data')}
              </AdminButton>
              <AdminButton
                variant="danger"
                loading={busy}
                disabled={busy}
                data-testid="data-import-rollback-confirm-btn"
                onClick={() => { void handleConfirmRollback(); }}
              >
                {__('Confirm rollback')}
              </AdminButton>
            </div>
          </div>
        </ModalDialog>
      )}
    </div>
  );
};
