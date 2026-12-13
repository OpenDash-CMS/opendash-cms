import React, { useCallback, useEffect, useState } from 'react';
import { __ } from '../../i18n/index.tsx';
import {
  ADMIN_CHECKBOX_CLASS,
  ADMIN_CONTROL_CLASS,
  ADMIN_TOOLBAR_INPUT_CLASS,
  ADMIN_TOOLBAR_SELECT_CLASS,
  AdminAlert,
  AdminBadge,
  AdminButton,
  AdminEmptyState,
  AdminPageHeader,
  AdminTabs,
} from '../../components/AdminPrimitives.tsx';
import { AdminPageJump } from '../../components/AdminPageJump.tsx';
import { ModalDialog, ModalDialogHeader } from '../../components/ModalDialog.tsx';
import { UploadFileButton } from '../../components/UploadFileButton.tsx';
import { useConfirmDialog } from '../../components/useConfirmDialog.ts';
import {
  formatCommerceMoney,
  getCommerceSettings,
  listAdminCommerceProducts,
  type CommerceProductSummaryRow,
  type CurrencyConfig,
} from '../../api/commerce.ts';
import {
  bulkCommerceProducts,
  exportProductsCsvUrl,
  importProductsCsv,
  quickUpdateVariant,
  type CommerceCsvImportReport,
} from '../../api/commercePhase2.ts';
import { mediaThumbnailUrl } from '../../api/media.ts';
import { SAMPLE_PRODUCTS_CSV, majorStrToMinor, minorToMajorStr } from './commerceLabels.ts';

interface CommerceProductsPageProps {
  csrfToken?: string | null;
  isAdmin?: boolean;
  onNavigateHash: (hash: string) => void;
  onApiError: (error: unknown, fallback: string) => void;
}

