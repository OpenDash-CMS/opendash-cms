use std::str::FromStr;

use opendash_core::commerce::{DiscountKind, DiscountSpec};
use serde::{Deserialize, Serialize};
use sqlx::{Row, SqliteConnection, SqlitePool};

use crate::{
    auth::SessionContext,
    error::{ApiError, ApiResult},
};

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscountDto {
    pub id: i64,
    pub code: String,
    pub kind: DiscountKind,
    pub value_minor: i64,
    pub min_subtotal_minor: i64,
    pub max_uses: Option<i64>,
    pub used_count: i64,
    pub starts_at: Option<String>,
    pub ends_at: Option<String>,
    pub active: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DiscountInput {
    pub code: String,
    pub kind: DiscountKind,
    #[serde(default)]
    pub value_minor: i64,
    #[serde(default)]
    pub min_subtotal_minor: i64,
    #[serde(default)]
    pub max_uses: Option<i64>,
    #[serde(default)]
    pub starts_at: Option<String>,
    #[serde(default)]
    pub ends_at: Option<String>,
    #[serde(default = "default_true")]
    pub active: bool,
}

fn normalize_optional_timestamp(
    raw: Option<String>,
    end_of_day: bool,
) -> ApiResult<Option<String>> {
    let Some(trimmed) = raw.as_deref().map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    let expanded;
    let candidate = if trimmed.len() == 10
        && trimmed.as_bytes().get(4) == Some(&b'-')
        && trimmed.as_bytes().get(7) == Some(&b'-')
    {
        expanded = format!(
            "{trimmed}{}",
            if end_of_day {
                "T23:59:59Z"
            } else {
                "T00:00:00Z"
            }
        );
        expanded.as_str()
    } else {
        trimmed
    };
    let ts = jiff::Timestamp::from_str(candidate).map_err(|_| {
        ApiError::unprocessable("Định dạng thời gian hiệu lực mã giảm giá không hợp lệ.")
    })?;
    Ok(Some(ts.to_string()))
}

fn normalize_discount_input(mut input: DiscountInput) -> ApiResult<DiscountInput> {
    let code = input.code.trim().to_ascii_uppercase();
    if code.is_empty()
        || code.len() > 64
        || !code
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err(ApiError::unprocessable(
            "Mã giảm giá phải gồm 1..=64 ký tự ASCII chữ, số, '-' hoặc '_'.",
        ));
    }
    input.code = code;

    match input.kind {
        DiscountKind::Percentage => {
            if !(1..=10_000).contains(&input.value_minor) {
                return Err(ApiError::unprocessable(
                    "Mã giảm phần trăm phải nằm trong 1..=10000 bps (0.01%..=100%).",
                ));
            }
        }
        DiscountKind::FixedAmount => {
            if input.value_minor < 1 {
                return Err(ApiError::unprocessable(
                    "Giá trị giảm cố định phải lớn hơn 0.",
                ));
            }
        }
        DiscountKind::FreeShipping => {
            if input.value_minor < 0 {
                return Err(ApiError::unprocessable(
                    "Giá trị mã miễn phí vận chuyển không được âm.",
                ));
            }
            input.value_minor = 0;
        }
    }
    if input.min_subtotal_minor < 0 {
        return Err(ApiError::unprocessable(
            "Giá trị đơn tối thiểu không được âm.",
        ));
    }
    if input.max_uses.is_some_and(|m| m <= 0) {
        return Err(ApiError::unprocessable(
            "Giới hạn lượt dùng phải lớn hơn 0.",
        ));
    }
    input.starts_at = normalize_optional_timestamp(input.starts_at, false)?;
    input.ends_at = normalize_optional_timestamp(input.ends_at, true)?;
    if let (Some(start), Some(end)) = (&input.starts_at, &input.ends_at)
        && let (Ok(ts_start), Ok(ts_end)) = (
            jiff::Timestamp::from_str(start),
            jiff::Timestamp::from_str(end),
        )
        && ts_end < ts_start
    {
        return Err(ApiError::unprocessable(
            "Thời điểm kết thúc mã giảm giá không được trước thời điểm bắt đầu.",
        ));
    }
    Ok(input)
}

