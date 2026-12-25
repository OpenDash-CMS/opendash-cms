import React from 'react';
import {
  ADMIN_CHECKBOX_CLASS,
  ADMIN_CONTROL_CLASS,
  AdminAlert,
  AdminBadge,
  AdminButton,
  AdminSubPanel,
} from '../../components/AdminPrimitives.tsx';
import { useI18n } from '../../i18n/index.tsx';
import { formatNumber } from '../../i18n/format.ts';
import { formatCommerceMoney } from '../../api/commerce.ts';
import type {
  CommerceRunOptions,
  CommerceWeightUnit,
  DataImportJobDetailDto,
  ImportConflictMode,
} from '../../api/dataImport.ts';
import { formatMediaBytes } from '../media/library/format.ts';

interface DataImportCommercePreflightPanelProps {
  job: DataImportJobDetailDto;
  options: CommerceRunOptions;
  busy: boolean;
  onChangeOptions: (next: CommerceRunOptions) => void;
  onStart: () => void;
  onDiscard: () => void;
}

function formatCommerceAction(action: string, __: (msgid: string) => string): string {
  switch (action) {
    case 'create':
      return __('Create');
    case 'update_mapped':
      return __('Update mapped');
    case 'collision_unmapped':
      return __('Unmapped slug suffix');
    case 'suffix_trashed_slug':
      return __('Trashed slug suffix');
    case 'skip_trashed':
      return __('Skip trashed');
    default:
      return action;
  }
}

