use opendash_core::commerce::{PaymentStatus, normalize_phone};
use serde_json::{Value, json};
use sqlx::{QueryBuilder, Row, Sqlite, SqliteConnection, SqlitePool};
use subtle::ConstantTimeEq;

use crate::{
    auth::hash_token,
    error::{ApiError, ApiResult},
};

use super::{
    AdminOrderList, AdminOrderQuery, OrderDetail, OrderDto, OrderEventDto, OrderItemDto,
    OrderPaymentDto, PublicOrderReceiptView, bank_transfer_info,
    load_order_download_grants_in_conn, map_order_row, media_url_for_id,
    to_public_download_grant_views, try_render_order_vietqr_svg,
};

pub(super) async fn load_order_items_in_conn(
    conn: &mut SqliteConnection,
    order_id: i64,
) -> ApiResult<Vec<OrderItemDto>> {
    let rows = sqlx::query(
        "SELECT id, entry_id, variant_id, product_title_snapshot, variant_title_snapshot,
                sku_snapshot, image_media_id_snapshot, qty, unit_price_minor,
                line_discount_minor, line_tax_minor, line_total_minor,
                requires_shipping_snapshot, restocked_qty
           FROM commerce_order_items
          WHERE order_id = ?
          ORDER BY id ASC",
    )
    .bind(order_id)
    .fetch_all(&mut *conn)
    .await?;
    let media_candidates: Vec<String> = rows
        .iter()
        .filter_map(|r| {
            r.try_get::<Option<String>, _>("image_media_id_snapshot")
                .ok()
                .flatten()
        })
        .collect();
    let media_urls = super::product_media::resolve_publicly_referenced_media_urls_in_conn(
        conn,
        &media_candidates,
    )
    .await?;
    let mut items = Vec::with_capacity(rows.len());
    for r in rows {
        let img_id: Option<String> = r.try_get("image_media_id_snapshot")?;
        let image_url = img_id
            .as_deref()
            .and_then(|id| media_urls.get(id.trim()).cloned())
            .or_else(|| media_url_for_id(img_id.as_deref()));
        items.push(OrderItemDto {
            id: r.try_get("id")?,
            entry_id: r.try_get("entry_id")?,
            variant_id: r.try_get("variant_id")?,
            product_title_snapshot: r.try_get("product_title_snapshot")?,
            variant_title_snapshot: r.try_get("variant_title_snapshot")?,
            sku_snapshot: r.try_get("sku_snapshot")?,
            image_media_id_snapshot: img_id,
            image_url,
            qty: r.try_get("qty")?,
            unit_price_minor: r.try_get("unit_price_minor")?,
            line_discount_minor: r.try_get("line_discount_minor")?,
            line_tax_minor: r.try_get("line_tax_minor")?,
            line_total_minor: r.try_get("line_total_minor")?,
            requires_shipping_snapshot: r.try_get::<i64, _>("requires_shipping_snapshot")? != 0,
            restocked_qty: r.try_get("restocked_qty")?,
        });
    }
    Ok(items)
}

pub(super) async fn load_order_detail_in_conn(
    conn: &mut SqliteConnection,
    order_id: i64,
) -> ApiResult<OrderDetail> {
    let row = sqlx::query("SELECT * FROM commerce_orders WHERE id = ?")
        .bind(order_id)
        .fetch_optional(&mut *conn)
        .await?
        .ok_or_else(|| ApiError::not_found("Không tìm thấy đơn hàng."))?;
    let order = map_order_row(&row)?;
    let items = load_order_items_in_conn(conn, order_id).await?;

    let ev_rows = sqlx::query(
        "SELECT id, actor_kind, actor_label, event_type, message, meta_json, created_at
           FROM commerce_order_events
          WHERE order_id = ?
          ORDER BY created_at DESC, id DESC",
    )
    .bind(order_id)
    .fetch_all(&mut *conn)
    .await?;
    let mut events = Vec::with_capacity(ev_rows.len());
    for r in ev_rows {
        let meta_raw: Option<String> = r.try_get("meta_json")?;
        events.push(OrderEventDto {
            id: r.try_get("id")?,
            actor_kind: r.try_get("actor_kind")?,
            actor_label: r.try_get("actor_label")?,
            event_type: r.try_get("event_type")?,
            message: r.try_get("message")?,
            meta_json: meta_raw.and_then(|s| serde_json::from_str(&s).ok()),
            created_at: r.try_get("created_at")?,
        });
    }

    let pay_rows = sqlx::query(
        "SELECT id, gateway_id, external_tx_id, amount_minor, status, raw_meta_json, created_at
           FROM commerce_payments
          WHERE order_id = ?
          ORDER BY id DESC",
    )
    .bind(order_id)
    .fetch_all(&mut *conn)
    .await?;
    let mut payments = Vec::with_capacity(pay_rows.len());
    for r in pay_rows {
        let meta_raw: Option<String> = r.try_get("raw_meta_json")?;
        payments.push(OrderPaymentDto {
            id: r.try_get("id")?,
            gateway_id: r.try_get("gateway_id")?,
            external_tx_id: r.try_get("external_tx_id")?,
            amount_minor: r.try_get("amount_minor")?,
            status: r.try_get("status")?,
            raw_meta_json: meta_raw.and_then(|s| serde_json::from_str(&s).ok()),
            created_at: r.try_get("created_at")?,
        });
    }

    let (settings, _) = crate::storage::settings::get_commerce_settings_in_conn(conn).await?;
    let vietqr_svg = try_render_order_vietqr_svg(
        &settings,
        &order.payment_method,
        &order.currency_code,
        order.total_minor,
        &order.order_number,
    );
    let bank_transfer = bank_transfer_info(
        &settings,
        &order.payment_method,
        &order.currency_code,
        order.total_minor,
        &order.order_number,
    );

    let refunded_minor: i64 = payments
        .iter()
        .filter(|p| p.status == "refunded")
        .fold(0_i64, |acc, p| acc.saturating_add(p.amount_minor));
    let digital_grants = load_order_download_grants_in_conn(conn, order_id).await?;

    Ok(OrderDetail {
        order,
        items,
        events,
        payments,
        refunded_minor,
        digital_grants,
        currency: settings.currency,
        tax_label: settings.tax.label,
        vietqr_svg,
        bank_transfer,
    })
}

