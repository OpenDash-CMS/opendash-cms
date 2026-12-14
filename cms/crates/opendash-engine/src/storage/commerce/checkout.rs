use std::collections::{BTreeMap, HashSet};

use opendash_core::commerce::{
    CartLineInput, DiscountKind, ShippingRateKind, ShippingRateSpec, calculate_cart_totals,
    format_money,
};
use serde_json::json;
use sqlx::{Row, SqlitePool};

use crate::{
    auth::{current_time_secs, generate_random_token, hash_token},
    error::{ApiError, ApiResult},
    smtp::CommerceOrderEmailJob,
};

use super::{
    CheckoutExecutionOutcome, CheckoutInput, QuotedShippingRate, load_cart_snapshot_in_conn,
    recompute_product_meta_stock_in_conn, try_render_order_vietqr_svg, valid_client_token,
};

struct ValidatedCheckoutArgs {
    idempotency_scope_hash: String,
    checkout_payload_hash: String,
    customer_name: String,
    customer_phone: String,
    customer_email: Option<String>,
    shipping_address: opendash_core::commerce::ShippingAddressInput,
    shipping_address_json: String,
    billing_address_json: Option<String>,
    country_code: String,
    shipping_rate_id: Option<i64>,
    payment_method: String,
    customer_note: Option<String>,
    checkout_token: Option<String>,
}

fn prepare_checkout_args(
    cart_token_hash: Option<&str>,
    customer_id: Option<i64>,
    mut input: CheckoutInput,
) -> ApiResult<ValidatedCheckoutArgs> {
    let idemp_key = input.idempotency_key.trim().to_owned();
    if !(8..=128).contains(&idemp_key.len())
        || idemp_key
            .bytes()
            .any(|b| b.is_ascii_control() || b.is_ascii_whitespace())
    {
        return Err(ApiError::unprocessable(
            "idempotency_key phải gồm 8..=128 ký tự ASCII không chứa khoảng trắng.",
        ));
    }

    let customer_name = input.customer_name.trim().to_owned();
    if customer_name.is_empty() || customer_name.chars().count() > 120 {
        return Err(ApiError::unprocessable(
            "Tên khách hàng phải từ 1..=120 ký tự.",
        ));
    }
    let customer_phone = opendash_core::commerce::normalize_phone(&input.customer_phone)
        .map_err(ApiError::unprocessable)?;
    let customer_email = match input
        .customer_email
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(em) => Some(
            crate::storage::customers::normalize_and_validate_email(em)
                .map_err(ApiError::unprocessable)?,
        ),
        None => None,
    };
    input
        .shipping_address
        .normalize_optional_for_checkout(&customer_name, &customer_phone)
        .map_err(ApiError::unprocessable)?;
    if let Some(ref mut billing) = input.billing_address {
        billing
            .normalize_and_validate(&customer_name, &customer_phone)
            .map_err(ApiError::unprocessable)?;
    }
    let customer_note = input
        .customer_note
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    if customer_note
        .as_ref()
        .is_some_and(|n| n.chars().count() > 1000)
    {
        return Err(ApiError::unprocessable(
            "Ghi chú đơn hàng tối đa 1000 ký tự.",
        ));
    }
    let payment_method = input.payment_method.trim().to_owned();
    let checkout_token = input.checkout_token.as_deref().and_then(valid_client_token);
    let scope_seed = cart_token_hash.unwrap_or("no_cart");
    let idempotency_scope_hash = hash_token(&format!("{scope_seed}:{idemp_key}"));
    let shipping_address_json = serde_json::to_string(&input.shipping_address)?;
    let billing_address_json = input
        .billing_address
        .as_ref()
        .map(serde_json::to_string)
        .transpose()?;
    let payload_canon = json!({
        "customer_id": customer_id,
        "customer_name": &customer_name,
        "customer_phone": &customer_phone,
        "customer_email": &customer_email,
        "shipping_address": &input.shipping_address,
        "billing_address": &input.billing_address,
        "shipping_rate_id": input.shipping_rate_id,
        "payment_method": &payment_method,
        "customer_note": &customer_note,
    });
    let checkout_payload_hash = hash_token(&serde_json::to_string(&payload_canon)?);

    let country_code = input.shipping_address.country_code.clone();
    Ok(ValidatedCheckoutArgs {
        idempotency_scope_hash,
        checkout_payload_hash,
        customer_name,
        customer_phone,
        customer_email,
        shipping_address: input.shipping_address,
        shipping_address_json,
        billing_address_json,
        country_code,
        shipping_rate_id: input.shipping_rate_id,
        payment_method,
        customer_note,
        checkout_token,
    })
}

