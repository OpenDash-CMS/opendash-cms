import type { ProductAssignments } from './commerceAttributes.ts';
import { __ } from '../i18n/index.tsx';
import { requestJson } from './client.ts';

export type TaxMode = 'none' | 'exclusive' | 'inclusive';
export type SymbolPosition = 'before' | 'after';
export type ProductKind = 'simple' | 'variable';
export type DiscountKind = 'percentage' | 'fixed_amount' | 'free_shipping';
export type ShippingRateKind = 'flat' | 'free_over_subtotal' | 'local_pickup' | 'weight_tier';
export type PaymentStatus =
  | 'unpaid'
  | 'pending'
  | 'paid'
  | 'partially_refunded'
  | 'refunded'
  | 'failed';
export type FulfillmentStatus =
  | 'unfulfilled'
  | 'processing'
  | 'shipped'
  | 'delivered'
  | 'cancelled'
  | 'returned';
export type PaymentAction = 'mark_paid' | 'mark_failed' | 'mark_refunded';

export interface CurrencyConfig {
  code: string;
  symbol: string;
  symbol_position: SymbolPosition;
  decimal_digits: number;
  thousand_sep: string;
  decimal_sep: string;
}

export interface TaxConfig {
  mode: TaxMode;
  default_rate_bps: number;
  label: string;
}

export interface CheckoutSettings {
  require_email: boolean;
  require_phone: boolean;
  allow_guest_checkout: boolean;
  order_prefix: string;
  reservation_ttl_secs: number;
}

export interface PaymentSettings {
  cod_enabled: boolean;
  cod_label: string;
  bank_transfer_enabled: boolean;
  bank_transfer_label: string;
  bank_bin: string;
  bank_name: string;
  account_number: string;
  account_name: string;
  qr_note_prefix: string;
}

export interface ReviewsSettings {
  enabled: boolean;
  require_verified_purchase: boolean;
  auto_approve_verified: boolean;
}

export interface CommerceSettingsV1 {
  currency: CurrencyConfig;
  tax: TaxConfig;
  checkout: CheckoutSettings;
  payments: PaymentSettings;
  reviews?: ReviewsSettings;
}

export interface CommerceSettingsSnapshot {
  enabled: boolean;
  settings: CommerceSettingsV1;
  version: number;
}

export interface CommerceToggleResponse {
  enabled: boolean;
  active_product_count: number;
}

export interface ProductOptionInput {
  name: string;
  values: string[];
}

export interface VariantInput {
  id?: number | null;
  sku?: string | null;
  title?: string | null;
  option1?: string | null;
  option2?: string | null;
  option3?: string | null;
  price_minor: number;
  compare_at_minor?: number | null;
  cost_minor?: number | null;
  track_inventory: boolean;
  stock_qty: number;
  weight_grams: number;
  image_media_id?: string | null;
  is_default: boolean;
}

export interface ProductCommerceInput extends ProductAssignments {
  expected_commerce_version?: number | null;
  product_kind: ProductKind;
  gallery_media_ids: string[];
  taxable: boolean;
  requires_shipping: boolean;
  weight_grams: number;
  options: ProductOptionInput[];
  variants: VariantInput[];
}

export interface ProductCommerceMetaDto {
  entry_id: number;
  product_kind: ProductKind;
  price_min_minor: number;
  price_max_minor: number;
  compare_at_min_minor: number | null;
  in_stock: boolean;
  total_stock: number;
  sales_count: number;
  gallery_media_ids: string[];
  taxable: boolean;
  requires_shipping: boolean;
  weight_grams: number;
  version: number;
}

export interface ProductOptionDto {
  id: number;
  name: string;
  position: number;
  values: string[];
}

export interface ProductVariantDto {
  id: number;
  sku: string | null;
  title: string;
  option1: string | null;
  option2: string | null;
  option3: string | null;
  price_minor: number;
  compare_at_minor: number | null;
  cost_minor: number | null;
  track_inventory: boolean;
  stock_qty: number;
  weight_grams: number;
  image_media_id: string | null;
  is_default: boolean;
  position: number;
  version: number;
}

export interface ProductCommerceDetail {
  assignments?: ProductAssignments;
  meta: ProductCommerceMetaDto;
  options: ProductOptionDto[];
  variants: ProductVariantDto[];
}

