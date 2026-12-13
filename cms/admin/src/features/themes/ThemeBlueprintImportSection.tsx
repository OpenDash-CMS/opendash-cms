import React, { useEffect, useRef, useState } from 'react';
import {
  applyBlueprintFile,
  extractBlueprintFieldErrors,
  isBlueprintZipFile,
  type BlueprintApplyMode,
  type BlueprintApplyReport,
  type BlueprintFieldError,
} from '../../api/blueprint.ts';
import { ApiClientError } from '../../api/client.ts';
import {
  ADMIN_CHECKBOX_CLASS,
  ADMIN_CONTROL_CLASS,
  AdminAlert,
  AdminBadge,
  AdminButton,
  AdminSubPanel,
} from '../../components/AdminPrimitives.tsx';
import { UploadFileButton } from '../../components/UploadFileButton.tsx';
import { useI18n } from '../../i18n/index.tsx';

const MAX_BLUEPRINT_JSON_BYTES = 16 * 1024 * 1024;
const MAX_BLUEPRINT_ZIP_BYTES = 32 * 1024 * 1024;

export interface ThemeBlueprintImportSectionProps {
  csrfToken: string | null;
  activeThemeId?: string | null;
  onBlueprintApplied: () => void;
  onApiError: (error: unknown, fallback: string) => void;
}