fn map_discount_row(row: &sqlx::sqlite::SqliteRow) -> ApiResult<DiscountDto> {
    let kind_raw: String = row.try_get("kind")?;
    Ok(DiscountDto {
        id: row.try_get("id")?,
        code: row.try_get("code")?,
        kind: DiscountKind::from_db(&kind_raw).map_err(ApiError::internal)?,
        value_minor: row.try_get("value_minor")?,
        min_subtotal_minor: row.try_get("min_subtotal_minor")?,
        max_uses: row.try_get("max_uses")?,
        used_count: row.try_get("used_count")?,
        starts_at: row.try_get("starts_at")?,
        ends_at: row.try_get("ends_at")?,
        active: row.try_get::<i64, _>("active")? != 0,
    })
}

fn map_discount_db_err(err: sqlx::Error) -> ApiError {
    if let sqlx::Error::Database(ref db_err) = err
        && db_err.is_unique_violation()
    {
        return ApiError::conflict("duplicate_discount_code: Mã giảm giá đã tồn tại.");
    }
    ApiError::from(err)
}

pub async fn list_discounts(db: &SqlitePool) -> ApiResult<Vec<DiscountDto>> {
    let rows = sqlx::query(
        "SELECT id, code, kind, value_minor, min_subtotal_minor, max_uses, used_count, starts_at, ends_at, active
           FROM commerce_discounts
          ORDER BY id DESC",
    )
    .fetch_all(db)
    .await?;
    rows.iter().map(map_discount_row).collect()
}

pub async fn create_discount(
    db: &SqlitePool,
    actor: &SessionContext,
    raw_input: DiscountInput,
) -> ApiResult<DiscountDto> {
    let input = normalize_discount_input(raw_input)?;
    let mut tx = crate::storage::taxonomy::begin_admin_write(db, actor, false).await?;
    let id = sqlx::query(
        "INSERT INTO commerce_discounts
         (code, kind, value_minor, min_subtotal_minor, max_uses, starts_at, ends_at, active)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&input.code)
    .bind(input.kind.as_str())
    .bind(input.value_minor)
    .bind(input.min_subtotal_minor)
    .bind(input.max_uses)
    .bind(&input.starts_at)
    .bind(&input.ends_at)
    .bind(if input.active { 1_i64 } else { 0_i64 })
    .execute(&mut *tx)
    .await
    .map_err(map_discount_db_err)?
    .last_insert_rowid();

    let row = sqlx::query(
        "SELECT id, code, kind, value_minor, min_subtotal_minor, max_uses, used_count, starts_at, ends_at, active
           FROM commerce_discounts WHERE id = ?",
    )
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
    let dto = map_discount_row(&row)?;
    tx.commit().await?;
    Ok(dto)
}

pub(crate) async fn upsert_discount_in_tx(
    tx: &mut SqliteConnection,
    raw_input: DiscountInput,
) -> ApiResult<DiscountDto> {
    let input = normalize_discount_input(raw_input)?;
    let id = sqlx::query_scalar::<_, i64>(
        "INSERT INTO commerce_discounts
         (code, kind, value_minor, min_subtotal_minor, max_uses, starts_at, ends_at, active)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?)
         ON CONFLICT(code) DO UPDATE SET
           kind = excluded.kind,
           value_minor = excluded.value_minor,
           min_subtotal_minor = excluded.min_subtotal_minor,
           max_uses = excluded.max_uses,
           starts_at = excluded.starts_at,
           ends_at = excluded.ends_at,
           active = excluded.active
         RETURNING id",
    )
    .bind(&input.code)
    .bind(input.kind.as_str())
    .bind(input.value_minor)
    .bind(input.min_subtotal_minor)
    .bind(input.max_uses)
    .bind(&input.starts_at)
    .bind(&input.ends_at)
    .bind(if input.active { 1_i64 } else { 0_i64 })
    .fetch_one(&mut *tx)
    .await
    .map_err(map_discount_db_err)?;

    let row = sqlx::query(
        "SELECT id, code, kind, value_minor, min_subtotal_minor, max_uses, used_count, starts_at, ends_at, active
           FROM commerce_discounts WHERE id = ?",
    )
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
    map_discount_row(&row)
}

