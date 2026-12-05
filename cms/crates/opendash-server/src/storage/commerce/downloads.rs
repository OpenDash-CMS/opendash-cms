use std::sync::LazyLock;

use axum::http::StatusCode;
use serde::Serialize;
use sqlx::{Row, SqliteConnection, SqlitePool};
use subtle::ConstantTimeEq;
use tokio::sync::Semaphore;

use crate::{
    auth::{current_time_secs, generate_random_token, hash_token},
    error::{ApiError, ApiResult},
};

static BLOB_READ_SEMAPHORE: LazyLock<Semaphore> = LazyLock::new(|| Semaphore::new(4));

#[derive(Debug, Clone, Serialize)]
pub struct DownloadGrantDto {
    pub id: i64,
    pub order_id: i64,
    pub order_item_id: i64,
    pub digital_file_id: Option<i64>,
    pub title_snapshot: String,
    pub filename_snapshot: String,
    pub max_downloads: Option<i64>,
    pub download_count: i64,
    pub expires_at: Option<i64>,
    pub revoked: bool,
    pub last_downloaded_at: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct PublicDownloadGrantView {
    pub id: i64,
    pub order_item_id: i64,
    pub title: String,
    pub filename: String,
    pub max_downloads: Option<i64>,
    pub download_count: i64,
    pub expires_at: Option<i64>,
    pub revoked: bool,
    pub claim_available: bool,
}

pub enum DownloadClaimAuth<'a> {
    BodyToken(&'a str),
    BodyOrderLookup {
        order_number: &'a str,
        lookup_token: &'a str,
    },
    CustomerSession(i64),
    ReceiptCookie {
        order_number: &'a str,
        lookup_token: &'a str,
    },
}

pub enum RedeemedDownloadPayload {
    InlineBlob {
        filename: String,
        mime_type: String,
        payload: Vec<u8>,
    },
    ExternalUrl {
        url: String,
    },
}

fn ct_eq_hex(a: &str, b: &str) -> bool {
    a.len() == b.len() && bool::from(a.as_bytes().ct_eq(b.as_bytes()))
}

pub(crate) async fn issue_digital_grants_and_deliver_in_tx(
    conn: &mut SqliteConnection,
    order_id: i64,
) -> ApiResult<(bool, Vec<(i64, String, String)>)> {
    let items: Vec<(i64, Option<i64>, Option<i64>, i64)> = sqlx::query_as(
        "SELECT id, entry_id, variant_id, requires_shipping_snapshot
           FROM commerce_order_items WHERE order_id = ? ORDER BY id ASC",
    )
    .bind(order_id)
    .fetch_all(&mut *conn)
    .await?;
    if items.is_empty() {
        return Ok((false, Vec::new()));
    }
    let now = current_time_secs();
    let mut issued = Vec::new();
    for (item_id, entry_id_opt, variant_id_opt, _) in &items {
        let Some(entry_id) = entry_id_opt else {
            continue;
        };
        let files: Vec<(i64, String, String, Option<i64>, Option<i64>)> = sqlx::query_as(
            "SELECT id, title, filename, max_downloads, expires_days
               FROM commerce_digital_files
              WHERE entry_id = ? AND (variant_id IS NULL OR variant_id = ?)
              ORDER BY position ASC, id ASC",
        )
        .bind(entry_id)
        .bind(variant_id_opt)
        .fetch_all(&mut *conn)
        .await?;
        for (file_id, title, filename, max_dl, exp_days) in files {
            let existing: Option<i64> = sqlx::query_scalar(
                "SELECT id FROM commerce_download_grants WHERE order_item_id = ? AND digital_file_id = ?",
            )
            .bind(item_id)
            .bind(file_id)
            .fetch_optional(&mut *conn)
            .await?;
            if existing.is_some() {
                continue;
            }
            let raw_token = generate_random_token();
            let token_hash = hash_token(&raw_token);
            let expires_at = exp_days.map(|d| now.saturating_add(d.saturating_mul(86_400)));
            let res = sqlx::query(
                "INSERT INTO commerce_download_grants
                 (order_id, order_item_id, digital_file_id, title_snapshot, filename_snapshot, email_token_hash, max_downloads, expires_at)
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(order_id)
            .bind(item_id)
            .bind(file_id)
            .bind(&title)
            .bind(&filename)
            .bind(&token_hash)
            .bind(max_dl)
            .bind(expires_at)
            .execute(&mut *conn)
            .await?;
            issued.push((res.last_insert_rowid(), title, raw_token));
        }
    }

    let mut auto_delivered = false;
    let all_digital = !items.is_empty() && items.iter().all(|(_, _, _, req)| *req == 0);
    if all_digital {
        let updated = sqlx::query(
            "UPDATE commerce_orders
                SET fulfillment_status = 'delivered', version = version + 1,
                    updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
              WHERE id = ? AND fulfillment_status = 'unfulfilled'",
        )
        .bind(order_id)
        .execute(&mut *conn)
        .await?;
        if updated.rows_affected() > 0 {
            sqlx::query(
                "INSERT INTO commerce_order_events (order_id, actor_kind, actor_label, event_type, message, meta_json)
                 VALUES (?, 'system', 'system', 'auto_digital_delivery', 'Đơn hàng sản phẩm số được giao tự động sau khi thanh toán.', NULL)",
            )
            .bind(order_id)
            .execute(&mut *conn)
            .await?;
            auto_delivered = true;
        }
    }
    Ok((auto_delivered, issued))
}

pub(crate) async fn revoke_order_download_grants_in_tx(
    conn: &mut SqliteConnection,
    order_id: i64,
) -> ApiResult<()> {
    sqlx::query("UPDATE commerce_download_grants SET revoked = 1 WHERE order_id = ?")
        .bind(order_id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

pub(crate) async fn rotate_active_grants_tokens_in_tx(
    conn: &mut SqliteConnection,
    order_id: i64,
) -> ApiResult<Vec<(i64, String, String)>> {
    let rows: Vec<(i64, String)> = sqlx::query_as(
        "SELECT id, title_snapshot
           FROM commerce_download_grants
          WHERE order_id = ? AND revoked = 0 AND digital_file_id IS NOT NULL
          ORDER BY id ASC",
    )
    .bind(order_id)
    .fetch_all(&mut *conn)
    .await?;
    let mut rotated = Vec::with_capacity(rows.len());
    for (grant_id, title) in rows {
        let raw_token = generate_random_token();
        let token_hash = hash_token(&raw_token);
        sqlx::query("UPDATE commerce_download_grants SET email_token_hash = ? WHERE id = ?")
            .bind(&token_hash)
            .bind(grant_id)
            .execute(&mut *conn)
            .await?;
        rotated.push((grant_id, title, raw_token));
    }
    Ok(rotated)
}

pub(crate) async fn load_order_download_grants_in_conn(
    conn: &mut SqliteConnection,
    order_id: i64,
) -> ApiResult<Vec<DownloadGrantDto>> {
    let rows = sqlx::query(
        "SELECT id, order_id, order_item_id, digital_file_id, title_snapshot, filename_snapshot,
                max_downloads, download_count, expires_at, revoked, last_downloaded_at, created_at
           FROM commerce_download_grants WHERE order_id = ? ORDER BY id ASC",
    )
    .bind(order_id)
    .fetch_all(&mut *conn)
    .await?;
    let mut out = Vec::with_capacity(rows.len());
    for r in rows {
        out.push(DownloadGrantDto {
            id: r.try_get("id")?,
            order_id: r.try_get("order_id")?,
            order_item_id: r.try_get("order_item_id")?,
            digital_file_id: r.try_get("digital_file_id")?,
            title_snapshot: r.try_get("title_snapshot")?,
            filename_snapshot: r.try_get("filename_snapshot")?,
            max_downloads: r.try_get("max_downloads")?,
            download_count: r.try_get("download_count")?,
            expires_at: r.try_get("expires_at")?,
            revoked: r.try_get::<i64, _>("revoked")? != 0,
            last_downloaded_at: r.try_get("last_downloaded_at")?,
            created_at: r.try_get("created_at")?,
        });
    }
    Ok(out)
}

pub(crate) fn to_public_download_grant_views(
    grants: &[DownloadGrantDto],
    payment_status: &str,
    fulfillment_status: &str,
    now_secs: i64,
) -> Vec<PublicDownloadGrantView> {
    let order_ok = matches!(payment_status, "paid" | "partially_refunded")
        && !matches!(fulfillment_status, "cancelled" | "returned");
    grants
        .iter()
        .map(|g| {
            let not_expired = g.expires_at.is_none_or(|exp| now_secs < exp);
            let under_limit = g.max_downloads.is_none_or(|m| g.download_count < m);
            let claim_available =
                order_ok && !g.revoked && g.digital_file_id.is_some() && not_expired && under_limit;
            PublicDownloadGrantView {
                id: g.id,
                order_item_id: g.order_item_id,
                title: g.title_snapshot.clone(),
                filename: g.filename_snapshot.clone(),
                max_downloads: g.max_downloads,
                download_count: g.download_count,
                expires_at: g.expires_at,
                revoked: g.revoked,
                claim_available,
            }
        })
        .collect()
}

pub async fn redeem_download_grant(
    db: &SqlitePool,
    grant_id: i64,
    auth: DownloadClaimAuth<'_>,
) -> ApiResult<RedeemedDownloadPayload> {
    let not_found = || ApiError::not_found("download_not_found: Không tìm thấy quyền tải tệp.");
    let now = current_time_secs();
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let row = sqlx::query(
        "SELECT g.digital_file_id, g.email_token_hash, g.max_downloads, g.download_count,
                g.expires_at, g.revoked, o.customer_id, o.order_number,
                o.public_lookup_token_hash, o.payment_status, o.fulfillment_status
           FROM commerce_download_grants g
           JOIN commerce_orders o ON o.id = g.order_id
          WHERE g.id = ? LIMIT 1",
    )
    .bind(grant_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(not_found)?;

    let email_token_hash: Option<String> = row.try_get("email_token_hash")?;
    let order_customer_id: Option<i64> = row.try_get("customer_id")?;
    let order_number: String = row.try_get("order_number")?;
    let lookup_hash: String = row.try_get("public_lookup_token_hash")?;
    let proof_ok = match auth {
        DownloadClaimAuth::BodyToken(raw) => email_token_hash
            .as_deref()
            .filter(|h| h.len() == 64)
            .is_some_and(|h| ct_eq_hex(&hash_token(raw.trim()), h)),
        DownloadClaimAuth::BodyOrderLookup {
            order_number: on,
            lookup_token: lt,
        }
        | DownloadClaimAuth::ReceiptCookie {
            order_number: on,
            lookup_token: lt,
        } => {
            on.trim() == order_number
                && lookup_hash.len() == 64
                && ct_eq_hex(&hash_token(lt.trim()), &lookup_hash)
        }
        DownloadClaimAuth::CustomerSession(cid) => order_customer_id == Some(cid),
    };
    if !proof_ok {
        return Err(not_found());
    }

    let revoked: i64 = row.try_get("revoked")?;
    let expires_at: Option<i64> = row.try_get("expires_at")?;
    let pay_status: String = row.try_get("payment_status")?;
    let ful_status: String = row.try_get("fulfillment_status")?;
    if revoked != 0
        || !matches!(pay_status.as_str(), "paid" | "partially_refunded")
        || matches!(ful_status.as_str(), "cancelled" | "returned")
        || expires_at.is_some_and(|exp| now >= exp)
    {
        return Err(ApiError::forbidden(
            "download_access_denied: Quyền tải tệp chưa kích hoạt, đã hết hạn hoặc bị thu hồi.",
        ));
    }

    let max_dl: Option<i64> = row.try_get("max_downloads")?;
    let dl_count: i64 = row.try_get("download_count")?;
    if max_dl.is_some_and(|m| dl_count >= m) {
        return Err(ApiError::forbidden(
            "download_limit_reached: Đã hết lượt tải cho tệp này.",
        ));
    }

    let unavailable = || {
        ApiError(
            StatusCode::GONE,
            "download_file_unavailable: Tệp số gốc không còn tồn tại.".into(),
        )
    };
    let file_id: i64 = row
        .try_get::<Option<i64>, _>("digital_file_id")?
        .ok_or_else(unavailable)?;
    let file_row = sqlx::query(
        "SELECT delivery_kind, filename, mime_type, external_url FROM commerce_digital_files WHERE id = ?",
    )
    .bind(file_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(unavailable)?;

    let delivery_kind: String = file_row.try_get("delivery_kind")?;
    let filename: String = file_row.try_get("filename")?;
    let mime_type: String = file_row.try_get("mime_type")?;
    let external_url: Option<String> = file_row.try_get("external_url")?;

    let payload_res = if delivery_kind == "inline_blob" {
        let _permit = BLOB_READ_SEMAPHORE
            .acquire()
            .await
            .map_err(|_| ApiError::internal("Bộ đọc tệp số không khả dụng."))?;
        let blob: Vec<u8> =
            sqlx::query_scalar("SELECT payload FROM commerce_digital_blobs WHERE file_id = ?")
                .bind(file_id)
                .fetch_optional(&mut *tx)
                .await?
                .ok_or_else(unavailable)?;
        RedeemedDownloadPayload::InlineBlob {
            filename,
            mime_type,
            payload: blob,
        }
    } else {
        let url = external_url.ok_or_else(unavailable)?;
        RedeemedDownloadPayload::ExternalUrl { url }
    };

    sqlx::query(
        "UPDATE commerce_download_grants
            SET download_count = download_count + 1,
                last_downloaded_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
          WHERE id = ?",
    )
    .bind(grant_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(payload_res)
}
