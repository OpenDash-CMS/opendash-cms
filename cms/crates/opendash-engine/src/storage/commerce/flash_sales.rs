use std::{
    collections::{BTreeMap, BTreeSet},
    str::FromStr,
};

use opendash_core::commerce::{
    FlashSaleDetailDto, FlashSaleInput, FlashSaleItemDto, FlashSaleStatus, FlashSaleSummaryDto,
    format_money, validate_flash_sale_items, validate_flash_sale_metadata,
};
use sqlx::{Row, SqliteConnection, SqlitePool};

use crate::{
    auth::{SessionContext, current_time_secs},
    error::{ApiError, ApiResult},
};

/// Formats a timestamp strictly as fixed 20-char UTC `%Y-%m-%dT%H:%M:%SZ` (zero fractional seconds)
/// so SQLite lexicographical window comparisons never invert around `.5Z < Z`.
pub(crate) fn format_timestamp_utc_fixed(ts: jiff::Timestamp) -> ApiResult<String> {
    let whole = jiff::Timestamp::from_second(ts.as_second()).map_err(|_| {
        ApiError::unprocessable("invalid_flash_sale_window: Mốc thời gian Flash Sale không hợp lệ.")
    })?;
    let zdt = whole.to_zoned_datetime(jiff::tz::TimeZone::UTC);
    jiff::fmt::strtime::format("%Y-%m-%dT%H:%M:%SZ", &zdt)
        .map_err(|_| ApiError::internal("Không thể định dạng thời gian Flash Sale."))
}

/// Returns current wall-clock time truncated to fixed 20-char UTC `%Y-%m-%dT%H:%M:%SZ`.
pub(crate) fn now_utc_iso_fixed() -> String {
    format_timestamp_utc_fixed(jiff::Timestamp::now())
        .unwrap_or_else(|_| "1970-01-01T00:00:00Z".to_owned())
}

/// Parses RFC-3339 or `YYYY-MM-DD` (`-> T00:00:00Z`) and normalizes to `%Y-%m-%dT%H:%M:%SZ`.
pub(crate) fn normalize_utc_iso_fixed(raw: &str) -> ApiResult<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(ApiError::unprocessable(
            "invalid_flash_sale_window: Thời gian bắt đầu và kết thúc Flash Sale là bắt buộc.",
        ));
    }
    let expanded;
    let candidate = if trimmed.len() == 10
        && trimmed.as_bytes().get(4) == Some(&b'-')
        && trimmed.as_bytes().get(7) == Some(&b'-')
    {
        expanded = format!("{trimmed}T00:00:00Z");
        expanded.as_str()
    } else {
        trimmed
    };
    let ts = jiff::Timestamp::from_str(candidate).map_err(|_| {
        ApiError::unprocessable(
            "invalid_flash_sale_window: Thời gian Flash Sale phải đúng định dạng ISO-8601 UTC.",
        )
    })?;
    format_timestamp_utc_fixed(ts)
}

fn map_flash_sale_db_err(err: sqlx::Error) -> ApiError {
    if let sqlx::Error::Database(ref db_err) = err
        && db_err.is_unique_violation()
    {
        return ApiError::conflict(
            "duplicate_flash_sale_slug: Slug chiến dịch Flash Sale đã tồn tại.",
        );
    }
    ApiError::from(err)
}

struct ValidatedFlashSale {
    name: String,
    slug: String,
    starts_at: String,
    ends_at: String,
    status: FlashSaleStatus,
    priority: i64,
    items: Vec<opendash_core::commerce::FlashSaleItemInput>,
}

fn validate_and_normalize_input(raw: FlashSaleInput) -> ApiResult<ValidatedFlashSale> {
    let (name, slug) = validate_flash_sale_metadata(&raw.name, &raw.slug, raw.priority)
        .map_err(ApiError::unprocessable)?;
    validate_flash_sale_items(&raw.items).map_err(ApiError::unprocessable)?;
    let starts_at = normalize_utc_iso_fixed(&raw.starts_at)?;
    let ends_at = normalize_utc_iso_fixed(&raw.ends_at)?;
    if ends_at <= starts_at {
        return Err(ApiError::unprocessable(
            "invalid_flash_sale_window: Thời điểm kết thúc Flash Sale phải sau thời điểm bắt đầu.",
        ));
    }
    Ok(ValidatedFlashSale {
        name,
        slug,
        starts_at,
        ends_at,
        status: raw.status,
        priority: raw.priority,
        items: raw.items,
    })
}

