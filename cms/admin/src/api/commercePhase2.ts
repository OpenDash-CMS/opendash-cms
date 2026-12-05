import { __ } from '../i18n/index.tsx';
import { requestJson } from './client.ts';
import type { CurrencyConfig, FulfillmentStatus, OrderDetail, PaymentStatus } from './commerce.ts';

export type OverviewRange = '7d' | '30d' | '90d' | 'all';

export interface CommerceOverviewSeriesPoint {
  date: string;
  revenue_minor: number;
  orders_count: number;
}

export interface CommerceOverviewTopProduct {
  entry_id: number | null;
  title: string;
  qty_sold: number;
  revenue_minor: number;
}

export interface CommerceOverviewLowStock {
  variant_id: number;
  entry_id: number;
  product_title: string;
  variant_title: string;
  sku: string | null;
  stock_qty: number;
  version: number;
}

export interface CommerceOverviewRecentOrder {
  id: number;
  order_number: string;
  customer_name: string;
  total_minor: number;
  refunded_minor: number;
  payment_status: PaymentStatus;
  fulfillment_status: FulfillmentStatus;
  created_at: string;
}

export interface CommerceOverviewDto {
  range: OverviewRange;
  currency: CurrencyConfig;
  net_revenue_minor: number;
  orders_count: number;
  paid_orders_count: number;
  pending_payment_count: number;
  awaiting_fulfillment_count: number;
  low_stock_variants_count: number;
  out_of_stock_products_count: number;
  series: CommerceOverviewSeriesPoint[];
  top_products: CommerceOverviewTopProduct[];
  low_stock_variants: CommerceOverviewLowStock[];
  recent_orders: CommerceOverviewRecentOrder[];
}

export interface AdminCommerceCustomerRow {
  id: number;
  email: string;
  display_name: string;
  status: 'active' | 'disabled' | string;
  email_verified: boolean;
  created_at: string;
  updated_at: string;
  orders_count: number;
  paid_orders_count: number;
  total_spent_minor: number;
  last_order_at: string | null;
  saved_addresses_count: number;
}

export interface AdminCommerceCustomerList {
  items: AdminCommerceCustomerRow[];
  currency: CurrencyConfig;
  total: number;
  page: number;
  limit: number;
}

export interface SavedCustomerAddressDto {
  id: string;
  label: string;
  is_default: boolean;
  address: {
    recipient_name: string;
    phone: string;
    address_line1: string;
    address_line2?: string | null;
    ward_or_district?: string | null;
    city_or_province: string;
    postal_code?: string | null;
    country_code: string;
  };
}

export interface CustomerOrderSummaryDto {
  id: number;
  order_number: string;
  locale: string;
  total_minor: number;
  refunded_minor: number;
  currency_code: string;
  currency: CurrencyConfig;
  payment_method: string;
  payment_status: PaymentStatus;
  fulfillment_status: FulfillmentStatus;
  item_count: number;
  created_at: string;
  updated_at: string;
}

export interface AdminCommerceCustomerDetail {
  customer: AdminCommerceCustomerRow;
  currency: CurrencyConfig;
  saved_addresses: SavedCustomerAddressDto[];
  orders: CustomerOrderSummaryDto[];
}

export interface InventoryVariantStockDto {
  variant_id: number;
  entry_id: number;
  product_title: string;
  product_slug: string;
  variant_title: string;
  sku: string | null;
  track_inventory: boolean;
  stock_qty: number;
  reserved_qty: number;
  available_qty: number;
  price_minor: number;
  version: number;
}

export interface InventoryLedgerEntryDto {
  id: number;
  variant_id: number;
  order_id: number | null;
  delta_qty: number;
  reason: string;
  actor_label: string;
  created_at: string;
  sku: string | null;
  variant_title: string;
  product_title: string;
}

export interface InventoryLedgerResponse {
  variants: InventoryVariantStockDto[];
  ledger: InventoryLedgerEntryDto[];
}

