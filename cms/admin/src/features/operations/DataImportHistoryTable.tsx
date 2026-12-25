import React, { useId } from 'react';
import {
  AdminAlert,
  AdminBadge,
  AdminButton,
  AdminSubPanel,
} from '../../components/AdminPrimitives.tsx';
import { ModalDialog, ModalDialogHeader } from '../../components/ModalDialog.tsx';
import { useI18n, type TranslationParams } from '../../i18n/index.tsx';
import { formatNumber } from '../../i18n/format.ts';
import {
  importStateBadgeTone,
  isCommerceSourceKind,
  type DataImportJobDetailDto,
  type DataImportJobListItemDto,
  type ImportJobState,
  type ImportSourceKind,
  type ImportWarningItem,
} from '../../api/dataImport.ts';
import { formatMediaDate } from '../media/library/format.ts';

interface DataImportHistoryTableProps {
  jobs: DataImportJobListItemDto[];
  busy: boolean;
  inspectedJob: DataImportJobDetailDto | null;
  onInspectWarnings: (jobId: string) => void;
  onCloseWarnings: () => void;
  onRequestRollback: (job: DataImportJobListItemDto) => void;
}

export function formatImportSourceLabel(
  sourceKind: ImportSourceKind,
  __: (msgid: string) => string,
): string {
  switch (sourceKind) {
    case 'woocommerce_csv':
      return __('WooCommerce');
    case 'shopee_export':
      return __('Shopee');
    case 'shopify_csv':
      return __('Shopify');
    case 'wordpress_wxr':
    default:
      return __('WordPress WXR');
  }
}

export function formatImportJobState(state: ImportJobState, __: (msgid: string) => string): string {
  switch (state) {
    case 'staged':
      return __('Staged');
    case 'queued':
      return __('Queued');
    case 'running':
      return __('Running');
    case 'succeeded':
      return __('Succeeded');
    case 'failed':
      return __('Failed');
    case 'cancelled':
      return __('Cancelled');
    case 'interrupted':
      return __('Interrupted');
    case 'rolled_back':
      return __('Rolled back');
  }
}

export function formatImportWarningLine(
  w: ImportWarningItem,
  __: (msgid: string, params?: TranslationParams) => string,
): string {
  switch (w.code) {
    case 'ignored_post_type':
      return __('Unsupported custom post type skipped: {{detail}}', { detail: w.message });
    case 'ignored_product_type':
      return __('Unsupported WooCommerce product type skipped: {{detail}}', { detail: w.message });
    case 'unmapped_slug_collision':
      return __('Existing unmapped slug collision handled: {{detail}}', { detail: w.message });
    case 'trashed_slug_collision':
      return __('Existing trashed slug collision handled: {{detail}}', { detail: w.message });
    case 'media_download_failed':
      return __('Media download failed; skipped media attachment: {{detail}}', { detail: w.message });
    case 'sku_collision_cleared':
      return __('Duplicate SKU cleared to prevent cross-product conflict: {{detail}}', { detail: w.message });
    case 'sku_clamped':
      return __('SKU exceeded 64 bytes and was normalized cleanly: {{detail}}', { detail: w.message });
    case 'orphan_variation_skipped':
      return __('Variation skipped because parent product was missing: {{detail}}', { detail: w.message });
    case 'invalid_product_price':
      return __('Product row skipped due to missing or invalid price: {{detail}}', { detail: w.message });
    case 'product_variant_protected_skipped':
      return __('Protected variant update skipped cleanly: {{detail}}', { detail: w.message });
    case 'product_has_attribute_axes':
      return __('Global attribute axes conflict; product commerce update skipped: {{detail}}', { detail: w.message });
    case 'rollback_product_has_orders':
      return __('Product kept on rollback because order history references it: {{detail}}', { detail: w.message });
    case 'rollback_product_in_flash_sale':
      return __('Product kept on rollback because Flash Sale campaigns reference it: {{detail}}', { detail: w.message });
    case 'rollback_product_has_active_reservations':
      return __('Product kept on rollback because active checkout reservations hold stock: {{detail}}', { detail: w.message });
    case 'rollback_product_has_digital_files':
      return __('Product kept on rollback because digital download files exist: {{detail}}', { detail: w.message });
    case 'rollback_variant_protected':
      return __('Variant kept on rollback to protect existing orders or campaigns: {{detail}}', { detail: w.message });
    case 'shopify_gift_card_skipped':
      return __('Shopify Gift Card skipped cleanly: {{detail}}', { detail: w.message });
    case 'shopify_archived_product_drafted':
      return __('Archived Shopify product saved as draft: {{detail}}', { detail: w.message });
    case 'shopify_unpublished_product_drafted':
      return __('Unpublished active Shopify product saved as draft: {{detail}}', { detail: w.message });
    case 'shopify_missing_handle':
      return __('Row skipped because Shopify Handle was empty: {{detail}}', { detail: w.message });
    case 'shopify_missing_title_fallback':
      return __('Product handle used because Shopify Title was empty: {{detail}}', { detail: w.message });
    case 'shopify_orphan_rows_skipped':
      return __('Shopify handle skipped because no valid variants existed: {{detail}}', { detail: w.message });
    case 'shopify_invalid_compare_at_price':
      return __('Invalid Shopify Compare At Price ignored: {{detail}}', { detail: w.message });
    default:
      return w.message;
  }
}