async fn resolve_variant_entry_map(
    conn: &mut SqliteConnection,
    items: &[opendash_core::commerce::FlashSaleItemInput],
) -> ApiResult<BTreeMap<i64, i64>> {
    let variant_ids: Vec<i64> = items.iter().map(|i| i.variant_id).collect();
    let ids_json = serde_json::to_string(&variant_ids)?;
    let rows: Vec<(i64, i64)> = sqlx::query_as(
        "SELECT v.id, v.entry_id
           FROM commerce_variants v
           JOIN content_entries e ON e.id = v.entry_id
          WHERE v.id IN (SELECT value FROM json_each(?))
            AND e.content_type_key = 'product'
            AND e.trashed_at IS NULL",
    )
    .bind(&ids_json)
    .fetch_all(&mut *conn)
    .await?;
    let map: BTreeMap<i64, i64> = rows.into_iter().collect();
    for item in items {
        if !map.contains_key(&item.variant_id) {
            return Err(ApiError::unprocessable(
                "invalid_flash_sale_variant: Biến thể không tồn tại hoặc thuộc sản phẩm đã bị xóa.",
            ));
        }
    }
    Ok(map)
}

async fn load_flash_sale_detail_in_conn(
    conn: &mut SqliteConnection,
    id: i64,
) -> ApiResult<Option<FlashSaleDetailDto>> {
    let Some(row) = sqlx::query(
        "SELECT fs.id, fs.name, fs.slug, fs.starts_at, fs.ends_at, fs.status, fs.priority,
                fs.version, fs.created_at, fs.updated_at,
                EXISTS(SELECT 1 FROM commerce_flash_sale_allocations a WHERE a.flash_sale_id = fs.id) AS has_allocs
           FROM commerce_flash_sales fs
          WHERE fs.id = ?",
    )
    .bind(id)
    .fetch_optional(&mut *conn)
    .await?
    else {
        return Ok(None);
    };

    let (settings, _) = crate::storage::settings::get_commerce_settings_in_conn(&mut *conn).await?;
    let item_rows = sqlx::query(
        "SELECT fsi.id, fsi.flash_sale_id, fsi.entry_id, fsi.variant_id,
                e.title AS product_title, v.title AS variant_title, v.sku,
                v.price_minor AS regular_price_minor, fsi.sale_price_minor,
                fsi.quota_total, fsi.quota_sold, fsi.per_customer_limit, fsi.position
           FROM commerce_flash_sale_items fsi
           JOIN commerce_variants v ON v.id = fsi.variant_id
           JOIN content_entries e ON e.id = fsi.entry_id
          WHERE fsi.flash_sale_id = ?
          ORDER BY fsi.position ASC, fsi.id ASC",
    )
    .bind(id)
    .fetch_all(&mut *conn)
    .await?;

    let mut items = Vec::with_capacity(item_rows.len());
    for r in item_rows {
        let regular_price_minor: i64 = r.try_get("regular_price_minor")?;
        let sale_price_minor: i64 = r.try_get("sale_price_minor")?;
        let quota_total: i64 = r.try_get("quota_total")?;
        let quota_sold: i64 = r.try_get("quota_sold")?;
        items.push(FlashSaleItemDto {
            id: r.try_get("id")?,
            flash_sale_id: r.try_get("flash_sale_id")?,
            entry_id: r.try_get("entry_id")?,
            variant_id: r.try_get("variant_id")?,
            product_title: r.try_get("product_title")?,
            variant_title: r.try_get("variant_title")?,
            sku: r.try_get("sku")?,
            regular_price_minor,
            regular_price_formatted: format_money(regular_price_minor, &settings.currency),
            sale_price_minor,
            sale_price_formatted: format_money(sale_price_minor, &settings.currency),
            quota_total,
            quota_sold,
            quota_remaining: (quota_total - quota_sold).max(0),
            per_customer_limit: r.try_get("per_customer_limit")?,
            position: r.try_get("position")?,
        });
    }

    Ok(Some(FlashSaleDetailDto {
        id: row.try_get("id")?,
        name: row.try_get("name")?,
        slug: row.try_get("slug")?,
        starts_at: row.try_get("starts_at")?,
        ends_at: row.try_get("ends_at")?,
        status: row.try_get("status")?,
        priority: row.try_get("priority")?,
        version: row.try_get("version")?,
        created_at: row.try_get("created_at")?,
        updated_at: row.try_get("updated_at")?,
        has_allocations: row.try_get::<i64, _>("has_allocs")? != 0,
        items,
    }))
}

