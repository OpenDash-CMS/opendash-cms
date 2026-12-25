import React from 'react';
import {
  ADMIN_CONTROL_CLASS,
  AdminAlert,
  AdminSubPanel,
  AdminTabs,
} from '../../components/AdminPrimitives.tsx';
import { UploadFileButton } from '../../components/UploadFileButton.tsx';
import { useI18n } from '../../i18n/index.tsx';
import {
  isCommerceSourceKind,
  type DataImportLocaleDto,
  type SupportedImportSourceKind,
} from '../../api/dataImport.ts';

interface DataImportSourceUploaderProps {
  sourceKind: SupportedImportSourceKind;
  commerceEnabled: boolean;
  locales: DataImportLocaleDto[];
  targetLocale: string;
  sourceScope: string;
  selectedFileName: string | null;
  tabDisabled: boolean;
  controlsDisabled: boolean;
  onSelectSourceKind: (kind: SupportedImportSourceKind) => void;
  onChangeTargetLocale: (locale: string) => void;
  onChangeSourceScope: (scope: string) => void;
  onUploadFile: (e: React.ChangeEvent<HTMLInputElement>) => void;
}

export const DataImportSourceUploader: React.FC<DataImportSourceUploaderProps> = ({
  sourceKind,
  commerceEnabled,
  locales,
  targetLocale,
  sourceScope,
  selectedFileName,
  tabDisabled,
  controlsDisabled,
  onSelectSourceKind,
  onChangeTargetLocale,
  onChangeSourceScope,
  onUploadFile,
}) => {
  const { __ } = useI18n();
  const isCommerce = isCommerceSourceKind(sourceKind);
  const blockedByDisabledCommerce = isCommerce && !commerceEnabled;
  const uploadDisabled = controlsDisabled || blockedByDisabledCommerce;

  const tabs = [
    { id: 'wordpress_wxr' as const, label: __('WordPress WXR'), disabled: tabDisabled },
    { id: 'woocommerce_csv' as const, label: __('WooCommerce (.csv)'), disabled: tabDisabled },
    { id: 'shopee_export' as const, label: __('Shopee (.xlsx / .csv)'), disabled: tabDisabled },
    { id: 'shopify_csv' as const, label: __('Shopify (.csv)'), disabled: tabDisabled },
  ];

  const fileLabel = sourceKind === 'wordpress_wxr'
    ? __('WordPress WXR XML file (max 64 MiB)')
    : sourceKind === 'woocommerce_csv'
      ? __('WooCommerce Product CSV file (max 16 MiB)')
      : sourceKind === 'shopify_csv'
        ? __('Shopify Product CSV file (max 16 MiB)')
        : __('Shopee Mass Update XLSX or CSV file (max 16 MiB)');

  const uploadBtnLabel = sourceKind === 'wordpress_wxr'
    ? __('Upload WordPress WXR (.xml)')
    : sourceKind === 'woocommerce_csv'
      ? __('Upload WooCommerce CSV (.csv)')
      : sourceKind === 'shopify_csv'
        ? __('Upload Shopify CSV (.csv)')
        : __('Upload Shopee export (.xlsx / .csv)');

  const acceptAttr = sourceKind === 'wordpress_wxr'
    ? '.xml,application/xml,text/xml'
    : sourceKind === 'woocommerce_csv' || sourceKind === 'shopify_csv'
      ? '.csv,text/csv,application/csv'
      : '.xlsx,.csv,application/vnd.openxmlformats-officedocument.spreadsheetml.sheet,text/csv,application/csv';

  const scopePlaceholder = isCommerce
    ? __('default (leave blank for same store)')
    : __('https://example.com or legacy-blog');

  const scopeLabel = isCommerce
    ? __('Store scope key (defaults to "default")')
    : __('Source scope identifier (optional fallback)');

  return (
    <AdminSubPanel as="section" divider={false} className="space-y-4">
      <AdminTabs
        wrap
        idPrefix="data-import-source-tabs"
        testId="data-import-source-tabs"
        ariaLabel={__('Import source')}
        tabs={tabs}
        activeId={sourceKind}
        onChange={onSelectSourceKind}
      />

      {blockedByDisabledCommerce && (
        <AdminAlert tone="warning" data-testid="data-import-commerce-disabled-alert">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <span>{__('Commerce is currently disabled; enable Commerce before importing products.')}</span>
            <a href="#/settings/commerce" className="font-medium underline">
              {__('Open Commerce settings')}
            </a>
          </div>
        </AdminAlert>
      )}

      <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3">
        <div>
          <label htmlFor="data-import-locale" className="mb-1 block text-xs font-medium text-zinc-700">
            {__('Target site locale')}
          </label>
          <select
            id="data-import-locale"
            className={ADMIN_CONTROL_CLASS}
            disabled={controlsDisabled}
            value={targetLocale}
            data-testid="data-import-target-locale"
            onChange={(e) => onChangeTargetLocale(e.target.value)}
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
            {scopeLabel}
          </label>
          <input
            id="data-import-scope"
            type="text"
            maxLength={255}
            className={ADMIN_CONTROL_CLASS}
            disabled={controlsDisabled}
            value={sourceScope}
            placeholder={scopePlaceholder}
            data-testid="data-import-source-scope"
            onChange={(e) => onChangeSourceScope(e.target.value)}
          />
        </div>

        <div>
          <label htmlFor="data-import-file-input" className="mb-1 block text-xs font-medium text-zinc-700">
            {fileLabel}
          </label>
          <UploadFileButton
            id="data-import-file-input"
            accept={acceptAttr}
            disabled={uploadDisabled}
            variant="primary"
            size="md"
            buttonLabel={uploadBtnLabel}
            selectedFileName={selectedFileName}
            ariaLabel={uploadBtnLabel}
            testId="data-import-file-input"
            onChange={onUploadFile}
          />
        </div>
      </div>
    </AdminSubPanel>
  );
};
