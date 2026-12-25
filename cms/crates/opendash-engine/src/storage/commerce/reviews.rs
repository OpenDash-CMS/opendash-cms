use opendash_core::commerce::ReviewsSettings;
use sqlx::{Row, SqliteConnection, SqlitePool};
use subtle::ConstantTimeEq;

use crate::{
    auth::hash_token,
    error::{ApiError, ApiResult},
    storage::customers::normalize_and_validate_email,
};

use super::reviews_types::{
    ProductReviewSummary, PublicProductReviewView, PublicProductReviewsPage, ReviewPurchaseAuth,
    SubmitProductReviewInput, SubmitProductReviewResponse,
};

const MAX_REVIEWS_PER_24H: i64 = 2;

fn ct_eq_hex(a: &str, b: &str) -> bool {
    a.len() == b.len() && bool::from(a.as_bytes().ct_eq(b.as_bytes()))
}

fn has_disallowed_control(s: &str, allow_newline: bool) -> bool {
    s.chars()
        .any(|c| c == '\0' || (c.is_control() && !(allow_newline && c == '\n')))
}

pub(super) fn clean_review_text(
    raw: &str,
    min_chars: usize,
    max_chars: usize,
    allow_newline: bool,
    err_code: &'static str,
) -> ApiResult<String> {
    let normalized = raw.replace("\r\n", "\n");
    let trimmed = normalized.trim();
    if has_disallowed_control(trimmed, allow_newline) {
        return Err(ApiError::unprocessable(err_code));
    }
    let count = trimmed.chars().count();
    if count < min_chars || count > max_chars {
        return Err(ApiError::unprocessable(err_code));
    }
    Ok(trimmed.to_owned())
}

pub(super) fn escape_like(raw: &str) -> String {
    raw.replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}

async fn ensure_public_reviews_product_in_conn(
    conn: &mut SqliteConnection,
    entry_id: i64,
) -> ApiResult<ReviewsSettings> {
    if !crate::storage::settings::is_commerce_enabled_in_conn(conn).await? {
        return Err(ApiError::not_found(
            "commerce_disabled: Tính năng thương mại chưa được bật.",
        ));
    }
    let (settings, _) = crate::storage::settings::get_commerce_settings_in_conn(conn).await?;
    if !settings.reviews.enabled {
        return Err(ApiError::not_found(
            "reviews_disabled: Đánh giá sản phẩm đang tắt.",
        ));
    }
    let exists: Option<i64> = sqlx::query_scalar(
        "SELECT 1 FROM content_entries
          WHERE id = ? AND content_type_key = 'product'
            AND publication_status = 'published' AND trashed_at IS NULL
          LIMIT 1",
    )
    .bind(entry_id)
    .fetch_optional(&mut *conn)
    .await?;
    if exists.is_none() {
        return Err(ApiError::not_found(
            "product_not_found: Không tìm thấy sản phẩm.",
        ));
    }
    Ok(settings.reviews)
}

async fn load_public_reviews_page_in_conn(
    conn: &mut SqliteConnection,
    entry_id: i64,
    limit: i64,
    offset: i64,
) -> ApiResult<PublicProductReviewsPage> {
    let clamped_limit = limit.clamp(1, 20);
    let clamped_offset = offset.max(0);

    let star_rows: Vec<(i64, i64)> = sqlx::query_as(
        "SELECT rating, COUNT(*) AS cnt
           FROM commerce_product_reviews
          WHERE entry_id = ? AND status = 'approved'
          GROUP BY rating",
    )
    .bind(entry_id)
    .fetch_all(&mut *conn)
    .await?;

    let mut counts_by_star = [0i64; 5];
    let mut approved_count = 0i64;
    let mut weighted_sum = 0i64;
    for (star, cnt) in star_rows {
        if (1..=5).contains(&star) {
            counts_by_star[(star - 1) as usize] = cnt;
            approved_count += cnt;
            weighted_sum += star * cnt;
        }
    }
    let average_rating = if approved_count > 0 {
        ((weighted_sum as f64 / approved_count as f64) * 10.0).round() / 10.0
    } else {
        0.0
    };

    let rows = sqlx::query(
        "SELECT id, entry_id, rating, author_name, title, body, verified_purchase,
                admin_reply, admin_replied_at, created_at
           FROM commerce_product_reviews
          WHERE entry_id = ? AND status = 'approved'
          ORDER BY created_at DESC, id DESC
          LIMIT ? OFFSET ?",
    )
    .bind(entry_id)
    .bind(clamped_limit)
    .bind(clamped_offset)
    .fetch_all(&mut *conn)
    .await?;

    let mut items = Vec::with_capacity(rows.len());
    for r in rows {
        let verified_i64: i64 = r.try_get("verified_purchase")?;
        items.push(PublicProductReviewView {
            id: r.try_get("id")?,
            entry_id: r.try_get("entry_id")?,
            rating: r.try_get("rating")?,
            author_name: r.try_get("author_name")?,
            title: r.try_get("title")?,
            body: r.try_get("body")?,
            verified_purchase: verified_i64 != 0,
            admin_reply: r.try_get("admin_reply")?,
            admin_replied_at: r.try_get("admin_replied_at")?,
            created_at: r.try_get("created_at")?,
        });
    }

    Ok(PublicProductReviewsPage {
        items,
        summary: ProductReviewSummary {
            approved_count,
            average_rating,
            counts_by_star,
        },
        total: approved_count,
    })
}

