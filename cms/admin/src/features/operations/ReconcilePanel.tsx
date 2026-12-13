import { useAdminConfirm } from '../../components/AdminConfirmProvider.tsx';
import { __, useI18n } from '../../i18n/index.tsx';
import React, { useEffect, useState } from 'react';
import {
  applyReconcile,
  getOperationsDiagnostics,
  planReconcile,
  purgeQuarantine,
  type OperationsDiagnostics,
  type ReconcilePlan,
} from '../../api/operations.ts';
import { AdminAlert, AdminBadge, AdminButton, AdminPageHeader } from '../../components/AdminPrimitives.tsx';
import { enumLabel } from '../../i18n/enumLabels.ts';
import { formatMediaBytes } from '../media/library/format.ts';
import { MediaVariantsRegenerateCard } from '../media/MediaVariantsRegenerateCard.tsx';

export function hasPurgeableQuarantine(diagnostics: OperationsDiagnostics | null): boolean {
  return Boolean(diagnostics && (diagnostics.purgeable_quarantine_dirs > 0 || diagnostics.purgeable_secret_blobs > 0));
}

interface ReconcilePanelProps {
  csrfToken: string | null;
  onApiError: (error: unknown) => void;
}

export const ReconcilePanel: React.FC<ReconcilePanelProps> = ({ csrfToken, onApiError }) => {
  const confirmActionMessage = useAdminConfirm();
  const { __ } = useI18n();
  const [diagnostics, setDiagnostics] = useState<OperationsDiagnostics | null>(null);
  const [plan, setPlan] = useState<ReconcilePlan | null>(null);
  const [loading, setLoading] = useState(true);
  const [busyAction, setBusyAction] = useState<'plan' | 'apply' | 'purge' | null>(null);
  const busy = busyAction !== null;
  const [notice, setNotice] = useState<string | null>(null);
  const [errorMessage, setErrorMessage] = useState<string | null>(null);

  const reportError = (err: unknown, fallback: string) => {
    setErrorMessage(err instanceof Error ? err.message : fallback);
    onApiError(err);
  };

  const loadDiagnostics = async () => {
    setLoading(true);
    try {
      setErrorMessage(null);
      const data = await getOperationsDiagnostics();
      setDiagnostics(data);
    } catch (err) {
      reportError(err, __("Could not load storage diagnostics."));
    } finally { setLoading(false); }
  };

  useEffect(() => {
    void loadDiagnostics();
  }, []);

  const handlePlan = async () => {
    if (!csrfToken) return;
    setBusyAction('plan');
    setNotice(null);
    setErrorMessage(null);
    try {
      const next = await planReconcile(csrfToken);
      setPlan(next);
      setNotice(__("Reconciliation plan created (generation {{value1}}, {{value2}} orphaned files >= 24h).", { value1: next.generation, value2: next.orphan_candidates.length }));
      await loadDiagnostics();
    } catch (err) {
      reportError(err, __("Could not create reconciliation plan."));
    } finally {
      setBusyAction(null);
    }
  };

  const handleApply = async () => {
    if (!csrfToken || !plan) return;
    if (!(await confirmActionMessage(__("Confirm moving {{value1}} orphaned files to quarantine?", { value1: plan.orphan_candidates.length })))) {
      return;
    }
    setBusyAction('apply');
    setNotice(null);
    setErrorMessage(null);
    try {
      const res = await applyReconcile(csrfToken, plan);
      setPlan(null);
      setNotice(__("Quarantined {{value1}} files (generation {{value2}}).", { value1: res.quarantined_files, value2: res.generation }));
      await loadDiagnostics();
    } catch (err) {
      reportError(err, __("Could not apply quarantine."));
    } finally {
      setBusyAction(null);
    }
  };

  const handlePurge = async () => {
    if (!csrfToken) return;
    if (!(await confirmActionMessage(__("Confirm permanently deleting quarantine directories and orphaned secrets older than 7 days?")))) {
      return;
    }
    setBusyAction('purge');
    setNotice(null);
    setErrorMessage(null);
    try {
      const res = await purgeQuarantine(csrfToken);
      setNotice(
        __("Purged {{value1}} quarantine directories and {{value2}} orphaned secrets (skipped {{value3}} items younger than 7 days).", { value1: res.purged_quarantine_dirs, value2: res.purged_secret_blobs, value3: res.skipped_under_grace }),
      );
      await loadDiagnostics();
    } catch (err) {
      reportError(err, __("Could not purge quarantine."));
    } finally {
      setBusyAction(null);
    }
  };

  const canonicalOrphans = plan?.orphan_candidates.filter(candidate => (candidate.kind ?? 'canonical') === 'canonical') ?? [];
  const variantOrphans = plan?.orphan_candidates.filter(candidate => candidate.kind === 'variant') ?? [];
  const hasOrphansToApply = Boolean(plan && plan.orphan_candidates.length > 0);
  const hasPurgeableItems = hasPurgeableQuarantine(diagnostics);

  return (
    <div className="min-w-0 space-y-6">
      <section className="space-y-4">
        <AdminPageHeader
          eyebrow={__('Utilities')}
          title={__('Storage reconciliation & quarantine')}
          description={__('Manually scan orphaned files (≥ 24 hours), missing files and orphaned secrets; purge quarantine (≥ 7 days).')}
          actions={
            <>
              <AdminButton
                variant={hasOrphansToApply ? 'secondary' : 'primary'}
                size="sm"
                loading={busyAction === 'plan'}
                disabled={busy || !csrfToken}
                onClick={handlePlan}
              >
                {__('Scan & plan')}
              </AdminButton>
              <AdminButton
                variant={hasOrphansToApply ? 'primary' : 'secondary'}
                size="sm"
                loading={busyAction === 'apply'}
                disabled={busy || !csrfToken || !hasOrphansToApply}
                onClick={handleApply}
              >
                {__('Apply quarantine')}
              </AdminButton>
              <AdminButton
                variant="danger"
                size="sm"
                loading={busyAction === 'purge'}
                disabled={busy || !csrfToken || loading || !hasPurgeableItems}
                data-testid="reconcile-purge-btn"
                onClick={handlePurge}
              >
                {__('Purge quarantine (≥ 7 days)')}
              </AdminButton>
            </>
          }
        />
        {diagnostics && !hasPurgeableItems && (
          <p className="text-xs text-zinc-500" data-testid="reconcile-purge-empty-hint">
            {__('No quarantine directories or orphaned secrets are eligible for purge (items require a 7-day grace period).')}
          </p>
        )}
        {loading && <p role="status" className="text-sm text-zinc-500">{__('Loading storage diagnostics…')}</p>}
        {!loading && !diagnostics && <AdminButton size="sm" onClick={() => void loadDiagnostics()}>{__('Retry')}</AdminButton>}
        {errorMessage && <AdminAlert tone="error">{errorMessage}</AdminAlert>}

        {notice && <AdminAlert tone="success">{notice}</AdminAlert>}

        {diagnostics && (
          <div className="grid grid-cols-1 divide-y divide-zinc-200 border-y border-zinc-200 text-sm sm:grid-cols-2 lg:grid-cols-4 lg:divide-x lg:divide-y-0">
            <div className="py-3 lg:px-4 first:lg:pl-0">
              <div className="text-xs font-medium text-zinc-500">{__('Generation')}</div>
              <div className="mt-1 text-lg font-semibold tabular-nums text-zinc-950">{diagnostics.maintenance_generation}</div>
            </div>
            <div className="py-3 lg:px-4">
              <div className="text-xs font-medium text-zinc-500">{__('Pending deletions')}</div>
              <div className="mt-1 text-lg font-semibold tabular-nums text-zinc-950">{diagnostics.pending_delete_jobs.length}</div>
            </div>
            <div className="py-3 lg:px-4">
              <div className="text-xs font-medium text-zinc-500">{__('Quarantine (eligible after 7d / retained)')}</div>
              <div className="mt-1 text-lg font-semibold tabular-nums text-zinc-950">
                {diagnostics.purgeable_quarantine_dirs} / {diagnostics.retained_quarantine_dirs}
              </div>
            </div>
            <div className="py-3 lg:px-4 last:lg:pr-0">
              <div className="text-xs font-medium text-zinc-500">{__('Orphaned secrets (eligible after 7d)')}</div>
              <div className="mt-1 text-lg font-semibold tabular-nums text-zinc-950">
                {diagnostics.orphan_secret_blobs} ({diagnostics.purgeable_secret_blobs})
              </div>
            </div>
          </div>
        )}

        {plan && (
          <div className="space-y-3">
            <AdminAlert tone="warning">
              {__("Plan {{planId}}… — Scanned {{records}} records, {{files}} files; missing files: {{missing}}; orphaned ≥ 24h: {{orphans}} (canonical: {{canonical}}, variants: {{variants}}); new orphans (< 24h): {{recent}}.", {
                planId: plan.plan_id.slice(0, 12),
                records: plan.scanned_records,
                files: plan.scanned_files,
                missing: plan.missing_canonical_files.length,
                orphans: plan.orphan_candidates.length,
                canonical: canonicalOrphans.length,
                variants: variantOrphans.length,
                recent: plan.recent_orphans_under_grace,
              })}
            </AdminAlert>
            {plan.missing_canonical_files.length > 0 && (
              <div className="overflow-x-auto rounded-xl border border-amber-200 bg-white" data-testid="reconcile-missing-files">
                <h3 className="border-b border-amber-100 bg-amber-50/40 px-3 py-2 text-sm font-semibold text-zinc-950">
                  {__("Missing original media files")}
                </h3>
                <table className="w-full min-w-[560px] text-left text-xs">
                  <thead className="border-b border-zinc-200 bg-zinc-50 text-zinc-600">
                    <tr>
                      <th className="whitespace-nowrap px-3 py-2 font-medium">{__("Media ID")}</th>
                      <th className="whitespace-nowrap px-3 py-2 font-medium">{__("Logical path")}</th>
                      <th className="whitespace-nowrap px-3 py-2 font-medium">{__("State")}</th>
                    </tr>
                  </thead>
                  <tbody>
                    {plan.missing_canonical_files.map(item => (
                      <tr key={`${item.media_id}:${item.logical_key}`} className="border-t border-zinc-100">
                        <td className="break-all px-3 py-2 font-mono">{item.media_id}</td>
                        <td className="break-all px-3 py-2 font-mono">{item.logical_key}</td>
                        <td className="whitespace-nowrap px-3 py-2">{enumLabel(item.lifecycle_state)}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
            {plan.orphan_candidates.length > 0 && (
              <div className="overflow-x-auto rounded-xl border border-zinc-200 bg-white">
                <table className="w-full min-w-[560px] border-collapse text-left text-xs">
                  <thead>
                    <tr className="border-b border-zinc-200 bg-zinc-50 text-zinc-600">
                      <th className="whitespace-nowrap px-3 py-2 font-medium">{__("Type")}</th>
                      <th className="whitespace-nowrap px-3 py-2 font-medium">{__("Logical path")}</th>
                      <th className="whitespace-nowrap px-3 py-2 font-medium">{__("Size")}</th>
                    </tr>
                  </thead>
                  <tbody>
                    {plan.orphan_candidates.slice(0, 50).map(candidate => {
                      const isVariant = candidate.kind === 'variant';
                      return (
                        <tr key={`${candidate.kind ?? 'canonical'}-${candidate.logical_key}`} className="border-b border-zinc-100 last:border-b-0">
                          <td className="whitespace-nowrap px-3 py-1.5">
                            <AdminBadge tone={isVariant ? 'warning' : 'neutral'}>
                              {isVariant ? __("Variant") : __("Canonical")}
                            </AdminBadge>
                          </td>
                          <td className="break-all px-3 py-1.5 font-mono text-zinc-800">{candidate.logical_key}</td>
                          <td className="whitespace-nowrap px-3 py-1.5 tabular-nums text-zinc-600">{formatMediaBytes(candidate.size_bytes)}</td>
                        </tr>
                      );
                    })}
                  </tbody>
                </table>
                {plan.orphan_candidates.length > 50 && (
                  <p className="border-t border-zinc-100 px-3 py-2 text-xs text-zinc-500">
                    {__("Showing first 50 of {{value1}} orphaned candidates.", { value1: plan.orphan_candidates.length })}
                  </p>
                )}
              </div>
            )}
          </div>
        )}
      </section>

      <MediaVariantsRegenerateCard csrfToken={csrfToken} onApiError={onApiError} />
    </div>
  );
};