pub async fn list_flash_sales(db: &SqlitePool) -> ApiResult<Vec<FlashSaleSummaryDto>> {
    let rows = sqlx::query(
        "SELECT fs.id, fs.name, fs.slug, fs.starts_at, fs.ends_at, fs.status, fs.priority,
                fs.version, fs.created_at, fs.updated_at,
                COUNT(fsi.id) AS item_count,
                COALESCE(SUM(fsi.quota_total), 0) AS total_quota,
                COALESCE(SUM(fsi.quota_sold), 0) AS total_sold
           FROM commerce_flash_sales fs
           LEFT JOIN commerce_flash_sale_items fsi ON fsi.flash_sale_id = fs.id
          GROUP BY fs.id
          ORDER BY fs.id DESC",
    )
    .fetch_all(db)
    .await?;

    let mut out = Vec::with_capacity(rows.len());
    for r in rows {
        out.push(FlashSaleSummaryDto {
            id: r.try_get("id")?,
            name: r.try_get("name")?,
            slug: r.try_get("slug")?,
            starts_at: r.try_get("starts_at")?,
            ends_at: r.try_get("ends_at")?,
            status: r.try_get("status")?,
            priority: r.try_get("priority")?,
            version: r.try_get("version")?,
            item_count: r.try_get("item_count")?,
            total_quota: r.try_get("total_quota")?,
            total_sold: r.try_get("total_sold")?,
            created_at: r.try_get("created_at")?,
            updated_at: r.try_get("updated_at")?,
        });
    }
    Ok(out)
}

pub async fn get_flash_sale(db: &SqlitePool, id: i64) -> ApiResult<Option<FlashSaleDetailDto>> {
    let mut conn = db.acquire().await?;
    load_flash_sale_detail_in_conn(&mut conn, id).await
}

