import React, { useCallback, useEffect, useRef, useState } from 'react';
import { __, _x } from '../../i18n/index.tsx';
import { ApiClientError } from '../../api/client.ts';
import {
  compareEntryRevisions,
  getEntryRevision,
  listEntryRevisions,
  restoreEntryRevision,
  type MissingRefsReport,
  type RestoreRevisionResponse,
  type RevisionCompareResponse,
  type RevisionDetailDto,
  type RevisionSummaryDto,
} from '../../api/revisions.ts';
import { useAdminConfirm } from '../../components/AdminConfirmProvider.tsx';
import { ADMIN_CONTROL_CLASS, AdminAlert, AdminButton, AdminTabs } from '../../components/AdminPrimitives.tsx';
import { ModalDialog, ModalDialogHeader } from '../../components/ModalDialog.tsx';
import { RevisionDiffView } from './RevisionDiffView.tsx';
import { RevisionListSidebar } from './RevisionListSidebar.tsx';
import { RevisionMissingRefsNotice } from './RevisionMissingRefsNotice.tsx';
import { RevisionSnapshotView } from './RevisionSnapshotView.tsx';
import { formatRevisionSource, type RevisionModalInitialCompare } from './types.ts';

export interface RevisionHistoryModalProps {
  open: boolean;
  typeKey: string;
  entryId: number;
  csrfToken: string | null;
  currentVersion: number;
  initialCompare?: RevisionModalInitialCompare;
  onClose: () => void;
  onBeforeRestore?: () => void;
  onRestored: (res: RestoreRevisionResponse, restoredFromRevisionNumber: number) => void;
  onApiError: (error: unknown, fallback: string) => void;
}

const PAGE_LIMIT = 25;

