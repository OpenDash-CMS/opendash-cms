use std::collections::BTreeMap;

use crate::starter_components;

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

const STARTER_THEME_JSON: &str =
    include_str!("../../opendash-server/src/builtin_themes/opendash-starter/theme.json");
const STARTER_VI_MO: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/opendash-starter-vi.mo"));

pub const STARTER_THEME_ID: &str = "opendash-starter";
pub const STARTER_THEME_NAME: &str = "OpenDash Starter";
pub const STARTER_THEME_VERSION: &str = "1.2.1";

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

    let mut files = starter_files![
        "blocks/archive-intro/block.json",
        "blocks/archive-intro/render.html",
        "404.html",
        "archive-post.html",
        "archive.html",
        "assets/screenshot.png",
        "assets/style.css",
        "blocks/feature-list/block.json",
        "blocks/feature-list/render.html",
        "blocks/footer-brand/block.json",
        "blocks/footer-brand/render.html",
        "blocks/footer-navigation/block.json",
        "blocks/footer-navigation/render.html",
        "blocks/header-brand/block.json",
        "blocks/header-brand/render.html",
        "blocks/header-cta/block.json",
        "blocks/header-cta/render.html",
        "blocks/header-language/block.json",
        "blocks/header-language/render.html",
        "blocks/header-navigation/block.json",
        "blocks/header-navigation/render.html",
        "blocks/header-search/block.json",
        "blocks/header-search/render.html",
        "blocks/icon-box/block.json",
        "blocks/icon-box/render.html",
        "blocks/logo-strip/block.json",
        "blocks/logo-strip/render.html",
        "blocks/post-card/block.json",
        "blocks/post-card/render.html",
        "blocks/quote-box/block.json",
        "blocks/quote-box/render.html",
        "blocks/stats-bar/block.json",
        "blocks/stats-bar/render.html",
        "blocks/testimonial/block.json",
        "blocks/testimonial/render.html",
        "index.html",
        "languages/opendash-starter-vi.po",
        "languages/opendash-starter.pot",
        "page-layouts/canvas.html",
        "page-layouts/default.html",
        "page-layouts/full-width.html",
        "page.html",
        "patterns/about-story-split.json",
        "patterns/cta-newsletter-banner.json",
        "patterns/faq-accordion.json",
        "patterns/features-bento-grid.json",
        "patterns/hero-launchpad.json",
        "patterns/pricing-tiers.json",
        "search.html",
        "single-post.html",
        "single.html",
        "taxonomy.html",
        "template-part/footer.html",
        "template-part/header.html",
        "template-part/home-heading.html",
        "template-part/language-switcher.html",
        "template-part/not-found-0.html",
        "template-part/not-found-1.html",
        "template-part/not-found-2.html",
        "template-part/not-found-3.html",
        "template-part/page-fields.html",
        "template-part/post-card.html",
        "template-part/taxonomy-eyebrow.html",
        "template-part/search-heading.html",
        "template-part/single-fields.html",
        "template-part/single-navigation.html",
        "template-part/single-post-fields.html",
        "template-part/single-post-navigation.html",
    ];
    starter_components::append(&mut files);
    files
}