pub async fn create_flash_sale(
    db: &SqlitePool,
    actor: &SessionContext,
    raw_input: FlashSaleInput,
) -> ApiResult<FlashSaleDetailDto> {
    let clean = validate_and_normalize_input(raw_input)?;
    let mut tx = crate::storage::taxonomy::begin_admin_write(db, actor, false).await?;
    let entry_map = resolve_variant_entry_map(&mut tx, &clean.items).await?;

    let id = sqlx::query(
        "INSERT INTO commerce_flash_sales (name, slug, starts_at, ends_at, status, priority)
         VALUES (?, ?, ?, ?, ?, ?)",
    )
    .bind(&clean.name)
    .bind(&clean.slug)
    .bind(&clean.starts_at)
    .bind(&clean.ends_at)
    .bind(clean.status.as_str())
    .bind(clean.priority)
    .execute(&mut *tx)
    .await
    .map_err(map_flash_sale_db_err)?
    .last_insert_rowid();

    for (idx, item) in clean.items.iter().enumerate() {
        let entry_id = entry_map[&item.variant_id];
        sqlx::query(
            "INSERT INTO commerce_flash_sale_items
                (flash_sale_id, entry_id, variant_id, sale_price_minor, quota_total, per_customer_limit, position)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(id)
        .bind(entry_id)
        .bind(item.variant_id)
        .bind(item.sale_price_minor)
        .bind(item.quota_total)
        .bind(item.per_customer_limit)
        .bind(item.position.unwrap_or(idx as i64))
        .execute(&mut *tx)
        .await?;
    }

    let detail = load_flash_sale_detail_in_conn(&mut tx, id)
        .await?
        .ok_or_else(|| ApiError::internal("Không thể đọc lại chiến dịch Flash Sale vừa tạo."))?;
    tx.commit().await?;
    Ok(detail)
}

pub async fn update_flash_sale(
    db: &SqlitePool,
    actor: &SessionContext,
    id: i64,
    expected_version: i64,
    raw_input: FlashSaleInput,
) -> ApiResult<FlashSaleDetailDto> {
    let clean = validate_and_normalize_input(raw_input)?;
    let mut tx = crate::storage::taxonomy::begin_admin_write(db, actor, false).await?;

    let Some(existing_campaign) = sqlx::query(
        "SELECT version, starts_at, ends_at, status FROM commerce_flash_sales WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    else {
        return Err(ApiError::not_found(
            "flash_sale_not_found: Không tìm thấy chiến dịch Flash Sale.",
        ));
    };
    let curr_ver: i64 = existing_campaign.try_get("version")?;
    if curr_ver != expected_version {
        return Err(ApiError::precondition_failed(
            "flash_sale_version_conflict: Phiên bản chiến dịch Flash Sale đã thay đổi. Vui lòng tải lại.",
        ));
    }
    let campaign_window_changed = existing_campaign.try_get::<String, _>("starts_at")?
        != clean.starts_at
        || existing_campaign.try_get::<String, _>("ends_at")? != clean.ends_at
        || existing_campaign.try_get::<String, _>("status")? != clean.status.as_str();

    let entry_map = resolve_variant_entry_map(&mut tx, &clean.items).await?;
    let existing_rows = sqlx::query(
        "SELECT id, variant_id, sale_price_minor, quota_total, quota_sold, per_customer_limit
           FROM commerce_flash_sale_items
          WHERE flash_sale_id = ?",
    )
    .bind(id)
    .fetch_all(&mut *tx)
    .await?;

    struct ExistingItem {
        item_id: i64,
        sale_price_minor: i64,
        quota_total: i64,
        quota_sold: i64,
        per_customer_limit: Option<i64>,
    }
    let mut existing_by_variant: BTreeMap<i64, ExistingItem> = BTreeMap::new();
    for r in existing_rows {
        existing_by_variant.insert(
            r.try_get("variant_id")?,
            ExistingItem {
                item_id: r.try_get("id")?,
                sale_price_minor: r.try_get("sale_price_minor")?,
                quota_total: r.try_get("quota_total")?,
                quota_sold: r.try_get("quota_sold")?,
                per_customer_limit: r.try_get("per_customer_limit")?,
            },
        );
    }

    let now_unix = current_time_secs();
    let incoming_variants: BTreeSet<i64> = clean.items.iter().map(|i| i.variant_id).collect();
    for (old_vid, ex) in &existing_by_variant {
        if !incoming_variants.contains(old_vid) {
            let has_refs: i64 = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM commerce_flash_sale_allocations WHERE flash_sale_item_id = ?)
                     OR EXISTS(SELECT 1 FROM commerce_flash_sale_reservations WHERE flash_sale_item_id = ? AND expires_at > ?)",
            )
            .bind(ex.item_id)
            .bind(ex.item_id)
            .bind(now_unix)
            .fetch_one(&mut *tx)
            .await?;
            if has_refs != 0 {
                return Err(ApiError::conflict(
                    "flash_sale_has_allocations: Không thể xóa biến thể Flash Sale đã phát sinh giữ chỗ hoặc đơn hàng.",
                ));
            }
            sqlx::query("DELETE FROM commerce_flash_sale_items WHERE id = ?")
                .bind(ex.item_id)
                .execute(&mut *tx)
                .await?;
        }
    }

    for (idx, item) in clean.items.iter().enumerate() {
        let entry_id = entry_map[&item.variant_id];
        let pos = item.position.unwrap_or(idx as i64);
        if let Some(ex) = existing_by_variant.get(&item.variant_id) {
            if item.quota_total < ex.quota_sold {
                return Err(ApiError::unprocessable(
                    "invalid_flash_sale_quota: Số lượng suất Flash Sale không được nhỏ hơn số suất đã bán.",
                ));
            }
            let item_changed = campaign_window_changed
                || clean.status != FlashSaleStatus::Active
                || ex.sale_price_minor != item.sale_price_minor
                || ex.quota_total != item.quota_total
                || ex.per_customer_limit != item.per_customer_limit;
            if item_changed {
                sqlx::query(
                    "DELETE FROM commerce_flash_sale_reservations WHERE flash_sale_item_id = ?",
                )
                .bind(ex.item_id)
                .execute(&mut *tx)
                .await?;
            }
            sqlx::query(
                "UPDATE commerce_flash_sale_items
                    SET entry_id = ?, sale_price_minor = ?, quota_total = ?,
                        per_customer_limit = ?, position = ?
                  WHERE id = ?",
            )
            .bind(entry_id)
            .bind(item.sale_price_minor)
            .bind(item.quota_total)
            .bind(item.per_customer_limit)
            .bind(pos)
            .bind(ex.item_id)
            .execute(&mut *tx)
            .await?;
        } else {
            sqlx::query(
                "INSERT INTO commerce_flash_sale_items
                    (flash_sale_id, entry_id, variant_id, sale_price_minor, quota_total, per_customer_limit, position)
                 VALUES (?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(id)
            .bind(entry_id)
            .bind(item.variant_id)
            .bind(item.sale_price_minor)
            .bind(item.quota_total)
            .bind(item.per_customer_limit)
            .bind(pos)
            .execute(&mut *tx)
            .await?;
        }
    }

    sqlx::query(
        "UPDATE commerce_flash_sales
            SET name = ?, slug = ?, starts_at = ?, ends_at = ?, status = ?, priority = ?,
                version = version + 1, updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
          WHERE id = ?",
    )
    .bind(&clean.name)
    .bind(&clean.slug)
    .bind(&clean.starts_at)
    .bind(&clean.ends_at)
    .bind(clean.status.as_str())
    .bind(clean.priority)
    .bind(id)
    .execute(&mut *tx)
    .await
    .map_err(map_flash_sale_db_err)?;

    let detail = load_flash_sale_detail_in_conn(&mut tx, id)
        .await?
        .ok_or_else(|| {
            ApiError::internal("Không thể đọc lại chiến dịch Flash Sale vừa cập nhật.")
        })?;
    tx.commit().await?;
    Ok(detail)
}

pub async fn delete_flash_sale(db: &SqlitePool, actor: &SessionContext, id: i64) -> ApiResult<()> {
    let mut tx = crate::storage::taxonomy::begin_admin_write(db, actor, false).await?;
    let exists: i64 =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM commerce_flash_sales WHERE id = ?)")
            .bind(id)
            .fetch_one(&mut *tx)
            .await?;
    if exists == 0 {
        return Err(ApiError::not_found(
            "flash_sale_not_found: Không tìm thấy chiến dịch Flash Sale.",
        ));
    }
    let now_unix = current_time_secs();
    let has_refs: i64 = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM commerce_flash_sale_allocations WHERE flash_sale_id = ?)
             OR EXISTS(
                 SELECT 1
                   FROM commerce_flash_sale_reservations r
                   JOIN commerce_flash_sale_items fsi ON fsi.id = r.flash_sale_item_id
                  WHERE fsi.flash_sale_id = ? AND r.expires_at > ?
             )",
    )
    .bind(id)
    .bind(id)
    .bind(now_unix)
    .fetch_one(&mut *tx)
    .await?;
    if has_refs != 0 {
        return Err(ApiError::conflict(
            "flash_sale_has_allocations: Không thể xóa chiến dịch Flash Sale đã phát sinh giữ chỗ hoặc đơn hàng.",
        ));
    }
    sqlx::query("DELETE FROM commerce_flash_sales WHERE id = ?")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}
