use serde_json::{Value, json};
use sqlx::{Row, SqliteConnection, SqlitePool};

use crate::{
    auth::{current_time_secs, hash_token},
    error::ApiResult,
};

use super::{OrderDto, cart_cookies::CartSnapshotRow};

pub const LOW_STOCK_THRESHOLD: i64 = 5;

/// Loads read-only cart + variant context for `filter:commerce/cart_validation` before mutation.
pub async fn load_cart_validation_context(
    db: &SqlitePool,
    raw_cart_token: Option<&str>,
    customer_id: Option<i64>,
    variant_id: i64,
    requested_qty: i64,
    is_add: bool,
) -> ApiResult<(Option<Value>, i64, String)> {
    let mut conn = db.acquire().await?;
    let now = current_time_secs();
    let (settings, _) = crate::storage::settings::get_commerce_settings_in_conn(&mut conn).await?;
    let default_locale =
        crate::storage::settings::get_default_locale_code_in_conn(&mut conn).await?;
    if variant_id <= 0 {
        return Ok((None, requested_qty, default_locale));
    }
    let var_row = sqlx::query(
        "SELECT v.id, v.entry_id, v.title AS variant_title, v.sku, v.price_minor,
                v.track_inventory, v.stock_qty, e.title AS product_title,
                e.slug AS product_slug, e.locale AS product_locale,
                COALESCE((SELECT SUM(r.qty) FROM commerce_inventory_reservations r
                           WHERE r.variant_id = v.id AND r.order_id IS NULL AND r.expires_at > ?), 0) AS active_holds
           FROM commerce_variants v
           JOIN content_entries e ON e.id = v.entry_id
          WHERE v.id = ? AND e.content_type_key = 'product'
            AND e.publication_status = 'published' AND e.trashed_at IS NULL LIMIT 1",
    )
    .bind(now)
    .bind(variant_id)
    .fetch_optional(&mut *conn)
    .await?;
    let Some(vr) = var_row else {
        return Ok((None, requested_qty, default_locale));
    };
    let snapshot = match raw_cart_token.map(str::trim).filter(|s| !s.is_empty()) {
        Some(raw) => {
            super::load_cart_snapshot_in_conn(&mut conn, &hash_token(raw), now, None).await?
        }
        None => None,
    };
    let existing_qty = snapshot
        .as_ref()
        .and_then(|s| s.rows.iter().find(|r| r.variant_id == variant_id))
        .map_or(0, |r| r.qty);
    let proposed_qty = if is_add {
        existing_qty.saturating_add(requested_qty)
    } else {
        requested_qty
    };
    let product_locale: String = vr.try_get("product_locale")?;
    let locale = if product_locale.trim().is_empty() {
        default_locale
    } else {
        product_locale
    };
    let reg_price: i64 = vr.try_get("price_minor")?;
    let flash_map = super::flash_sale_hydrate::load_active_flash_sales_by_variant_ids(
        &mut conn,
        &[variant_id],
        &settings.currency,
    )
    .await?;
    let unit_price_minor = flash_map
        .get(&variant_id)
        .map_or(reg_price, |fs| reg_price.min(fs.sale_price_minor));
    let track_inventory = vr.try_get::<i64, _>("track_inventory")? != 0;
    let available_qty = track_inventory.then(|| {
        (vr.try_get::<i64, _>("stock_qty").unwrap_or(0)
            - vr.try_get::<i64, _>("active_holds").unwrap_or(0))
        .max(0)
    });
    let (cart_exists, line_count, total_items, subtotal_minor, currency_code) = match snapshot {
        Some(s) => (
            true,
            s.rows.len() as i64,
            s.rows.iter().map(|r| r.qty).sum(),
            s.rows.iter().fold(0_i64, |acc, r| {
                acc.saturating_add(r.qty.saturating_mul(r.unit_price_minor))
            }),
            s.currency_code,
        ),
        None => (false, 0, 0, 0, settings.currency.code),
    };
    let ctx = json!({
        "operation": if is_add { "add" } else { "update" },
        "locale": locale,
        "customer_id": customer_id,
        "cart_exists": cart_exists,
        "item": {
            "entry_id": vr.try_get::<i64, _>("entry_id")?,
            "product_slug": vr.try_get::<String, _>("product_slug")?,
            "product_title": vr.try_get::<String, _>("product_title")?,
            "variant_id": variant_id,
            "variant_title": vr.try_get::<String, _>("variant_title")?,
            "sku": vr.try_get::<Option<String>, _>("sku")?,
            "unit_price_minor": unit_price_minor,
            "track_inventory": track_inventory,
            "available_qty": available_qty,
            "existing_qty": existing_qty,
            "requested_qty": requested_qty,
            "proposed_qty": proposed_qty,
        },
        "cart": { "line_count": line_count, "total_items": total_items, "subtotal_minor": subtotal_minor, "currency_code": currency_code },
    });
    Ok((Some(ctx), proposed_qty, locale))
}

/// Builds the PII-free payload for `commerce/order_refunded`.
pub(super) fn build_order_refunded_payload(
    order: &OrderDto,
    refunded_amount_minor: i64,
    cumulative_refunded_minor: i64,
    is_full_refund: bool,
    restocked: bool,
    note: Option<&str>,
) -> Value {
    let clean_note = note
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| opendash_core::hooks::sanitize_plain_text(s, 240))
        .filter(|s| !s.is_empty());
    json!({
        "order_id": order.id, "order_number": &order.order_number, "locale": &order.locale,
        "customer_id": order.customer_id, "currency_code": &order.currency_code,
        "total_minor": order.total_minor, "refunded_amount_minor": refunded_amount_minor,
        "cumulative_refunded_minor": cumulative_refunded_minor, "is_full_refund": is_full_refund,
        "payment_method": &order.payment_method, "payment_status": order.payment_status,
        "fulfillment_status": order.fulfillment_status, "restocked": restocked, "note": clean_note,
    })
}

