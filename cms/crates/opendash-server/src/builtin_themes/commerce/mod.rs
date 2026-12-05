pub const SHOP_HTML: &str = include_str!("shop.html");
pub const CART_HTML: &str = include_str!("cart.html");
pub const CHECKOUT_HTML: &str = include_str!("checkout.html");
pub const ORDER_RECEIVED_HTML: &str = include_str!("order-received.html");
pub const ORDER_LOOKUP_HTML: &str = include_str!("order-lookup.html");
pub const ACCOUNT_HTML: &str = include_str!("account.html");
pub const ACCOUNT_ORDERS_HTML: &str = include_str!("account-orders.html");
pub const DOWNLOAD_CLAIM_HTML: &str = include_str!("download-claim.html");
pub const TAXONOMY_PRODUCT_HTML: &str = include_str!("taxonomy-product.html");

pub fn builtin_commerce_template(slug: &str) -> Option<&'static str> {
    match slug {
        "shop" => Some(SHOP_HTML),
        "cart" => Some(CART_HTML),
        "checkout" => Some(CHECKOUT_HTML),
        "order-received" => Some(ORDER_RECEIVED_HTML),
        "order-lookup" => Some(ORDER_LOOKUP_HTML),
        "account" => Some(ACCOUNT_HTML),
        "account-orders" => Some(ACCOUNT_ORDERS_HTML),
        "download-claim" => Some(DOWNLOAD_CLAIM_HTML),
        "taxonomy-product" => Some(TAXONOMY_PRODUCT_HTML),
        _ => None,
    }
}
