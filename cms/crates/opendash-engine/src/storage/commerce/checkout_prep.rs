use std::collections::HashSet;

use opendash_core::commerce::{ShippingAddressInput, calculate_cart_totals, render_vietqr_svg};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{SqliteConnection, SqlitePool};

use crate::{
    auth::{current_time_secs, generate_random_token},
    error::{ApiError, ApiResult},
    smtp::CommerceOrderEmailJob,
};

use super::{QuotedShippingRate, load_cart_snapshot_in_conn};

#[derive(Debug, Clone, Serialize)]
pub struct CheckoutReservationDto {
    pub checkout_token: String,
    pub expires_at: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CheckoutInput {
    pub idempotency_key: String,
    #[serde(default)]
    pub checkout_token: Option<String>,
    pub customer_name: String,
    pub customer_phone: String,
    #[serde(default)]
    pub customer_email: Option<String>,
    pub shipping_address: ShippingAddressInput,
    #[serde(default)]
    pub billing_address: Option<ShippingAddressInput>,
    #[serde(default)]
    pub shipping_rate_id: Option<i64>,
    pub payment_method: String,
    #[serde(default)]
    pub customer_note: Option<String>,
    #[serde(default)]
    pub locale: Option<String>,
    #[serde(default)]
    pub expected_total_minor: Option<i64>,
}

#[derive(Debug, Clone)]
pub struct CheckoutShippingOverride {
    pub rate: QuotedShippingRate,
    pub context_digest: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct CheckoutFilterContext {
    pub subtotal_after_discount_minor: i64,
    pub total_weight_grams: i64,
    pub free_shipping_coupon: bool,
    pub requires_shipping: bool,
    pub country_code: String,
    pub quoted_rates: Vec<QuotedShippingRate>,
    pub base_payment_methods: Vec<String>,
    #[serde(skip)]
    pub shipping_context_digest: String,
}

pub(crate) fn compute_shipping_context_digest(
    lines: &[opendash_core::commerce::CartLineInput],
    subtotal_after_discount_minor: i64,
    total_weight_grams: i64,
    free_shipping_coupon: bool,
    coupon_code: Option<&str>,
    country_code: &str,
) -> String {
    use sha2::{Digest, Sha256};

    let mut normalized: Vec<(i64, i64, i64, i64, bool)> = lines
        .iter()
        .map(|l| {
            (
                l.variant_id,
                l.qty,
                l.unit_price_minor,
                l.weight_grams,
                l.requires_shipping,
            )
        })
        .collect();
    normalized.sort_unstable();

    let mut hasher = Sha256::new();
    for (variant_id, qty, unit_price, weight, req_ship) in normalized {
        hasher.update(variant_id.to_le_bytes());
        hasher.update(qty.to_le_bytes());
        hasher.update(unit_price.to_le_bytes());
        hasher.update(weight.to_le_bytes());
        hasher.update([u8::from(req_ship)]);
    }
    hasher.update(b"|");
    hasher.update(subtotal_after_discount_minor.to_le_bytes());
    hasher.update(total_weight_grams.to_le_bytes());
    hasher.update([u8::from(free_shipping_coupon)]);
    let coupon_norm = coupon_code
        .map(|c| c.trim().to_ascii_uppercase())
        .unwrap_or_default();
    hasher.update((coupon_norm.len() as u64).to_le_bytes());
    hasher.update(coupon_norm.as_bytes());
    let cc_norm = country_code.trim().to_ascii_uppercase();
    hasher.update((cc_norm.len() as u64).to_le_bytes());
    hasher.update(cc_norm.as_bytes());

    let digest = hasher.finalize();
    let mut hex = String::with_capacity(64);
    for byte in digest {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{byte:02x}");
    }
    hex
}

#[allow(clippy::too_many_arguments)]
pub(super) fn verify_shipping_override_digest(
    ov: &CheckoutShippingOverride,
    lines: &[opendash_core::commerce::CartLineInput],
    subtotal_after_discount_minor: i64,
    total_weight_grams: i64,
    free_shipping_coupon: bool,
    coupon_code: Option<&str>,
    country_code: &str,
) -> ApiResult<()> {
    let actual = compute_shipping_context_digest(
        lines,
        subtotal_after_discount_minor,
        total_weight_grams,
        free_shipping_coupon,
        coupon_code,
        country_code,
    );
    if actual != ov.context_digest {
        return Err(ApiError::conflict(
            "cart_changed: Giỏ hàng vừa thay đổi trong lúc thanh toán; vui lòng kiểm tra lại phí vận chuyển và thử lại.",
        ));
    }
    Ok(())
}

#[derive(Debug, Clone)]
pub enum CheckoutExecutionOutcome {
    Created {
        order_id: i64,
        order_number: String,
        lookup_token: String,
        redirect_url: String,
        vietqr_svg: Option<String>,
        email_job: Option<CommerceOrderEmailJob>,
        hook_payload: Value,
        low_stock_hooks: Vec<Value>,
        paid_zero_total: bool,
        payment_status: String,
        payment_method: String,
        total_minor: i64,
        currency_code: String,
    },
    Replayed {
        order_id: i64,
        order_number: String,
        fresh_lookup_token: String,
        redirect_url: String,
        vietqr_svg: Option<String>,
        payment_status: String,
        payment_method: String,
        total_minor: i64,
        currency_code: String,
    },
    PriceChanged {
        expected_total_minor: i64,
        updated_total_minor: i64,
        updated_total_formatted: String,
        message: String,
        cart: super::CartView,
    },
}

pub(super) fn build_checkout_email_job(
    order_id: i64,
    order_number: &str,
    customer_name: &str,
    customer_email: Option<&String>,
    payment_method: &str,
    total_formatted: &str,
    item_text_lines: &[String],
    issued_grants: &[(i64, String, String)],
    downloads_claim_url: &str,
    public_origin: &str,
) -> Option<CommerceOrderEmailJob> {
    let origin_base = public_origin.trim_end_matches('/');
    customer_email.map(|to_email| {
        let mut body = format!(
            "Cảm ơn {customer_name} đã đặt đơn hàng {order_number}.\n\nChi tiết sản phẩm:\n{}\n\nTổng thanh toán: {total_formatted}\nPhương thức: {payment_method}",
            item_text_lines.join("\n"),
        );
        if !issued_grants.is_empty() {
            body.push_str("\n\nLiên kết tải sản phẩm số:");
            for (gid, title, tok) in issued_grants {
                body.push_str(&format!("\n- {title}: {origin_base}{downloads_claim_url}?grant={gid}&token={tok}"));
            }
        }
        CommerceOrderEmailJob {
            order_id,
            to_email: to_email.clone(),
            subject: format!("Xác nhận đơn hàng {order_number}"),
            text_body: body,
            html_body: None,
        }
    })
}

pub(super) fn valid_client_token(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let valid = (8..=128).contains(&trimmed.len())
        && trimmed
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'));
    valid.then(|| trimmed.to_owned())
}

pub(super) async fn recompute_product_meta_stock_in_conn(
    conn: &mut SqliteConnection,
    entry_ids: &HashSet<i64>,
) -> ApiResult<()> {
    for &entry_id in entry_ids {
        sqlx::query(
            "UPDATE commerce_product_meta
                SET total_stock = COALESCE((
                        SELECT SUM(CASE WHEN v.track_inventory = 1 THEN v.stock_qty ELSE 0 END)
                          FROM commerce_variants v
                         WHERE v.entry_id = ?
                    ), 0),
                    in_stock = CASE
                        WHEN EXISTS (
                            SELECT 1 FROM commerce_variants v
                             WHERE v.entry_id = ? AND (v.track_inventory = 0 OR v.stock_qty > 0)
                        ) THEN 1 ELSE 0
                    END,
                    updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
              WHERE entry_id = ?",
        )
        .bind(entry_id)
        .bind(entry_id)
        .bind(entry_id)
        .execute(&mut *conn)
        .await?;
    }
    Ok(())
}

pub(super) fn try_render_order_vietqr_svg(
    settings: &opendash_core::commerce::CommerceSettingsV1,
    payment_method: &str,
    currency_code: &str,
    total_minor: i64,
    order_number: &str,
) -> Option<String> {
    if payment_method != "bank_vietqr"
        || !currency_code.eq_ignore_ascii_case("VND")
        || total_minor <= 0
        || settings.payments.bank_bin.trim().is_empty()
        || settings.payments.account_number.trim().is_empty()
    {
        return None;
    }
    let prefix = settings.payments.qr_note_prefix.trim();
    let purpose = if prefix.is_empty() {
        order_number.to_owned()
    } else {
        format!("{prefix} {order_number}")
    };
    render_vietqr_svg(
        currency_code,
        &settings.payments.bank_bin,
        &settings.payments.account_number,
        Some(total_minor),
        &purpose,
    )
    .ok()
    .map(|(_, svg)| svg)
}

pub async fn preview_checkout_filter_context(
    db: &SqlitePool,
    cart_token_hash: Option<&str>,
    country_code: Option<&str>,
    locale: Option<&str>,
) -> ApiResult<Option<CheckoutFilterContext>> {
    let mut conn = db.acquire().await?;
    let effective_locale =
        crate::storage::settings::resolve_requested_locale_in_conn(&mut conn, locale).await?;
    let (settings, _) = crate::storage::settings::get_commerce_settings_in_conn(&mut conn).await?;
    let mut base_payment_methods = Vec::new();
    if settings.payments.cod_enabled {
        base_payment_methods.push("cod".to_owned());
    }
    if settings.payments.bank_transfer_enabled {
        base_payment_methods.push("bank_vietqr".to_owned());
    }
    let Some(th) = cart_token_hash else {
        return Ok(None);
    };
    let Some(state) = load_cart_snapshot_in_conn(&mut conn, th, current_time_secs(), None).await?
    else {
        return Ok(None);
    };
    if state.rows.is_empty() {
        return Ok(None);
    }

    let line_inputs: Vec<opendash_core::commerce::CartLineInput> = state
        .rows
        .iter()
        .map(|r| opendash_core::commerce::CartLineInput {
            variant_id: r.variant_id,
            qty: r.qty,
            unit_price_minor: r.unit_price_minor,
            weight_grams: r.weight_grams,
            taxable: r.taxable,
            requires_shipping: r.requires_shipping,
        })
        .collect();
    let subtotal_raw: i64 = state.rows.iter().fold(0_i64, |acc, r| {
        acc.saturating_add(r.qty.saturating_mul(r.unit_price_minor))
    });
    let valid_disc = if let Some(ref code) = state.coupon_code {
        super::validate_active_discount_in_conn(&mut conn, code, subtotal_raw)
            .await
            .ok()
            .map(|(_, s)| s)
    } else {
        None
    };
    let free_shipping_coupon = valid_disc
        .as_ref()
        .is_some_and(|d| d.kind == opendash_core::commerce::DiscountKind::FreeShipping);
    let calc = calculate_cart_totals(&line_inputs, valid_disc.as_ref(), None, &settings.tax)
        .unwrap_or_else(|_| {
            calculate_cart_totals(&line_inputs, None, None, &settings.tax)
                .expect("valid cart lines")
        });
    let cc = country_code
        .map(|s| s.trim().to_ascii_uppercase())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "VN".to_owned());
    let after_disc = (calc.subtotal_minor - calc.discount_minor).max(0);
    let quoted_rates = super::quote_shipping_rates_in_conn(
        &mut conn,
        &cc,
        after_disc,
        calc.total_weight_grams,
        free_shipping_coupon,
        Some(&effective_locale),
    )
    .await?;