export interface DigitalFileDto {
  id: number;
  entry_id: number;
  variant_id: number | null;
  title: string;
  delivery_kind: 'inline_blob' | 'external_url' | string;
  filename: string;
  mime_type: string;
  byte_size: number;
  sha256_hex: string | null;
  external_url: string | null;
  max_downloads: number | null;
  expires_days: number | null;
  position: number;
  created_at: string;
}

export interface DigitalFilesListResponse {
  items: DigitalFileDto[];
  total_blob_bytes: number;
  max_site_blob_bytes: number;
}

export interface VariantQuickUpdateDto {
  variant_id: number;
  entry_id: number;
  sku: string | null;
  price_minor: number;
  compare_at_minor: number | null;
  track_inventory: boolean;
  stock_qty: number;
  version: number;
}

export interface CommerceCsvImportReport {
  ok: boolean;
  dry_run: boolean;
  created_products: number;
  updated_products: number;
  upserted_variants: number;
  errors: Array<{ row: number; field: string; message: string }>;
}

export const getCommerceOverview = (range: OverviewRange) =>
  requestJson<CommerceOverviewDto>(`/api/admin/commerce/overview?range=${encodeURIComponent(range)}`, {
    defaultErrorMessage: __("Could not load commerce overview."),
  });

export const listAdminCommerceCustomers = (q: { q?: string; status?: string; page?: number; limit?: number }) => {
  const params = new URLSearchParams();
  if (q.q) params.set('q', q.q);
  if (q.status) params.set('status', q.status);
  if (q.page) params.set('page', String(q.page));
  if (q.limit) params.set('limit', String(q.limit));
  return requestJson<AdminCommerceCustomerList>(`/api/admin/commerce/customers?${params}`, {
    defaultErrorMessage: __("Could not load customers."),
  });
};

export const getAdminCommerceCustomerDetail = (id: number) =>
  requestJson<AdminCommerceCustomerDetail>(`/api/admin/commerce/customers/${id}`, {
    defaultErrorMessage: __("Could not load customer details."),
  });

export const patchAdminCustomerStatus = (id: number, status: 'active' | 'disabled', csrfToken: string) =>
  requestJson<{ customer: { id: number; status: string } }>(`/api/admin/customers/${id}`, {
    method: 'PATCH',
    csrfToken,
    contentType: 'application/json',
    body: JSON.stringify({ status }),
    defaultErrorMessage: __("Could not update customer status."),
  });

export const listInventoryLedger = (q: { q?: string; reason?: string; limit?: number }) => {
  const params = new URLSearchParams();
  if (q.q) params.set('q', q.q);
  if (q.reason) params.set('reason', q.reason);
  if (q.limit) params.set('limit', String(q.limit));
  return requestJson<InventoryLedgerResponse>(`/api/admin/commerce/inventory/ledger?${params}`, {
    defaultErrorMessage: __("Could not load inventory ledger."),
  });
};

export const adjustInventoryStock = (
  input: { variant_id: number; delta_qty?: number; set_stock_qty?: number; note?: string },
  version: number,
  csrfToken: string,
) =>
  requestJson<InventoryVariantStockDto>('/api/admin/commerce/inventory/adjust', {
    method: 'POST',
    csrfToken,
    ifMatchVersion: version,
    contentType: 'application/json',
    body: JSON.stringify({ ...input, expected_version: version }),
    defaultErrorMessage: __("Could not adjust stock quantity."),
  });

export const listProductDigitalFiles = (entryId: number) =>
  requestJson<DigitalFilesListResponse>(`/api/admin/commerce/products/${entryId}/digital-files`, {
    defaultErrorMessage: __("Could not load digital files."),
  });

export const uploadProductDigitalFile = (
  entryId: number,
  file: File,
  opts: { title?: string; variant_id?: number; max_downloads?: number | null; expires_days?: number | null },
  csrfToken: string,
) => {
  const params = new URLSearchParams();
  if (opts.title) params.set('title', opts.title);
  if (opts.variant_id) params.set('variant_id', String(opts.variant_id));
  if (opts.max_downloads) params.set('max_downloads', String(opts.max_downloads));
  if (opts.expires_days) params.set('expires_days', String(opts.expires_days));
  return requestJson<DigitalFileDto>(`/api/admin/commerce/products/${entryId}/digital-files/upload?${params}`, {
    method: 'POST',
    csrfToken,
    contentType: file.type || 'application/octet-stream',
    uploadFilename: file.name,
    body: file,
    defaultErrorMessage: __("Could not upload digital file."),
  });
};

