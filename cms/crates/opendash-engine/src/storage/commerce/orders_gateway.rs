use opendash_core::commerce::{
    FulfillmentStatus, PaymentStatus, can_restock_on_transition, format_money,
    validate_fulfillment_transition, validate_payment_transition, validate_tracking_url,
};
use serde_json::json;
use sqlx::{Row, SqlitePool};

use crate::smtp::CommerceOrderEmailJob;

use super::orders_gateway_types::{
    db_err, ensure_commerce_enabled_in_conn, load_plugin_order_bundle_in_conn,
    normalize_gateway_id, normalize_optional_note, normalize_tx_ref, resolve_target_order_id,
    validate_order_lookup_args,
};
use super::{
    GatewayFulfillmentInput, GatewayFulfillmentOutcome, GatewayMarkPaidInput,
    GatewayMarkPaidOutcome, PluginOrderBundle, issue_digital_grants_and_deliver_in_tx,
    restock_order_items_in_tx, revoke_order_download_grants_in_tx,
};

pub async fn get_order_for_gateway(
    db: &SqlitePool,
    id: Option<i64>,
    order_number: Option<&str>,
) -> Result<PluginOrderBundle, String> {
    let (oid, onum) = validate_order_lookup_args(id, order_number)?;
    let mut conn = db.acquire().await.map_err(db_err)?;
    ensure_commerce_enabled_in_conn(&mut conn).await?;
    let target_id = resolve_target_order_id(&mut conn, oid, onum.as_deref()).await?;
    let (order, items) = load_plugin_order_bundle_in_conn(&mut conn, target_id).await?;
    Ok(PluginOrderBundle { order, items })
}