export const DataImportHistoryTable: React.FC<DataImportHistoryTableProps> = ({
  jobs,
  busy,
  inspectedJob,
  onInspectWarnings,
  onCloseWarnings,
  onRequestRollback,
}) => {
  const { __ } = useI18n();
  const warningsModalTitleId = useId();

  return (
    <AdminSubPanel as="section" className="mt-6 space-y-3" data-testid="data-import-history-section">
      <div className="flex items-center justify-between gap-2">
        <h3 className="m-0 text-base font-semibold text-zinc-950">
          {__('Import history')}
        </h3>
      </div>

      {jobs.length === 0 ? (
        <p className="text-sm text-zinc-500">
          {__('No data import runs recorded yet.')}
        </p>
      ) : (
        <div className="overflow-x-auto border-y border-zinc-200">
          <table className="min-w-full border-collapse text-left text-xs" data-testid="data-import-history-table">
            <thead>
              <tr className="border-b border-zinc-200 text-zinc-500">
                <th className="py-2 pr-3 font-medium">{__('Source & file')}</th>
                <th className="py-2 pr-3 font-medium">{__('Locale')}</th>
                <th className="py-2 pr-3 font-medium">{__('State')}</th>
                <th className="py-2 pr-3 font-medium">{__('Summary')}</th>
                <th className="py-2 pr-3 font-medium">{__('Started')}</th>
                <th className="py-2 text-right font-medium">{__('Actions')}</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-zinc-100">
              {jobs.map((job) => {
                const sourceText = formatImportSourceLabel(job.source_kind, __);
                const fileText = job.original_filename;
                const localeText = job.target_locale;
                const stateText = formatImportJobState(job.state, __);
                const errText = job.error_message_display || job.error_message;
                const isCommerce = isCommerceSourceKind(job.source_kind);
                const createdEntries = job.summary ? job.summary.entries_created : job.progress.entries_done;
                const updatedEntries = job.summary ? job.summary.entries_updated : 0;
                const variantsUpserted = job.summary?.variants_upserted ?? 0;
                const mediaCount = job.summary ? job.summary.media_downloaded : job.progress.media_downloaded;
                const redirCount = job.summary ? job.summary.redirects_created : job.progress.redirects_created;
                const timestampText = formatMediaDate(job.started_at || job.created_at);

                return (
                  <tr key={job.id} data-testid={`data-import-row-${job.id}`}>
                    <td className="max-w-[15rem] py-2.5 pr-3 font-medium text-zinc-900">
                      <div className="mb-1">
                        <AdminBadge tone="neutral">{sourceText}</AdminBadge>
                      </div>
                      <div className="truncate">{fileText}</div>
                      {errText && (
                        <div className="mt-0.5 truncate text-rose-700">{errText}</div>
                      )}
                    </td>
                    <td className="py-2.5 pr-3 font-mono text-zinc-700">{localeText}</td>
                    <td className="py-2.5 pr-3">
                      <AdminBadge tone={importStateBadgeTone(job.state)}>{stateText}</AdminBadge>
                    </td>
                    <td className="py-2.5 pr-3 text-zinc-700">
                      {job.rollback_summary ? (
                        isCommerce ? (
                          <span>
                            {__('Rolled back {{entries}} products, {{variants}} variants ({{skipped}} protected)', {
                              entries: formatNumber(job.rollback_summary.entries_deleted),
                              variants: formatNumber(job.rollback_summary.variants_deleted ?? 0),
                              skipped: formatNumber(
                                job.rollback_summary.entries_skipped_protected
                                  + (job.rollback_summary.variants_skipped_protected ?? 0),
                              ),
                            })}
                          </span>
                        ) : (
                          <span>
                            {__('Rolled back {{entries}} entries, {{redirects}} redirects', {
                              entries: formatNumber(job.rollback_summary.entries_deleted),
                              redirects: formatNumber(job.rollback_summary.redirects_deleted),
                            })}
                          </span>
                        )
                      ) : isCommerce ? (
                        <span>
                          {__('{{created}} created · {{updated}} updated · {{variants}} variants · {{media}} media', {
                            created: formatNumber(createdEntries),
                            updated: formatNumber(updatedEntries),
                            variants: formatNumber(variantsUpserted),
                            media: formatNumber(mediaCount),
                          })}
                        </span>
                      ) : (
                        <span>
                          {__('{{created}} created · {{updated}} updated · {{media}} media · {{redirects}} redirects', {
                            created: formatNumber(createdEntries),
                            updated: formatNumber(updatedEntries),
                            media: formatNumber(mediaCount),
                            redirects: formatNumber(redirCount),
                          })}
                        </span>
                      )}
                    </td>
                    <td className="whitespace-nowrap py-2.5 pr-3 text-zinc-600">{timestampText}</td>
                    <td className="whitespace-nowrap py-2.5 text-right">
                      <div className="inline-flex items-center gap-1.5">
                        {job.warnings_count > 0 && (
                          <AdminButton
                            size="sm"
                            variant="ghost"
                            disabled={busy}
                            onClick={() => onInspectWarnings(job.id)}
                          >
                            {__('Warnings ({{count}})', { count: formatNumber(job.warnings_count) })}
                          </AdminButton>
                        )}
                        {job.can_rollback && (
                          <AdminButton
                            size="sm"
                            variant="danger"
                            disabled={busy}
                            data-testid={`data-import-rollback-btn-${job.id}`}
                            onClick={() => onRequestRollback(job)}
                          >
                            {__('Rollback')}
                          </AdminButton>
                        )}
                      </div>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      )}

      {inspectedJob && (
        <ModalDialog
          testId="data-import-warnings-modal"
          ariaLabelledBy={warningsModalTitleId}
          busy={false}
          maxWidthClass="max-w-2xl"
          onClose={onCloseWarnings}
        >
          <div className="flex max-h-[calc(90vh-2.5rem)] w-full flex-col">
            <ModalDialogHeader
              titleId={warningsModalTitleId}
              title={__('Import warnings & notices')}
              busy={false}
              onClose={onCloseWarnings}
            />
            <div className="space-y-2.5 overflow-y-auto pr-1 text-sm">
              {inspectedJob.warnings.length === 0 ? (
                <AdminAlert tone="info">{__('No stored warnings for this run.')}</AdminAlert>
              ) : (
                inspectedJob.warnings.map((w, idx) => {
                  const formattedLine = formatImportWarningLine(w, __);
                  const extRef = w.external_id;
                  const codeTag = w.code;
                  return (
                    <AdminAlert key={`${codeTag}-${idx}`} tone={w.severity === 'warning' ? 'warning' : 'info'}>
                      <div className="font-mono text-xs text-zinc-600">
                        {extRef ? `${codeTag} · #${extRef}` : codeTag}
                      </div>
                      <div className="mt-0.5">{formattedLine}</div>
                    </AdminAlert>
                  );
                })
              )}
            </div>
            <div className="mt-4 flex justify-end border-t border-zinc-200 pt-3">
              <AdminButton variant="secondary" onClick={onCloseWarnings}>
                {__('Close')}
              </AdminButton>
            </div>
          </div>
        </ModalDialog>
      )}
    </AdminSubPanel>
  );
};
