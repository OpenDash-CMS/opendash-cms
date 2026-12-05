use opendash_core::commerce::{CurrencyConfig, SavedCustomerAddress};
use serde::{Deserialize, Serialize};
use sqlx::{QueryBuilder, Row, Sqlite, SqlitePool};

use crate::error::{ApiError, ApiResult};

use super::{
    CustomerOrderSummaryDto, account::parse_addresses_from_meta_raw, list_customer_orders,
};

#[derive(Debug, Clone, Deserialize)]
pub struct AdminCommerceCustomersQuery {
    pub q: Option<String>,
    pub status: Option<String>,
    pub page: Option<i64>,
    pub limit: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AdminCommerceCustomerRow {
    pub id: i64,
    pub email: String,
    pub display_name: String,
    pub status: String,
    pub email_verified: bool,
    pub created_at: String,
    pub updated_at: String,
    pub orders_count: i64,
    pub paid_orders_count: i64,
    pub total_spent_minor: i64,
    pub last_order_at: Option<String>,
    pub saved_addresses_count: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct AdminCommerceCustomerList {
    pub items: Vec<AdminCommerceCustomerRow>,
    pub currency: CurrencyConfig,
    pub total: i64,
    pub page: i64,
    pub limit: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct AdminCommerceCustomerDetail {
    pub customer: AdminCommerceCustomerRow,
    pub currency: CurrencyConfig,
    pub saved_addresses: Vec<SavedCustomerAddress>,
    pub orders: Vec<CustomerOrderSummaryDto>,
}

fn map_customer_row(
    r: &sqlx::sqlite::SqliteRow,
) -> ApiResult<(AdminCommerceCustomerRow, Vec<SavedCustomerAddress>)> {
    let meta_raw: String = r.try_get("meta_json")?;
    let addrs = parse_addresses_from_meta_raw(&meta_raw);
    let row = AdminCommerceCustomerRow {
        id: r.try_get("id")?,
        email: r.try_get("email")?,
        display_name: r.try_get("display_name")?,
        status: r.try_get("status")?,
        email_verified: r.try_get::<i64, _>("email_verified")? != 0,
        created_at: r.try_get("created_at")?,
        updated_at: r.try_get("updated_at")?,
        orders_count: r.try_get("orders_count")?,
        paid_orders_count: r.try_get("paid_orders_count")?,
        total_spent_minor: r.try_get("total_spent_minor")?,
        last_order_at: r.try_get("last_order_at")?,
        saved_addresses_count: addrs.len(),
    };
    Ok((row, addrs))
}

pub async fn list_admin_commerce_customers(
    db: &SqlitePool,
    filters: &AdminCommerceCustomersQuery,
) -> ApiResult<AdminCommerceCustomerList> {
    let page = filters.page.unwrap_or(1).max(1);
    let limit = filters.limit.unwrap_or(20).clamp(1, 100);
    let offset = (page - 1) * limit;
    let (settings, _) = crate::storage::settings::get_commerce_settings(db).await?;

    let push_filters = |qb: &mut QueryBuilder<Sqlite>| {
        qb.push(" WHERE 1=1");
        if let Some(ref st) = filters.status
            && matches!(st.as_str(), "active" | "disabled")
        {
            qb.push(" AND c.status = ").push_bind(st.clone());
        }
        if let Some(ref raw_q) = filters.q
            && !raw_q.trim().is_empty()
        {
            let esc = raw_q
                .trim()
                .replace('\\', "\\\\")
                .replace('%', "\\%")
                .replace('_', "\\_");
            let pat = format!("%{esc}%");
            qb.push(" AND (c.email LIKE ")
                .push_bind(pat.clone())
                .push(" ESCAPE '\\' OR c.display_name LIKE ")
                .push_bind(pat)
                .push(" ESCAPE '\\')");
        }
    };

    let mut count_qb = QueryBuilder::<Sqlite>::new("SELECT COUNT(*) FROM customers c");
    push_filters(&mut count_qb);
    let total: i64 = count_qb.build_query_scalar().fetch_one(db).await?;

    let mut list_qb = QueryBuilder::<Sqlite>::new(
        "SELECT c.id, c.email, c.display_name, c.status, c.email_verified, c.meta_json,
                c.created_at, c.updated_at,
                (SELECT COUNT(*) FROM commerce_orders o WHERE o.customer_id = c.id) AS orders_count,
                (SELECT COUNT(*) FROM commerce_orders o WHERE o.customer_id = c.id AND o.payment_status IN ('paid', 'partially_refunded')) AS paid_orders_count,
                COALESCE((SELECT SUM(CASE WHEN o.payment_status IN ('paid', 'partially_refunded') THEN MAX(0, o.total_minor - COALESCE((SELECT SUM(p.amount_minor) FROM commerce_payments p WHERE p.order_id = o.id AND p.status = 'refunded'), 0)) ELSE 0 END) FROM commerce_orders o WHERE o.customer_id = c.id), 0) AS total_spent_minor,
                (SELECT MAX(o.created_at) FROM commerce_orders o WHERE o.customer_id = c.id) AS last_order_at
           FROM customers c",
    );
    push_filters(&mut list_qb);
    list_qb
        .push(" ORDER BY c.id DESC LIMIT ")
        .push_bind(limit)
        .push(" OFFSET ")
        .push_bind(offset);

    let rows = list_qb.build().fetch_all(db).await?;
    let mut items = Vec::with_capacity(rows.len());
    for r in rows {
        items.push(map_customer_row(&r)?.0);
    }
    Ok(AdminCommerceCustomerList {
        items,
        currency: settings.currency,
        total,
        page,
        limit,
    })
}

pub async fn get_admin_commerce_customer_detail(
    db: &SqlitePool,
    customer_id: i64,
) -> ApiResult<AdminCommerceCustomerDetail> {
    let row = sqlx::query(
        "SELECT c.id, c.email, c.display_name, c.status, c.email_verified, c.meta_json,
                c.created_at, c.updated_at,
                (SELECT COUNT(*) FROM commerce_orders o WHERE o.customer_id = c.id) AS orders_count,
                (SELECT COUNT(*) FROM commerce_orders o WHERE o.customer_id = c.id AND o.payment_status IN ('paid', 'partially_refunded')) AS paid_orders_count,
                COALESCE((SELECT SUM(CASE WHEN o.payment_status IN ('paid', 'partially_refunded') THEN MAX(0, o.total_minor - COALESCE((SELECT SUM(p.amount_minor) FROM commerce_payments p WHERE p.order_id = o.id AND p.status = 'refunded'), 0)) ELSE 0 END) FROM commerce_orders o WHERE o.customer_id = c.id), 0) AS total_spent_minor,
                (SELECT MAX(o.created_at) FROM commerce_orders o WHERE o.customer_id = c.id) AS last_order_at
           FROM customers c
          WHERE c.id = ? LIMIT 1",
    )
    .bind(customer_id)
    .fetch_optional(db)
    .await?
    .ok_or_else(|| ApiError::not_found("Không tìm thấy khách hàng."))?;

    let (customer, saved_addresses) = map_customer_row(&row)?;
    let (settings, _) = crate::storage::settings::get_commerce_settings(db).await?;
    let orders = list_customer_orders(db, customer_id).await?;
    Ok(AdminCommerceCustomerDetail {
        customer,
        currency: settings.currency,
        saved_addresses,
        orders,
    })
}