export const createExternalDigitalFile = (
  entryId: number,
  input: { title: string; external_url: string; filename?: string; max_downloads?: number | null; expires_days?: number | null },
  csrfToken: string,
) =>
  requestJson<DigitalFileDto>(`/api/admin/commerce/products/${entryId}/digital-files/external`, {
    method: 'POST',
    csrfToken,
    contentType: 'application/json',
    body: JSON.stringify(input),
    defaultErrorMessage: __("Could not save external digital file link."),
  });

export const deleteDigitalFile = (fileId: number, csrfToken: string) =>
  requestJson<{ deleted: boolean }>(`/api/admin/commerce/digital-files/${fileId}`, {
    method: 'DELETE',
    csrfToken,
    defaultErrorMessage: __("Could not delete digital file."),
  });

export const bulkCommerceProducts = (
  action: 'publish' | 'draft' | 'trash' | 'set_taxable' | 'set_untaxable',
  entryIds: number[],
  csrfToken: string,
) =>
  requestJson<{ ok: boolean; affected_count: number }>('/api/admin/commerce/products/bulk', {
    method: 'POST',
    csrfToken,
    contentType: 'application/json',
    body: JSON.stringify({ action, entry_ids: entryIds }),
    defaultErrorMessage: __("Could not apply bulk product action."),
  });

export const quickUpdateVariant = (
  variantId: number,
  input: { price_minor?: number; stock_qty?: number; sku?: string | null },
  version: number,
  csrfToken: string,
) =>
  requestJson<VariantQuickUpdateDto>(`/api/admin/commerce/variants/${variantId}/quick`, {
    method: 'PATCH',
    csrfToken,
    ifMatchVersion: version,
    contentType: 'application/json',
    body: JSON.stringify({ ...input, expected_version: version }),
    defaultErrorMessage: __("Could not update variant."),
  });

export const updateOrderShipping = (
  orderId: number,
  input: {
    customer_name: string;
    customer_phone: string;
    customer_email?: string | null;
    shipping_address: Record<string, unknown>;
    tracking_number?: string | null;
    tracking_url?: string | null;
  },
  version: number,
  csrfToken: string,
) =>
  requestJson<OrderDetail>(`/api/admin/commerce/orders/${orderId}/shipping`, {
    method: 'PATCH',
    csrfToken,
    ifMatchVersion: version,
    contentType: 'application/json',
    body: JSON.stringify({ ...input, expected_version: version }),
    defaultErrorMessage: __("Could not update shipping details."),
  });

export const resendOrderEmail = (
  orderId: number,
  kind: 'confirmation' | 'shipped' | 'digital_delivery',
  csrfToken: string,
) =>
  requestJson<OrderDetail>(`/api/admin/commerce/orders/${orderId}/resend-email`, {
    method: 'POST',
    csrfToken,
    contentType: 'application/json',
    body: JSON.stringify({ kind }),
    defaultErrorMessage: __("Could not queue order email."),
  });

export const importProductsCsv = (
  csvText: string,
  dryRun: boolean,
  mode: 'upsert' | 'create_only',
  csrfToken: string,
) =>
  requestJson<CommerceCsvImportReport>('/api/admin/commerce/import/products.csv', {
    method: 'POST',
    csrfToken,
    contentType: 'application/json',
    body: JSON.stringify({ csv_text: csvText, dry_run: dryRun, mode }),
    defaultErrorMessage: __("Could not import products CSV."),
  });

export const exportProductsCsvUrl = '/api/admin/commerce/export/products.csv';
export const exportOrdersCsvUrl = '/api/admin/commerce/export/orders.csv';
export const orderPrintUrl = (orderId: number, kind: 'invoice' | 'packing_slip') =>
  `/api/admin/commerce/orders/${orderId}/print?kind=${kind}`;
