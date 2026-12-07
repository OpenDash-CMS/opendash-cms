import React from 'react';
import {
  effectiveContentTypeSettings,
  listContentTypes,
  queryContentEntryTable,
} from '../../api/content.ts';
import type { EntryTableRow } from '../content/types.ts';
import { getManualRedirect, type ManualRedirectItem } from '../../api/redirects.ts';
import { useAdminConfirm } from '../../components/AdminConfirmProvider.tsx';
import {
  ADMIN_CHECKBOX_CLASS,
  ADMIN_CONTROL_CLASS,
  AdminAlert,
  AdminButton,
  AdminSubPanel,
} from '../../components/AdminPrimitives.tsx';
import { ModalDialog, ModalDialogHeader } from '../../components/ModalDialog.tsx';
import { useI18n } from '../../i18n/index.tsx';
import { metadataLabel } from '../../i18n/metadata.ts';
import { safePublicPath } from '../content/EntryListColumns.tsx';
import type { RedirectModalMode } from './redirectsDraftStore.ts';

interface TargetSuggestion {
  row: EntryTableRow;
  path: string;
}

export interface RedirectFormModalProps {
  mode: Extract<RedirectModalMode, 'create' | 'edit' | 'from_404'>;
  editingId: number | null;
  sourcePath: string;
  targetUrl: string;
  statusCode: 301 | 302;
  enabled: boolean;
  note: string;
  resolveNotFound: boolean;
  dirty?: boolean;
  staleConflict: boolean;
  busy: boolean;
  formError: string | null;
  onChange: (patch: {
    sourcePath?: string;
    targetUrl?: string;
    statusCode?: 301 | 302;
    enabled?: boolean;
    note?: string;
    resolveNotFound?: boolean;
  }) => void;
  onRebaseLatest: (latest: ManualRedirectItem) => void;
  onKeepDraft: () => void;
  onError: (err: unknown) => void;
  onSubmit: (e: React.FormEvent) => void;
  onClose: () => void;
}

