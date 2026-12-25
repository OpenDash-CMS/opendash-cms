pub mod account;
pub mod analytics;
pub mod attribute_filters;
pub mod attributes;
pub mod campaign_blocks;
pub mod cart;
pub mod cart_cookies;
pub mod checkout;
pub mod checkout_prep;
pub mod csv_io;
pub mod customers_admin;
pub mod digital_files;
pub mod discounts;
pub mod downloads;
pub mod flash_sale_checkout;
pub mod flash_sale_hydrate;
pub mod flash_sales;
pub mod inventory;
pub mod main_catalog_hydration;
pub(crate) mod order_accounting;
pub mod order_ops;
pub mod order_print;
pub mod order_queries;
pub mod order_types;
pub mod orders;
pub mod orders_gateway;
pub mod orders_gateway_types;
pub mod product_media;
pub mod product_ops;
pub mod products;
pub mod provisioning;
pub mod public_batch_hydrate;
pub mod related;
pub mod reviews;
pub mod reviews_admin;
pub mod reviews_types;
pub mod shipping;
pub mod storefront;
pub mod storefront_block_collectors;
pub mod storefront_enrich;
pub mod storefront_filters;
pub mod storefront_hydration;
pub mod wishlist;

use sqlx::SqliteConnection;

use crate::error::ApiResult;

pub use account::*;
pub use analytics::*;
pub use campaign_blocks::*;
pub use cart::*;
pub use cart_cookies::*;
pub use checkout::*;
pub use checkout_prep::*;
pub use csv_io::*;
pub use customers_admin::*;
pub use digital_files::*;
pub use discounts::*;
pub use downloads::*;
pub use flash_sale_checkout::*;
pub use flash_sale_hydrate::*;
pub use flash_sales::*;
pub use inventory::*;
pub use main_catalog_hydration::*;
pub(crate) use order_accounting::*;
pub use order_ops::*;
pub use order_print::*;
pub use order_queries::*;
pub use order_types::*;
pub use orders::*;
pub use orders_gateway::*;
pub use orders_gateway_types::*;
pub use product_ops::*;
pub use products::*;
pub use provisioning::*;
pub use public_batch_hydrate::*;
pub use related::*;
pub use reviews::*;
pub use reviews_admin::*;
pub use reviews_types::*;
pub use shipping::*;
pub use storefront::*;
pub use storefront_enrich::*;
pub use storefront_filters::*;
pub use storefront_hydration::*;
pub use wishlist::*;
pub mod wave3_hooks;
pub use wave3_hooks::*;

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
    let has_grants_table: i64 = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type = 'table' AND name = 'commerce_download_grants')",
    )
    .fetch_one(&mut *conn)
    .await?;
    if has_grants_table != 0 {
        sqlx::query("UPDATE commerce_download_grants SET email_token_hash = NULL")
            .execute(&mut *conn)
            .await?;
    }
    let has_flash_sale_reservations: i64 = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type = 'table' AND name = 'commerce_flash_sale_reservations')",
    )
    .fetch_one(&mut *conn)
    .await?;
    if has_flash_sale_reservations != 0 {
        sqlx::query("DELETE FROM commerce_flash_sale_reservations")
            .execute(&mut *conn)
            .await?;
    }
    Ok(())
}
