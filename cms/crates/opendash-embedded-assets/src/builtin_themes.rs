use std::collections::BTreeMap;

/// Public Tailwind v4 stylesheet compiled at build time (`opendash-tailwind.css`).
pub const PUBLIC_TAILWIND_CSS: &[u8] =
    include_bytes!("../../opendash-server/src/builtin_themes/opendash-tailwind.css");
/// Public interactive block helper runtime (`opendash-blocks.js`).
pub const PUBLIC_BLOCKS_JS: &[u8] =
    include_bytes!("../../opendash-server/src/builtin_themes/opendash-blocks.js");
/// Public Studio/Preview Tailwind runtime (`opendash-tailwind-runtime.js`).
pub const PUBLIC_TAILWIND_RUNTIME_JS: &[u8] =
    include_bytes!("../../opendash-server/src/builtin_themes/opendash-tailwind-runtime.js");
/// Public Core E-Commerce interactive storefront helper (`opendash-commerce.js`).
pub const PUBLIC_COMMERCE_JS: &[u8] =
    include_bytes!("../../opendash-server/src/builtin_themes/opendash-commerce.js");
/// Public Core E-Commerce storefront stylesheet (`opendash-commerce.css`).
pub const PUBLIC_COMMERCE_CSS: &[u8] =
    include_bytes!("../../opendash-server/src/builtin_themes/opendash-commerce.css");

const STARTER_THEME_JSON: &str =
    include_str!("../../opendash-server/src/builtin_themes/opendash-starter/theme.json");
const STARTER_VI_MO: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/opendash-starter-vi.mo"));

pub const STARTER_THEME_ID: &str = "opendash-starter";
pub const STARTER_THEME_NAME: &str = "OpenDash Starter";
pub const STARTER_THEME_VERSION: &str = "2.0.0";

pub const fn public_tailwind_css() -> &'static [u8] {
    PUBLIC_TAILWIND_CSS
}

pub const fn public_blocks_js() -> &'static [u8] {
    PUBLIC_BLOCKS_JS
}

pub const fn public_tailwind_runtime_js() -> &'static [u8] {
    PUBLIC_TAILWIND_RUNTIME_JS
}

pub const fn public_commerce_js() -> &'static [u8] {
    PUBLIC_COMMERCE_JS
}

pub const fn public_commerce_css() -> &'static [u8] {
    PUBLIC_COMMERCE_CSS
}

pub mod commerce {
    pub const SHOP_HTML: &str =
        include_str!("../../opendash-server/src/builtin_themes/commerce/shop.html");
    pub const CART_HTML: &str =
        include_str!("../../opendash-server/src/builtin_themes/commerce/cart.html");
    pub const CHECKOUT_HTML: &str =
        include_str!("../../opendash-server/src/builtin_themes/commerce/checkout.html");
    pub const ORDER_RECEIVED_HTML: &str =
        include_str!("../../opendash-server/src/builtin_themes/commerce/order-received.html");
    pub const ORDER_LOOKUP_HTML: &str =
        include_str!("../../opendash-server/src/builtin_themes/commerce/order-lookup.html");
    pub const ACCOUNT_HTML: &str =
        include_str!("../../opendash-server/src/builtin_themes/commerce/account.html");
    pub const ACCOUNT_ORDERS_HTML: &str =
        include_str!("../../opendash-server/src/builtin_themes/commerce/account-orders.html");
    pub const DOWNLOAD_CLAIM_HTML: &str =
        include_str!("../../opendash-server/src/builtin_themes/commerce/download-claim.html");
    pub const TAXONOMY_PRODUCT_HTML: &str =
        include_str!("../../opendash-server/src/builtin_themes/commerce/taxonomy-product.html");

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
}

pub const fn starter_theme_json() -> &'static str {
    STARTER_THEME_JSON
}

/// Returns a full map of built-in OpenDash Starter V1 theme files, with `opendash-starter-vi.mo` compiled in `build.rs`.
pub fn builtin_starter_theme_files() -> BTreeMap<String, Vec<u8>> {
    macro_rules! starter_files {
        ($( $rel:literal ),* $(,)?) => {
            BTreeMap::from([
                $(
                    (
                        $rel.to_owned(),
                        include_bytes!(concat!(
                            "../../opendash-server/src/builtin_themes/opendash-starter/",
                            $rel
                        ))
                        .to_vec(),
                    ),
                )*
                ("theme.json".to_owned(), STARTER_THEME_JSON.as_bytes().to_vec()),
                ("languages/opendash-starter-vi.mo".to_owned(), STARTER_VI_MO.to_vec()),
            ])
        };
    }

    starter_files![
        "404.html",
        "archive-post.html",
        "archive.html",
        "assets/screenshot.png",
        "assets/style.css",
        "index.html",
        "languages/opendash-starter-vi.po",
        "languages/opendash-starter.pot",
        "page-layouts/canvas.html",
        "page-layouts/default.html",
        "page-layouts/full-width.html",
        "page.html",
        "search.html",
        "single-post.html",
        "single.html",
        "taxonomy.html",
        "template-part/footer.html",
        "template-part/header.html",
    ]
}
