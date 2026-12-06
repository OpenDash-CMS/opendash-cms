import React, { useCallback, useEffect, useState } from 'react';
import { __ } from '../../i18n/index.tsx';
import {
  ADMIN_CONTROL_CLASS,
  ADMIN_TOOLBAR_INPUT_CLASS,
  AdminBadge,
  AdminButton,
  AdminEmptyState,
  AdminPageHeader,
  AdminSubPanel,
  AdminTabs,
  type AdminTabItem,
} from '../../components/AdminPrimitives.tsx';
import { ModalDialog, ModalDialogHeader } from '../../components/ModalDialog.tsx';
import { useConfirmDialog } from '../../components/useConfirmDialog.ts';
import {
  deleteCommerceReview,
  listAdminCommerceReviews,
  moderateCommerceReview,
  reviewStatusLabel,
  reviewStatusTone,
  type AdminProductReviewDto,
  type ReviewStatus,
} from '../../api/commerceReviews.ts';
import { formatAdminDateTime } from './commerceLabels.ts';

interface CommerceReviewsPageProps {
  csrfToken: string | null;
  onApiError: (error: unknown, fallback: string) => void;
}

type StatusTab = 'all' | ReviewStatus;

const PAGE_SIZE = 20;

export const CommerceReviewsPage: React.FC<CommerceReviewsPageProps> = ({
  csrfToken,
  onApiError,
}) => {
  const [statusFilter, setStatusFilter] = useState<StatusTab>('all');
  const [q, setQ] = useState('');
  const [page, setPage] = useState(1);
  const [items, setItems] = useState<AdminProductReviewDto[]>([]);
  const [total, setTotal] = useState(0);
  const [loading, setLoading] = useState(true);
  const [busyId, setBusyId] = useState<number | null>(null);
  const [replyTarget, setReplyTarget] = useState<AdminProductReviewDto | null>(null);
  const [replyText, setReplyText] = useState('');
  const { confirm, confirmDialogNode } = useConfirmDialog();

  const load = useCallback(async () => {
    setLoading(true);
    try {
      const res = await listAdminCommerceReviews({
        status: statusFilter === 'all' ? undefined : statusFilter,
        q: q.trim() || undefined,
        page,
        limit: PAGE_SIZE,
      });
      setItems(res.items);
      setTotal(res.total);
    } catch (err) {
      onApiError(err, __("Could not load product reviews."));
    } finally {
      setLoading(false);
    }
  }, [statusFilter, q, page, onApiError]);

  useEffect(() => {
    void load();
  }, [load]);

  const handleModerateStatus = async (review: AdminProductReviewDto, nextStatus: ReviewStatus) => {
    if (!csrfToken || busyId !== null) return;
    setBusyId(review.id);
    try {
      await moderateCommerceReview(review.id, review.version, { status: nextStatus }, csrfToken);
      await load();
    } catch (err) {
      onApiError(err, __("Could not update product review."));
    } finally {
      setBusyId(null);
    }
  };

  const handleSaveReply = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!csrfToken || !replyTarget || busyId !== null) return;
    setBusyId(replyTarget.id);
    try {
      await moderateCommerceReview(
        replyTarget.id,
        replyTarget.version,
        { admin_reply: replyText.trim() },
        csrfToken,
      );
      setReplyTarget(null);
      setReplyText('');
      await load();
    } catch (err) {
      onApiError(err, __("Could not save store reply."));
    } finally {
      setBusyId(null);
    }
  };

  const handleDelete = async (review: AdminProductReviewDto) => {
    if (!csrfToken || busyId !== null) return;
    const ok = await confirm({
      title: __("Delete review"),
      description: __("Permanently remove this product review from storefront ratings?"),
      confirmLabel: __("Delete"),
      tone: 'danger',
      testId: 'commerce-review-delete-dialog',
    });
    if (!ok) return;
    setBusyId(review.id);
    try {
      await deleteCommerceReview(review.id, review.version, csrfToken);
      await load();
    } catch (err) {
      onApiError(err, __("Could not delete product review."));
    } finally {
      setBusyId(null);
    }
  };

  const statusTabs: readonly AdminTabItem<StatusTab>[] = [
    { id: 'all', label: __("All") },
    { id: 'pending', label: __("Pending") },
    { id: 'approved', label: __("Approved") },
    { id: 'rejected', label: __("Rejected") },
  ];

  const totalPages = Math.max(1, Math.ceil(total / PAGE_SIZE));

  return (
    <div className="space-y-5" data-testid="commerce-reviews-page">
      <AdminPageHeader
        eyebrow={__("Commerce")}
        title={__("Reviews")}
        description={__("Moderate customer product ratings, verified purchase badges, and store replies.")}
      />

      <div className="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
        <AdminTabs
          tabs={statusTabs}
          activeId={statusFilter}
          onChange={next => {
            setStatusFilter(next);
            setPage(1);
          }}
          ariaLabel={__("Review status filter")}
          testId="commerce-reviews-tabs"
          wrap
        />
        <input
          type="search"
          value={q}
          onChange={e => {
            setQ(e.target.value);
            setPage(1);
          }}
          placeholder={__("Search reviews or products…")}
          data-testid="commerce-reviews-search"
          className={`${ADMIN_TOOLBAR_INPUT_CLASS} w-full sm:w-64`}
        />
      </div>

      {loading ? (
        <p className="text-sm text-zinc-500">{__("Loading product reviews…")}</p>
      ) : items.length === 0 ? (
        <AdminEmptyState>
          {__("No product reviews found")}
        </AdminEmptyState>
      ) : (
        <div className="space-y-3">
          {items.map(rv => {
            const stars = `${'★'.repeat(Math.max(1, Math.min(5, rv.rating)))}${'☆'.repeat(5 - Math.max(1, Math.min(5, rv.rating)))}`;
            const isBusy = busyId === rv.id;
            return (
              <AdminSubPanel key={rv.id} className="space-y-2.5" data-testid={`commerce-review-row-${rv.id}`}>
                <div className="flex flex-wrap items-start justify-between gap-3">
                  <div className="space-y-1">
                    <div className="flex flex-wrap items-center gap-2 text-xs text-zinc-600">
                      <span className="font-semibold text-amber-700">{stars}</span>
                      <span className="font-semibold text-zinc-950">{rv.author_name}</span>
                      {rv.author_email && <span className="text-zinc-500">({rv.author_email})</span>}
                      {rv.verified_purchase && (
                        <AdminBadge tone="success">{__("Verified buyer")}</AdminBadge>
                      )}
                      <AdminBadge tone={reviewStatusTone(rv.status)}>
                        {reviewStatusLabel(rv.status)}
                      </AdminBadge>
                    </div>
                    <div className="text-xs text-zinc-500">
                      {rv.product_title} · {formatAdminDateTime(rv.created_at)}
                    </div>
                  </div>
                  <div className="flex flex-wrap items-center gap-1.5">
                    {rv.status !== 'approved' && (
                      <AdminButton
                        variant="secondary"
                        size="sm"
                        disabled={!csrfToken || isBusy}
                        loading={isBusy}
                        onClick={() => void handleModerateStatus(rv, 'approved')}
                        data-testid={`review-approve-${rv.id}`}
                      >
                        {__("Approve")}
                      </AdminButton>
                    )}
                    {rv.status !== 'rejected' && (
                      <AdminButton
                        variant="secondary"
                        size="sm"
                        disabled={!csrfToken || isBusy}
                        onClick={() => void handleModerateStatus(rv, 'rejected')}
                        data-testid={`review-reject-${rv.id}`}
                      >
                        {__("Reject")}
                      </AdminButton>
                    )}
                    <AdminButton
                      variant="ghost"
                      size="sm"
                      disabled={!csrfToken || isBusy}
                      onClick={() => {
                        setReplyTarget(rv);
                        setReplyText(rv.admin_reply ?? '');
                      }}
                      data-testid={`review-reply-open-${rv.id}`}
                    >
                      {__("Reply")}
                    </AdminButton>
                    <AdminButton
                      variant="ghost"
                      size="sm"
                      disabled={!csrfToken || isBusy}
                      onClick={() => void handleDelete(rv)}
                      data-testid={`review-delete-${rv.id}`}
                      className="text-rose-700 hover:bg-rose-50"
                    >
                      {__("Delete")}
                    </AdminButton>
                  </div>
                </div>
                {rv.title && <div className="text-sm font-medium text-zinc-900">{rv.title}</div>}
                <p className="text-sm whitespace-pre-line text-zinc-700">{rv.body}</p>
                {rv.admin_reply && (
                  <div className="border-l-2 border-zinc-300 pl-3 text-xs text-zinc-700">
                    <span className="font-semibold text-zinc-900">{__("Store reply")}: </span>
                    <span className="whitespace-pre-line">{rv.admin_reply}</span>
                  </div>
                )}
              </AdminSubPanel>
            );
          })}
        </div>
      )}

      {totalPages > 1 && (
        <div className="flex items-center justify-between border-t border-zinc-200 pt-3 text-xs text-zinc-600">
          <span>
            {__("Page {{page}} of {{total}}", { page, total: totalPages })}
          </span>
          <div className="flex items-center gap-2">
            <AdminButton
              variant="secondary"
              size="sm"
              disabled={page <= 1 || loading}
              onClick={() => setPage(p => Math.max(1, p - 1))}
            >
              {__("Previous")}
            </AdminButton>
            <AdminButton
              variant="secondary"
              size="sm"
              disabled={page >= totalPages || loading}
              onClick={() => setPage(p => Math.min(totalPages, p + 1))}
            >
              {__("Next")}
            </AdminButton>
          </div>
        </div>
      )}

      {replyTarget && (
        <ModalDialog
          testId="commerce-review-reply-modal"
          title={__("Store reply")}
          onClose={() => setReplyTarget(null)}
          busy={busyId !== null}
        >
          <ModalDialogHeader
            title={__("Reply to {{author}}", { author: replyTarget.author_name })}
            onClose={() => setReplyTarget(null)}
            busy={busyId !== null}
          />
          <form onSubmit={e => void handleSaveReply(e)} className="space-y-4">
            <p className="rounded-md bg-zinc-50 px-3 py-2 text-xs text-zinc-600">{replyTarget.body}</p>
            <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
              <span>{__("Public store reply (leave empty to clear)")}</span>
              <textarea
                className={`${ADMIN_CONTROL_CLASS} min-h-24 py-2`}
                rows={4}
                maxLength={2000}
                value={replyText}
                onChange={e => setReplyText(e.target.value)}
                data-testid="review-reply-textarea"
              />
            </label>
            <div className="flex justify-end gap-2">
              <AdminButton
                type="button"
                variant="secondary"
                size="md"
                disabled={busyId !== null}
                onClick={() => setReplyTarget(null)}
              >
                {__("Cancel")}
              </AdminButton>
              <AdminButton
                type="submit"
                variant="primary"
                size="md"
                loading={busyId === replyTarget.id}
                data-testid="review-reply-save"
              >
                {__("Save reply")}
              </AdminButton>
            </div>
          </form>
        </ModalDialog>
      )}

      {confirmDialogNode}
    </div>
  );
};
