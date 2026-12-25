use sqlx::{QueryBuilder, Row, Sqlite, SqliteConnection, SqlitePool};

use crate::{
    auth::SessionContext,
    error::{ApiError, ApiResult},
};

use super::{
    reviews::{clean_review_text, escape_like},
    reviews_types::{
        AdminProductReviewDto, AdminReviewQuery, AdminReviewsListResponse, ModerateReviewInput,
    },
};

fn map_admin_review_row(r: &sqlx::sqlite::SqliteRow) -> ApiResult<AdminProductReviewDto> {
    let vp: i64 = r.try_get("verified_purchase")?;
    Ok(AdminProductReviewDto {
        id: r.try_get("id")?,
        entry_id: r.try_get("entry_id")?,
        product_title: r.try_get("product_title")?,
        product_slug: r.try_get("product_slug")?,
        customer_id: r.try_get("customer_id")?,
        order_id: r.try_get("order_id")?,
        rating: r.try_get("rating")?,
        author_name: r.try_get("author_name")?,
        author_email: r.try_get("author_email")?,
        title: r.try_get("title")?,
        body: r.try_get("body")?,
        verified_purchase: vp != 0,
        status: r.try_get("status")?,
        admin_reply: r.try_get("admin_reply")?,
        admin_replied_at: r.try_get("admin_replied_at")?,
        version: r.try_get("version")?,
        created_at: r.try_get("created_at")?,
        updated_at: r.try_get("updated_at")?,
    })
}

fn push_review_filters(qb: &mut QueryBuilder<Sqlite>, q: &AdminReviewQuery) {
    let mut has_where = false;
    let mut sep = |qb: &mut QueryBuilder<Sqlite>| {
        if has_where {
            qb.push(" AND ");
        } else {
            qb.push(" WHERE ");
            has_where = true;
        }
    };
    if let Some(st) = q.status.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        sep(qb);
        qb.push("r.status = ");
        qb.push_bind(st.to_owned());
    }
    if let Some(eid) = q.entry_id.filter(|&id| id > 0) {
        sep(qb);
        qb.push("r.entry_id = ");
        qb.push_bind(eid);
    }
    if let Some(search) = q.q.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let pat = format!("%{}%", escape_like(search));
        sep(qb);
        qb.push("(r.author_name LIKE ");
        qb.push_bind(pat.clone());
        qb.push(" ESCAPE '\\' OR r.title LIKE ");
        qb.push_bind(pat.clone());
        qb.push(" ESCAPE '\\' OR r.body LIKE ");
        qb.push_bind(pat.clone());
        qb.push(" ESCAPE '\\' OR e.title LIKE ");
        qb.push_bind(pat);
        qb.push(" ESCAPE '\\')");
    }
}

pub async fn list_admin_reviews(
    db: &SqlitePool,
    query: &AdminReviewQuery,
) -> ApiResult<AdminReviewsListResponse> {
    if let Some(st) = query
        .status
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        && !matches!(st, "pending" | "approved" | "rejected")
    {
        return Err(ApiError::bad_request(
            "review_status_invalid: Trạng thái đánh giá phải là pending, approved hoặc rejected.",
        ));
    }
    let page = query.page.unwrap_or(1).max(1);
    let limit = query.limit.unwrap_or(20).clamp(1, 100);
    let offset = (page - 1) * limit;

    let mut cnt_qb = QueryBuilder::<Sqlite>::new(
        "SELECT COUNT(*) FROM commerce_product_reviews r JOIN content_entries e ON e.id = r.entry_id",
    );
    push_review_filters(&mut cnt_qb, query);
    let total: i64 = cnt_qb.build_query_scalar().fetch_one(db).await?;

    let mut list_qb = QueryBuilder::<Sqlite>::new(
        "SELECT r.id, r.entry_id, e.title AS product_title, e.slug AS product_slug,
                r.customer_id, r.order_id, r.rating, r.author_name, r.author_email,
                r.title, r.body, r.verified_purchase, r.status,
                r.admin_reply, r.admin_replied_at, r.version, r.created_at, r.updated_at
           FROM commerce_product_reviews r
           JOIN content_entries e ON e.id = r.entry_id",
    );
    push_review_filters(&mut list_qb, query);
    list_qb.push(" ORDER BY r.created_at DESC, r.id DESC LIMIT ");
    list_qb.push_bind(limit);
    list_qb.push(" OFFSET ");
    list_qb.push_bind(offset);

    let rows = list_qb.build().fetch_all(db).await?;
    let items = rows
        .iter()
        .map(map_admin_review_row)
        .collect::<ApiResult<Vec<_>>>()?;

    Ok(AdminReviewsListResponse {
        items,
        total,
        page,
        limit,
    })
}

async fn load_admin_review_in_conn(
    conn: &mut SqliteConnection,
    review_id: i64,
) -> ApiResult<AdminProductReviewDto> {
    let row = sqlx::query(
        "SELECT r.id, r.entry_id, e.title AS product_title, e.slug AS product_slug,
                r.customer_id, r.order_id, r.rating, r.author_name, r.author_email,
                r.title, r.body, r.verified_purchase, r.status,
                r.admin_reply, r.admin_replied_at, r.version, r.created_at, r.updated_at
           FROM commerce_product_reviews r
           JOIN content_entries e ON e.id = r.entry_id
          WHERE r.id = ?
          LIMIT 1",
    )
    .bind(review_id)
    .fetch_optional(&mut *conn)
    .await?
    .ok_or_else(|| ApiError::not_found("review_not_found: Không tìm thấy đánh giá."))?;
    map_admin_review_row(&row)
}