export interface CommerceProductSummaryRow {
  entry_id: number;
  locale: string;
  title: string;
  slug: string;
  publication_status: 'draft' | 'published';
  product_kind: ProductKind;
  price_min_minor: number;
  price_max_minor: number;
  compare_at_min_minor: number | null;
  in_stock: boolean;
  total_stock: number;
  sales_count: number;
  variant_count: number;
  default_variant_id?: number | null;
  default_sku?: string | null;
  default_variant_version?: number | null;
  requires_shipping?: boolean;
  digital_file_count?: number;
  thumbnail_media_id: string | null;
  updated_at: string;
}

export interface AdminCommerceProductList {
  items: CommerceProductSummaryRow[];
  total: number;
  page: number;
  limit: number;
}

export interface DiscountDto {
  id: number;
  code: string;
  kind: DiscountKind;
  value_minor: number;
  min_subtotal_minor: number;
  max_uses: number | null;
  used_count: number;
  starts_at: string | null;
  ends_at: string | null;
  active: boolean;
}

export interface DiscountInput {
  code: string;
  kind: DiscountKind;
  value_minor: number;
  min_subtotal_minor: number;
  max_uses?: number | null;
  starts_at?: string | null;
  ends_at?: string | null;
  active: boolean;
}

export interface ShippingRateDto {
  id: number;
  zone_id: number;
  label: string;
  kind: ShippingRateKind;
  amount_minor: number;
  min_subtotal_minor: number;
  min_weight_grams: number;
  max_weight_grams: number | null;
  position: number;
  active: boolean;
}

export interface ShippingZoneDto {
  id: number;
  name: string;
  countries: string[];
  position: number;
  active: boolean;
  rates: ShippingRateDto[];
}

export interface ShippingRateInput {
  id?: number | null;
  label: string;
  kind: ShippingRateKind;
  amount_minor: number;
  min_subtotal_minor: number;
  min_weight_grams: number;
  max_weight_grams?: number | null;
  active: boolean;
}

export interface ShippingZoneInput {
  id?: number | null;
  name: string;
  countries: string[];
  rates: ShippingRateInput[];
  active: boolean;
}

export interface OrderDto {
  id: number;
  order_number: string;
  locale: string;
  customer_id: number | null;
  customer_email: string | null;
  customer_phone: string;
  customer_name: string;
  shipping_address: Record<string, unknown>;
  billing_address: Record<string, unknown> | null;
  currency_code: string;
  subtotal_minor: number;
  discount_minor: number;
  shipping_minor: number;
  tax_minor: number;
  total_minor: number;
  coupon_code: string | null;
  shipping_method_label: string;
  payment_method: string;
  payment_status: PaymentStatus;
  fulfillment_status: FulfillmentStatus;
  tracking_number: string | null;
  tracking_url: string | null;
  customer_note: string | null;
  internal_note: string | null;
  version: number;
  created_at: string;
  updated_at: string;
}

export interface OrderItemDto {
  id: number;
  entry_id: number | null;
  variant_id: number | null;
  product_title_snapshot: string;
  variant_title_snapshot: string | null;
  sku_snapshot: string | null;
  image_media_id_snapshot: string | null;
  image_url: string | null;
  qty: number;
  unit_price_minor: number;
  line_discount_minor: number;
  line_tax_minor: number;
  line_total_minor: number;
  requires_shipping_snapshot?: boolean;
  restocked_qty?: number;
}

export interface OrderEventDto {
  id: number;
  actor_kind: string;
  actor_label: string;
  event_type: string;
  message: string;
  meta_json: unknown;
  created_at: string;
}

export interface OrderPaymentDto {
  id: number;
  gateway_id: string;
  external_tx_id: string | null;
  amount_minor: number;
  status: string;
  raw_meta_json: unknown;
  created_at: string;
}

export interface BankTransferInfo {
  bank_bin: string;
  bank_name: string;
  account_number: string;
  account_name: string;
  transfer_note: string;
}

export interface DownloadGrantDto {
  id: number;
  order_id: number;
  order_item_id: number;
  digital_file_id: number | null;
  title_snapshot: string;
  filename_snapshot: string;
  max_downloads: number | null;
  download_count: number;
  expires_at: number | null;
  revoked: boolean;
  last_downloaded_at: string | null;
  created_at: string;
}

