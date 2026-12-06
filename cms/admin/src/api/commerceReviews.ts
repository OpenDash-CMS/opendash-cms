import { __ } from '../i18n/index.tsx';
import { requestJson } from './client.ts';

export type ReviewStatus = 'pending' | 'approved' | 'rejected';

export interface AdminProductReviewDto {
  id: number;
  entry_id: number;
  product_title: string;
  product_slug: string;
  customer_id: number | null;
  order_id: number | null;
  rating: number;
  author_name: string;
  author_email: string | null;
  title: string;
  body: string;
  verified_purchase: boolean;
  status: ReviewStatus;
  admin_reply: string | null;
  admin_replied_at: string | null;
  version: number;
  created_at: string;
  updated_at: string;
}

export interface AdminReviewsListResponse {
  items: AdminProductReviewDto[];
  total: number;
  page: number;
  limit: number;
}

export interface ModerateReviewInput {
  status?: ReviewStatus;
  admin_reply?: string;
}

export const listAdminCommerceReviews = (q: {
  status?: string;
  entry_id?: number;
  q?: string;
  page?: number;
  limit?: number;
}) => {
  const qs = new URLSearchParams();
  if (q.status) qs.set('status', q.status);
  if (q.entry_id) qs.set('entry_id', String(q.entry_id));
  if (q.q) qs.set('q', q.q);
  if (q.page) qs.set('page', String(q.page));
  if (q.limit) qs.set('limit', String(q.limit));
  return requestJson<AdminReviewsListResponse>(`/api/admin/commerce/reviews?${qs.toString()}`, {
    defaultErrorMessage: __("Could not load product reviews."),
  });
};

export const moderateCommerceReview = (
  id: number,
  version: number,
  input: ModerateReviewInput,
  csrfToken: string,
) =>
  requestJson<AdminProductReviewDto>(`/api/admin/commerce/reviews/${id}`, {
    method: 'PATCH',
    csrfToken,
    ifMatchVersion: version,
    contentType: 'application/json',
    body: JSON.stringify({ ...input, expected_version: version }),
    defaultErrorMessage: __("Could not update product review."),
  });

export const deleteCommerceReview = (id: number, version: number, csrfToken: string) =>
  requestJson<void>(`/api/admin/commerce/reviews/${id}`, {
    method: 'DELETE',
    csrfToken,
    ifMatchVersion: version,
    defaultErrorMessage: __("Could not delete product review."),
  });

export const reviewStatusLabel = (status: ReviewStatus): string => {
  if (status === 'approved') return __("Approved");
  if (status === 'rejected') return __("Rejected");
  return __("Pending");
};

export const reviewStatusTone = (status: ReviewStatus): 'success' | 'warning' | 'danger' => {
  if (status === 'approved') return 'success';
  if (status === 'rejected') return 'danger';
  return 'warning';
};
