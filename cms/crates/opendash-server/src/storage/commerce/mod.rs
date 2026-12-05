pub mod cart;
pub mod cart_cookies;
pub mod checkout;
pub mod checkout_prep;
pub mod discounts;
pub mod order_queries;
pub mod order_types;
pub mod orders;
pub mod products;
pub mod provisioning;
pub mod shipping;
pub mod storefront;
pub mod storefront_hydration;

use sqlx::SqliteConnection;

use crate::error::ApiResult;

pub use cart::*;
pub use cart_cookies::*;
pub use checkout::*;
pub use checkout_prep::*;
pub use discounts::*;
pub use order_queries::*;
pub use order_types::*;
pub use orders::*;
pub use products::*;
pub use provisioning::*;
pub use shipping::*;
pub use storefront::*;
pub use storefront_hydration::*;

/// Disposes transient shopping carts and checkout reservations when restoring a backup copy,
/// while preserving saved products, variants, and immutable order history.
pub async fn sanitize_restored_commerce_in_conn(conn: &mut SqliteConnection) -> ApiResult<()> {
    let has_commerce_tables: i64 = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type = 'table' AND name = 'commerce_carts')",
    )
    .fetch_one(&mut *conn)
    .await?;
    if has_commerce_tables != 0 {
        sqlx::query("DELETE FROM commerce_inventory_reservations")
            .execute(&mut *conn)
            .await?;
        sqlx::query("DELETE FROM commerce_carts")
            .execute(&mut *conn)
            .await?;
    }
    Ok(())
}
