pub mod admin_analytics;
pub mod admin_csv;
pub mod admin_downloads;
pub mod admin_flash_sales;
pub mod admin_inventory;
pub mod admin_orders;
pub mod admin_permalinks;
pub mod admin_products;
pub mod admin_reviews;
pub mod admin_settings;
pub mod public_account;
pub mod public_batch;
pub mod public_cart;
pub mod public_catalog;
pub mod public_checkout;
pub mod public_downloads;
pub mod public_reviews;
pub mod public_storefront;
pub mod public_wishlist;
pub mod rate_limit;
pub(crate) mod shop_builder_render;
pub(crate) mod storefront_catalog;
pub(crate) mod storefront_context;
pub(crate) mod storefront_labels;
pub(crate) mod storefront_render;
pub(crate) mod storefront_taxonomy;

pub use rate_limit::CommerceRateLimiter;

#[derive(Clone, Default)]
pub struct PublicCatalogRateLimiter(pub CommerceRateLimiter);

impl PublicCatalogRateLimiter {
    pub fn new() -> Self {
        Self(CommerceRateLimiter::new())
    }
}

use axum::{
    Router,
    extract::DefaultBodyLimit,
    routing::{delete, get, patch, post, put},
};

use crate::app::AppState;

pub fn mount_commerce_routes(router: Router<AppState>) -> Router<AppState> {
    router
        .route(
            "/api/admin/commerce/attributes",
            get(crate::routes::commerce::admin_settings::list_attributes)
                .put(crate::routes::commerce::admin_settings::save_attribute),
        )
        .route(
            "/api/admin/commerce/settings",
            get(crate::routes::commerce::admin_settings::get_commerce_settings_handler)
                .put(crate::routes::commerce::admin_settings::put_commerce_settings_handler),
        )
        .route(
            "/api/admin/settings/commerce-permalinks",
            get(crate::routes::commerce::admin_permalinks::get_commerce_permalinks_handler)
                .put(crate::routes::commerce::admin_permalinks::put_commerce_permalinks_handler),
        )
        .route(
            "/api/admin/commerce/toggle",
            post(crate::routes::commerce::admin_settings::toggle_commerce_handler),
        )
        .route(
            "/api/admin/commerce/purge",
            post(crate::routes::commerce::admin_settings::purge_commerce_handler),
        )
        .route(
            "/api/admin/commerce/products",
            get(crate::routes::commerce::admin_products::list_commerce_products_handler),
        )
        .route(
            "/api/admin/commerce/products/{entry_id}",
            get(crate::routes::commerce::admin_products::get_product_commerce_handler)
                .put(crate::routes::commerce::admin_products::put_product_commerce_handler)
                .layer(DefaultBodyLimit::max(1024 * 1024)),
        )
        .route(
            "/api/admin/commerce/products/{entry_id}/digital-files",
            get(crate::routes::commerce::admin_downloads::list_digital_files_handler),
        )
        .route(
            "/api/admin/commerce/products/{entry_id}/digital-files/upload",
            post(crate::routes::commerce::admin_downloads::upload_digital_file_handler).layer(
                DefaultBodyLimit::max(opendash_core::commerce::MAX_DIGITAL_FILE_BYTES + 64 * 1024),
            ),
        )
        .route(
            "/api/admin/commerce/products/{entry_id}/digital-files/external",
            post(crate::routes::commerce::admin_downloads::create_external_digital_file_handler),
        )
        .route(
            "/api/admin/commerce/digital-files/{file_id}",
            delete(crate::routes::commerce::admin_downloads::delete_digital_file_handler),
        )
        .route(
            "/api/admin/commerce/inventory/ledger",
            get(crate::routes::commerce::admin_inventory::list_inventory_ledger_handler),
        )
        .route(
            "/api/admin/commerce/inventory/adjust",
            post(crate::routes::commerce::admin_inventory::adjust_inventory_handler),
        )
        .route(
            "/api/admin/commerce/discounts",
            get(crate::routes::commerce::admin_orders::list_discounts_handler)
                .post(crate::routes::commerce::admin_orders::create_discount_handler),
        )
        .route(
            "/api/admin/commerce/discounts/{id}",
            put(crate::routes::commerce::admin_orders::update_discount_handler)
                .delete(crate::routes::commerce::admin_orders::delete_discount_handler),
        )
        .route(
            "/api/admin/commerce/flash-sales",
            get(crate::routes::commerce::admin_flash_sales::list_flash_sales_handler)
                .post(crate::routes::commerce::admin_flash_sales::create_flash_sale_handler),
        )
        .route(
            "/api/admin/commerce/flash-sales/{id}",
            get(crate::routes::commerce::admin_flash_sales::get_flash_sale_handler)
                .put(crate::routes::commerce::admin_flash_sales::update_flash_sale_handler)
                .delete(crate::routes::commerce::admin_flash_sales::delete_flash_sale_handler),
        )
        .route(
            "/api/admin/commerce/shipping-zones",
            get(crate::routes::commerce::admin_orders::list_shipping_zones_handler)
                .put(crate::routes::commerce::admin_orders::put_shipping_zones_handler),
        )
        .route(
            "/api/admin/commerce/orders",
            get(crate::routes::commerce::admin_orders::list_orders_handler),
        )
        .route(
            "/api/admin/commerce/orders/{id}",
            get(crate::routes::commerce::admin_orders::get_order_detail_handler),
        )
        .route(
            "/api/admin/commerce/orders/{id}/fulfillment",
            post(crate::routes::commerce::admin_orders::transition_order_fulfillment_handler),
        )
        .route(
            "/api/admin/commerce/orders/{id}/payment",
            post(crate::routes::commerce::admin_orders::transition_order_payment_handler),
        )
        .route(
            "/api/admin/commerce/orders/{id}/note",
            post(crate::routes::commerce::admin_orders::add_order_note_handler),
        )
        .route(
            "/api/admin/commerce/reviews",
            get(crate::routes::commerce::admin_reviews::list_reviews_handler),
        )
        .route(
            "/api/admin/commerce/reviews/{id}",
            patch(crate::routes::commerce::admin_reviews::moderate_review_handler)
                .delete(crate::routes::commerce::admin_reviews::delete_review_handler),
        )
        .route(
            "/api/admin/commerce/overview",
            get(crate::routes::commerce::admin_analytics::get_commerce_overview_handler),
        )
        .route(
            "/api/admin/commerce/customers",
            get(crate::routes::commerce::admin_analytics::list_commerce_customers_handler),
        )
        .route(
            "/api/admin/commerce/customers/{id}",
            get(crate::routes::commerce::admin_analytics::get_commerce_customer_detail_handler),
        )
        .route(
            "/api/admin/commerce/products/bulk",
            post(crate::routes::commerce::admin_products::bulk_commerce_products_handler)
                .layer(DefaultBodyLimit::max(1024 * 1024)),
        )
        .route(
            "/api/admin/commerce/variants/{variant_id}/quick",
            patch(crate::routes::commerce::admin_products::quick_update_variant_handler),
        )
        .route(
            "/api/admin/commerce/orders/{id}/shipping",
            patch(crate::routes::commerce::admin_orders::update_order_shipping_handler),
        )
        .route(
            "/api/admin/commerce/orders/{id}/resend-email",
            post(crate::routes::commerce::admin_orders::resend_order_email_handler),
        )
        .route(
            "/api/admin/commerce/orders/{id}/print",
            get(crate::routes::commerce::admin_orders::print_order_handler),
        )
        .route(
            "/api/admin/commerce/export/products.csv",
            get(crate::routes::commerce::admin_csv::export_products_csv_handler),
        )
        .route(
            "/api/admin/commerce/export/orders.csv",
            get(crate::routes::commerce::admin_csv::export_orders_csv_handler),
        )
        .route(
            "/api/admin/commerce/import/products.csv",
            post(crate::routes::commerce::admin_csv::import_products_csv_handler)
                .layer(DefaultBodyLimit::max(5 * 1024 * 1024)),
        )
        .route(
            "/api/public/commerce/products",
            get(crate::routes::commerce::public_catalog::list_public_catalog_products_handler),
        )
        .route(
            "/api/public/commerce/products/batch",
            get(crate::routes::commerce::public_batch::get_public_products_batch_handler),
        )
        .route(
            "/api/public/commerce/products/{entry_id}",
            get(crate::routes::commerce::public_batch::get_public_product_detail_handler),
        )
        .route(
            "/api/public/commerce/cart",
            get(crate::routes::commerce::public_cart::get_cart_handler),
        )
        .route(
            "/api/public/commerce/cart/items",
            post(crate::routes::commerce::public_cart::add_cart_item_handler),
        )
        .route(
            "/api/public/commerce/cart/items/{variant_id}",
            patch(crate::routes::commerce::public_cart::update_cart_item_handler)
                .delete(crate::routes::commerce::public_cart::remove_cart_item_handler),
        )
        .route(
            "/api/public/commerce/cart/coupon",
            post(crate::routes::commerce::public_cart::apply_cart_coupon_handler),
        )
        .route(
            "/api/public/commerce/shipping-quote",
            post(crate::routes::commerce::public_cart::quote_shipping_handler),
        )
        .route(
            "/api/public/commerce/checkout/reserve",
            post(crate::routes::commerce::public_checkout::reserve_checkout_handler),
        )
        .route(
            "/api/public/commerce/checkout",
            post(crate::routes::commerce::public_checkout::submit_checkout_handler),
        )
        .route(
            "/api/public/commerce/orders/lookup",
            post(crate::routes::commerce::public_checkout::lookup_public_order_handler),
        )
        .route(
            "/api/public/commerce/downloads/{grant_id}",
            post(crate::routes::commerce::public_downloads::claim_download_handler),
        )
        .route(
            "/api/public/commerce/account/orders",
            get(crate::routes::commerce::public_account::list_account_orders_handler),
        )
        .route(
            "/api/public/commerce/account/orders/{order_number}",
            get(crate::routes::commerce::public_account::get_account_order_detail_handler),
        )
        .route(
            "/api/public/commerce/account/addresses",
            get(crate::routes::commerce::public_account::get_account_addresses_handler)
                .put(crate::routes::commerce::public_account::put_account_addresses_handler),
        )
        .route(
            "/api/public/commerce/account/wishlist",
            get(crate::routes::commerce::public_wishlist::get_wishlist_handler)
                .post(crate::routes::commerce::public_wishlist::add_wishlist_item_handler),
        )
        .route(
            "/api/public/commerce/account/wishlist/merge",
            post(crate::routes::commerce::public_wishlist::merge_wishlist_handler),
        )
        .route(
            "/api/public/commerce/account/wishlist/{entry_id}",
            delete(crate::routes::commerce::public_wishlist::remove_wishlist_item_handler),
        )
        .route(
            "/api/public/commerce/products/{entry_id}/reviews",
            get(crate::routes::commerce::public_reviews::get_product_reviews_handler)
                .post(crate::routes::commerce::public_reviews::post_product_review_handler),
        )
}