pub async fn mark_order_paid_from_gateway(
    db: &SqlitePool,
    plugin_id: &str,
    public_origin: &str,
    input: GatewayMarkPaidInput,
) -> Result<GatewayMarkPaidOutcome, String> {
    let (oid, onum) = validate_order_lookup_args(input.id, input.order_number.as_deref())?;
    if input.expected_amount_minor < 0 {
        return Err("invalid_input: expectedAmountMinor must be non-negative.".to_owned());
    }
    let gateway_id = normalize_gateway_id(&input.gateway_id)?;
    let tx_ref = normalize_tx_ref(&input.transaction_ref)?;
    let note = normalize_optional_note(input.note.as_deref())?;
    let expected_currency = input
        .currency_code
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_uppercase);

    let mut tx = db.begin_with("BEGIN IMMEDIATE").await.map_err(db_err)?;
    ensure_commerce_enabled_in_conn(&mut tx).await?;
    let target_id = resolve_target_order_id(&mut tx, oid, onum.as_deref()).await?;

    let existing_pay = sqlx::query(
        "SELECT id, order_id, amount_minor, status
           FROM commerce_payments
          WHERE gateway_id = ? AND external_tx_id = ?
          LIMIT 1",
    )
    .bind(&gateway_id)
    .bind(&tx_ref)
    .fetch_optional(&mut *tx)
    .await
    .map_err(db_err)?;

    let mut prior_non_succeeded_id: Option<i64> = None;
    if let Some(pr) = existing_pay {
        let pay_id: i64 = pr.try_get("id").map_err(db_err)?;
        let pay_order_id: i64 = pr.try_get("order_id").map_err(db_err)?;
        let pay_amount: i64 = pr.try_get("amount_minor").map_err(db_err)?;
        let pay_status: String = pr.try_get("status").map_err(db_err)?;
        if pay_order_id != target_id {
            return Err("gateway_conflict: Mã giao dịch đã gắn với đơn hàng khác.".to_owned());
        }
        if pay_status == "succeeded" {
            let (order, items) = load_plugin_order_bundle_in_conn(&mut tx, target_id).await?;
            let curr_ok = expected_currency
                .as_deref()
                .is_none_or(|c| order.currency_code.eq_ignore_ascii_case(c));
            if pay_amount == input.expected_amount_minor && curr_ok {
                let _ = tx.rollback().await;
                return Ok(GatewayMarkPaidOutcome {
                    idempotent: true,
                    order,
                    items,
                    mail_job: None,
                    hook_payload: None,
                });
            }
            return Err(
                "gateway_conflict: Mã giao dịch trùng nhưng số tiền hoặc tiền tệ không khớp."
                    .to_owned(),
            );
        }
        prior_non_succeeded_id = Some(pay_id);
    }

    let ord_row = sqlx::query(
        "SELECT order_number, locale, payment_status, fulfillment_status, total_minor, currency_code,
                customer_email
           FROM commerce_orders
          WHERE id = ?",
    )
    .bind(target_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(db_err)?
    .ok_or_else(|| "not_found: Order not found.".to_owned())?;

    let order_number: String = ord_row.try_get("order_number").map_err(db_err)?;
    let order_locale: String = ord_row.try_get("locale").map_err(db_err)?;
    let pay_raw: String = ord_row.try_get("payment_status").map_err(db_err)?;
    let ful_raw: String = ord_row.try_get("fulfillment_status").map_err(db_err)?;
    let total_minor: i64 = ord_row.try_get("total_minor").map_err(db_err)?;
    let ord_currency: String = ord_row.try_get("currency_code").map_err(db_err)?;
    let customer_email: Option<String> = ord_row.try_get("customer_email").map_err(db_err)?;

    if matches!(ful_raw.as_str(), "cancelled" | "returned") {
        return Err("order_cancelled: Không thể thanh toán đơn đã hủy hoặc hoàn trả.".to_owned());
    }
    let from = PaymentStatus::from_db(&pay_raw).map_err(str::to_owned)?;
    if from == PaymentStatus::Paid {
        return Err("gateway_conflict: Đơn đã thanh toán bởi giao dịch khác.".to_owned());
    }
    validate_payment_transition(from, PaymentStatus::Paid).map_err(|msg| {
        msg.replacen(
            "invalid_payment_transition:",
            "invalid_order_transition:",
            1,
        )
    })?;

    if total_minor != input.expected_amount_minor {
        return Err(format!(
            "amount_mismatch: Expected {} minor units, received {}.",
            total_minor, input.expected_amount_minor
        ));
    }
    if let Some(ref cur) = expected_currency
        && !ord_currency.eq_ignore_ascii_case(cur)
    {
        return Err(format!(
            "currency_mismatch: Order currency is {ord_currency}, received {cur}."
        ));
    }

    sqlx::query(
        "UPDATE commerce_orders
            SET payment_status = 'paid',
                version = version + 1,
                updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
          WHERE id = ?",
    )
    .bind(target_id)
    .execute(&mut *tx)
    .await
    .map_err(db_err)?;

    super::sync_order_sales_count_in_tx(&mut tx, target_id)
        .await
        .map_err(|e| format!("db_error: {}", e.1))?;

    let pay_meta = json!({
        "plugin_id": plugin_id,
        "note": note,
    })
    .to_string();
    if let Some(existing_pay_id) = prior_non_succeeded_id {
        sqlx::query(
            "UPDATE commerce_payments
                SET amount_minor = ?, status = 'succeeded', raw_meta_json = ?
              WHERE id = ?",
        )
        .bind(input.expected_amount_minor)
        .bind(&pay_meta)
        .bind(existing_pay_id)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;
    } else {
        sqlx::query(
            "INSERT INTO commerce_payments
                (order_id, gateway_id, external_tx_id, amount_minor, status, raw_meta_json)
             VALUES (?, ?, ?, ?, 'succeeded', ?)",
        )
        .bind(target_id)
        .bind(&gateway_id)
        .bind(&tx_ref)
        .bind(input.expected_amount_minor)
        .bind(&pay_meta)
        .execute(&mut *tx)
        .await
        .map_err(|e| {
            if e.to_string().contains("UNIQUE") {
                "gateway_conflict: Mã giao dịch đã tồn tại.".to_owned()
            } else {
                db_err(e)
            }
        })?;
    }

    let (_, issued_grants) = issue_digital_grants_and_deliver_in_tx(&mut tx, target_id)
        .await
        .map_err(|e| format!("db_error: {}", e.1))?;

    let event_msg = match note.as_deref() {
        Some(n) => format!("Cổng thanh toán '{gateway_id}' xác nhận giao dịch {tx_ref}: {n}"),
        None => format!("Cổng thanh toán '{gateway_id}' xác nhận giao dịch {tx_ref}"),
    };
    let event_meta = json!({
        "gateway_id": gateway_id,
        "transaction_ref": tx_ref,
        "amount_minor": input.expected_amount_minor,
    })
    .to_string();
    sqlx::query(
        "INSERT INTO commerce_order_events
            (order_id, actor_kind, actor_label, event_type, message, meta_json)
         VALUES (?, 'plugin', ?, 'gateway_payment_confirmed', ?, ?)",
    )
    .bind(target_id)
    .bind(plugin_id)
    .bind(&event_msg)
    .bind(&event_meta)
    .execute(&mut *tx)
    .await
    .map_err(db_err)?;

    let (settings, _) = crate::storage::settings::get_commerce_settings_in_conn(&mut tx)
        .await
        .map_err(|e| format!("db_error: {}", e.1))?;
    let (order, items) = load_plugin_order_bundle_in_conn(&mut tx, target_id).await?;
    let downloads_claim_url = if !issued_grants.is_empty() {
        crate::storage::settings::resolve_order_storefront_url_in_conn(
            &mut tx,
            &order_locale,
            opendash_core::commerce::StorefrontSlugRole::DownloadsClaim,
        )
        .await
        .map_err(|e| format!("db_error: {}", e.1))?
    } else {
        String::new()
    };
    tx.commit().await.map_err(db_err)?;

    let mail_job = customer_email.map(|to_email| {
        let mut body = format!(
            "Thanh toán {} cho đơn hàng {} đã được xác nhận.",
            format_money(order.total_minor, &settings.currency),
            order_number
        );
        if !issued_grants.is_empty() {
            let base = public_origin.trim_end_matches('/');
            body.push_str("\n\nLiên kết tải sản phẩm số:");
            for (gid, title, tok) in &issued_grants {
                body.push_str(&format!(
                    "\n- {title}: {base}{downloads_claim_url}?grant={gid}&token={tok}"
                ));
            }
        }
        CommerceOrderEmailJob {
            order_id: order.id,
            to_email,
            subject: format!("Đã xác nhận thanh toán cho đơn hàng {order_number}"),
            text_body: body,
            html_body: None,
        }
    });

    Ok(GatewayMarkPaidOutcome {
        idempotent: false,
        hook_payload: Some(json!({
            "order_id": order.id,
            "order_number": &order.order_number,
            "payment_status": order.payment_status,
            "amount_minor": input.expected_amount_minor,
            "gateway_id": &gateway_id,
            "transaction_ref": &tx_ref,
        })),
        order,
        items,
        mail_job,
    })
}