pub async fn update_discount(
    db: &SqlitePool,
    actor: &SessionContext,
    id: i64,
    raw_input: DiscountInput,
) -> ApiResult<DiscountDto> {
    let input = normalize_discount_input(raw_input)?;
    let mut tx = crate::storage::taxonomy::begin_admin_write(db, actor, false).await?;
    let res = sqlx::query(
        "UPDATE commerce_discounts
            SET code = ?, kind = ?, value_minor = ?, min_subtotal_minor = ?, max_uses = ?,
                starts_at = ?, ends_at = ?, active = ?
          WHERE id = ?",
    )
    .bind(&input.code)
    .bind(input.kind.as_str())
    .bind(input.value_minor)
    .bind(input.min_subtotal_minor)
    .bind(input.max_uses)
    .bind(&input.starts_at)
    .bind(&input.ends_at)
    .bind(if input.active { 1_i64 } else { 0_i64 })
    .bind(id)
    .execute(&mut *tx)
    .await
    .map_err(map_discount_db_err)?;
    if res.rows_affected() == 0 {
        return Err(ApiError::not_found("Không tìm thấy mã giảm giá."));
    }
    let row = sqlx::query(
        "SELECT id, code, kind, value_minor, min_subtotal_minor, max_uses, used_count, starts_at, ends_at, active
           FROM commerce_discounts WHERE id = ?",
    )
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
    let dto = map_discount_row(&row)?;
    tx.commit().await?;
    Ok(dto)
}

pub async fn delete_discount(db: &SqlitePool, actor: &SessionContext, id: i64) -> ApiResult<()> {
    let mut tx = crate::storage::taxonomy::begin_admin_write(db, actor, false).await?;
    let res = sqlx::query("DELETE FROM commerce_discounts WHERE id = ?")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    if res.rows_affected() == 0 {
        return Err(ApiError::not_found("Không tìm thấy mã giảm giá."));
    }
    tx.commit().await?;
    Ok(())
}

pub async fn validate_active_discount_in_conn(
    conn: &mut SqliteConnection,
    raw_code: &str,
    subtotal_minor: i64,
) -> ApiResult<(i64, DiscountSpec)> {
    let code = raw_code.trim();
    if code.is_empty() {
        return Err(ApiError::unprocessable(
            "invalid_coupon: Mã giảm giá không được để trống.",
        ));
    }
    let row = sqlx::query(
        "SELECT id, code, kind, value_minor, min_subtotal_minor, max_uses, used_count, starts_at, ends_at, active
           FROM commerce_discounts
          WHERE code = ?",
    )
    .bind(code)
    .fetch_optional(&mut *conn)
    .await?
    .ok_or_else(|| ApiError::unprocessable("invalid_coupon: Mã giảm giá không tồn tại."))?;

    let dto = map_discount_row(&row)?;
    if !dto.active {
        return Err(ApiError::unprocessable(
            "invalid_coupon: Mã giảm giá đang tạm ngưng.",
        ));
    }
    let now = jiff::Timestamp::now();
    if let Some(ref s) = dto.starts_at
        && jiff::Timestamp::from_str(s).is_ok_and(|ts| now < ts)
    {
        return Err(ApiError::unprocessable(
            "invalid_coupon: Mã giảm giá chưa đến thời gian áp dụng.",
        ));
    }
    if let Some(ref e) = dto.ends_at
        && jiff::Timestamp::from_str(e).is_ok_and(|ts| now > ts)
    {
        return Err(ApiError::unprocessable(
            "invalid_coupon: Mã giảm giá đã hết hạn.",
        ));
    }
    if dto.max_uses.is_some_and(|max| dto.used_count >= max) {
        return Err(ApiError::unprocessable(
            "invalid_coupon: Mã giảm giá đã hết lượt sử dụng.",
        ));
    }
    if subtotal_minor < dto.min_subtotal_minor {
        return Err(ApiError::unprocessable(
            "invalid_coupon: Giá trị đơn hàng chưa đạt mức tối thiểu để dùng mã giảm giá.",
        ));
    }

    Ok((
        dto.id,
        DiscountSpec {
            code: dto.code,
            kind: dto.kind,
            value_minor: dto.value_minor,
            min_subtotal_minor: dto.min_subtotal_minor,
        },
    ))
}