pub async fn load_public_reviews_for_api(
    db: &SqlitePool,
    entry_id: i64,
    limit: i64,
    offset: i64,
) -> ApiResult<PublicProductReviewsPage> {
    let mut conn = db.acquire().await?;
    ensure_public_reviews_product_in_conn(&mut conn, entry_id).await?;
    load_public_reviews_page_in_conn(&mut conn, entry_id, limit, offset).await
}

pub async fn load_public_reviews_for_render_in_conn(
    conn: &mut SqliteConnection,
    entry_id: i64,
    limit: i64,
    offset: i64,
) -> ApiResult<Option<PublicProductReviewsPage>> {
    if !crate::storage::settings::is_commerce_enabled_in_conn(conn).await? {
        return Ok(None);
    }
    let (settings, _) = crate::storage::settings::get_commerce_settings_in_conn(conn).await?;
    if !settings.reviews.enabled {
        return Ok(None);
    }
    let page = load_public_reviews_page_in_conn(conn, entry_id, limit, offset).await?;
    Ok(Some(page))
}

async fn verify_customer_purchase_order_id(
    conn: &mut SqliteConnection,
    entry_id: i64,
    customer_id: i64,
    customer_email: &str,
    email_verified: bool,
) -> ApiResult<Option<i64>> {
    let oid: Option<i64> = sqlx::query_scalar(
        "SELECT o.id
           FROM commerce_orders o
           JOIN commerce_order_items oi ON oi.order_id = o.id
          WHERE oi.entry_id = ?
            AND o.payment_status IN ('paid', 'partially_refunded')
            AND o.fulfillment_status NOT IN ('cancelled', 'returned')
            AND (
                o.customer_id = ?
                OR (? = 1 AND lower(COALESCE(o.customer_email, '')) = lower(?))
            )
          ORDER BY o.id DESC
          LIMIT 1",
    )
    .bind(entry_id)
    .bind(customer_id)
    .bind(i64::from(email_verified))
    .bind(customer_email)
    .fetch_optional(&mut *conn)
    .await?;
    Ok(oid)
}

async fn verify_receipt_purchase_order_id(
    conn: &mut SqliteConnection,
    entry_id: i64,
    order_number: &str,
    lookup_token: &str,
) -> ApiResult<Option<i64>> {
    let ord = order_number.trim();
    let tok = lookup_token.trim();
    if ord.is_empty() || ord.len() > 64 || tok.is_empty() || tok.len() > 256 {
        return Ok(None);
    }
    let row = sqlx::query(
        "SELECT o.id, o.public_lookup_token_hash, o.payment_status, o.fulfillment_status,
                EXISTS(
                    SELECT 1 FROM commerce_order_items oi
                     WHERE oi.order_id = o.id AND oi.entry_id = ?
                ) AS has_item
           FROM commerce_orders o
          WHERE o.order_number = ?
          LIMIT 1",
    )
    .bind(entry_id)
    .bind(ord)
    .fetch_optional(&mut *conn)
    .await?;
    let Some(r) = row else {
        return Ok(None);
    };
    let stored_hash: String = r.try_get("public_lookup_token_hash")?;
    let pay_status: String = r.try_get("payment_status")?;
    let ful_status: String = r.try_get("fulfillment_status")?;
    let has_item: i64 = r.try_get("has_item")?;
    if stored_hash.len() != 64
        || !ct_eq_hex(&hash_token(tok), &stored_hash)
        || has_item == 0
        || !matches!(pay_status.as_str(), "paid" | "partially_refunded")
        || matches!(ful_status.as_str(), "cancelled" | "returned")
    {
        return Ok(None);
    }
    Ok(Some(r.try_get("id")?))
}

