import { __, _x } from '../../i18n/index.tsx';
import type { AdminBadgeTone } from '../../components/AdminPrimitives.tsx';
import type { FulfillmentStatus, PaymentStatus } from '../../api/commerce.ts';

export function paymentStatusTone(status: string): AdminBadgeTone {
  switch (status) {
    case 'paid':
      return 'success';
    case 'partially_refunded':
      return 'warning';
    case 'failed':
      return 'danger';
    case 'unpaid':
    case 'pending':
      return 'warning';
    default:
      return 'neutral';
  }
}

export function paymentStatusLabel(status: PaymentStatus | string): string {
  switch (status) {
    case 'unpaid':
      return __("Unpaid");
    case 'pending':
      return __("Pending");
    case 'paid':
      return __("Paid");
    case 'partially_refunded':
      return __("Partially refunded");
    case 'refunded':
      return __("Refunded");
    case 'failed':
      return __("Failed");
    default:
      return status;
  }
}

export function paymentStatusInline(status: PaymentStatus | string): string {
  switch (status) {
    case 'unpaid':
      return _x("unpaid", "commerce_status");
    case 'pending':
      return _x("pending", "commerce_status");
    case 'paid':
      return _x("paid", "commerce_status");
    case 'partially_refunded':
      return _x("partially_refunded", "commerce_status");
    case 'refunded':
      return _x("refunded", "commerce_status");
    case 'failed':
      return _x("failed", "commerce_status");
    default:
      return status;
  }
}

export function fulfillmentStatusTone(status: string): AdminBadgeTone {
  switch (status) {
    case 'delivered':
      return 'success';
    case 'shipped':
      return 'warning';
    case 'cancelled':
    case 'returned':
      return 'danger';
    default:
      return 'neutral';
  }
}

export function fulfillmentStatusLabel(status: FulfillmentStatus | string): string {
  switch (status) {
    case 'unfulfilled':
      return __("Unfulfilled");
    case 'processing':
      return __("Processing");
    case 'shipped':
      return __("Shipped");
    case 'delivered':
      return __("Delivered");
    case 'cancelled':
      return __("Cancelled");
    case 'returned':
      return __("Returned");
    default:
      return status;
  }
}

export function fulfillmentStatusInline(status: FulfillmentStatus | string): string {
  switch (status) {
    case 'unfulfilled':
      return _x("unfulfilled", "commerce_status");
    case 'processing':
      return _x("processing", "commerce_status");
    case 'shipped':
      return _x("shipped", "commerce_status");
    case 'delivered':
      return _x("delivered", "commerce_status");
    case 'cancelled':
      return _x("cancelled", "commerce_status");
    case 'returned':
      return _x("returned", "commerce_status");
    default:
      return status;
  }
}

export function discountKindLabel(kind: string): string {
  switch (kind) {
    case 'percentage':
      return __("Percentage");
    case 'fixed_amount':
      return __("Fixed amount");
    case 'free_shipping':
      return __("Free shipping");
    default:
      return kind;
  }
}

export function ledgerReasonLabel(reason: string): string {
  switch (reason) {
    case 'checkout':
      return __("Checkout confirm");
    case 'checkout_reserve':
      return __("Checkout reserve");
    case 'checkout_confirm':
      return __("Checkout confirm");
    case 'reservation_release':
      return __("Reservation release");
    case 'cancel_restock':
      return __("Cancel restock");
    case 'return_restock':
    case 'refund_restock':
      return __("Return restock");
    case 'admin_adjustment':
      return __("Admin adjustment");
    default:
      return reason;
  }
}

export function formatAdminDateTime(iso: string): string {
  if (!iso) return '';
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso.slice(0, 16).replace('T', ' ');
  const p = (n: number) => String(n).padStart(2, '0');
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())} ${p(d.getHours())}:${p(d.getMinutes())}`;
}

export function allowedNextFulfillmentStatuses(status: FulfillmentStatus): FulfillmentStatus[] {
  switch (status) {
    case 'unfulfilled':
      return ['processing', 'shipped', 'cancelled'];
    case 'processing':
      return ['shipped', 'cancelled'];
    case 'shipped':
      return ['delivered', 'returned'];
    case 'delivered':
      return ['returned'];
    case 'cancelled':
    case 'returned':
    default:
      return [];
  }
}

export function minorToMajorStr(minor: number, decimals = 0): string {
  const d = Math.max(0, Math.min(4, decimals));
  if (d === 0) return String(Math.trunc(minor));
  return (minor / Math.pow(10, d)).toFixed(d);
}

export function majorStrToMinor(raw: string, decimals = 0): number {
  const num = Number(raw);
  if (!Number.isFinite(num) || num < 0) return 0;
  const d = Math.max(0, Math.min(4, decimals));
  return Math.round(num * Math.pow(10, d));
}

export const SAMPLE_PRODUCTS_CSV = [
  'slug,title,status,product_kind,taxable,requires_shipping,weight_grams,categories,tags,short_description,gallery_urls,option1_name,option2_name,option3_name,variant_sku,variant_title,option1_value,option2_value,option3_value,price_minor,compare_at_minor,cost_minor,track_inventory,stock_qty,is_default',
  'ao-thun-sample,Sample Cotton Tee,draft,variable,true,true,220,apparel,summer,Soft 100% combed cotton tee,,Size,,,,S,S,,,199000,249000,110000,true,20,true',
  'ao-thun-sample,Sample Cotton Tee,draft,variable,true,true,220,apparel,summer,Soft 100% combed cotton tee,,Size,,,,M,M,,,199000,249000,110000,true,15,false',
  'ebook-guide-sample,Sample Digital Ebook,draft,simple,false,false,0,ebooks,,Instant PDF guide,,EBOOK-01,Default,,,,99000,,0,false,0,true',
].join('\n');
