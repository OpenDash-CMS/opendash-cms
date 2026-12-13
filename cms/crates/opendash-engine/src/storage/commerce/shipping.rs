use std::collections::{BTreeMap, HashSet};

use opendash_core::commerce::{
    ShippingRateKind, ShippingRateSpec, evaluate_shipping_rate_cost, is_vi_locale,
    localize_default_shipping_label,
};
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
pub struct ShippingRateDto {
    pub id: i64,
    pub zone_id: i64,
    pub label: String,
    pub kind: ShippingRateKind,
    pub amount_minor: i64,
    pub min_subtotal_minor: i64,
    pub min_weight_grams: i64,
    pub max_weight_grams: Option<i64>,
    pub position: i64,
    pub active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShippingZoneDto {
    pub id: i64,
    pub name: String,
    pub countries: Vec<String>,
    pub position: i64,
    pub active: bool,
    pub rates: Vec<ShippingRateDto>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShippingRateInput {
    #[serde(default)]
    pub id: Option<i64>,
    pub label: String,
    pub kind: ShippingRateKind,
    #[serde(default)]
    pub amount_minor: i64,
    #[serde(default)]
    pub min_subtotal_minor: i64,
    #[serde(default)]
    pub min_weight_grams: i64,
    #[serde(default)]
    pub max_weight_grams: Option<i64>,
    #[serde(default = "default_true")]
    pub active: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShippingZoneInput {
    #[serde(default)]
    pub id: Option<i64>,
    pub name: String,
    pub countries: Vec<String>,
    #[serde(default)]
    pub rates: Vec<ShippingRateInput>,
    #[serde(default = "default_true")]
    pub active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuotedShippingRate {
    pub rate_id: i64,
    pub label: String,
    pub kind: ShippingRateKind,
    pub amount_minor: i64,
}

fn validate_zones(raw: &[ShippingZoneInput]) -> ApiResult<Vec<ShippingZoneInput>> {
    if raw.len() > 64 {
        return Err(ApiError::unprocessable(
            "invalid_shipping_zone: Tối đa 64 khu vực giao hàng.",
        ));
    }
    let mut out = Vec::with_capacity(raw.len());
    for z in raw {
        let name = z.name.trim().to_owned();
        if name.is_empty() || name.chars().count() > 120 {
            return Err(ApiError::unprocessable(
                "invalid_shipping_zone: Tên khu vực giao hàng phải từ 1..=120 ký tự.",
            ));
        }
        if z.countries.is_empty() || z.countries.len() > 260 {
            return Err(ApiError::unprocessable(
                "invalid_shipping_zone: Mỗi khu vực phải khai báo ít nhất 1 mã quốc gia hoặc '*'.",
            ));
        }
        let mut seen_cc = HashSet::new();
        let mut clean_cc = Vec::with_capacity(z.countries.len());
        for raw_cc in &z.countries {
            let cc = raw_cc.trim().to_ascii_uppercase();
            let valid = cc == "*" || (cc.len() == 2 && cc.bytes().all(|b| b.is_ascii_uppercase()));
            if !valid {
                return Err(ApiError::unprocessable(
                    "invalid_shipping_zone: Mã quốc gia chỉ nhận ISO 2 ký tự hoặc '*'.",
                ));
            }
            if seen_cc.insert(cc.clone()) {
                clean_cc.push(cc);
            }
        }
        if z.rates.len() > 64 {
            return Err(ApiError::unprocessable(
                "invalid_shipping_zone: Tối đa 64 phương thức giao hàng trên mỗi khu vực.",
            ));
        }
        let mut clean_rates = Vec::with_capacity(z.rates.len());
        for r in &z.rates {
            let label = r.label.trim().to_owned();
            if label.is_empty() || label.chars().count() > 120 {
                return Err(ApiError::unprocessable(
                    "invalid_shipping_zone: Tên phương thức vận chuyển phải từ 1..=120 ký tự.",
                ));
            }
            if r.amount_minor < 0 || r.min_subtotal_minor < 0 || r.min_weight_grams < 0 {
                return Err(ApiError::unprocessable(
                    "invalid_shipping_zone: Phí và ngưỡng vận chuyển không được âm.",
                ));
            }
            if r.max_weight_grams.is_some_and(|m| m < r.min_weight_grams) {
                return Err(ApiError::unprocessable(
                    "invalid_shipping_zone: Trọng lượng tối đa không được nhỏ hơn tối thiểu.",
                ));
            }
            clean_rates.push(ShippingRateInput {
                id: r.id,
                label,
                kind: r.kind,
                amount_minor: r.amount_minor,
                min_subtotal_minor: r.min_subtotal_minor,
                min_weight_grams: r.min_weight_grams,
                max_weight_grams: r.max_weight_grams,
                active: r.active,
            });
        }
        out.push(ShippingZoneInput {
            id: z.id,
            name,
            countries: clean_cc,
            rates: clean_rates,
            active: z.active,
        });
    }
    Ok(out)
}

pub async fn list_shipping_zones_in_conn(
    conn: &mut SqliteConnection,
) -> ApiResult<Vec<ShippingZoneDto>> {
    let zone_rows = sqlx::query(
        "SELECT id, name, countries_json, position, active
           FROM commerce_shipping_zones
          ORDER BY position ASC, id ASC",
    )
    .fetch_all(&mut *conn)
    .await?;

    let rate_rows = sqlx::query(
        "SELECT id, zone_id, label, kind, amount_minor, min_subtotal_minor,
                min_weight_grams, max_weight_grams, position, active
           FROM commerce_shipping_rates
          ORDER BY zone_id ASC, position ASC, id ASC",
    )
    .fetch_all(&mut *conn)
    .await?;

    let mut rates_by_zone: BTreeMap<i64, Vec<ShippingRateDto>> = BTreeMap::new();
    for r in rate_rows {
        let kind_raw: String = r.try_get("kind")?;
        let dto = ShippingRateDto {
            id: r.try_get("id")?,
            zone_id: r.try_get("zone_id")?,
            label: r.try_get("label")?,
            kind: ShippingRateKind::from_db(&kind_raw).map_err(ApiError::internal)?,
            amount_minor: r.try_get("amount_minor")?,
            min_subtotal_minor: r.try_get("min_subtotal_minor")?,
            min_weight_grams: r.try_get("min_weight_grams")?,
            max_weight_grams: r.try_get("max_weight_grams")?,
            position: r.try_get("position")?,
            active: r.try_get::<i64, _>("active")? != 0,
        };
        rates_by_zone.entry(dto.zone_id).or_default().push(dto);
    }

    let mut zones = Vec::with_capacity(zone_rows.len());
    for z in zone_rows {
        let zid: i64 = z.try_get("id")?;
        let countries_raw: String = z.try_get("countries_json")?;
        let countries: Vec<String> = serde_json::from_str(&countries_raw).unwrap_or_default();
        zones.push(ShippingZoneDto {
            id: zid,
            name: z.try_get("name")?,
            countries,
            position: z.try_get("position")?,
            active: z.try_get::<i64, _>("active")? != 0,
            rates: rates_by_zone.remove(&zid).unwrap_or_default(),
        });
    }
    Ok(zones)
}

pub async fn list_shipping_zones(db: &SqlitePool) -> ApiResult<Vec<ShippingZoneDto>> {
    let mut conn = db.acquire().await?;
    list_shipping_zones_in_conn(&mut conn).await
}

pub async fn replace_shipping_zones(
    db: &SqlitePool,
    actor: &SessionContext,
    raw_zones: &[ShippingZoneInput],
) -> ApiResult<Vec<ShippingZoneDto>> {
    let mut tx = crate::storage::taxonomy::begin_admin_write(db, actor, false).await?;
    let updated = replace_shipping_zones_in_tx(&mut tx, raw_zones).await?;
    tx.commit().await?;
    Ok(updated)
}

pub(crate) async fn replace_shipping_zones_in_tx(
    tx: &mut SqliteConnection,
    raw_zones: &[ShippingZoneInput],
) -> ApiResult<Vec<ShippingZoneDto>> {
    let zones = validate_zones(raw_zones)?;

    let existing_zones: HashSet<i64> =
        sqlx::query_scalar::<_, i64>("SELECT id FROM commerce_shipping_zones")
            .fetch_all(&mut *tx)
            .await?
            .into_iter()
            .collect();
    let keep_zones: HashSet<i64> = zones
        .iter()
        .filter_map(|z| z.id.filter(|id| existing_zones.contains(id)))
        .collect();
    for old_id in existing_zones {
        if !keep_zones.contains(&old_id) {
            sqlx::query("DELETE FROM commerce_shipping_zones WHERE id = ?")
                .bind(old_id)
                .execute(&mut *tx)
                .await?;
        }
    }

    for (zpos, zone) in zones.iter().enumerate() {
        let countries_json = serde_json::to_string(&zone.countries)?;
        let zactive = if zone.active { 1_i64 } else { 0_i64 };
        let zone_id = if let Some(zid) = zone.id.filter(|id| keep_zones.contains(id)) {
            sqlx::query(
                "UPDATE commerce_shipping_zones
                    SET name = ?, countries_json = ?, position = ?, active = ?
                  WHERE id = ?",
            )
            .bind(&zone.name)
            .bind(&countries_json)
            .bind(zpos as i64)
            .bind(zactive)
            .bind(zid)
            .execute(&mut *tx)
            .await?;
            zid
        } else {
            sqlx::query(
                "INSERT INTO commerce_shipping_zones (name, countries_json, position, active)
                 VALUES (?, ?, ?, ?)",
            )
            .bind(&zone.name)
            .bind(&countries_json)
            .bind(zpos as i64)
            .bind(zactive)
            .execute(&mut *tx)
            .await?
            .last_insert_rowid()
        };

        let existing_rates: HashSet<i64> = sqlx::query_scalar::<_, i64>(
            "SELECT id FROM commerce_shipping_rates WHERE zone_id = ?",
        )
        .bind(zone_id)
        .fetch_all(&mut *tx)
        .await?
        .into_iter()
        .collect();
        let keep_rates: HashSet<i64> = zone
            .rates
            .iter()
            .filter_map(|r| r.id.filter(|id| existing_rates.contains(id)))
            .collect();
        for old_rid in existing_rates {
            if !keep_rates.contains(&old_rid) {
                sqlx::query("DELETE FROM commerce_shipping_rates WHERE id = ?")
                    .bind(old_rid)
                    .execute(&mut *tx)
                    .await?;
            }
        }

        for (rpos, rate) in zone.rates.iter().enumerate() {
            let ractive = if rate.active { 1_i64 } else { 0_i64 };
            if let Some(rid) = rate.id.filter(|id| keep_rates.contains(id)) {
                sqlx::query(
                    "UPDATE commerce_shipping_rates
                        SET label = ?, kind = ?, amount_minor = ?, min_subtotal_minor = ?,
                            min_weight_grams = ?, max_weight_grams = ?, position = ?, active = ?
                      WHERE id = ? AND zone_id = ?",
                )
                .bind(&rate.label)
                .bind(rate.kind.as_str())
                .bind(rate.amount_minor)
                .bind(rate.min_subtotal_minor)
                .bind(rate.min_weight_grams)
                .bind(rate.max_weight_grams)
                .bind(rpos as i64)
                .bind(ractive)
                .bind(rid)
                .bind(zone_id)
                .execute(&mut *tx)
                .await?;
            } else {
                sqlx::query(
                    "INSERT INTO commerce_shipping_rates
                     (zone_id, label, kind, amount_minor, min_subtotal_minor, min_weight_grams, max_weight_grams, position, active)
                     VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
                )
                .bind(zone_id)
                .bind(&rate.label)
                .bind(rate.kind.as_str())
                .bind(rate.amount_minor)
                .bind(rate.min_subtotal_minor)
                .bind(rate.min_weight_grams)
                .bind(rate.max_weight_grams)
                .bind(rpos as i64)
                .bind(ractive)
                .execute(&mut *tx)
                .await?;
            }
        }
    }

    let updated = list_shipping_zones_in_conn(&mut *tx).await?;
    Ok(updated)
}

pub async fn quote_shipping_rates_in_conn(
    conn: &mut SqliteConnection,
    country_code: &str,
    subtotal_after_discount_minor: i64,
    total_weight_grams: i64,
    free_shipping_coupon: bool,
    locale: Option<&str>,
) -> ApiResult<Vec<QuotedShippingRate>> {
    let effective_locale =
        crate::storage::settings::resolve_requested_locale_in_conn(conn, locale).await?;
    let vi = is_vi_locale(&effective_locale);
    let zones = list_shipping_zones_in_conn(conn).await?;
    let cc = country_code.trim().to_ascii_uppercase();
    let matched_zone = zones
        .iter()
        .find(|z| z.active && !cc.is_empty() && z.countries.iter().any(|c| c == &cc))
        .or_else(|| {
            zones
                .iter()
                .find(|z| z.active && z.countries.iter().any(|c| c == "*"))
        });

    let Some(zone) = matched_zone else {
        return Ok(Vec::new());
    };

    let mut out = Vec::new();
    for rate in zone.rates.iter().filter(|r| r.active) {
        let spec = ShippingRateSpec {
            id: rate.id,
            label: rate.label.clone(),
            kind: rate.kind,
            amount_minor: rate.amount_minor,
            min_subtotal_minor: rate.min_subtotal_minor,
            min_weight_grams: rate.min_weight_grams,
            max_weight_grams: rate.max_weight_grams,
        };
        if let Some(cost) = evaluate_shipping_rate_cost(
            &spec,
            subtotal_after_discount_minor,
            total_weight_grams,
            free_shipping_coupon,
        ) {
            out.push(QuotedShippingRate {
                rate_id: rate.id,
                label: localize_default_shipping_label(&rate.label, vi),
                kind: rate.kind,
                amount_minor: cost,
            });
        }
    }
    Ok(out)
}

#[derive(Debug, Clone, Serialize)]
pub struct ShippingQuoteContext {
    pub requires_shipping: bool,
    pub country_code: String,
    pub subtotal_after_discount_minor: i64,
    pub total_weight_grams: i64,
    pub free_shipping_coupon: bool,
    pub rates: Vec<QuotedShippingRate>,
}

pub async fn quote_cart_shipping(
    db: &SqlitePool,
    cart_token_hash: Option<&str>,
    country_code: Option<&str>,
    locale: Option<&str>,
) -> ApiResult<ShippingQuoteContext> {
    let mut conn = db.acquire().await?;
    let cart =
        super::build_cart_view_in_conn(&mut conn, cart_token_hash, None, country_code).await?;
    let cc = country_code
        .map(|s| s.trim().to_ascii_uppercase())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "VN".to_owned());
    let after_disc = (cart.subtotal_minor - cart.discount_minor).max(0);
    let free_ship = if let Some(ref code) = cart.coupon_code {
        super::validate_active_discount_in_conn(&mut conn, code, cart.subtotal_minor)
            .await
            .ok()
            .is_some_and(|(_, d)| d.kind == opendash_core::commerce::DiscountKind::FreeShipping)
    } else {
        false
    };
    let rates = quote_shipping_rates_in_conn(
        &mut conn,
        &cc,
        after_disc,
        cart.total_weight_grams,
        free_ship,
        locale,
    )
    .await?;
    Ok(ShippingQuoteContext {
        requires_shipping: cart.requires_shipping,
        country_code: cc,
        subtotal_after_discount_minor: after_disc,
        total_weight_grams: cart.total_weight_grams,
        free_shipping_coupon: free_ship,
        rates,
    })
}