export const RevisionHistoryModal: React.FC<RevisionHistoryModalProps> = ({
  open,
  typeKey,
  entryId,
  csrfToken,
  currentVersion,
  initialCompare = null,
  onClose,
  onBeforeRestore,
  onRestored,
  onApiError,
}) => {
  const confirmAction = useAdminConfirm();
  const onApiErrorRef = useRef(onApiError);
  onApiErrorRef.current = onApiError;
  const initialFrom = initialCompare?.from ?? '';
  const initialTo = initialCompare?.to ?? '';

  const [revisions, setRevisions] = useState<RevisionSummaryDto[]>([]);
  const [total, setTotal] = useState(0);
  const [hasAutosave, setHasAutosave] = useState(false);
  const [loadingList, setLoadingList] = useState(false);
  const [loadingMore, setLoadingMore] = useState(false);
  const [listError, setListError] = useState<string | null>(null);

  const [activeTab, setActiveTab] = useState<'diff' | 'snapshot'>('diff');
  const [technicalDiff, setTechnicalDiff] = useState(false);
  const [selectedRevId, setSelectedRevId] = useState<number | null>(null);
  const [fromTarget, setFromTarget] = useState<string>('');
  const [toTarget, setToTarget] = useState<string>('current');

  const [compareData, setCompareData] = useState<RevisionCompareResponse | null>(null);
  const [loadingCompare, setLoadingCompare] = useState(false);
  const [compareError, setCompareError] = useState<string | null>(null);

  const [detailData, setDetailData] = useState<RevisionDetailDto | null>(null);
  const [loadingDetail, setLoadingDetail] = useState(false);
  const [detailError, setDetailError] = useState<string | null>(null);

  const [restoring, setRestoring] = useState(false);
  const [pendingMissingRefs, setPendingMissingRefs] = useState<MissingRefsReport | null>(null);
  const [restoreError, setRestoreError] = useState<string | null>(null);
  const [restoreFieldErrors, setRestoreFieldErrors] = useState<Record<string, string> | null>(null);

  useEffect(() => {
    if (!open) {
      setRevisions([]);
      setTotal(0);
      setSelectedRevId(null);
      setFromTarget('');
      setToTarget('current');
      setPendingMissingRefs(null);
      setRestoreError(null);
      setRestoreFieldErrors(null);
      return;
    }

    const controller = new AbortController();
    setRevisions([]);
    setTotal(0);
    setSelectedRevId(null);
    setFromTarget('');
    setToTarget('current');
    setLoadingList(true);
    setListError(null);
    setCompareData(null);
    setDetailData(null);
    setActiveTab('diff');
    setTechnicalDiff(false);

    void listEntryRevisions(typeKey, entryId, {
      limit: PAGE_LIMIT,
      offset: 0,
      signal: controller.signal,
    })
      .then(res => {
        if (controller.signal.aborted) return;
        setRevisions(res.items);
        setTotal(res.total);
        setHasAutosave(res.has_autosave);
        if (initialFrom || initialTo) {
          const parsedFrom = Number(initialFrom);
          setSelectedRevId(
            Number.isSafeInteger(parsedFrom) && parsedFrom > 0
              ? parsedFrom
              : (res.items[0]?.id ?? null),
          );
          setFromTarget(initialFrom);
          setToTarget(initialTo);
        } else if (res.items.length >= 2) {
          setSelectedRevId(res.items[1].id);
          setFromTarget(String(res.items[1].id));
          setToTarget(String(res.items[0].id));
        } else if (res.items.length === 1) {
          setSelectedRevId(res.items[0].id);
          setFromTarget(String(res.items[0].id));
          setToTarget('current');
        } else {
          setSelectedRevId(null);
          setFromTarget('current');
          setToTarget(res.has_autosave ? 'autosave' : 'current');
        }
      })
      .catch(err => {
        if (controller.signal.aborted) return;
        setListError(err instanceof Error ? err.message : __('Could not load revision history.'));
        if (err instanceof ApiClientError && err.status === 401) {
          onApiErrorRef.current(err, __('Your session expired while loading revision history.'));
        }
      })
      .finally(() => {
        if (!controller.signal.aborted) setLoadingList(false);
      });

    return () => controller.abort();
  }, [open, typeKey, entryId, initialFrom, initialTo]);

  useEffect(() => {
    if (!open || activeTab !== 'diff' || !fromTarget || !toTarget) return;
    const controller = new AbortController();
    setLoadingCompare(true);
    setCompareError(null);

    void compareEntryRevisions(typeKey, entryId, fromTarget, toTarget, controller.signal)
      .then(res => {
        if (!controller.signal.aborted) setCompareData(res);
      })
      .catch(err => {
        if (controller.signal.aborted) return;
        setCompareError(err instanceof Error ? err.message : __('Could not compare revisions.'));
        if (err instanceof ApiClientError && err.status === 401) {
          onApiErrorRef.current(err, __('Your session expired while comparing revisions.'));
        }
      })
      .finally(() => {
        if (!controller.signal.aborted) setLoadingCompare(false);
      });

    return () => controller.abort();
  }, [open, activeTab, typeKey, entryId, fromTarget, toTarget]);

  useEffect(() => {
    if (!open || activeTab !== 'snapshot' || selectedRevId === null) return;
    const controller = new AbortController();
    setLoadingDetail(true);
    setDetailError(null);

    void getEntryRevision(typeKey, entryId, selectedRevId, controller.signal)
      .then(res => {
        if (!controller.signal.aborted) setDetailData(res);
      })
      .catch(err => {
        if (controller.signal.aborted) return;
        setDetailError(err instanceof Error ? err.message : __('Could not load revision details.'));
        if (err instanceof ApiClientError && err.status === 401) {
          onApiErrorRef.current(err, __('Your session expired while loading revision details.'));
        }
      })
      .finally(() => {
        if (!controller.signal.aborted) setLoadingDetail(false);
      });

    return () => controller.abort();
  }, [open, activeTab, typeKey, entryId, selectedRevId]);

  const handleLoadMore = async () => {
    if (loadingMore || revisions.length >= total) return;
    setLoadingMore(true);
    try {
      const next = await listEntryRevisions(typeKey, entryId, {
        limit: PAGE_LIMIT,
        offset: revisions.length,
      });
      setRevisions(prev => {
        const seen = new Set(prev.map(item => item.id));
        return [...prev, ...next.items.filter(item => !seen.has(item.id))];
      });
      setTotal(next.total);
      setHasAutosave(next.has_autosave);
    } catch (err) {
      setListError(err instanceof Error ? err.message : __('Could not load more revisions.'));
      onApiError(err, __('Could not load more revisions.'));
    } finally {
      setLoadingMore(false);
    }
  };

  const selectedRevision = revisions.find(item => item.id === selectedRevId) ?? null;

  const executeRestore = useCallback(
    async (acknowledgeMissingRefs: boolean) => {
      if (!selectedRevision || !csrfToken || restoring) return;
      onBeforeRestore?.();
      setRestoring(true);
      setRestoreError(null);
      setRestoreFieldErrors(null);
      try {
        const res = await restoreEntryRevision(
          typeKey,
          entryId,
          selectedRevision.id,
          currentVersion,
          csrfToken,
          { acknowledgeMissingRefs },
        );
        setPendingMissingRefs(null);
        onRestored(res, selectedRevision.revision_number);
      } catch (err) {
        if (
          err instanceof ApiClientError &&
          err.status === 409 &&
          (err.bodyCode === 'revision_missing_refs' || err.errorCode === 'revision.missing_refs') &&
          err.missingRefs
        ) {
          setPendingMissingRefs(err.missingRefs);
          return;
        }
        if (err instanceof ApiClientError && err.status === 422) {
          setRestoreError(err.message);
          setRestoreFieldErrors(err.fieldErrors ?? null);
          return;
        }
        const fallback = __('Could not restore this revision.');
        setRestoreError(err instanceof Error ? err.message : fallback);
        onApiError(err, fallback);
      } finally {
        setRestoring(false);
      }
    },
    [
      selectedRevision,
      csrfToken,
      restoring,
      onBeforeRestore,
      typeKey,
      entryId,
      currentVersion,
      onRestored,
      onApiError,
    ],
  );

  const handleRestoreClick = async () => {
    if (!selectedRevision || !csrfToken || restoring) return;
    const ok = await confirmAction(
      __('Restore revision #{{value1}}? This creates a new saved version from that snapshot.', {
        value1: selectedRevision.revision_number,
      }),
    );
    if (!ok) return;
    await executeRestore(false);
  };

  if (!open) return null;

  const targetOptions = (
    <>
      <option value="current">{__('Current saved state')}</option>
      {hasAutosave && <option value="autosave">{__('Latest autosave')}</option>}
      {revisions.map(rev => (
        <option key={rev.id} value={String(rev.id)}>
          {`#${rev.revision_number} · ${formatRevisionSource(rev.source)} (${rev.author_username})`}
        </option>
      ))}
    </>
  );

  return (
    <ModalDialog
      testId="revision-history-modal"
      ariaLabelledBy="revision-history-modal-title"
      onClose={onClose}
      busy={restoring}
      maxWidthClass="w-[min(1120px,calc(100vw-2rem))]"
    >
      <div className="flex max-h-[82vh] flex-col">
        <ModalDialogHeader
          title={__('Revision History')}
          titleId="revision-history-modal-title"
          onClose={onClose}
          busy={restoring}
          actions={
            <span className="text-xs text-zinc-500">
              {__('Current saved version: v{{value1}}', { value1: currentVersion })}
            </span>
          }
        />

        <div className="grid min-h-0 flex-1 grid-cols-1 overflow-hidden rounded-lg border border-zinc-200 md:grid-cols-[290px_minmax(0,1fr)]">
          <RevisionListSidebar
            revisions={revisions}
            total={total}
            hasAutosave={hasAutosave}
            loadingList={loadingList}
            loadingMore={loadingMore}
            listError={listError}
            selectedRevId={selectedRevId}
            onSelectRevision={revId => {
              setSelectedRevId(revId);
              setFromTarget(String(revId));
              setToTarget('current');
              setPendingMissingRefs(null);
              setRestoreError(null);
              setRestoreFieldErrors(null);
            }}
            onLoadMore={() => void handleLoadMore()}
          />

          <div className="flex min-h-0 flex-1 flex-col overflow-hidden">
            <div className="flex flex-wrap items-center justify-between gap-2 border-b border-zinc-200 bg-white px-4 py-2">
              <AdminTabs<'diff' | 'snapshot'>
                testId="revision-tab"
                ariaLabel={__('Revision inspection mode')}
                wrap
                activeId={activeTab}
                onChange={setActiveTab}
                className="border-b-0"
                tabs={[
                  { id: 'diff', label: __('Compare changes') },
                  { id: 'snapshot', label: __('Snapshot details') },
                ]}
              />
              <div className="flex flex-wrap items-center gap-2">
                <AdminButton
                  variant="ghost"
                  size="sm"
                  data-testid="revision-technical-diff-toggle"
                  aria-pressed={technicalDiff}
                  onClick={() => setTechnicalDiff(v => !v)}
                >
                  {technicalDiff ? __('Readable view') : __('Technical diff')}
                </AdminButton>
                <AdminButton
                  variant="primary"
                  size="sm"
                  loading={restoring}
                  disabled={!selectedRevision || !csrfToken}
                  onClick={() => void handleRestoreClick()}
                  data-testid="revision-restore-btn"
                >
                  {restoring
                    ? __('Restoring…')
                    : selectedRevision
                      ? __('Restore #{{value1}}', { value1: selectedRevision.revision_number })
                      : __('Restore')}
                </AdminButton>
              </div>
            </div>

            <div className="min-h-0 flex-1 space-y-3 overflow-y-auto overscroll-contain p-4">
              {restoreError && (
                <AdminAlert tone="error" data-testid="revision-restore-error" className="space-y-1 text-xs">
                  <p className="font-semibold">{restoreError}</p>
                  {restoreFieldErrors && (
                    <ul className="list-disc pl-4">
                      {Object.entries(restoreFieldErrors).map(([key, msg]) => (
                        <li key={key}>
                          <code>{key}</code>: {msg}
                        </li>
                      ))}
                    </ul>
                  )}
                </AdminAlert>
              )}

              {pendingMissingRefs && (
                <AdminAlert
                  tone="warning"
                  role="alert"
                  data-testid="revision-missing-refs-confirm"
                  className="space-y-3 text-xs"
                >
                  <p className="font-semibold">
                    {__(
                      'This revision references items that are missing or inactive. Restoring it will drop or sanitize those references.',
                    )}
                  </p>
                  <RevisionMissingRefsNotice report={pendingMissingRefs} variant="warning" />
                  <div className="flex flex-wrap justify-end gap-2">
                    <AdminButton
                      variant="secondary"
                      size="sm"
                      autoFocus
                      disabled={restoring}
                      onClick={() => setPendingMissingRefs(null)}
                      data-testid="revision-missing-refs-cancel"
                    >
                      {_x('Cancel', 'multilingual.cancel')}
                    </AdminButton>
                    <AdminButton
                      variant="primary"
                      size="sm"
                      loading={restoring}
                      disabled={!csrfToken}
                      onClick={() => void executeRestore(true)}
                      data-testid="revision-missing-refs-proceed"
                    >
                      {restoring ? __('Restoring…') : __('Acknowledge and restore')}
                    </AdminButton>
                  </div>
                </AdminAlert>
              )}

              <div
                id="rev-panel-diff"
                role="tabpanel"
                aria-labelledby="rev-tab-diff"
                hidden={activeTab !== 'diff'}
                className="space-y-3"
              >
                <div className="grid grid-cols-1 gap-3 rounded-lg border border-zinc-200 bg-zinc-50 p-3 sm:grid-cols-2">
                  <div className="flex flex-col gap-1 text-xs">
                    <label htmlFor="rev-compare-from" className="font-medium text-zinc-700">
                      {__('Compare from')}
                    </label>
                    <select
                      id="rev-compare-from"
                      data-testid="revision-compare-from"
                      className={ADMIN_CONTROL_CLASS}
                      value={fromTarget}
                      onChange={e => setFromTarget(e.target.value)}
                    >
                      {targetOptions}
                    </select>
                  </div>
                  <div className="flex flex-col gap-1 text-xs">
                    <label htmlFor="rev-compare-to" className="font-medium text-zinc-700">
                      {__('Compare to')}
                    </label>
                    <select
                      id="rev-compare-to"
                      data-testid="revision-compare-to"
                      className={ADMIN_CONTROL_CLASS}
                      value={toTarget}
                      onChange={e => setToTarget(e.target.value)}
                    >
                      {targetOptions}
                    </select>
                  </div>
                </div>
                {loadingCompare && (
                  <p className="text-xs text-zinc-500">{__('Computing comparison…')}</p>
                )}
                {compareError && (
                  <p role="alert" className="text-xs font-medium text-rose-700">
                    {compareError}
                  </p>
                )}
                {compareData && (
                  <RevisionDiffView compare={compareData} technicalDiff={technicalDiff} />
                )}
              </div>

              <div
                id="rev-panel-snapshot"
                role="tabpanel"
                aria-labelledby="rev-tab-snapshot"
                hidden={activeTab !== 'snapshot'}
                className="space-y-3"
              >
                <RevisionSnapshotView
                  loadingDetail={loadingDetail}
                  detailError={detailError}
                  detailData={detailData}
                  technicalDiff={technicalDiff}
                />
              </div>
            </div>
          </div>
        </div>
      </div>
    </ModalDialog>
  );
};