/// Builds a `commerce/low_stock` payload when tracked variant stock decreases to `<= 5`.
pub(super) async fn load_variant_low_stock_payload_in_conn(
    conn: &mut SqliteConnection,
    variant_id: i64,
    previous_stock: i64,
    stock_qty: i64,
    reason: &str,
    order_id: Option<i64>,
    order_number: Option<&str>,
) -> ApiResult<Option<Value>> {
    if stock_qty >= previous_stock || stock_qty > LOW_STOCK_THRESHOLD {
        return Ok(None);
    }
    let row = sqlx::query(
        "SELECT v.entry_id, v.title AS variant_title, v.sku, v.track_inventory,
                e.title AS product_title, e.slug AS product_slug, e.locale
           FROM commerce_variants v JOIN content_entries e ON e.id = v.entry_id
          WHERE v.id = ? AND e.content_type_key = 'product' AND e.trashed_at IS NULL LIMIT 1",
    )
    .bind(variant_id)
    .fetch_optional(&mut *conn)
    .await?;
    let Some(r) = row else {
        return Ok(None);
    };
    if r.try_get::<i64, _>("track_inventory")? == 0 {
        return Ok(None);
    }
    Ok(Some(json!({
        "entry_id": r.try_get::<i64, _>("entry_id")?,
        "product_title": r.try_get::<String, _>("product_title")?,
        "product_slug": r.try_get::<String, _>("product_slug")?,
        "locale": r.try_get::<String, _>("locale")?,
        "variant_id": variant_id,
        "variant_title": r.try_get::<String, _>("variant_title")?,
        "sku": r.try_get::<Option<String>, _>("sku")?,
        "previous_stock": previous_stock, "stock_qty": stock_qty,
        "threshold": LOW_STOCK_THRESHOLD,
        "crossed_threshold": previous_stock > LOW_STOCK_THRESHOLD && stock_qty <= LOW_STOCK_THRESHOLD,
        "out_of_stock": stock_qty == 0,
        "reason": reason, "order_id": order_id, "order_number": order_number,
    })))
}

/// Collects `commerce/low_stock` payloads for tracked order items decremented during checkout.
pub(super) async fn collect_checkout_low_stock_in_conn(
    conn: &mut SqliteConnection,
    rows: &[CartSnapshotRow],
    order_id: i64,
    order_number: &str,
) -> ApiResult<Vec<Value>> {
    let mut payloads = Vec::new();
    for row in rows {
        if !row.track_inventory || row.qty <= 0 {
            continue;
        }
        let next_stock: Option<i64> = sqlx::query_scalar(
            "SELECT stock_qty FROM commerce_variants WHERE id = ? AND track_inventory != 0 LIMIT 1",
        )
        .bind(row.variant_id)
        .fetch_optional(&mut *conn)
        .await?;
        let Some(next_stock) = next_stock else {
            continue;
        };
        let previous_stock = next_stock.saturating_add(row.qty);
        if let Some(p) = load_variant_low_stock_payload_in_conn(
            conn,
            row.variant_id,
            previous_stock,
            next_stock,
            "checkout",
            Some(order_id),
            Some(order_number),
        )
        .await?
        {
            payloads.push(p);
        }
    }
    Ok(payloads)
}

/// Loads PII-free payload for `commerce/review_submitted` and `commerce/review_approved`.
pub(super) async fn load_review_hook_payload_in_conn(
    conn: &mut SqliteConnection,
    review_id: i64,
    auto_approved: bool,
) -> ApiResult<Option<Value>> {
    let row = sqlx::query(
        "SELECT r.id, r.entry_id, e.title AS product_title, e.slug AS product_slug, e.locale,
                r.customer_id, r.order_id, r.rating, r.author_name, r.title, r.body,
                r.verified_purchase, r.status, r.admin_reply, r.created_at
           FROM commerce_product_reviews r JOIN content_entries e ON e.id = r.entry_id
          WHERE r.id = ? LIMIT 1",
    )
    .bind(review_id)
    .fetch_optional(&mut *conn)
    .await?;
    let Some(r) = row else {
        return Ok(None);
    };
    Ok(Some(json!({
        "review_id": r.try_get::<i64, _>("id")?,
        "entry_id": r.try_get::<i64, _>("entry_id")?,
        "product_title": r.try_get::<String, _>("product_title")?,
        "product_slug": r.try_get::<String, _>("product_slug")?,
        "locale": r.try_get::<String, _>("locale")?,
        "customer_id": r.try_get::<Option<i64>, _>("customer_id")?,
        "order_id": r.try_get::<Option<i64>, _>("order_id")?,
        "rating": r.try_get::<i64, _>("rating")?,
        "author_name": r.try_get::<String, _>("author_name")?,
        "title": r.try_get::<String, _>("title")?,
        "body": r.try_get::<String, _>("body")?,
        "verified_purchase": r.try_get::<i64, _>("verified_purchase")? != 0,
        "status": r.try_get::<String, _>("status")?,
        "auto_approved": auto_approved,
        "admin_reply": r.try_get::<Option<String>, _>("admin_reply")?,
        "created_at": r.try_get::<String, _>("created_at")?,
    })))
}