pub async fn list_admin_orders(
    db: &SqlitePool,
    filters: &AdminOrderQuery,
) -> ApiResult<AdminOrderList> {
    let page = filters.page.unwrap_or(1).max(1);
    let limit = filters.limit.unwrap_or(20).clamp(1, 100);
    let offset = (page - 1) * limit;

    let push_filters = |qb: &mut QueryBuilder<Sqlite>| {
        qb.push(" WHERE 1=1");
        if let Some(ref ps) = filters.payment_status
            && !ps.trim().is_empty()
        {
            qb.push(" AND payment_status = ")
                .push_bind(ps.trim().to_owned());
        }
        if let Some(ref fs) = filters.fulfillment_status
            && !fs.trim().is_empty()
        {
            qb.push(" AND fulfillment_status = ")
                .push_bind(fs.trim().to_owned());
        }
        if let Some(ref raw_q) = filters.q {
            let q = raw_q.trim();
            if !q.is_empty() {
                let escaped = q
                    .replace('\\', "\\\\")
                    .replace('%', "\\%")
                    .replace('_', "\\_");
                let pat = format!("%{escaped}%");
                qb.push(" AND (order_number LIKE ")
                    .push_bind(pat.clone())
                    .push(" ESCAPE '\\' OR customer_name LIKE ")
                    .push_bind(pat.clone())
                    .push(" ESCAPE '\\' OR customer_phone LIKE ")
                    .push_bind(pat.clone())
                    .push(" ESCAPE '\\' OR COALESCE(customer_email, '') LIKE ")
                    .push_bind(pat)
                    .push(" ESCAPE '\\')");
            }
        }
    };

    let mut count_qb = QueryBuilder::<Sqlite>::new("SELECT COUNT(*) FROM commerce_orders");
    push_filters(&mut count_qb);
    let total: i64 = count_qb.build_query_scalar().fetch_one(db).await?;

    let mut list_qb = QueryBuilder::<Sqlite>::new("SELECT * FROM commerce_orders");
    push_filters(&mut list_qb);
    list_qb
        .push(" ORDER BY created_at DESC, id DESC LIMIT ")
        .push_bind(limit)
        .push(" OFFSET ")
        .push_bind(offset);

    let rows = list_qb.build().fetch_all(db).await?;
    let items: Vec<OrderDto> = rows
        .iter()
        .map(map_order_row)
        .collect::<ApiResult<Vec<_>>>()?;
    Ok(AdminOrderList {
        items,
        total,
        page,
        limit,
    })
}

pub async fn get_admin_order_detail(db: &SqlitePool, order_id: i64) -> ApiResult<OrderDetail> {
    let mut conn = db.acquire().await?;
    load_order_detail_in_conn(&mut conn, order_id).await
}