#[allow(clippy::too_many_arguments)]
pub async fn execute_checkout(
    db: &SqlitePool,
    cart_token_hash: Option<&str>,
    customer_id: Option<i64>,
    locale: Option<&str>,
    input: CheckoutInput,
    shipping_override: Option<QuotedShippingRate>,
    allowed_payment_methods: Option<&[String]>,
    public_origin: &str,
) -> ApiResult<CheckoutExecutionOutcome> {
    let args = prepare_checkout_args(cart_token_hash, customer_id, input)?;
    let mut conn = db.acquire().await?;
    sqlx::query("BEGIN IMMEDIATE").execute(&mut *conn).await?;

    let outcome = async {
        let now = current_time_secs();
        let (settings, _) =
            crate::storage::settings::get_commerce_settings_in_conn(&mut conn).await?;
        let effective_locale =
            crate::storage::settings::resolve_requested_locale_in_conn(&mut conn, locale).await?;

        if let Some(existing) = sqlx::query(
            "SELECT id, order_number, locale, checkout_payload_hash, payment_method, payment_status, currency_code, total_minor,
                    (strftime('%s', 'now') - strftime('%s', created_at)) AS age_secs
               FROM commerce_orders
              WHERE idempotency_scope_hash = ?",
        )
        .bind(&args.idempotency_scope_hash)
        .fetch_optional(&mut *conn)
        .await?
        {
            let age_secs: i64 = existing.try_get("age_secs")?;
            let prev_hash: String = existing.try_get("checkout_payload_hash")?;
            if age_secs > 900 || prev_hash != args.checkout_payload_hash {
                return Err(ApiError::conflict(
                    "idempotency_conflict: Khóa giao dịch đã được sử dụng với dữ liệu hoặc thời hạn khác.",
                ));
            }
            let order_id: i64 = existing.try_get("id")?;
            let order_number: String = existing.try_get("order_number")?;
            let order_locale: String = existing.try_get("locale")?;
            let pm: String = existing.try_get("payment_method")?;
            let payment_status: String = existing.try_get("payment_status")?;
            let curr_code: String = existing.try_get("currency_code")?;
            let total_minor: i64 = existing.try_get("total_minor")?;
            let fresh_lookup_token = generate_random_token();
            sqlx::query(
                "UPDATE commerce_orders SET public_lookup_token_hash = ?, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = ?",
            )
            .bind(hash_token(&fresh_lookup_token))
            .bind(order_id)
            .execute(&mut *conn)
            .await?;

            let order_received_url = crate::storage::settings::resolve_order_storefront_url_in_conn(
                &mut conn,
                &order_locale,
                opendash_core::commerce::StorefrontSlugRole::OrderReceived,
            )
            .await?;

            return Ok(CheckoutExecutionOutcome::Replayed {
                order_id,
                vietqr_svg: try_render_order_vietqr_svg(&settings, &pm, &curr_code, total_minor, &order_number),
                redirect_url: format!("{order_received_url}?order={order_number}"),
                order_number,
                fresh_lookup_token,
                payment_status,
                payment_method: pm,
                total_minor,
                currency_code: curr_code,
            });
        }

        if settings.checkout.require_email && args.customer_email.is_none() {
            return Err(ApiError::unprocessable("Cửa hàng yêu cầu nhập email khi đặt hàng."));
        }
        if !settings.checkout.allow_guest_checkout && customer_id.is_none() {
            return Err(ApiError::unauthorized("Vui lòng đăng nhập tài khoản khách hàng để đặt hàng."));
        }
        let pm_ok = match args.payment_method.as_str() {
            "cod" => settings.payments.cod_enabled,
            "bank_vietqr" => settings.payments.bank_transfer_enabled,
            _ => false,
        };
        if !pm_ok || !allowed_payment_methods.is_none_or(|a| a.iter().any(|m| m == &args.payment_method)) {
            return Err(ApiError::unprocessable("Phương thức thanh toán không hợp lệ hoặc đang bị tắt."));
        }

        let th = cart_token_hash
            .ok_or_else(|| ApiError::bad_request("empty_cart: Không tìm thấy giỏ hàng để thanh toán."))?;

        sqlx::query("DELETE FROM commerce_inventory_reservations WHERE order_id IS NULL AND expires_at <= ?")
            .bind(now)
            .execute(&mut *conn)
            .await?;
        if let Some(ref tok) = args.checkout_token {
            sqlx::query("DELETE FROM commerce_inventory_reservations WHERE checkout_token = ? AND order_id IS NULL")
                .bind(tok)
                .execute(&mut *conn)
                .await?;
        }

        let state = load_cart_snapshot_in_conn(&mut conn, th, now, None)
            .await?
            .ok_or_else(|| ApiError::bad_request("empty_cart: Giỏ hàng trống hoặc đã hết hạn."))?;
        if state.rows.is_empty() {
            return Err(ApiError::bad_request("empty_cart: Giỏ hàng hiện không có sản phẩm nào."));
        }
        if state.currency_code != settings.currency.code {
            return Err(ApiError::conflict("currency_mismatch: Tiền tệ cửa hàng đã thay đổi; vui lòng tải lại giỏ hàng."));
        }

        let line_inputs: Vec<CartLineInput> = state
            .rows
            .iter()
            .map(|r| CartLineInput {
                variant_id: r.variant_id,
                qty: r.qty,
                unit_price_minor: r.unit_price_minor,
                weight_grams: r.weight_grams,
                taxable: r.taxable,
                requires_shipping: r.requires_shipping,
            })
            .collect();
        let subtotal_raw: i64 = state
            .rows
            .iter()
            .fold(0_i64, |acc, r| acc.saturating_add(r.qty.saturating_mul(r.unit_price_minor)));

        let coupon_resolved = if let Some(ref code) = state.coupon_code {
            Some(super::validate_active_discount_in_conn(&mut conn, code, subtotal_raw).await?)
        } else {
            None
        };
        if let Some((disc_id, _)) = coupon_resolved {
            let upd = sqlx::query(
                "UPDATE commerce_discounts SET used_count = used_count + 1
                  WHERE id = ? AND (max_uses IS NULL OR used_count < max_uses)",
            )
            .bind(disc_id)
            .execute(&mut *conn)
            .await?;
            if upd.rows_affected() != 1 {
                return Err(ApiError::unprocessable("invalid_coupon: Mã giảm giá vừa hết lượt sử dụng."));
            }
        }

        let pre_calc = calculate_cart_totals(&line_inputs, coupon_resolved.as_ref().map(|(_, s)| s), None, &settings.tax)
            .map_err(ApiError::unprocessable)?;
        if pre_calc.requires_shipping {
            args.shipping_address
                .require_physical_fields()
                .map_err(ApiError::unprocessable)?;
        }
        let vi = opendash_core::commerce::is_vi_locale(&effective_locale);
        let free_ship = coupon_resolved.as_ref().is_some_and(|(_, d)| d.kind == DiscountKind::FreeShipping);
        let (selected_rate_spec, shipping_label) = if !pre_calc.requires_shipping {
            (
                None,
                opendash_core::commerce::localize_default_shipping_label(
                    "Digital / No shipping",
                    vi,
                ),
            )
        } else if let Some(ov) = shipping_override {
            let lbl = opendash_core::commerce::localize_default_shipping_label(&ov.label, vi);
            (
                Some(ShippingRateSpec {
                    id: ov.rate_id,
                    label: lbl.clone(),
                    kind: ShippingRateKind::Flat,
                    amount_minor: ov.amount_minor.max(0),
                    min_subtotal_minor: 0,
                    min_weight_grams: 0,
                    max_weight_grams: None,
                }),
                lbl,
            )
        } else {
            let after_disc = (pre_calc.subtotal_minor - pre_calc.discount_minor).max(0);
            let quoted = super::quote_shipping_rates_in_conn(
                &mut conn,
                &args.country_code,
                after_disc,
                pre_calc.total_weight_grams,
                free_ship,
                Some(&effective_locale),
            )
            .await?;
            let chosen = if let Some(rid) = args.shipping_rate_id {
                quoted.into_iter().find(|r| r.rate_id == rid)
            } else if quoted.len() == 1 {
                quoted.into_iter().next()
            } else {
                None
            }
            .ok_or_else(|| ApiError::unprocessable("invalid_shipping_rate: Vui lòng chọn phương thức giao hàng hợp lệ."))?;
            let lbl = opendash_core::commerce::localize_default_shipping_label(&chosen.label, vi);
            (
                Some(ShippingRateSpec {
                    id: chosen.rate_id,
                    label: lbl.clone(),
                    kind: ShippingRateKind::Flat,
                    amount_minor: chosen.amount_minor.max(0),
                    min_subtotal_minor: 0,
                    min_weight_grams: 0,
                    max_weight_grams: None,
                }),
                lbl,
            )
        };

        let calc = calculate_cart_totals(
            &line_inputs,
            coupon_resolved.as_ref().map(|(_, s)| s),
            selected_rate_spec.as_ref(),
            &settings.tax,
        )
        .map_err(ApiError::unprocessable)?;

        let mut affected_entries = HashSet::new();
        let mut sales_deltas = BTreeMap::new();
        for row in &state.rows {
            affected_entries.insert(row.entry_id);
            *sales_deltas.entry(row.entry_id).or_insert(0) += row.qty;
            if row.track_inventory {
                if (row.stock_qty - row.active_holds) < row.qty {
                    return Err(ApiError::conflict(format!(
                        "out_of_stock: Sản phẩm '{}' ({}) vừa hết hàng hoặc đang được giữ cho đơn khác.",
                        row.product_title, row.variant_title
                    )));
                }
                let dec = sqlx::query("UPDATE commerce_variants SET stock_qty = stock_qty - ?, version = version + 1 WHERE id = ? AND stock_qty >= ?")
                    .bind(row.qty)
                    .bind(row.variant_id)
                    .bind(row.qty)
                    .execute(&mut *conn)
                    .await?;
                if dec.rows_affected() != 1 {
                    return Err(ApiError::conflict("out_of_stock: Tồn kho thay đổi đồng thời; không thể chốt đơn."));
                }
            }
        }
        recompute_product_meta_stock_in_conn(&mut conn, &affected_entries, &sales_deltas).await?;

        let order_number = crate::storage::settings::next_commerce_order_number_in_tx(&mut conn, &settings.checkout.order_prefix).await?;
        let lookup_token = generate_random_token();
        let payment_status = if calc.total_minor == 0 { "paid" } else if args.payment_method == "bank_vietqr" { "pending" } else { "unpaid" };
        let effective_customer_id = customer_id.or(state.customer_id);
        let coupon_applied = coupon_resolved.as_ref().map(|(_, d)| d.code.as_str());

        let order_id = sqlx::query(
            "INSERT INTO commerce_orders (
                order_number, public_lookup_token_hash, idempotency_scope_hash, checkout_payload_hash,
                locale, customer_id, customer_email, customer_phone, customer_name,
                shipping_address_json, billing_address_json, currency_code,
                subtotal_minor, discount_minor, shipping_minor, tax_minor, total_minor,
                coupon_code, shipping_method_label, payment_method, payment_status, fulfillment_status, customer_note
             ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 'unfulfilled', ?)",
        )
        .bind(&order_number)
        .bind(hash_token(&lookup_token))
        .bind(&args.idempotency_scope_hash)
        .bind(&args.checkout_payload_hash)
        .bind(&effective_locale)
        .bind(effective_customer_id)
        .bind(&args.customer_email)
        .bind(&args.customer_phone)
        .bind(&args.customer_name)
        .bind(&args.shipping_address_json)
        .bind(&args.billing_address_json)
        .bind(&settings.currency.code)
        .bind(calc.subtotal_minor)
        .bind(calc.discount_minor)
        .bind(calc.shipping_minor)
        .bind(calc.tax_minor)
        .bind(calc.total_minor)
        .bind(coupon_applied)
        .bind(&shipping_label)
        .bind(&args.payment_method)
        .bind(payment_status)
        .bind(&args.customer_note)
        .execute(&mut *conn)
        .await?
        .last_insert_rowid();

        let mut hook_items = Vec::with_capacity(state.rows.len());
        let mut item_text_lines = Vec::with_capacity(state.rows.len());
        for (row, cl) in state.rows.iter().zip(calc.lines.iter()) {
            sqlx::query(
                "INSERT INTO commerce_order_items (
                    order_id, entry_id, variant_id, product_title_snapshot, variant_title_snapshot,
                    sku_snapshot, image_media_id_snapshot, qty, unit_price_minor,
                    line_discount_minor, line_tax_minor, line_total_minor, requires_shipping_snapshot
                 ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(order_id)
            .bind(row.entry_id)
            .bind(row.variant_id)
            .bind(&row.product_title)
            .bind(&row.variant_title)
            .bind(&row.sku)
            .bind(&row.image_media_id)
            .bind(row.qty)
            .bind(row.unit_price_minor)
            .bind(cl.line_discount_minor)
            .bind(cl.line_tax_minor)
            .bind(cl.line_total_minor)
            .bind(i64::from(row.requires_shipping))
            .execute(&mut *conn)
            .await?;
            if row.track_inventory {
                sqlx::query(
                    "INSERT INTO commerce_inventory_ledger (variant_id, order_id, delta_qty, reason, actor_label)
                     VALUES (?, ?, ?, 'checkout', ?)",
                )
                .bind(row.variant_id)
                .bind(order_id)
                .bind(-row.qty)
                .bind(&order_number)
                .execute(&mut *conn)
                .await?;
            }
            hook_items.push(json!({
                "entry_id": row.entry_id,
                "variant_id": row.variant_id,
                "sku": row.sku,
                "product_title": row.product_title,
                "variant_title": row.variant_title,
                "qty": row.qty,
                "unit_price_minor": row.unit_price_minor,
                "line_total_minor": cl.line_total_minor,
            }));
            item_text_lines.push(format!(
                "- {} ({}) x{} = {}",
                row.product_title, row.variant_title, row.qty, format_money(cl.line_total_minor, &settings.currency)
            ));
        }

        let pay_rec = if payment_status == "paid" { "succeeded" } else { "pending" };
        sqlx::query("INSERT INTO commerce_payments (order_id, gateway_id, external_tx_id, amount_minor, status, raw_meta_json) VALUES (?, ?, NULL, ?, ?, NULL)")
            .bind(order_id)
            .bind(&args.payment_method)
            .bind(calc.total_minor)
            .bind(pay_rec)
            .execute(&mut *conn)
            .await?;

        let actor_kind = if effective_customer_id.is_some() { "customer" } else { "system" };
        sqlx::query("INSERT INTO commerce_order_events (order_id, actor_kind, actor_label, event_type, message, meta_json) VALUES (?, ?, ?, 'order_created', 'Đơn hàng mới được tạo.', NULL)")
            .bind(order_id)
            .bind(actor_kind)
            .bind(&args.customer_name)
            .execute(&mut *conn)
            .await?;

        sqlx::query("DELETE FROM commerce_carts WHERE id = ?")
            .bind(state.cart_id)
            .execute(&mut *conn)
            .await?;

        let (final_fulfillment, issued_grants, paid_zero_total) = if calc.total_minor == 0 {
            let (auto_dl, grants) =
                super::issue_digital_grants_and_deliver_in_tx(&mut conn, order_id).await?;
            (if auto_dl { "delivered" } else { "unfulfilled" }, grants, true)
        } else {
            ("unfulfilled", Vec::new(), false)
        };

        let vietqr_svg = try_render_order_vietqr_svg(&settings, &args.payment_method, &settings.currency.code, calc.total_minor, &order_number);
        let order_received_url = crate::storage::settings::resolve_order_storefront_url_in_conn(
            &mut conn,
            &effective_locale,
            opendash_core::commerce::StorefrontSlugRole::OrderReceived,
        )
        .await?;
        let downloads_claim_url = if !issued_grants.is_empty() {
            crate::storage::settings::resolve_order_storefront_url_in_conn(
                &mut conn,
                &effective_locale,
                opendash_core::commerce::StorefrontSlugRole::DownloadsClaim,
            )
            .await?
        } else {
            String::new()
        };
        let origin_base = public_origin.trim_end_matches('/');
        let email_job = args.customer_email.as_ref().map(|to_email| {
            let mut body = format!(
                "Cảm ơn {} đã đặt đơn hàng {order_number}.\n\nChi tiết sản phẩm:\n{}\n\nTổng thanh toán: {}\nPhương thức: {}",
                args.customer_name,
                item_text_lines.join("\n"),
                format_money(calc.total_minor, &settings.currency),
                args.payment_method
            );
            if !issued_grants.is_empty() {
                body.push_str("\n\nLiên kết tải sản phẩm số:");
                for (gid, title, tok) in &issued_grants {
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
        });

        Ok(CheckoutExecutionOutcome::Created {
            order_id,
            redirect_url: format!("{order_received_url}?order={order_number}"),
            order_number: order_number.clone(),
            lookup_token,
            vietqr_svg,
            email_job,
            paid_zero_total,
            payment_status: payment_status.to_owned(),
            payment_method: args.payment_method.clone(),
            total_minor: calc.total_minor,
            currency_code: settings.currency.code.clone(),
            hook_payload: json!({
                "order_id": order_id,
                "order_number": order_number,
                "locale": effective_locale,
                "customer_id": effective_customer_id,
                "currency_code": &settings.currency.code,
                "subtotal_minor": calc.subtotal_minor,
                "discount_minor": calc.discount_minor,
                "shipping_minor": calc.shipping_minor,
                "tax_minor": calc.tax_minor,
                "total_minor": calc.total_minor,
                "payment_method": &args.payment_method,
                "payment_status": payment_status,
                "fulfillment_status": final_fulfillment,
                "items": hook_items,
            }),
        })
    }
    .await;

    match outcome {
        Ok(res) => {
            sqlx::query("COMMIT").execute(&mut *conn).await?;
            Ok(res)
        }
        Err(err) => {
            let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
            Err(err)
        }
    }
}
