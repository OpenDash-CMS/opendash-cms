pub mod admin_products;
pub mod admin_settings;

use axum::{
    Router,
    routing::{get, post},
};

use crate::app::AppState;

pub fn mount_commerce_routes(router: Router<AppState>) -> Router<AppState> {
    router
        .route(
            "/api/admin/commerce/settings",
            get(crate::routes::commerce::admin_settings::get_commerce_settings_handler)
                .put(crate::routes::commerce::admin_settings::put_commerce_settings_handler),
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
                .put(crate::routes::commerce::admin_products::put_product_commerce_handler),
        )
}