export const ThemeBlueprintImportSection: React.FC<ThemeBlueprintImportSectionProps> = ({
  csrfToken,
  activeThemeId = null,
  onBlueprintApplied,
  onApiError,
}) => {
  const { __, refreshBootstrap } = useI18n();
  const [selectedFile, setSelectedFile] = useState<File | null>(null);
  const [mode, setMode] = useState<BlueprintApplyMode>('upsert');
  const [confirmUpsert, setConfirmUpsert] = useState(false);
  const [previewing, setPreviewing] = useState(false);
  const [applying, setApplying] = useState(false);
  const [previewReport, setPreviewReport] = useState<BlueprintApplyReport | null>(null);
  const [applyReport, setApplyReport] = useState<BlueprintApplyReport | null>(null);
  const [errorMessage, setErrorMessage] = useState('');
  const [fieldErrors, setFieldErrors] = useState<BlueprintFieldError[]>([]);
  const abortRef = useRef<AbortController | null>(null);
  const mountedRef = useRef(true);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
      abortRef.current?.abort();
    };
  }, []);

  const resetSelection = () => {
    abortRef.current?.abort();
    setSelectedFile(null);
    setConfirmUpsert(false);
    setPreviewReport(null);
    setApplyReport(null);
    setErrorMessage('');
    setFieldErrors([]);
  };

  const handleTransportError = (cause: unknown, fallback: string) => {
    if (
      cause instanceof ApiClientError &&
      [400, 409, 413, 415, 422].includes(cause.status)
    ) {
      return;
    }
    onApiError(cause, fallback);
  };

  const runDryRun = async (file: File, nextMode: BlueprintApplyMode) => {
    abortRef.current?.abort();
    const controller = new AbortController();
    abortRef.current = controller;

    setPreviewing(true);
    setErrorMessage('');
    setFieldErrors([]);
    setPreviewReport(null);
    setApplyReport(null);
    setConfirmUpsert(false);

    const zip = isBlueprintZipFile(file);
    const maxBytes = zip ? MAX_BLUEPRINT_ZIP_BYTES : MAX_BLUEPRINT_JSON_BYTES;
    if (file.size > maxBytes) {
      setErrorMessage(
        zip
          ? __('Blueprint ZIP exceeds the 32 MiB limit.')
          : __('Blueprint JSON exceeds the 16 MiB limit.'),
      );
      setPreviewing(false);
      return;
    }

    try {
      const report = await applyBlueprintFile(file, {
        dryRun: true,
        mode: nextMode,
        csrfToken,
        signal: controller.signal,
        defaultErrorMessage: __('Could not validate demo blueprint.'),
      });
      if (!mountedRef.current || controller.signal.aborted) return;
      setPreviewReport(report);
    } catch (cause) {
      if (!mountedRef.current || controller.signal.aborted) return;
      if (cause instanceof DOMException && cause.name === 'AbortError') return;
      const fields = extractBlueprintFieldErrors(cause);
      const fallback = __('Could not validate demo blueprint.');
      const messageText = cause instanceof Error ? cause.message : fallback;
      setFieldErrors(fields);
      setErrorMessage(messageText);
      handleTransportError(cause, fallback);
    } finally {
      if (mountedRef.current && !controller.signal.aborted) {
        setPreviewing(false);
      }
    }
  };

  const handleFileChange = (event: React.ChangeEvent<HTMLInputElement>) => {
    const file = event.target.files?.[0] ?? null;
    event.target.value = '';
    if (!file || applying) return;
    setSelectedFile(file);
    void runDryRun(file, mode);
  };

  const handleModeChange = (event: React.ChangeEvent<HTMLSelectElement>) => {
    const nextMode: BlueprintApplyMode =
      event.target.value === 'create_only' ? 'create_only' : 'upsert';
    setMode(nextMode);
    setConfirmUpsert(false);
    if (selectedFile && !applying) {
      void runDryRun(selectedFile, nextMode);
    }
  };

  const handleApply = async () => {
    if (
      !selectedFile ||
      !previewReport?.ok ||
      !csrfToken ||
      previewing ||
      applying ||
      (mode === 'upsert' && !confirmUpsert)
    ) {
      return;
    }
    setApplying(true);
    setErrorMessage('');
    setFieldErrors([]);
    try {
      const report = await applyBlueprintFile(selectedFile, {
        dryRun: false,
        mode,
        csrfToken,
        defaultErrorMessage: __('Could not apply demo blueprint.'),
      });
      if (!mountedRef.current) return;
      await refreshBootstrap();
      if (!mountedRef.current) return;
      setApplyReport(report);
      setPreviewReport(null);
      setConfirmUpsert(false);
      onBlueprintApplied();
    } catch (cause) {
      if (!mountedRef.current) return;
      const fields = extractBlueprintFieldErrors(cause);
      const fallback = __('Could not apply demo blueprint.');
      const messageText = cause instanceof Error ? cause.message : fallback;
      setFieldErrors(fields);
      setErrorMessage(messageText);
      handleTransportError(cause, fallback);
    } finally {
      if (mountedRef.current) {
        setApplying(false);
      }
    }
  };

  const activeThemeLabel = activeThemeId ?? '';
  const summaryReport = applyReport ?? previewReport;
  const countItems = summaryReport
    ? [
        { key: 'content_types', label: __('Content types'), count: summaryReport.counts.content_types },
        { key: 'field_groups', label: __('Field groups'), count: summaryReport.counts.field_groups },
        { key: 'taxonomies', label: __('Taxonomies'), count: summaryReport.counts.taxonomies },
        { key: 'terms', label: __('Terms'), count: summaryReport.counts.terms },
        { key: 'entries', label: __('Entries'), count: summaryReport.counts.entries },
        { key: 'menus', label: __('Menus'), count: summaryReport.counts.menus },
        { key: 'media', label: __('Media'), count: summaryReport.counts.media ?? 0 },
        { key: 'contact_forms', label: __('Contact forms'), count: summaryReport.counts.contact_forms ?? 0 },
      ]
    : [];

  return (
    <AdminSubPanel
      as="section"
      divider={false}
      className="space-y-4"
      aria-label={__('Import Demo Blueprint')}
      data-testid="blueprint-import-section"
    >
      <div className="flex flex-wrap items-start justify-between gap-2">
        <div className="min-w-0">
          <div className="flex flex-wrap items-center gap-2">
            <h3 className="text-base font-semibold text-zinc-950">
              {__('Import Demo Blueprint')}
            </h3>
            {activeThemeLabel && <AdminBadge tone="neutral">{activeThemeLabel}</AdminBadge>}
          </div>
          <p className="mt-1 text-xs text-zinc-600">
            {__('Upload a blueprint.json file or packaged .zip demo bundle with seed media. A validation preview runs automatically before saving changes.')}
          </p>
        </div>
      </div>

      <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
        <div className="min-w-0 space-y-1.5">
          <span className="block text-xs font-medium text-zinc-700">
            {__('Blueprint package (.json or .zip)')}
          </span>
          <UploadFileButton
            testId="blueprint-file-input"
            accept=".json,.zip,application/json,application/zip,application/x-zip-compressed"
            variant="secondary"
            size="md"
            disabled={!csrfToken || applying}
            buttonLabel={__('Choose blueprint file')}
            ariaLabel={__('Import Demo Blueprint')}
            showFileName={Boolean(selectedFile)}
            selectedFileName={selectedFile?.name}
            onChange={handleFileChange}
          />
        </div>

        <div className="min-w-0 space-y-1.5">
          <label htmlFor="blueprint-import-mode" className="block text-xs font-medium text-zinc-700">
            {__('Import mode')}
          </label>
          <select
            id="blueprint-import-mode"
            data-testid="blueprint-mode-select"
            className={ADMIN_CONTROL_CLASS}
            disabled={applying}
            value={mode}
            onChange={handleModeChange}
          >
            <option value="upsert">{__('Upsert (update matching slugs or create new)')}</option>
            <option value="create_only">{__('Create only (abort if matching slugs exist)')}</option>
          </select>
        </div>
      </div>

      {previewing && (
        <p role="status" className="text-xs font-medium text-zinc-600">
          {__('Validating blueprint package (dry run)…')}
        </p>
      )}

      {errorMessage && (
        <AdminAlert tone="error" data-testid="blueprint-import-error">
          <p className="font-medium break-words">{errorMessage}</p>
        </AdminAlert>
      )}

      {fieldErrors.length > 0 && (
        <AdminAlert tone="error" data-testid="blueprint-field-errors">
          <p className="font-semibold">{__('Blueprint validation issues:')}</p>
          <ul className="mt-1.5 list-disc space-y-1 pl-4 text-xs">
            {fieldErrors.map((item, idx) => {
              const pathText = item.path || 'blueprint';
              const detailText = item.message;
              return (
                <li key={`${pathText}-${idx}`} className="break-words">
                  <code className="font-mono font-semibold">{pathText}</code>
                  {': '}
                  <span>{detailText}</span>
                </li>
              );
            })}
          </ul>
        </AdminAlert>
      )}

      {previewReport && !applyReport && (
        <div
          className="space-y-3 rounded-lg border border-zinc-200 bg-zinc-50/70 p-3.5 text-xs text-zinc-700"
          data-testid="blueprint-dry-run-summary"
        >
          <div className="flex flex-wrap items-center justify-between gap-2">
            <span className="font-semibold text-zinc-900">
              {__('Dry-run preview')}
            </span>
            <AdminBadge tone={previewReport.ok ? 'success' : 'warning'}>
              {previewReport.ok ? __('Ready to apply') : __('Review required')}
            </AdminBadge>
          </div>

          <dl className="grid grid-cols-2 gap-2 sm:grid-cols-4">
            {countItems.map(({ key, label, count }) => (
              <div
                key={key}
                className="flex items-center justify-between rounded-md border border-zinc-200/80 bg-zinc-100/70 px-2.5 py-1.5"
              >
                <dt className="truncate text-zinc-600">{label}</dt>
                <dd className="ml-2 font-mono font-semibold text-zinc-950">{count}</dd>
              </div>
            ))}
          </dl>

          {previewReport.warnings.length > 0 && (
            <AdminAlert tone="warning" data-testid="blueprint-dry-run-warnings">
              <ul className="list-disc space-y-1 pl-4 text-xs">
                {previewReport.warnings.map((warning, idx) => {
                  const warningText = warning;
                  return <li key={idx} className="break-words">{warningText}</li>;
                })}
              </ul>
            </AdminAlert>
          )}

          {mode === 'upsert' && previewReport.ok && (
            <label className="flex items-start gap-2 text-xs text-zinc-800">
              <input
                type="checkbox"
                data-testid="blueprint-confirm-upsert"
                className={`${ADMIN_CHECKBOX_CLASS} mt-0.5`}
                checked={confirmUpsert}
                disabled={applying}
                onChange={event => setConfirmUpsert(event.target.checked)}
              />
              <span>
                {__('I confirm that Upsert will update existing matching slugs, theme selection, menus, and site settings.')}
              </span>
            </label>
          )}

          <div className="flex flex-wrap items-center gap-2 pt-1">
            <AdminButton
              variant="primary"
              size="sm"
              data-testid="blueprint-apply-button"
              loading={applying}
              disabled={
                !csrfToken ||
                !previewReport.ok ||
                previewing ||
                applying ||
                (mode === 'upsert' && !confirmUpsert)
              }
              onClick={() => void handleApply()}
            >
              {__('Apply Demo Blueprint')}
            </AdminButton>
            <AdminButton
              variant="ghost"
              size="sm"
              disabled={applying || previewing}
              onClick={resetSelection}
            >
              {__('Clear selection')}
            </AdminButton>
          </div>
        </div>
      )}

      {applyReport && (
        <AdminAlert tone="success" data-testid="blueprint-apply-success">
          <div className="space-y-2">
            <p className="font-medium">
              {__('Applied demo blueprint ({{entries}} entries, {{media}} media, {{menus}} menus).', {
                entries: applyReport.counts.entries,
                media: applyReport.counts.media ?? 0,
                menus: applyReport.counts.menus,
              })}
            </p>
            <div className="flex flex-wrap items-center gap-3 text-xs">
              <a
                href="#/studio"
                data-testid="blueprint-open-studio-link"
                className="font-semibold text-od-accent hover:underline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent"
              >
                {__('Open Studio')}
              </a>
              <a
                href="/"
                target="_blank"
                rel="noreferrer"
                data-testid="blueprint-view-site-link"
                className="font-semibold text-od-accent hover:underline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent"
              >
                {__('View Live Site')}
              </a>
            </div>
          </div>
        </AdminAlert>
      )}
    </AdminSubPanel>
  );
};
