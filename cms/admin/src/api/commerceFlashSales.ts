import { __ } from '../i18n/index.tsx';
import { requestJson, requestText } from './client.ts';

export type FlashSaleStatus = 'draft' | 'active' | 'ended';

export interface FlashSaleSummaryDto {
  id: number;
  name: string;
  slug: string;
  starts_at: string;
  ends_at: string;
  status: FlashSaleStatus;
  priority: number;
  version: number;
  item_count: number;
  total_quota: number;
  total_sold: number;
  created_at: string;
  updated_at: string;
}

export interface FlashSaleItemDto {
  id: number;
  flash_sale_id: number;
  entry_id: number;
  variant_id: number;
  product_title: string;
  variant_title: string;
  sku: string | null;
  regular_price_minor: number;
  regular_price_formatted: string;
  sale_price_minor: number;
  sale_price_formatted: string;
  quota_total: number;
  quota_sold: number;
  quota_remaining: number;
  per_customer_limit: number | null;
  position: number;
}

export interface FlashSaleDetailDto {
  id: number;
  name: string;
  slug: string;
  starts_at: string;
  ends_at: string;
  status: FlashSaleStatus;
  priority: number;
  version: number;
  created_at: string;
  updated_at: string;
  has_allocations: boolean;
  items: FlashSaleItemDto[];
}

export interface FlashSaleItemInput {
  variant_id: number;
  sale_price_minor: number;
  quota_total: number;
  per_customer_limit?: number | null;
  position?: number | null;
}

export interface FlashSaleInput {
  name: string;
  slug: string;
  starts_at: string;
  ends_at: string;
  status: FlashSaleStatus;
  priority: number;
  expected_version?: number | null;
  items: FlashSaleItemInput[];
}

export const listFlashSales = () =>
  requestJson<{ items: FlashSaleSummaryDto[] }>('/api/admin/commerce/flash-sales', {
    defaultErrorMessage: __("Could not load flash sale campaigns."),
  });

export const getFlashSale = (id: number) =>
  requestJson<FlashSaleDetailDto>(`/api/admin/commerce/flash-sales/${id}`, {
    defaultErrorMessage: __("Could not load flash sale campaign."),
  });

export const createFlashSale = (input: FlashSaleInput, csrfToken: string) =>
  requestJson<FlashSaleDetailDto>('/api/admin/commerce/flash-sales', {
    method: 'POST',
    csrfToken,
    contentType: 'application/json',
    body: JSON.stringify(input),
    defaultErrorMessage: __("Could not create flash sale campaign."),
  });

export const updateFlashSale = (
  id: number,
  input: FlashSaleInput,
  version: number,
  csrfToken: string,
) =>
  requestJson<FlashSaleDetailDto>(`/api/admin/commerce/flash-sales/${id}`, {
    method: 'PUT',
    csrfToken,
    ifMatchVersion: version,
    contentType: 'application/json',
    body: JSON.stringify({ ...input, expected_version: version }),
    defaultErrorMessage: __("Could not update flash sale campaign."),
  });

export const deleteFlashSale = async (id: number, csrfToken: string): Promise<void> => {
  await requestText(`/api/admin/commerce/flash-sales/${id}`, {
    method: 'DELETE',
    csrfToken,
    defaultErrorMessage: __("Could not delete flash sale campaign."),
  });
};