export interface OrderDetail {
  order: OrderDto;
  items: OrderItemDto[];
  events: OrderEventDto[];
  payments: OrderPaymentDto[];
  refunded_minor?: number;
  digital_grants?: DownloadGrantDto[];
  currency: CurrencyConfig;
  tax_label?: string;
  vietqr_svg: string | null;
  bank_transfer: BankTransferInfo | null;
}

export interface AdminOrderList {
  items: OrderDto[];
  total: number;
  page: number;
  limit: number;
}

export function formatCommerceMoney(minor: number, currency?: CurrencyConfig): string {
  const c: CurrencyConfig = currency ?? {
    code: 'VND',
    symbol: '₫',
    symbol_position: 'after',
    decimal_digits: 0,
    thousand_sep: '.',
    decimal_sep: ',',
  };
  const d = Math.max(0, Math.min(4, c.decimal_digits));
  const scale = Math.pow(10, d);
  const neg = minor < 0;
  const abs = Math.abs(Math.trunc(minor || 0));
  const whole = Math.floor(abs / scale);
  const frac = abs % scale;
  const wStr = String(whole).replace(/\B(?=(\d{3})+(?!\d))/g, c.thousand_sep || '.');
  const num = d > 0 ? `${wStr}${c.decimal_sep || ','}${String(frac).padStart(d, '0')}` : wStr;
  return `${neg ? '-' : ''}${c.symbol_position === 'before' ? `${c.symbol}${num}` : `${num} ${c.symbol}`}`;
}

export const getCommerceSettings = (signal?: AbortSignal) =>
  requestJson<CommerceSettingsSnapshot>('/api/admin/commerce/settings', {
    signal,
    defaultErrorMessage: __("Could not load commerce settings."),
  });

export const putCommerceSettings = (input: CommerceSettingsV1, version: number, csrfToken: string) =>
  requestJson<{ settings: CommerceSettingsV1; version: number }>('/api/admin/commerce/settings', {
    method: 'PUT',
    csrfToken,
    ifMatchVersion: version,
    contentType: 'application/json',
    body: JSON.stringify(input),
    defaultErrorMessage: __("Could not save commerce settings."),
  });

export const toggleCommerce = (enabled: boolean, csrfToken: string) =>
  requestJson<CommerceToggleResponse>('/api/admin/commerce/toggle', {
    method: 'POST',
    csrfToken,
    contentType: 'application/json',
    body: JSON.stringify({ enabled }),
    defaultErrorMessage: __("Could not change commerce status."),
  });

export const purgeCommerceData = (confirm: string, csrfToken: string) =>
  requestJson<{ purged: boolean }>('/api/admin/commerce/purge', {
    method: 'POST',
    csrfToken,
    contentType: 'application/json',
    body: JSON.stringify({ confirm }),
    defaultErrorMessage: __("Could not purge commerce data."),
  });

export function listAdminCommerceProducts(query: {
  q?: string;
  status?: string;
  stock?: string;
  category?: string;
  kind?: string;
  sort?: string;
  page?: number;
  limit?: number;
}) {
  const params = new URLSearchParams();
  if (query.q) params.set('q', query.q);
  if (query.status) params.set('status', query.status);
  if (query.stock) params.set('stock', query.stock);
  if (query.category) params.set('category', query.category);
  if (query.kind) params.set('kind', query.kind);
  if (query.sort) params.set('sort', query.sort);
  if (query.page) params.set('page', String(query.page));
  if (query.limit) params.set('limit', String(query.limit));
  return requestJson<AdminCommerceProductList>(`/api/admin/commerce/products?${params}`, {
    defaultErrorMessage: __("Could not load products."),
  });
}

export const getAdminProductCommerce = (entryId: number) =>
  requestJson<ProductCommerceDetail>(`/api/admin/commerce/products/${entryId}`, {
    defaultErrorMessage: __("Could not load product commerce details."),
  });

export const putAdminProductCommerce = (
  entryId: number,
  input: ProductCommerceInput,
  version: number | undefined,
  csrfToken: string,
) =>
  requestJson<ProductCommerceDetail>(`/api/admin/commerce/products/${entryId}`, {
    method: 'PUT',
    csrfToken,
    ifMatchVersion: version,
    contentType: 'application/json',
    body: JSON.stringify(input),
    defaultErrorMessage: __("Could not save product commerce details."),
  });