pub async fn submit_product_review(
    db: &SqlitePool,
    entry_id: i64,
    auth: ReviewPurchaseAuth<'_>,
    input: SubmitProductReviewInput,
) -> ApiResult<SubmitProductReviewResponse> {
    if !(1..=5).contains(&input.rating) {
        return Err(ApiError::unprocessable(
            "review_rating_invalid: Số sao đánh giá phải trong khoảng 1..=5.",
        ));
    }
    let author_name = clean_review_text(
        &input.author_name,
        1,
        80,
        false,
        "review_author_invalid: Tên người đánh giá phải gồm 1..=80 ký tự.",
    )?;
    let title = match input.title.as_deref() {
        Some(t) if !t.trim().is_empty() => clean_review_text(
            t,
            0,
            120,
            false,
            "review_title_invalid: Tiêu đề đánh giá tối đa 120 ký tự.",
        )?,
        _ => String::new(),
    };
    let body = clean_review_text(
        &input.body,
        3,
        2000,
        true,
        "review_body_invalid: Nội dung đánh giá phải gồm 3..=2000 ký tự.",
    )?;

    let (customer_id, stored_email) = match auth.customer {
        Some(cust) => {
            let norm = normalize_and_validate_email(cust.email).map_err(|_| {
                ApiError::unprocessable("review_email_invalid: Email tài khoản không hợp lệ.")
            })?;
            (Some(cust.id), norm)
        }
        None => {
            let raw_email = input.author_email.as_deref().ok_or_else(|| {
                ApiError::unprocessable("review_email_invalid: Vui lòng nhập địa chỉ email hợp lệ.")
            })?;
            let norm = normalize_and_validate_email(raw_email).map_err(|_| {
                ApiError::unprocessable("review_email_invalid: Vui lòng nhập địa chỉ email hợp lệ.")
            })?;
            (None, norm)
        }
    };

    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let rev_settings = ensure_public_reviews_product_in_conn(&mut tx, entry_id).await?;

    let recent_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*)
           FROM commerce_product_reviews
          WHERE created_at >= strftime('%Y-%m-%dT%H:%M:%fZ', 'now', '-24 hours')
            AND (
                (? IS NOT NULL AND customer_id = ?)
                OR lower(COALESCE(author_email, '')) = lower(?)
            )",
    )
    .bind(customer_id)
    .bind(customer_id)
    .bind(&stored_email)
    .fetch_one(&mut *tx)
    .await?;
    if recent_count >= MAX_REVIEWS_PER_24H {
        return Err(ApiError::too_many_requests(
            "review_rate_limited: Bạn chỉ có thể gửi tối đa 2 đánh giá trong 24 giờ.",
        ));
    }

    let mut matched_order_id = if let Some(cust) = auth.customer {
        verify_customer_purchase_order_id(
            &mut tx,
            entry_id,
            cust.id,
            &stored_email,
            cust.email_verified,
        )
        .await?
    } else {
        None
    };
    if matched_order_id.is_none()
        && let (Some(ord), Some(tok)) = (
            input
                .order_number
                .as_deref()
                .filter(|s| !s.trim().is_empty()),
            input
                .lookup_token
                .as_deref()
                .filter(|s| !s.trim().is_empty()),
        )
    {
        matched_order_id = verify_receipt_purchase_order_id(&mut tx, entry_id, ord, tok).await?;
    }
    if matched_order_id.is_none()
        && let Some(proof) = auth.receipt
    {
        matched_order_id = verify_receipt_purchase_order_id(
            &mut tx,
            entry_id,
            proof.order_number,
            proof.lookup_token,
        )
        .await?;
    }

    let verified_purchase = matched_order_id.is_some();
    if rev_settings.require_verified_purchase && !verified_purchase {
        return Err(ApiError::forbidden(
            "verified_purchase_required: Chỉ khách đã mua sản phẩm mới có thể gửi đánh giá.",
        ));
    }

    let initial_status = if verified_purchase && rev_settings.auto_approve_verified {
        "approved"
    } else {
        "pending"
    };

    let row = sqlx::query(
        "INSERT INTO commerce_product_reviews (
            entry_id, customer_id, order_id, rating, author_name, author_email,
            title, body, verified_purchase, status
         ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
         RETURNING id, entry_id, rating, author_name, title, body, verified_purchase,
                   status, admin_reply, admin_replied_at, created_at",
    )
    .bind(entry_id)
    .bind(customer_id)
    .bind(matched_order_id)
    .bind(input.rating)
    .bind(&author_name)
    .bind(&stored_email)
    .bind(&title)
    .bind(&body)
    .bind(i64::from(verified_purchase))
    .bind(initial_status)
    .fetch_one(&mut *tx)
    .await?;

    let review_id: i64 = row.try_get("id")?;
    let auto_approved = initial_status == "approved";
    let hook_payloads =
        super::wave3_hooks::load_review_hook_payload_in_conn(&mut tx, review_id, auto_approved)
            .await?
            .map(
                |submitted| super::reviews_types::ReviewSubmissionHookPayloads {
                    approved: auto_approved.then(|| submitted.clone()),
                    submitted,
                },
            );

    tx.commit().await?;
    if auto_approved {
        crate::cache::SiteCacheEpoch::global().bump();
    }

    let verified_i64: i64 = row.try_get("verified_purchase")?;
    let status: String = row.try_get("status")?;
    Ok(SubmitProductReviewResponse {
        review: PublicProductReviewView {
            id: review_id,
            entry_id: row.try_get("entry_id")?,
            rating: row.try_get("rating")?,
            author_name: row.try_get("author_name")?,
            title: row.try_get("title")?,
            body: row.try_get("body")?,
            verified_purchase: verified_i64 != 0,
            admin_reply: row.try_get("admin_reply")?,
            admin_replied_at: row.try_get("admin_replied_at")?,
            created_at: row.try_get("created_at")?,
        },
        status,
        hook_payloads,
    })
}