pub async fn moderate_product_review(
    db: &SqlitePool,
    actor: &SessionContext,
    review_id: i64,
    expected_version: i64,
    input: ModerateReviewInput,
) -> ApiResult<AdminProductReviewDto> {
    moderate_product_review_with_hooks(db, actor, review_id, expected_version, input)
        .await
        .map(|(dto, _)| dto)
}

pub async fn moderate_product_review_with_hooks(
    db: &SqlitePool,
    actor: &SessionContext,
    review_id: i64,
    expected_version: i64,
    input: ModerateReviewInput,
) -> ApiResult<(AdminProductReviewDto, Option<serde_json::Value>)> {
    let next_status_opt = match input
        .status
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(s) if matches!(s, "pending" | "approved" | "rejected") => Some(s.to_owned()),
        Some(_) => {
            return Err(ApiError::unprocessable(
                "review_status_invalid: Trạng thái đánh giá phải là pending, approved hoặc rejected.",
            ));
        }
        None => None,
    };
    let next_reply_opt = match input.admin_reply.as_deref() {
        Some(raw) if raw.trim().is_empty() => Some(None),
        Some(raw) => Some(Some(clean_review_text(
            raw,
            1,
            2000,
            true,
            "review_reply_invalid: Phản hồi quản trị viên tối đa 2000 ký tự.",
        )?)),
        None => None,
    };
    if next_status_opt.is_none() && next_reply_opt.is_none() {
        return Err(ApiError::unprocessable(
            "review_moderation_empty: Cần cung cấp status hoặc admin_reply.",
        ));
    }

    let mut tx = crate::storage::taxonomy::begin_admin_write(db, actor, false).await?;
    let current = sqlx::query(
        "SELECT status, admin_reply, admin_replied_at, version
           FROM commerce_product_reviews
          WHERE id = ?
          LIMIT 1",
    )
    .bind(review_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| ApiError::not_found("review_not_found: Không tìm thấy đánh giá."))?;

    let curr_ver: i64 = current.try_get("version")?;
    if curr_ver != expected_version {
        return Err(ApiError::precondition_failed(
            "Phiên bản đánh giá đã thay đổi. Vui lòng tải lại.",
        ));
    }
    let prev_status: String = current.try_get("status")?;
    let prev_reply: Option<String> = current.try_get("admin_reply")?;
    let prev_replied_at: Option<String> = current.try_get("admin_replied_at")?;

    let final_status = next_status_opt.unwrap_or_else(|| prev_status.clone());
    let (final_reply, touch_replied_at) = match next_reply_opt {
        Some(None) => (None, false),
        Some(Some(txt)) => (Some(txt), true),
        None => (prev_reply, false),
    };

    if touch_replied_at {
        sqlx::query(
            "UPDATE commerce_product_reviews
                SET status = ?,
                    admin_reply = ?,
                    admin_replied_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'),
                    version = version + 1,
                    updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
              WHERE id = ?",
        )
        .bind(&final_status)
        .bind(&final_reply)
        .bind(review_id)
        .execute(&mut *tx)
        .await?;
    } else {
        let replied_at = if final_reply.is_none() {
            None
        } else {
            prev_replied_at
        };
        sqlx::query(
            "UPDATE commerce_product_reviews
                SET status = ?,
                    admin_reply = ?,
                    admin_replied_at = ?,
                    version = version + 1,
                    updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
              WHERE id = ?",
        )
        .bind(&final_status)
        .bind(&final_reply)
        .bind(&replied_at)
        .bind(review_id)
        .execute(&mut *tx)
        .await?;
    }

    let dto = load_admin_review_in_conn(&mut tx, review_id).await?;
    let hook_payload = if prev_status != "approved" && final_status == "approved" {
        super::wave3_hooks::load_review_hook_payload_in_conn(&mut tx, review_id, false).await?
    } else {
        None
    };
    tx.commit().await?;
    if prev_status == "approved" || final_status == "approved" {
        crate::cache::SiteCacheEpoch::global().bump();
    }
    Ok((dto, hook_payload))
}

pub async fn delete_product_review(
    db: &SqlitePool,
    actor: &SessionContext,
    review_id: i64,
    expected_version: i64,
) -> ApiResult<()> {
    let mut tx = crate::storage::taxonomy::begin_admin_write(db, actor, false).await?;
    let row =
        sqlx::query("SELECT status, version FROM commerce_product_reviews WHERE id = ? LIMIT 1")
            .bind(review_id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or_else(|| ApiError::not_found("review_not_found: Không tìm thấy đánh giá."))?;
    let curr_ver: i64 = row.try_get("version")?;
    if curr_ver != expected_version {
        return Err(ApiError::precondition_failed(
            "Phiên bản đánh giá đã thay đổi. Vui lòng tải lại.",
        ));
    }
    let prev_status: String = row.try_get("status")?;
    sqlx::query("DELETE FROM commerce_product_reviews WHERE id = ?")
        .bind(review_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    if prev_status == "approved" {
        crate::cache::SiteCacheEpoch::global().bump();
    }
    Ok(())
}