export const CommerceProductsPage: React.FC<CommerceProductsPageProps> = ({
  csrfToken = null,
  isAdmin = false,
  onNavigateHash,
  onApiError,
}) => {
  const [items, setItems] = useState<CommerceProductSummaryRow[]>([]);
  const [total, setTotal] = useState(0);
  const [page, setPage] = useState(1);
  const [q, setQ] = useState('');
  const [status, setStatus] = useState('');
  const [stock, setStock] = useState('');
  const [kind, setKind] = useState('');
  const [sort, setSort] = useState('updated_desc');
  const [currency, setCurrency] = useState<CurrencyConfig | undefined>(undefined);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [selectedIds, setSelectedIds] = useState<number[]>([]);
  const [quickTarget, setQuickTarget] = useState<CommerceProductSummaryRow | null>(null);
  const [quickPrice, setQuickPrice] = useState('');
  const [quickStock, setQuickStock] = useState('');
  const [quickSku, setQuickSku] = useState('');
  const [csvOpen, setCsvOpen] = useState(false);
  const [csvText, setCsvText] = useState('');
  const [csvFileName, setCsvFileName] = useState<string | null>(null);
  const [csvMode, setCsvMode] = useState<'upsert' | 'create_only'>('upsert');
  const [csvReport, setCsvReport] = useState<CommerceCsvImportReport | null>(null);
  const { confirm, confirmDialogNode } = useConfirmDialog();
  const currencyCode = currency?.code ?? 'VND';
  const currencyDecimals = currency?.decimal_digits ?? 0;

  const load = useCallback(async () => {
    setLoading(true);
    try {
      const [res, snap] = await Promise.all([
        listAdminCommerceProducts({
          q: q.trim() || undefined,
          status: status || undefined,
          stock: stock || undefined,
          kind: kind || undefined,
          sort,
          page,
          limit: 20,
        }),
        getCommerceSettings().catch(() => null),
      ]);
      setItems(res.items);
      setTotal(res.total);
      if (snap?.settings?.currency) setCurrency(snap.settings.currency);
    } catch (err) {
      onApiError(err, __("Could not load products."));
    } finally {
      setLoading(false);
    }
  }, [q, status, stock, kind, sort, page, onApiError]);

  useEffect(() => {
    void load();
  }, [load]);

  const toggleSelect = (id: number) => {
    setSelectedIds(prev => (prev.includes(id) ? prev.filter(x => x !== id) : [...prev, id]));
  };

  const runBulk = async (action: 'publish' | 'draft' | 'trash' | 'set_taxable' | 'set_untaxable') => {
    if (!csrfToken || busy || selectedIds.length === 0) return;
    if (action === 'trash') {
      const ok = await confirm({
        title: __("Move selected products to Trash?"),
        description: __("This will move {{count}} selected products to Trash.", { count: selectedIds.length }),
        confirmLabel: __("Move to Trash"),
        tone: 'danger',
      });
      if (!ok) return;
    }
    setBusy(true);
    setNotice(null);
    try {
      const res = await bulkCommerceProducts(action, selectedIds, csrfToken);
      setSelectedIds([]);
      setNotice(__("Updated {{count}} products.", { count: res.affected_count }));
      await load();
    } catch (err) {
      onApiError(err, __("Could not apply bulk product action."));
    } finally {
      setBusy(false);
    }
  };

  const openQuickEdit = (row: CommerceProductSummaryRow) => {
    setQuickTarget(row);
    setQuickPrice(minorToMajorStr(row.price_min_minor, currencyDecimals));
    setQuickStock(String(row.total_stock));
    setQuickSku(row.default_sku ?? '');
  };

  const saveQuickEdit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!csrfToken || !quickTarget?.default_variant_id || !quickTarget.default_variant_version || busy) return;
    setBusy(true);
    try {
      await quickUpdateVariant(
        quickTarget.default_variant_id,
        {
          price_minor: majorStrToMinor(quickPrice, currencyDecimals),
          stock_qty: Number(quickStock) || 0,
          sku: quickSku.trim() || null,
        },
        quickTarget.default_variant_version,
        csrfToken,
      );
      setQuickTarget(null);
      await load();
    } catch (err) {
      onApiError(err, __("Could not update variant."));
    } finally {
      setBusy(false);
    }
  };

  const handleCsvFilePick = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    e.target.value = '';
    if (!file) return;
    setCsvFileName(file.name);
    setCsvText(await file.text());
  };

  const downloadSampleCsv = () => {
    const blob = new Blob([SAMPLE_PRODUCTS_CSV], { type: 'text/csv;charset=utf-8' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = 'opendash-products-sample.csv';
    document.body.appendChild(a);
    a.click();
    a.remove();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
  };

  const runCsvImport = async (dryRun: boolean) => {
    if (!csrfToken || !csvText.trim() || busy) return;
    setBusy(true);
    try {
      const report = await importProductsCsv(csvText, dryRun, csvMode, csrfToken);
      setCsvReport(report);
      if (!dryRun && report.ok) await load();
    } catch (err) {
      onApiError(err, __("Could not import products CSV."));
    } finally {
      setBusy(false);
    }
  };

  const totalPages = Math.max(1, Math.ceil(total / 20));

  return (
    <div className="space-y-4" data-testid="commerce-products-page">
      {confirmDialogNode}
      <AdminPageHeader
        eyebrow={__("Commerce")}
        title={__("Products")}
        description={__("Manage product catalog, pricing, SKUs, variants, digital files, and inventory.")}
        actions={
          <>
            {isAdmin && (
              <>
                <a
                  href={exportProductsCsvUrl}
                  className="inline-flex h-8 items-center rounded-md border border-zinc-300 bg-white px-3 text-xs font-medium text-zinc-700 hover:bg-zinc-50"
                >
                  {__("Export CSV")}
                </a>
                <AdminButton variant="secondary" size="sm" onClick={() => { setCsvReport(null); setCsvOpen(true); }} data-testid="commerce-open-csv-import">
                  {__("Import CSV")}
                </AdminButton>
              </>
            )}
            <a
              href="/shop"
              target="_blank"
              rel="noopener noreferrer"
              className="inline-flex h-8 items-center rounded-md border border-zinc-300 bg-white px-3 text-xs font-medium text-zinc-700 hover:bg-zinc-50"
            >
              {__("View shop ↗")}
            </a>
            <AdminButton
              variant="primary"
              size="sm"
              data-testid="commerce-add-product-btn"
              onClick={() => onNavigateHash('#/cpt/product/new')}
            >
              {__("+ Add product")}
            </AdminButton>
          </>
        }
      />

      <div className="border-b border-zinc-200">
        <AdminTabs<'all' | 'published' | 'draft'>
          tabs={[
            { id: 'all', label: __('All') },
            { id: 'published', label: __('Published') },
            { id: 'draft', label: __('Draft') },
          ]}
          activeId={status === 'published' || status === 'draft' ? status : 'all'}
          onChange={nextStatus => {
            setStatus(nextStatus === 'all' ? '' : nextStatus);
            setPage(1);
          }}
          ariaLabel={__('Filter by status')}
          testId="commerce-products-status-tabs"
          className="border-b-0"
          wrap
        />
      </div>

      {notice && <AdminAlert tone="success">{notice}</AdminAlert>}

      <div className="space-y-3 rounded-xl border border-zinc-200 bg-white p-3.5">
        <div className="flex flex-wrap items-center gap-3">
          <input
            type="search"
            value={q}
            onChange={e => { setQ(e.target.value); setPage(1); }}
            placeholder={__("Search products…")}
            aria-label={__("Search products")}
            className={`${ADMIN_TOOLBAR_INPUT_CLASS} flex-1 sm:min-w-[200px]`}
          />
          <select
            className={ADMIN_TOOLBAR_SELECT_CLASS}
            value={kind}
            onChange={e => { setKind(e.target.value); setPage(1); }}
            aria-label={__("Filter by kind")}
          >
            <option value="">{__("All product kinds")}</option>
            <option value="simple">{__("Simple")}</option>
            <option value="variable">{__("Variable")}</option>
            <option value="digital">{__("Digital")}</option>
          </select>
          <select
            className={ADMIN_TOOLBAR_SELECT_CLASS}
            value={stock}
            onChange={e => { setStock(e.target.value); setPage(1); }}
            aria-label={__("Filter by stock")}
          >
            <option value="">{__("All stock levels")}</option>
            <option value="in_stock">{__("In stock")}</option>
            <option value="low_stock">{__("Low stock")}</option>
            <option value="out_of_stock">{__("Out of stock")}</option>
          </select>
          <select
            className={ADMIN_TOOLBAR_SELECT_CLASS}
            value={sort}
            onChange={e => { setSort(e.target.value); setPage(1); }}
            aria-label={__("Sort products")}
          >
            <option value="updated_desc">{__("Recently updated")}</option>
            <option value="price_asc">{__("Price: Low to High")}</option>
            <option value="price_desc">{__("Price: High to Low")}</option>
            <option value="stock_asc">{__("Lowest stock")}</option>
            <option value="sales_desc">{__("Best selling")}</option>
          </select>
        </div>

        {selectedIds.length > 0 && csrfToken && (
          <div className="flex flex-wrap items-center gap-2 border-t border-zinc-200 pt-2.5 text-xs" data-testid="commerce-bulk-bar">
            <span className="font-semibold text-zinc-900">{__("Selected ({{count}})", { count: selectedIds.length })}</span>
            <AdminButton variant="secondary" size="sm" loading={busy} onClick={() => void runBulk('publish')}>{__("Publish")}</AdminButton>
            <AdminButton variant="secondary" size="sm" loading={busy} onClick={() => void runBulk('draft')}>{__("Draft")}</AdminButton>
            <AdminButton variant="secondary" size="sm" loading={busy} onClick={() => void runBulk('set_taxable')}>{__("Taxable")}</AdminButton>
            <AdminButton variant="secondary" size="sm" loading={busy} onClick={() => void runBulk('set_untaxable')}>{__("Non-taxable")}</AdminButton>
            <AdminButton variant="danger" size="sm" loading={busy} onClick={() => void runBulk('trash')}>{__("Trash")}</AdminButton>
          </div>
        )}
      </div>

      {loading ? (
        <p className="text-sm text-zinc-500">{__("Loading products…")}</p>
      ) : items.length === 0 ? (
        <AdminEmptyState>{__("No products found. Click Add product to create your first item.")}</AdminEmptyState>
      ) : (
        <div className="overflow-x-auto rounded-xl border border-zinc-200 bg-white">
          <table className="w-full min-w-[680px] text-left text-sm">
            <thead className="border-b border-zinc-200 bg-zinc-50 text-xs uppercase text-zinc-500">
              <tr>
                <th className="w-9 px-3 py-3">
                  <input
                    type="checkbox"
                    className={ADMIN_CHECKBOX_CLASS}
                    aria-label={__("Select all visible products")}
                    checked={items.length > 0 && items.every(r => selectedIds.includes(r.entry_id))}
                    onChange={e => setSelectedIds(e.target.checked ? items.map(r => r.entry_id) : [])}
                  />
                </th>
                <th className="px-4 py-3">{__("Product")}</th>
                <th className="px-4 py-3">{__("Type")}</th>
                <th className="px-4 py-3">{__("Price")}</th>
                <th className="px-4 py-3">{__("Stock")}</th>
                <th className="px-4 py-3">{__("Status")}</th>
                <th className="px-4 py-3 text-right">{__("Actions")}</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-zinc-100">
              {items.map(row => {
                const rowTitle = row.title;
                const priceText = row.price_min_minor === row.price_max_minor
                  ? formatCommerceMoney(row.price_min_minor, currency)
                  : `${formatCommerceMoney(row.price_min_minor, currency)} - ${formatCommerceMoney(row.price_max_minor, currency)}`;
                const editHash = `#/cpt/product/${row.entry_id}/edit`;
                const digitalBadge = (row.digital_file_count ?? 0) > 0 || row.requires_shipping === false;
                return (
                  <tr key={row.entry_id} className="hover:bg-zinc-50/70">
                    <td className="px-3 py-3">
                      <input
                        type="checkbox"
                        className={ADMIN_CHECKBOX_CLASS}
                        aria-label={rowTitle}
                        checked={selectedIds.includes(row.entry_id)}
                        onChange={() => toggleSelect(row.entry_id)}
                      />
                    </td>
                    <td className="px-4 py-3">
                      <div className="flex items-center gap-3">
                        {row.thumbnail_media_id ? (
                          <img src={mediaThumbnailUrl(row.thumbnail_media_id)} alt={rowTitle} className="h-10 w-10 rounded border border-zinc-200 object-cover" />
                        ) : (
                          <div className="h-10 w-10 rounded border border-zinc-200 bg-zinc-100" />
                        )}
                        <div>
                          <a
                            href={editHash}
                            onClick={e => { e.preventDefault(); onNavigateHash(editHash); }}
                            className="font-semibold text-zinc-900 hover:text-od-accent"
                          >
                            {rowTitle}
                          </a>
                          <div className="text-xs text-zinc-500">{row.slug}</div>
                        </div>
                      </div>
                    </td>
                    <td className="px-4 py-3 text-xs text-zinc-700 space-x-1">
                      <span>
                        {row.product_kind === 'variable'
                          ? __("Variable ({{count}})", { count: row.variant_count })
                          : __("Simple")}
                      </span>
                      {digitalBadge && <AdminBadge tone="neutral">{__("Digital")}</AdminBadge>}
                    </td>
                    <td className="px-4 py-3 font-medium text-zinc-900">{priceText}</td>
                    <td className="px-4 py-3">
                      <AdminBadge tone={row.in_stock ? 'success' : 'danger'}>
                        {row.in_stock ? __("In stock ({{qty}})", { qty: row.total_stock }) : __("Out of stock")}
                      </AdminBadge>
                    </td>
                    <td className="px-4 py-3 text-xs">
                      <AdminBadge tone={row.publication_status === 'published' ? 'success' : 'warning'}>
                        {row.publication_status === 'published' ? __("Published") : __("Draft")}
                      </AdminBadge>
                    </td>
                    <td className="px-4 py-3 text-right space-x-1.5">
                      {row.default_variant_id && csrfToken && (
                        <AdminButton variant="ghost" size="sm" onClick={() => openQuickEdit(row)} data-testid={`quick-edit-${row.entry_id}`}>
                          {__("Quick Edit")}
                        </AdminButton>
                      )}
                      <AdminButton variant="secondary" size="sm" onClick={() => onNavigateHash(editHash)}>
                        {__("Edit")}
                      </AdminButton>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      )}

      {totalPages > 1 && (
        <div className="flex items-center justify-between text-sm text-zinc-600">
          <span>{__("Page {{page}} of {{total}}", { page, total: totalPages })}</span>
          <AdminPageJump
            currentPage={page}
            totalPages={totalPages}
            onPageChange={(targetPage) => setPage(targetPage)}
          />
        </div>
      )}

      {quickTarget && (() => {
        const quickTitle = quickTarget.title;
        return (
        <ModalDialog testId="quick-variant-modal" title={__("Quick Edit Variant")} onClose={() => setQuickTarget(null)} busy={busy}>
          <form onSubmit={e => void saveQuickEdit(e)} className="space-y-4">
            <ModalDialogHeader title={quickTitle} onClose={() => setQuickTarget(null)} busy={busy} />
            <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
              <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
                <span>{__("Price ({{currency}})", { currency: currencyCode })}</span>
                <input type="number" min={0} step={currencyDecimals > 0 ? '0.01' : '1'} value={quickPrice} onChange={e => setQuickPrice(e.target.value)} className={ADMIN_CONTROL_CLASS} />
              </label>
              <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
                <span>{__("Stock")}</span>
                <input type="number" min={0} value={quickStock} onChange={e => setQuickStock(e.target.value)} className={ADMIN_CONTROL_CLASS} />
              </label>
              <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
                <span>{__("SKU")}</span>
                <input type="text" value={quickSku} onChange={e => setQuickSku(e.target.value)} className={ADMIN_CONTROL_CLASS} />
              </label>
            </div>
            <div className="flex justify-end gap-2">
              <AdminButton variant="secondary" onClick={() => setQuickTarget(null)}>{__("Cancel")}</AdminButton>
              <AdminButton variant="primary" type="submit" loading={busy}>{__("Save")}</AdminButton>
            </div>
          </form>
        </ModalDialog>
        );
      })()}

      {csvOpen && (
        <ModalDialog testId="csv-import-modal" title={__("Import Products CSV")} onClose={() => setCsvOpen(false)} busy={busy}>
          <div className="space-y-4">
            <ModalDialogHeader
              title={__("Import Products CSV")}
              onClose={() => setCsvOpen(false)}
              busy={busy}
              actions={
                <AdminButton variant="ghost" size="sm" onClick={downloadSampleCsv}>
                  {__("Download sample CSV")}
                </AdminButton>
              }
            />
            <div className="flex flex-wrap items-center justify-between gap-2">
              <UploadFileButton
                accept=".csv,text/csv"
                buttonLabel={__("Choose CSV file")}
                selectedFileName={csvFileName}
                emptyLabel={__("No file selected")}
                testId="csv-file-upload-input"
                onChange={e => void handleCsvFilePick(e)}
              />
              <select className={ADMIN_TOOLBAR_SELECT_CLASS} value={csvMode} onChange={e => setCsvMode(e.target.value as 'upsert' | 'create_only')} aria-label={__("Import mode")}>
                <option value="upsert">{__("Upsert existing & create new")}</option>
                <option value="create_only">{__("Create new only")}</option>
              </select>
            </div>
            <textarea
              rows={8}
              className="w-full rounded-md border border-zinc-300 bg-white p-2.5 font-mono text-xs text-zinc-900 focus:border-od-accent focus:outline-none"
              value={csvText}
              onChange={e => setCsvText(e.target.value)}
              placeholder={__("Paste UTF-8 CSV content here (25 standard columns)…")}
              aria-label={__("CSV content")}
            />
            {csvReport && (
              <AdminAlert tone={csvReport.ok ? 'success' : 'error'}>
                {csvReport.ok
                  ? __("Result: created {{c}}, updated {{u}}, variants {{v}}.", { c: csvReport.created_products, u: csvReport.updated_products, v: csvReport.upserted_variants })
                  : __("CSV validation errors: {{count}}.", { count: csvReport.errors.length })}
              </AdminAlert>
            )}
            <div className="flex justify-end gap-2">
              <AdminButton variant="secondary" onClick={() => setCsvOpen(false)}>{__("Close")}</AdminButton>
              <AdminButton variant="secondary" loading={busy} disabled={!csrfToken || !csvText.trim()} onClick={() => void runCsvImport(true)}>{__("Dry Run")}</AdminButton>
              <AdminButton variant="primary" loading={busy} disabled={!csrfToken || !csvText.trim()} onClick={() => void runCsvImport(false)}>{__("Run Import")}</AdminButton>
            </div>
          </div>
        </ModalDialog>
      )}
    </div>
  );
};