    let shipping_context_digest = compute_shipping_context_digest(
        &line_inputs,
        after_disc,
        calc.total_weight_grams,
        free_shipping_coupon,
        state.coupon_code.as_deref(),
        &cc,
    );

    Ok(Some(CheckoutFilterContext {
        subtotal_after_discount_minor: after_disc,
        total_weight_grams: calc.total_weight_grams,
        free_shipping_coupon,
        requires_shipping: calc.requires_shipping,
        country_code: cc,
        quoted_rates,
        base_payment_methods,
        shipping_context_digest,
    }))
}

pub async fn reserve_checkout_stock(
    db: &SqlitePool,
    cart_token_hash: &str,
    customer_id: Option<i64>,
    existing_checkout_token: Option<&str>,
) -> ApiResult<CheckoutReservationDto> {
    let mut conn = db.acquire().await?;
    sqlx::query("BEGIN IMMEDIATE").execute(&mut *conn).await?;

    let outcome = async {
        let now = current_time_secs();
        sqlx::query("DELETE FROM commerce_inventory_reservations WHERE order_id IS NULL AND expires_at <= ?")
            .bind(now)
            .execute(&mut *conn)
            .await?;

        let (settings, _) = crate::storage::settings::get_commerce_settings_in_conn(&mut conn).await?;
        let token = existing_checkout_token
            .and_then(valid_client_token)
            .unwrap_or_else(generate_random_token);

        let state = load_cart_snapshot_in_conn(&mut conn, cart_token_hash, now, Some(&token))
            .await?
            .ok_or_else(|| ApiError::bad_request("empty_cart: Giỏ hàng trống hoặc đã hết hạn."))?;
        if state.rows.is_empty() {
            return Err(ApiError::bad_request("empty_cart: Giỏ hàng hiện không có sản phẩm nào."));
        }

        sqlx::query(
            "DELETE FROM commerce_inventory_reservations
              WHERE order_id IS NULL
                AND (checkout_token = ? OR cart_token_hash = ?)",
        )
        .bind(&token)
        .bind(cart_token_hash)
        .execute(&mut *conn)
        .await?;

        for row in &state.rows {
            if row.track_inventory && (row.stock_qty - row.active_holds) < row.qty {
                return Err(ApiError::conflict(format!(
                    "out_of_stock: Sản phẩm '{}' ({}) không đủ tồn kho.",
                    row.product_title, row.variant_title
                )));
            }
        }

        let eff_customer_id = customer_id.or(state.customer_id);
        super::flash_sale_checkout::reserve_flash_sale_in_tx(
            &mut conn,
            cart_token_hash,
            &token,
            eff_customer_id,
            &state.rows,
            now,
            settings.checkout.reservation_ttl_secs,
        )
        .await?;

        let expires_at = now + settings.checkout.reservation_ttl_secs.max(60);
        for row in &state.rows {
            if row.track_inventory {
                sqlx::query(
                    "INSERT INTO commerce_inventory_reservations (checkout_token, cart_token_hash, variant_id, qty, expires_at, order_id)
                     VALUES (?, ?, ?, ?, ?, NULL)",
                )
                .bind(&token)
                .bind(cart_token_hash)
                .bind(row.variant_id)
                .bind(row.qty)
                .bind(expires_at)
                .execute(&mut *conn)
                .await?;
            }
        }

        Ok(CheckoutReservationDto { checkout_token: token, expires_at })
    }
    .await;

    match outcome {
        Ok(dto) => {
            sqlx::query("COMMIT").execute(&mut *conn).await?;
            Ok(dto)
        }
        Err(err) => {
            let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
            Err(err)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use opendash_core::commerce::CartLineInput;

    #[test]
    fn shipping_context_digest_is_order_independent_and_tracks_cart_changes() {
        let l1 = CartLineInput {
            variant_id: 1,
            qty: 2,
            unit_price_minor: 100_000,
            weight_grams: 500,
            taxable: true,
            requires_shipping: true,
        };
        let l2 = CartLineInput {
            variant_id: 2,
            qty: 1,
            unit_price_minor: 50_000,
            weight_grams: 200,
            taxable: true,
            requires_shipping: true,
        };
        let base = compute_shipping_context_digest(
            &[l1.clone(), l2.clone()],
            250_000,
            1_200,
            false,
            Some("save10"),
            "vn",
        );
        let reordered = compute_shipping_context_digest(
            &[l2.clone(), l1.clone()],
            250_000,
            1_200,
            false,
            Some("SAVE10"),
            "VN",
        );
        assert_eq!(base, reordered);

        let ov = CheckoutShippingOverride {
            rate: QuotedShippingRate {
                rate_id: 1,
                label: "Standard".into(),
                kind: opendash_core::commerce::ShippingRateKind::Flat,
                amount_minor: 0,
            },
            context_digest: base.clone(),
        };
        assert!(
            verify_shipping_override_digest(
                &ov,
                &[l1.clone(), l2.clone()],
                250_000,
                1_200,
                false,
                Some("SAVE10"),
                "VN"
            )
            .is_ok()
        );
        let err = verify_shipping_override_digest(
            &ov,
            &[l1, l2],
            250_000,
            2_500,
            false,
            Some("SAVE10"),
            "VN",
        )
        .unwrap_err();
        assert_eq!(err.0, axum::http::StatusCode::CONFLICT);
        assert!(err.1.starts_with("cart_changed:"));
    }
}