export const DataImportCommercePreflightPanel: React.FC<DataImportCommercePreflightPanelProps> = ({
  job,
  options,
  busy,
  onChangeOptions,
  onStart,
  onDiscard,
}) => {
  const { __ } = useI18n();
  const report = job.commerce_preflight;
  if (!report) return null;

  const counts = report.counts;
  const currencyCode = report.currency.code;
  const hasCollisions =
    counts.slug_collisions > 0 || counts.trashed_slug_collisions > 0 || counts.sku_collisions > 0;

  const updateBool =
    (key: 'sideload_images' | 'update_inventory' | 'force_draft' | 'strip_shortcodes') =>
    (e: React.ChangeEvent<HTMLInputElement>) => {
      onChangeOptions({ ...options, [key]: e.target.checked });
    };

  const countItems = [
    { key: 'products', text: __('Products'), value: counts.products },
    { key: 'simple', text: __('Simple'), value: counts.simple_products },
    { key: 'variable', text: __('Variable'), value: counts.variable_products },
    { key: 'variants', text: __('Variants'), value: counts.variants },
    { key: 'categories', text: __('Categories'), value: counts.categories },
    { key: 'tags', text: __('Tags'), value: counts.tags },
    { key: 'images', text: __('Images'), value: counts.images },
    { key: 'mapped', text: __('Previously mapped'), value: counts.existing_mapped_products },
  ];

  const startLabel =
    job.source_kind === 'shopee_export'
      ? __('Start Shopee import')
      : job.source_kind === 'shopify_csv'
        ? __('Start Shopify import')
        : __('Start WooCommerce import');
  const showWeightUnit = job.source_kind !== 'shopify_csv';

  return (
    <AdminSubPanel as="section" className="mt-6 space-y-5" data-testid="data-import-preflight-panel">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div className="min-w-0">
          <h3 className="m-0 text-base font-semibold text-zinc-950">
            {__('Preflight analysis')}
          </h3>
          <p className="mt-1 text-sm text-zinc-600">
            {job.original_filename}
            {' · '}
            {formatMediaBytes(job.file_bytes)}
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <AdminBadge tone="neutral">{report.target_locale}</AdminBadge>
          <AdminBadge tone="neutral">{report.resolved_source_scope}</AdminBadge>
          <AdminBadge tone="neutral">{currencyCode}</AdminBadge>
        </div>
      </div>

      <dl className="grid grid-cols-2 gap-x-6 gap-y-3 border-y border-zinc-200 py-3 sm:grid-cols-4 lg:grid-cols-8">
        {countItems.map((entry) => {
          const itemCaption = entry.text;
          return (
            <div key={entry.key}>
              <dt className="text-xs font-medium text-zinc-500">{itemCaption}</dt>
              <dd className="mt-0.5 text-lg font-semibold tabular-nums text-zinc-950">
                {formatNumber(entry.value)}
              </dd>
            </div>
          );
        })}
      </dl>

      {hasCollisions && (
        <AdminAlert tone="warning">
          {__('Detected {{skus}} SKU collisions, {{active}} unmapped slug collisions, and {{trashed}} trashed slug collisions.', {
            skus: formatNumber(counts.sku_collisions),
            active: formatNumber(counts.slug_collisions),
            trashed: formatNumber(counts.trashed_slug_collisions),
          })}
        </AdminAlert>
      )}

      <div className="grid grid-cols-1 gap-5 lg:grid-cols-2">
        <div className="space-y-3">
          <h4 className="m-0 text-sm font-semibold text-zinc-900">
            {__('Import options')}
          </h4>

          <div className={showWeightUnit ? 'grid grid-cols-1 gap-3 sm:grid-cols-2' : 'grid grid-cols-1 gap-3'}>
            <div>
              <label htmlFor="commerce-conflict-mode" className="mb-1 block text-xs font-medium text-zinc-700">
                {__('Existing item conflict policy')}
              </label>
              <select
                id="commerce-conflict-mode"
                className={ADMIN_CONTROL_CLASS}
                disabled={busy}
                value={options.conflict_mode}
                onChange={(e) => onChangeOptions({ ...options, conflict_mode: e.target.value as ImportConflictMode })}
              >
                <option value="upsert">{__('Upsert mapped entries and keep collision suffixes safe')}</option>
                <option value="skip">{__('Skip entries already mapped from this source')}</option>
              </select>
            </div>

            {showWeightUnit && (
              <div>
                <label htmlFor="commerce-weight-unit" className="mb-1 block text-xs font-medium text-zinc-700">
                  {__('Default weight unit')}
                </label>
                <select
                  id="commerce-weight-unit"
                  className={ADMIN_CONTROL_CLASS}
                  disabled={busy}
                  value={options.default_weight_unit}
                  onChange={(e) => onChangeOptions({ ...options, default_weight_unit: e.target.value as CommerceWeightUnit })}
                >
                  <option value="grams">{__('Grams (g)')}</option>
                  <option value="kilograms">{__('Kilograms (kg)')}</option>
                </select>
              </div>
            )}
          </div>

          <div className="space-y-2 text-sm text-zinc-800">
            <label className="flex items-start gap-2.5">
              <input
                type="checkbox"
                className={`${ADMIN_CHECKBOX_CLASS} mt-0.5`}
                disabled={busy}
                checked={options.sideload_images}
                onChange={updateBool('sideload_images')}
              />
              <span>{__('Sideload remote product cover, gallery, variant, and description images into Media Library')}</span>
            </label>

            <label className="flex items-start gap-2.5">
              <input
                type="checkbox"
                className={`${ADMIN_CHECKBOX_CLASS} mt-0.5`}
                disabled={busy}
                checked={options.update_inventory}
                onChange={updateBool('update_inventory')}
              />
              <span>{__('Update stock levels on existing mapped variants (uncheck to preserve live inventory)')}</span>
            </label>

            <label className="flex items-start gap-2.5">
              <input
                type="checkbox"
                className={`${ADMIN_CHECKBOX_CLASS} mt-0.5`}
                disabled={busy}
                checked={options.strip_shortcodes}
                onChange={updateBool('strip_shortcodes')}
              />
              <span>{__('Sanitize HTML descriptions and strip legacy platform shortcodes')}</span>
            </label>

            <label className="flex items-start gap-2.5">
              <input
                type="checkbox"
                className={`${ADMIN_CHECKBOX_CLASS} mt-0.5`}
                disabled={busy}
                checked={options.force_draft}
                onChange={updateBool('force_draft')}
              />
              <span>{__('Import all products as drafts for manual review before publishing')}</span>
            </label>
          </div>
        </div>

        <div className="space-y-3">
          <h4 className="m-0 text-sm font-semibold text-zinc-900">
            {__('Sample products preview')}
          </h4>
          {report.sample_items.length === 0 ? (
            <p className="text-sm text-zinc-500">
              {__('No valid products detected in this export file.')}
            </p>
          ) : (
            <div className="overflow-x-auto border-y border-zinc-200">
              <table className="min-w-full border-collapse text-left text-xs">
                <thead>
                  <tr className="border-b border-zinc-200 text-zinc-500">
                    <th className="py-2 pr-3 font-medium">{__('Product')}</th>
                    <th className="py-2 pr-3 font-medium">{__('Kind')}</th>
                    <th className="py-2 pr-3 font-medium">{__('Variants')}</th>
                    <th className="py-2 pr-3 font-medium">{__('Price')}</th>
                    <th className="py-2 pr-3 font-medium">{__('SKU')}</th>
                    <th className="py-2 font-medium">{__('Action')}</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-zinc-100">
                  {report.sample_items.map((sample) => {
                    const rowTitle = sample.title;
                    const rowSlug = sample.slug;
                    const rowKind = sample.product_kind === 'variable' ? __('Variable') : __('Simple');
                    const rowPrice = formatCommerceMoney(sample.price_min_minor, report.currency);
                    const rowSku = sample.primary_sku || '—';
                    const rowPlan = formatCommerceAction(sample.action, __);
                    return (
                      <tr key={sample.external_id}>
                        <td className="max-w-[12rem] py-2 pr-3">
                          <div className="truncate font-medium text-zinc-900">{rowTitle}</div>
                          <div className="truncate font-mono text-[11px] text-zinc-500">{rowSlug}</div>
                        </td>
                        <td className="py-2 pr-3 text-zinc-600">{rowKind}</td>
                        <td className="py-2 pr-3 tabular-nums text-zinc-700">{formatNumber(sample.variants_count)}</td>
                        <td className="whitespace-nowrap py-2 pr-3 font-medium tabular-nums text-zinc-900">{rowPrice}</td>
                        <td className="py-2 pr-3 font-mono text-zinc-600">{rowSku}</td>
                        <td className="py-2">
                          <AdminBadge tone="neutral">{rowPlan}</AdminBadge>
                        </td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            </div>
          )}
        </div>
      </div>

      <div className="flex flex-wrap items-center justify-end gap-2 border-t border-zinc-200 pt-4">
        <AdminButton
          variant="secondary"
          disabled={busy}
          data-testid="data-import-discard-btn"
          onClick={onDiscard}
        >
          {__('Discard staged file')}
        </AdminButton>
        <AdminButton
          variant="primary"
          loading={busy}
          disabled={busy}
          data-testid="data-import-start-btn"
          onClick={onStart}
        >
          {startLabel}
        </AdminButton>
      </div>
    </AdminSubPanel>
  );
};
