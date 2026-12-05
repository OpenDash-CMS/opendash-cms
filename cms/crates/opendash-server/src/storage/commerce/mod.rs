use sqlx::SqliteConnection;

use crate::error::ApiResult;

/// Disposes transient shopping carts and checkout reservations when restoring a backup copy,
/// while preserving saved products, variants, and immutable order history.
pub async fn sanitize_restored_commerce_in_conn(conn: &mut SqliteConnection) -> ApiResult<()> {
    sqlx::query("DELETE FROM commerce_inventory_reservations")
        .execute(&mut *conn)
        .await?;
    sqlx::query("DELETE FROM commerce_carts")
        .execute(&mut *conn)
        .await?;
    Ok(())
}