export function RedirectFormModal({
  mode,
  editingId,
  sourcePath,
  targetUrl,
  statusCode,
  enabled,
  note,
  resolveNotFound,
  dirty = false,
  staleConflict,
  busy,
  formError,
  onChange,
  onRebaseLatest,
  onKeepDraft,
  onError,
  onSubmit,
  onClose,
}: RedirectFormModalProps) {
  const { __, _x } = useI18n();
  const confirmAction = useAdminConfirm();
  const titleId = React.useId();
  const [rebasing, setRebasing] = React.useState(false);
  const [suggestOpen, setSuggestOpen] = React.useState(false);
  const [suggestTypes, setSuggestTypes] = React.useState<Array<{ key: string; label: string }>>([]);
  const [suggestType, setSuggestType] = React.useState('');
  const [suggestQuery, setSuggestQuery] = React.useState('');
  const [suggestions, setSuggestions] = React.useState<TargetSuggestion[]>([]);
  const [suggestLoading, setSuggestLoading] = React.useState(false);
  const [suggestError, setSuggestError] = React.useState<string | null>(null);
  const sourceInputRef = React.useRef<HTMLInputElement>(null);
  const closingConfirmRef = React.useRef(false);
  const isBusy = busy || rebasing;

  React.useEffect(() => {
    const prev = document.activeElement as HTMLElement | null;
    sourceInputRef.current?.focus();
    return () => {
      prev?.focus();
    };
  }, []);

  React.useEffect(() => {
    if (!suggestOpen) return;
    const controller = new AbortController();
    let active = true;
    setSuggestLoading(true);
    setSuggestError(null);

    const loadSuggestions = async () => {
      try {
        let availableTypes = suggestTypes;
        if (availableTypes.length === 0) {
          const allTypes = await listContentTypes();
          availableTypes = allTypes
            .filter(
              (t) =>
                t.status === 'active' &&
                !['pattern', 'section'].includes(t.descriptor.key) &&
                effectiveContentTypeSettings(t.descriptor.key, t.descriptor.settings).public,
            )
            .map((t) => ({ key: t.descriptor.key, label: t.descriptor.label }));
          if (!active) return;
          setSuggestTypes(availableTypes);
        }
        const chosenType = suggestType && availableTypes.some((t) => t.key === suggestType)
          ? suggestType
          : (availableTypes.find((t) => t.key === 'page')?.key ?? availableTypes[0]?.key ?? '');
        if (!chosenType) {
          if (active) setSuggestions([]);
          return;
        }
        if (chosenType !== suggestType) setSuggestType(chosenType);
        const pageResult = await queryContentEntryTable(
          chosenType,
          { status: 'published', q: suggestQuery.trim() || undefined, limit: 25 },
          controller.signal,
        );
        if (!active || controller.signal.aborted) return;
        const mapped: TargetSuggestion[] = [];
        for (const row of pageResult.items) {
          const safePath = safePublicPath(row.public_url);
          if (safePath) mapped.push({ row, path: safePath });
        }
        setSuggestions(mapped);
      } catch (err) {
        if (!active || controller.signal.aborted) return;
        setSuggestError(err instanceof Error ? err.message : __('Could not load published URLs.'));
      } finally {
        if (active && !controller.signal.aborted) setSuggestLoading(false);
      }
    };

    const timer = window.setTimeout(() => { void loadSuggestions(); }, 180);
    return () => {
      active = false;
      controller.abort();
      window.clearTimeout(timer);
    };
  }, [suggestOpen, suggestType, suggestQuery]);

  const title =
    mode === 'edit'
      ? __('Edit Manual Redirect')
      : mode === 'from_404'
        ? __('Create Redirect from 404')
        : __('Add Manual Redirect');

  const requestClose = async () => {
    if (isBusy || closingConfirmRef.current) return;
    if (dirty) {
      closingConfirmRef.current = true;
      try {
        if (!(await confirmAction(__('Discard unsaved changes?')))) return;
      } finally {
        closingConfirmRef.current = false;
      }
    }
    onClose();
  };

  const handleRebase = async () => {
    if (!editingId) return;
    setRebasing(true);
    try {
      const latest = await getManualRedirect(editingId);
      onRebaseLatest(latest);
    } catch (err) {
      onError(err);
    } finally {
      setRebasing(false);
    }
  };

  return (
    <ModalDialog
      testId="redirect-form-modal"
      ariaLabelledBy={titleId}
      busy={isBusy}
      onClose={() => { void requestClose(); }}
      maxWidthClass="w-[min(34rem,calc(100vw-2rem))]"
    >
      <div className="w-full">
        <ModalDialogHeader
          titleId={titleId}
          title={title}
          busy={isBusy}
          onClose={() => { void requestClose(); }}
        />

        {staleConflict && (
          <AdminAlert tone="warning" className="mb-4 space-y-2">
            <p>{__('This rule was modified concurrently in another session. Reload the latest version to continue saving or keep editing your draft.')}</p>
            <div className="flex flex-wrap gap-2">
              <AdminButton
                variant="primary"
                size="sm"
                onClick={() => { void handleRebase(); }}
                disabled={rebasing || !editingId}
                data-testid="redirect-rebase-btn"
              >
                {__('Load latest (rebase)')}
              </AdminButton>
              <AdminButton variant="secondary" size="sm" onClick={onKeepDraft}>
                {__('Keep draft')}
              </AdminButton>
            </div>
          </AdminAlert>
        )}

        {formError && (
          <AdminAlert tone="error" className="mb-4">
            {formError}
          </AdminAlert>
        )}

        <form onSubmit={onSubmit} className="space-y-3.5">
          <div>
            <label htmlFor="redirect-source-input" className="mb-1 block text-xs font-medium text-zinc-700">
              {__('Source Path')}
            </label>
            <input
              ref={sourceInputRef}
              id="redirect-source-input"
              type="text"
              className={ADMIN_CONTROL_CLASS}
              value={sourcePath}
              placeholder={__('/old-page.html')}
              required
              data-testid="redirect-source-input"
              onChange={(e) => onChange({ sourcePath: e.target.value })}
            />
            <p className="mt-1 text-xs text-zinc-500">{__('Exact case-sensitive match')}</p>
          </div>

          <div className="space-y-2">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <label htmlFor="redirect-target-input" className="block text-xs font-medium text-zinc-700">
                {__('Target URL')}
              </label>
              <AdminButton
                type="button"
                variant="ghost"
                size="sm"
                disabled={isBusy}
                data-testid="redirect-suggest-toggle"
                onClick={() => setSuggestOpen((v) => !v)}
              >
                {suggestOpen ? __('Hide published URLs') : __('Suggest existing URL')}
              </AdminButton>
            </div>
            <input
              id="redirect-target-input"
              type="text"
              className={ADMIN_CONTROL_CLASS}
              value={targetUrl}
              placeholder={__('/new-page or https://example.com/path')}
              required
              data-testid="redirect-target-input"
              onChange={(e) => onChange({ targetUrl: e.target.value })}
            />
            {suggestOpen && (
              <AdminSubPanel className="space-y-2 border border-zinc-200" data-testid="redirect-suggest-panel">
                <div className="grid gap-2 sm:grid-cols-2">
                  <select
                    aria-label={__('Content type')}
                    className={ADMIN_CONTROL_CLASS}
                    value={suggestType}
                    disabled={suggestLoading}
                    data-testid="redirect-suggest-type-select"
                    onChange={(e) => setSuggestType(e.target.value)}
                  >
                    {suggestTypes.map((item) => (
                      <option key={item.key} value={item.key}>
                        {metadataLabel(item, 'label', item.label)}
                      </option>
                    ))}
                  </select>
                  <input
                    type="search"
                    aria-label={__('Search published pages or posts')}
                    placeholder={__('Filter published titles…')}
                    className={ADMIN_CONTROL_CLASS}
                    value={suggestQuery}
                    data-testid="redirect-suggest-search"
                    onChange={(e) => setSuggestQuery(e.target.value)}
                  />
                </div>
                {suggestError && <AdminAlert tone="error">{suggestError}</AdminAlert>}
                {suggestLoading && <p className="text-xs text-zinc-500">{__('Loading published URLs…')}</p>}
                {!suggestLoading && !suggestError && suggestions.length === 0 && (
                  <p className="text-xs text-zinc-500">{__('No published URLs match your search.')}</p>
                )}
                {!suggestLoading && suggestions.length > 0 && (
                  <div className="max-h-36 space-y-1 overflow-y-auto pr-1">
                    {suggestions.map((item) => (
                      <AdminButton
                        key={`${suggestType}:${item.row.id}`}
                        type="button"
                        variant="ghost"
                        size="sm"
                        className="w-full justify-between font-normal"
                        data-testid="redirect-target-suggestion"
                        onClick={() => {
                          onChange({ targetUrl: item.path });
                          setSuggestOpen(false);
                        }}
                      >
                        <span className="truncate">{metadataLabel(item.row, 'title', item.row.title)}</span>
                        <code className="ml-2 shrink-0 text-xs text-od-accent">{item.path}</code>
                      </AdminButton>
                    ))}
                  </div>
                )}
              </AdminSubPanel>
            )}
          </div>

          <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
            <div>
              <label htmlFor="redirect-status-select" className="mb-1 block text-xs font-medium text-zinc-700">
                {__('HTTP Status Code')}
              </label>
              <select
                id="redirect-status-select"
                className={ADMIN_CONTROL_CLASS}
                value={statusCode}
                data-testid="redirect-status-select"
                onChange={(e) => onChange({ statusCode: e.target.value === '302' ? 302 : 301 })}
              >
                <option value={301}>{__('301 — Permanent Redirect')}</option>
                <option value={302}>{__('302 — Temporary Redirect')}</option>
              </select>
            </div>

            <div className="flex items-end pb-2">
              <label className="inline-flex items-center gap-2 text-sm text-zinc-800">
                <input
                  type="checkbox"
                  className={ADMIN_CHECKBOX_CLASS}
                  checked={enabled}
                  data-testid="redirect-enabled-checkbox"
                  onChange={(e) => onChange({ enabled: e.target.checked })}
                />
                <span>{__('Rule enabled')}</span>
              </label>
            </div>
          </div>

          <div>
            <label htmlFor="redirect-note-input" className="mb-1 block text-xs font-medium text-zinc-700">
              {__('Note (optional)')}
            </label>
            <input
              id="redirect-note-input"
              type="text"
              className={ADMIN_CONTROL_CLASS}
              value={note}
              maxLength={256}
              data-testid="redirect-note-input"
              onChange={(e) => onChange({ note: e.target.value })}
            />
          </div>

          {mode !== 'edit' && (
            <label className="inline-flex items-center gap-2 text-xs text-zinc-700">
              <input
                type="checkbox"
                className={ADMIN_CHECKBOX_CLASS}
                checked={resolveNotFound}
                data-testid="redirect-resolve-404-checkbox"
                onChange={(e) => onChange({ resolveNotFound: e.target.checked })}
              />
              <span>{__('Remove matching 404 log entry after saving')}</span>
            </label>
          )}

          <div className="flex justify-end gap-2 pt-2">
            <AdminButton variant="secondary" onClick={() => { void requestClose(); }} disabled={isBusy}>
              {_x('Cancel', 'redirects')}
            </AdminButton>
            <AdminButton
              variant="primary"
              type="submit"
              disabled={isBusy || staleConflict}
              data-testid="redirect-save-btn"
            >
              {busy ? __('Saving…') : __('Save Redirect')}
            </AdminButton>
          </div>
        </form>
      </div>
    </ModalDialog>
  );
}