fn mask_name(raw: &str) -> String {
    raw.split_whitespace()
        .map(|w| match w.chars().next() {
            Some(c) => format!("{c}***"),
            None => "***".to_owned(),
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn mask_phone(raw: &str) -> String {
    let keep = raw.chars().rev().take(3).collect::<String>();
    let rev_keep: String = keep.chars().rev().collect();
    format!("***{rev_keep}")
}

pub async fn lookup_public_order(
    db: &SqlitePool,
    order_number: &str,
    lookup_token: Option<&str>,
    customer_phone: Option<&str>,
) -> ApiResult<PublicOrderReceiptView> {
    let not_found = || ApiError::not_found("order_not_found: Không tìm thấy đơn hàng.");
    let ord_num = order_number.trim();
    if ord_num.is_empty() || ord_num.len() > 64 {
        return Err(not_found());
    }

    let mut conn = db.acquire().await?;
    let Some(row) = sqlx::query(
        "SELECT *, public_lookup_token_hash FROM commerce_orders WHERE order_number = ?",
    )
    .bind(ord_num)
    .fetch_optional(&mut *conn)
    .await?
    else {
        let dummy_hash = hash_token(lookup_token.unwrap_or("dummy-lookup-token"));
        let _ = dummy_hash.as_bytes().ct_eq(&[b'0'; 64]);
        if let Some(p) = customer_phone {
            let _ = normalize_phone(p);
        }
        return Err(not_found());
    };

    let stored_hash: String = row.try_get("public_lookup_token_hash")?;
    let order = map_order_row(&row)?;

    let token_valid = lookup_token
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .is_some_and(|tok| {
            let cand = hash_token(tok);
            cand.len() == stored_hash.len()
                && bool::from(cand.as_bytes().ct_eq(stored_hash.as_bytes()))
        });

    let phone_valid = if !token_valid {
        customer_phone
            .and_then(|p| normalize_phone(p).ok())
            .is_some_and(|clean| {
                clean.len() == order.customer_phone.len()
                    && bool::from(clean.as_bytes().ct_eq(order.customer_phone.as_bytes()))
            })
    } else {
        false
    };

    if !token_valid && !phone_valid {
        return Err(not_found());
    }

    let items = load_order_items_in_conn(&mut conn, order.id).await?;
    let refunded_minor: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(amount_minor), 0) FROM commerce_payments WHERE order_id = ? AND status = 'refunded'",
    )
    .bind(order.id)
    .fetch_one(&mut *conn)
    .await?;
    let (settings, _) = crate::storage::settings::get_commerce_settings_in_conn(&mut conn).await?;

    if token_valid {
        let grants = load_order_download_grants_in_conn(&mut conn, order.id).await?;
        let digital_grants = to_public_download_grant_views(
            &grants,
            order.payment_status.as_str(),
            order.fulfillment_status.as_str(),
            crate::auth::current_time_secs(),
        );
        let awaiting_payment = matches!(
            order.payment_status,
            PaymentStatus::Unpaid | PaymentStatus::Pending
        );
        let vietqr_svg = if awaiting_payment {
            try_render_order_vietqr_svg(
                &settings,
                &order.payment_method,
                &order.currency_code,
                order.total_minor,
                &order.order_number,
            )
        } else {
            None
        };
        let bank_transfer = if awaiting_payment {
            bank_transfer_info(
                &settings,
                &order.payment_method,
                &order.currency_code,
                order.total_minor,
                &order.order_number,
            )
        } else {
            None
        };
        Ok(PublicOrderReceiptView {
            pii_masked: false,
            order_number: order.order_number,
            customer_name: order.customer_name,
            customer_phone: order.customer_phone,
            customer_email: order.customer_email,
            shipping_address: order.shipping_address,
            currency: settings.currency,
            subtotal_minor: order.subtotal_minor,
            discount_minor: order.discount_minor,
            shipping_minor: order.shipping_minor,
            tax_minor: order.tax_minor,
            total_minor: order.total_minor,
            refunded_minor,
            coupon_code: order.coupon_code,
            shipping_method_label: order.shipping_method_label,
            payment_method: order.payment_method,
            payment_status: order.payment_status,
            fulfillment_status: order.fulfillment_status,
            tracking_number: order.tracking_number,
            tracking_url: order.tracking_url,
            customer_note: order.customer_note,
            created_at: order.created_at,
            items,
            digital_grants,
            vietqr_svg,
            bank_transfer,
        })
    } else {
        let masked_addr = json!({
            "recipient_name": mask_name(&order.customer_name),
            "phone": mask_phone(&order.customer_phone),
            "address_line1": "***",
            "city_or_province": order.shipping_address.get("city_or_province").cloned().unwrap_or(Value::String(String::new())),
            "country_code": order.shipping_address.get("country_code").cloned().unwrap_or(Value::String("VN".into())),
        });
        Ok(PublicOrderReceiptView {
            pii_masked: true,
            order_number: order.order_number,
            customer_name: mask_name(&order.customer_name),
            customer_phone: mask_phone(&order.customer_phone),
            customer_email: None,
            shipping_address: masked_addr,
            currency: settings.currency,
            subtotal_minor: order.subtotal_minor,
            discount_minor: order.discount_minor,
            shipping_minor: order.shipping_minor,
            tax_minor: order.tax_minor,
            total_minor: order.total_minor,
            refunded_minor,
            coupon_code: order.coupon_code,
            shipping_method_label: order.shipping_method_label,
            payment_method: order.payment_method,
            payment_status: order.payment_status,
            fulfillment_status: order.fulfillment_status,
            tracking_number: order.tracking_number,
            tracking_url: order.tracking_url,
            customer_note: None,
            created_at: order.created_at,
            items,
            digital_grants: Vec::new(),
            vietqr_svg: None,
            bank_transfer: None,
        })
    }
}