export const listCommerceDiscounts = () =>
  requestJson<{ items: DiscountDto[] }>('/api/admin/commerce/discounts', {
    defaultErrorMessage: __("Could not load discount codes."),
  });

export const createCommerceDiscount = (input: DiscountInput, csrfToken: string) =>
  requestJson<DiscountDto>('/api/admin/commerce/discounts', {
    method: 'POST',
    csrfToken,
    contentType: 'application/json',
    body: JSON.stringify(input),
    defaultErrorMessage: __("Could not create discount code."),
  });

export const updateCommerceDiscount = (id: number, input: DiscountInput, csrfToken: string) =>
  requestJson<DiscountDto>(`/api/admin/commerce/discounts/${id}`, {
    method: 'PUT',
    csrfToken,
    contentType: 'application/json',
    body: JSON.stringify(input),
    defaultErrorMessage: __("Could not update discount code."),
  });

export const deleteCommerceDiscount = (id: number, csrfToken: string) =>
  requestJson<null>(`/api/admin/commerce/discounts/${id}`, {
    method: 'DELETE',
    csrfToken,
    defaultErrorMessage: __("Could not delete discount code."),
  });

export const listCommerceShippingZones = () =>
  requestJson<{ zones: ShippingZoneDto[] }>('/api/admin/commerce/shipping-zones', {
    defaultErrorMessage: __("Could not load shipping zones."),
  });

export const putCommerceShippingZones = (zones: ShippingZoneInput[], csrfToken: string) =>
  requestJson<{ zones: ShippingZoneDto[] }>('/api/admin/commerce/shipping-zones', {
    method: 'PUT',
    csrfToken,
    contentType: 'application/json',
    body: JSON.stringify({ zones }),
    defaultErrorMessage: __("Could not save shipping zones."),
  });

export function listCommerceOrders(query: {
  q?: string;
  payment_status?: string;
  fulfillment_status?: string;
  page?: number;
  limit?: number;
}) {
  const params = new URLSearchParams();
  if (query.q) params.set('q', query.q);
  if (query.payment_status) params.set('payment_status', query.payment_status);
  if (query.fulfillment_status) params.set('fulfillment_status', query.fulfillment_status);
  if (query.page) params.set('page', String(query.page));
  if (query.limit) params.set('limit', String(query.limit));
  return requestJson<AdminOrderList>(`/api/admin/commerce/orders?${params}`, {
    defaultErrorMessage: __("Could not load orders."),
  });
}

export const getCommerceOrder = (id: number) =>
  requestJson<OrderDetail>(`/api/admin/commerce/orders/${id}`, {
    defaultErrorMessage: __("Could not load order details."),
  });

export const updateCommerceOrderFulfillment = (
  id: number,
  input: {
    status: FulfillmentStatus;
    tracking_number?: string | null;
    tracking_url?: string | null;
    restock?: boolean;
  },
  version: number,
  csrfToken: string,
) =>
  requestJson<OrderDetail>(`/api/admin/commerce/orders/${id}/fulfillment`, {
    method: 'POST',
    csrfToken,
    ifMatchVersion: version,
    contentType: 'application/json',
    body: JSON.stringify({ ...input, expected_version: version }),
    defaultErrorMessage: __("Could not update fulfillment status."),
  });

export const updateCommerceOrderPayment = (
  id: number,
  input: {
    action: PaymentAction;
    amount_minor?: number;
    note?: string | null;
    restock_items?: Array<{ order_item_id: number; qty: number }>;
  },
  version: number,
  csrfToken: string,
) =>
  requestJson<OrderDetail>(`/api/admin/commerce/orders/${id}/payment`, {
    method: 'POST',
    csrfToken,
    ifMatchVersion: version,
    contentType: 'application/json',
    body: JSON.stringify({ ...input, expected_version: version }),
    defaultErrorMessage: __("Could not update payment status."),
  });

export const addCommerceOrderNote = (
  id: number,
  input: { internal_note?: string | null; message?: string | null },
  version: number,
  csrfToken: string,
) =>
  requestJson<OrderDetail>(`/api/admin/commerce/orders/${id}/note`, {
    method: 'POST',
    csrfToken,
    ifMatchVersion: version,
    contentType: 'application/json',
    body: JSON.stringify({ ...input, expected_version: version }),
    defaultErrorMessage: __("Could not save order note."),
  });
