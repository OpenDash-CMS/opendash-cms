use opendash_core::commerce::{CurrencyConfig, FulfillmentStatus, PaymentStatus};
use serde::{Deserialize, Serialize};
use sqlx::{Row, SqlitePool};

use crate::{
    auth::current_time_secs,
    error::{ApiError, ApiResult},
};

#[derive(Debug, Clone, Deserialize)]
pub struct CommerceOverviewQuery {
    pub range: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CommerceOverviewSeriesPoint {
    pub date: String,
    pub revenue_minor: i64,
    pub orders_count: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct CommerceOverviewTopProduct {
    pub entry_id: Option<i64>,
    pub title: String,
    pub qty_sold: i64,
    pub revenue_minor: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct CommerceOverviewLowStock {
    pub variant_id: i64,
    pub entry_id: i64,
    pub product_title: String,
    pub variant_title: String,
    pub sku: Option<String>,
    pub stock_qty: i64,
    pub version: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct CommerceOverviewRecentOrder {
    pub id: i64,
    pub order_number: String,
    pub customer_name: String,
    pub total_minor: i64,
    pub refunded_minor: i64,
    pub payment_status: PaymentStatus,
    pub fulfillment_status: FulfillmentStatus,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct CommerceOverviewDto {
    pub range: String,
    pub currency: CurrencyConfig,
    pub net_revenue_minor: i64,
    pub orders_count: i64,
    pub paid_orders_count: i64,
    pub pending_payment_count: i64,
    pub awaiting_fulfillment_count: i64,
    pub low_stock_variants_count: i64,
    pub out_of_stock_products_count: i64,
    pub series: Vec<CommerceOverviewSeriesPoint>,
    pub top_products: Vec<CommerceOverviewTopProduct>,
    pub low_stock_variants: Vec<CommerceOverviewLowStock>,
    pub recent_orders: Vec<CommerceOverviewRecentOrder>,
}

pub async fn get_commerce_overview(
    db: &SqlitePool,
    range_raw: Option<&str>,
) -> ApiResult<CommerceOverviewDto> {
    let range = match range_raw.unwrap_or("30d").trim() {
        "7d" => "7d",
        "90d" => "90d",
        "all" => "all",
        _ => "30d",
    };
    let since_unix: Option<i64> = match range {
        "7d" => Some(current_time_secs().saturating_sub(7 * 86_400)),
        "90d" => Some(current_time_secs().saturating_sub(90 * 86_400)),
        "30d" => Some(current_time_secs().saturating_sub(30 * 86_400)),
        _ => None,
    };

    let (settings, _) = crate::storage::settings::get_commerce_settings(db).await?;

    let kpi_row = sqlx::query(
        "SELECT COUNT(*) AS orders_count,
                COALESCE(SUM(CASE WHEN o.payment_status IN ('paid', 'partially_refunded') THEN 1 ELSE 0 END), 0) AS paid_orders_count,
                COALESCE(SUM(CASE WHEN o.payment_status IN ('unpaid', 'pending') THEN 1 ELSE 0 END), 0) AS pending_payment_count,
                COALESCE(SUM(CASE WHEN o.fulfillment_status IN ('unfulfilled', 'processing') THEN 1 ELSE 0 END), 0) AS awaiting_fulfillment_count,
                COALESCE(SUM(CASE WHEN o.payment_status IN ('paid', 'partially_refunded') THEN
                    MAX(0, o.total_minor - COALESCE((SELECT SUM(p.amount_minor) FROM commerce_payments p WHERE p.order_id = o.id AND p.status = 'refunded'), 0))
                ELSE 0 END), 0) AS net_revenue_minor
           FROM commerce_orders o
          WHERE (? IS NULL OR o.created_at >= strftime('%Y-%m-%dT00:00:00Z', ?, 'unixepoch'))",
    )
    .bind(since_unix)
    .bind(since_unix)
    .fetch_one(db)
    .await?;

    let low_stock_variants_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*)
           FROM commerce_variants v
           JOIN content_entries e ON e.id = v.entry_id
          WHERE e.content_type_key = 'product' AND e.trashed_at IS NULL
            AND v.track_inventory = 1 AND v.stock_qty BETWEEN 1 AND 5",
    )
    .fetch_one(db)
    .await?;

    let out_of_stock_products_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*)
           FROM commerce_product_meta pm
           JOIN content_entries e ON e.id = pm.entry_id
          WHERE e.content_type_key = 'product' AND e.publication_status = 'published'
            AND e.trashed_at IS NULL AND pm.in_stock = 0",
    )
    .fetch_one(db)
    .await?;

    let series_rows = sqlx::query(
        "SELECT substr(o.created_at, 1, 10) AS day_key,
                COUNT(*) AS orders_count,
                COALESCE(SUM(CASE WHEN o.payment_status IN ('paid', 'partially_refunded') THEN
                    MAX(0, o.total_minor - COALESCE((SELECT SUM(p.amount_minor) FROM commerce_payments p WHERE p.order_id = o.id AND p.status = 'refunded'), 0))
                ELSE 0 END), 0) AS net_revenue_minor
           FROM commerce_orders o
          WHERE (? IS NULL OR o.created_at >= strftime('%Y-%m-%dT00:00:00Z', ?, 'unixepoch'))
          GROUP BY day_key
          ORDER BY day_key ASC
          LIMIT 90",
    )
    .bind(since_unix)
    .bind(since_unix)
    .fetch_all(db)
    .await?;
    let mut series = Vec::with_capacity(series_rows.len());
    for r in series_rows {
        series.push(CommerceOverviewSeriesPoint {
            date: r.try_get("day_key")?,
            revenue_minor: r.try_get("net_revenue_minor")?,
            orders_count: r.try_get("orders_count")?,
        });
    }

    let top_rows = sqlx::query(
        "SELECT oi.entry_id, oi.product_title_snapshot AS title,
                COALESCE(SUM(oi.qty), 0) AS qty_sold,
                COALESCE(SUM(oi.line_total_minor), 0) AS revenue_minor
           FROM commerce_order_items oi
           JOIN commerce_orders o ON o.id = oi.order_id
          WHERE o.payment_status IN ('paid', 'partially_refunded')
            AND (? IS NULL OR o.created_at >= strftime('%Y-%m-%dT00:00:00Z', ?, 'unixepoch'))
          GROUP BY oi.entry_id, oi.product_title_snapshot
          ORDER BY qty_sold DESC, revenue_minor DESC
          LIMIT 5",
    )
    .bind(since_unix)
    .bind(since_unix)
    .fetch_all(db)
    .await?;
    let mut top_products = Vec::with_capacity(top_rows.len());
    for r in top_rows {
        top_products.push(CommerceOverviewTopProduct {
            entry_id: r.try_get("entry_id")?,
            title: r.try_get("title")?,
            qty_sold: r.try_get("qty_sold")?,
            revenue_minor: r.try_get("revenue_minor")?,
        });
    }

    let low_rows = sqlx::query(
        "SELECT v.id AS variant_id, v.entry_id, e.title AS product_title, v.title AS variant_title,
                v.sku, v.stock_qty, v.version
           FROM commerce_variants v
           JOIN content_entries e ON e.id = v.entry_id
          WHERE e.content_type_key = 'product' AND e.trashed_at IS NULL
            AND v.track_inventory = 1 AND v.stock_qty BETWEEN 1 AND 5
          ORDER BY v.stock_qty ASC, v.id ASC
          LIMIT 10",
    )
    .fetch_all(db)
    .await?;
    let mut low_stock_variants = Vec::with_capacity(low_rows.len());
    for r in low_rows {
        low_stock_variants.push(CommerceOverviewLowStock {
            variant_id: r.try_get("variant_id")?,
            entry_id: r.try_get("entry_id")?,
            product_title: r.try_get("product_title")?,
            variant_title: r.try_get("variant_title")?,
            sku: r.try_get("sku")?,
            stock_qty: r.try_get("stock_qty")?,
            version: r.try_get("version")?,
        });
    }

    let rec_rows = sqlx::query(
        "SELECT o.id, o.order_number, o.customer_name, o.total_minor, o.payment_status,
                o.fulfillment_status, o.created_at,
                COALESCE((SELECT SUM(p.amount_minor) FROM commerce_payments p WHERE p.order_id = o.id AND p.status = 'refunded'), 0) AS refunded_minor
           FROM commerce_orders o
          ORDER BY o.created_at DESC, o.id DESC
          LIMIT 5",
    )
    .fetch_all(db)
    .await?;
    let mut recent_orders = Vec::with_capacity(rec_rows.len());
    for r in rec_rows {
        recent_orders.push(CommerceOverviewRecentOrder {
            id: r.try_get("id")?,
            order_number: r.try_get("order_number")?,
            customer_name: r.try_get("customer_name")?,
            total_minor: r.try_get("total_minor")?,
            refunded_minor: r.try_get("refunded_minor")?,
            payment_status: PaymentStatus::from_db(&r.try_get::<String, _>("payment_status")?)
                .map_err(ApiError::internal)?,
            fulfillment_status: FulfillmentStatus::from_db(
                &r.try_get::<String, _>("fulfillment_status")?,
            )
            .map_err(ApiError::internal)?,
            created_at: r.try_get("created_at")?,
        });
    }

    Ok(CommerceOverviewDto {
        range: range.to_owned(),
        currency: settings.currency,
        net_revenue_minor: kpi_row.try_get("net_revenue_minor")?,
        orders_count: kpi_row.try_get("orders_count")?,
        paid_orders_count: kpi_row.try_get("paid_orders_count")?,
        pending_payment_count: kpi_row.try_get("pending_payment_count")?,
        awaiting_fulfillment_count: kpi_row.try_get("awaiting_fulfillment_count")?,
        low_stock_variants_count,
        out_of_stock_products_count,
        series,
        top_products,
        low_stock_variants,
        recent_orders,
    })
}