pub async fn update_fulfillment_from_gateway(
    db: &SqlitePool,
    plugin_id: &str,
    input: GatewayFulfillmentInput,
) -> Result<GatewayFulfillmentOutcome, String> {
    let (oid, onum) = validate_order_lookup_args(input.id, input.order_number.as_deref())?;
    let target_status = FulfillmentStatus::from_db(input.status.trim())
        .map_err(|_| "invalid_input: Invalid fulfillment status.".to_owned())?;
    let note = normalize_optional_note(input.note.as_deref())?;

    let tn_patch: Option<Option<String>> = match input.tracking_number {
        None => None,
        Some(raw) => {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                Some(None)
            } else if trimmed.chars().count() > 120 || trimmed.chars().any(char::is_control) {
                return Err("invalid_input: trackingNumber must be 1..=120 chars.".to_owned());
            } else {
                Some(Some(trimmed.to_owned()))
            }
        }
    };
    let tu_patch: Option<Option<String>> = match input.tracking_url {
        None => None,
        Some(raw) => {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                Some(None)
            } else {
                Some(Some(
                    validate_tracking_url(trimmed).map_err(|m| format!("invalid_input: {m}"))?,
                ))
            }
        }
    };

    let mut tx = db.begin_with("BEGIN IMMEDIATE").await.map_err(db_err)?;
    ensure_commerce_enabled_in_conn(&mut tx).await?;
    let target_id = resolve_target_order_id(&mut tx, oid, onum.as_deref()).await?;

    let row = sqlx::query(
        "SELECT fulfillment_status, customer_email, tracking_number, tracking_url
           FROM commerce_orders
          WHERE id = ?",
    )
    .bind(target_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(db_err)?
    .ok_or_else(|| "not_found: Order not found.".to_owned())?;

    let from = FulfillmentStatus::from_db(
        &row.try_get::<String, _>("fulfillment_status")
            .map_err(db_err)?,
    )
    .map_err(str::to_owned)?;
    validate_fulfillment_transition(from, target_status).map_err(str::to_owned)?;

    let existing_tn: Option<String> = row.try_get("tracking_number").map_err(db_err)?;
    let existing_tu: Option<String> = row.try_get("tracking_url").map_err(db_err)?;
    let customer_email: Option<String> = row.try_get("customer_email").map_err(db_err)?;
    let next_tn = tn_patch.unwrap_or(existing_tn);
    let next_tu = tu_patch.unwrap_or(existing_tu);

    let mut restocked = false;
    if input.restock == Some(true) {
        let reason = can_restock_on_transition(from, target_status).ok_or_else(|| {
            "invalid_order_transition: Không thể hoàn kho ở bước chuyển trạng thái này.".to_owned()
        })?;
        restocked = restock_order_items_in_tx(&mut tx, target_id, reason, plugin_id, None)
            .await
            .map_err(|e| format!("db_error: {}", e.1))?;
    }
    if matches!(
        target_status,
        FulfillmentStatus::Cancelled | FulfillmentStatus::Returned
    ) {
        revoke_order_download_grants_in_tx(&mut tx, target_id)
            .await
            .map_err(|e| format!("db_error: {}", e.1))?;
        super::release_order_flash_sale_allocations_in_tx(&mut tx, target_id)
            .await
            .map_err(|e| format!("db_error: {}", e.1))?;
    }

    sqlx::query(
        "UPDATE commerce_orders
            SET fulfillment_status = ?,
                tracking_number = ?,
                tracking_url = ?,
                version = version + 1,
                updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
          WHERE id = ?",
    )
    .bind(target_status.as_str())
    .bind(&next_tn)
    .bind(&next_tu)
    .bind(target_id)
    .execute(&mut *tx)
    .await
    .map_err(db_err)?;

    super::sync_order_sales_count_in_tx(&mut tx, target_id)
        .await
        .map_err(|e| format!("db_error: {}", e.1))?;

    let mut msg = format!(
        "Plugin '{}' cập nhật giao vận từ '{}' sang '{}'",
        plugin_id,
        from.as_str(),
        target_status.as_str()
    );
    if restocked {
        msg.push_str(" (đã hoàn kho)");
    }
    if let Some(ref n) = note {
        msg.push_str(": ");
        msg.push_str(n);
    }
    let meta = json!({
        "from": from.as_str(),
        "to": target_status.as_str(),
        "restocked": restocked,
    })
    .to_string();
    sqlx::query(
        "INSERT INTO commerce_order_events
            (order_id, actor_kind, actor_label, event_type, message, meta_json)
         VALUES (?, 'plugin', ?, 'fulfillment_changed', ?, ?)",
    )
    .bind(target_id)
    .bind(plugin_id)
    .bind(&msg)
    .bind(&meta)
    .execute(&mut *tx)
    .await
    .map_err(db_err)?;

    let (order, items) = load_plugin_order_bundle_in_conn(&mut tx, target_id).await?;
    tx.commit().await.map_err(db_err)?;

    let hook_event = match target_status {
        FulfillmentStatus::Shipped | FulfillmentStatus::Delivered => {
            Some("commerce/order_fulfilled")
        }
        FulfillmentStatus::Cancelled => Some("commerce/order_cancelled"),
        _ => None,
    };
    let mail_job = if target_status == FulfillmentStatus::Shipped {
        customer_email.map(|to_email| CommerceOrderEmailJob {
            order_id: order.id,
            to_email,
            subject: format!(
                "Đơn hàng {} đã được giao cho đơn vị vận chuyển",
                order.order_number
            ),
            text_body: format!(
                "Đơn hàng {} của bạn đang được giao.\nMã vận đơn: {}",
                order.order_number,
                order
                    .tracking_number
                    .as_deref()
                    .unwrap_or("(Chưa cập nhật)")
            ),
            html_body: None,
        })
    } else {
        None
    };

    Ok(GatewayFulfillmentOutcome {
        hook_payload: json!({
            "order_id": order.id,
            "order_number": &order.order_number,
            "payment_status": order.payment_status,
            "fulfillment_status": order.fulfillment_status,
            "tracking_number": &order.tracking_number,
            "tracking_url": &order.tracking_url,
            "restocked": restocked,
        }),
        order,
        items,
        restocked,
        mail_job,
        hook_event,
    })
}

pub async fn add_order_note_from_gateway(
    db: &SqlitePool,
    plugin_id: &str,
    id: Option<i64>,
    order_number: Option<&str>,
    message: &str,
) -> Result<(i64, i64), String> {
    let (oid, onum) = validate_order_lookup_args(id, order_number)?;
    let clean = message.trim();
    if clean.is_empty()
        || clean.chars().count() > 500
        || clean.chars().any(|c| c.is_control() && c != '\n')
    {
        return Err("invalid_input: message must be 1..=500 chars.".to_owned());
    }
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await.map_err(db_err)?;
    ensure_commerce_enabled_in_conn(&mut tx).await?;
    let target_id = resolve_target_order_id(&mut tx, oid, onum.as_deref()).await?;
    let res = sqlx::query(
        "INSERT INTO commerce_order_events
            (order_id, actor_kind, actor_label, event_type, message, meta_json)
         VALUES (?, 'plugin', ?, 'plugin_note', ?, NULL)",
    )
    .bind(target_id)
    .bind(plugin_id)
    .bind(clean)
    .execute(&mut *tx)
    .await
    .map_err(db_err)?;
    let event_id = res.last_insert_rowid();
    tx.commit().await.map_err(db_err)?;
    Ok((target_id, event_id))
}
