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
const STOREFRONT_THEME_JSON: &str =
    include_str!("../../opendash-server/src/builtin_themes/opendash-storefront/theme.json");
const STOREFRONT_VI_MO: &[u8] =
    include_bytes!(concat!(env!("OUT_DIR"), "/opendash-storefront-vi.mo"));
const STOREFRONT_EN_MO: &[u8] =
    include_bytes!(concat!(env!("OUT_DIR"), "/opendash-storefront-en.mo"));

pub const STARTER_THEME_ID: &str = "opendash-starter";
pub const STARTER_THEME_NAME: &str = "OpenDash Starter";
pub const STARTER_THEME_VERSION: &str = "3.0.0";

pub const STOREFRONT_THEME_ID: &str = "opendash-storefront";
pub const STOREFRONT_THEME_NAME: &str = "OpenDash Storefront";
pub const STOREFRONT_THEME_VERSION: &str = "1.1.0";

#[derive(Debug, Clone, Copy)]
pub struct BuiltinThemeSpec {
    pub theme_id: &'static str,
    pub name: &'static str,
    pub version: &'static str,
    pub default_active: bool,
    pub required_fallback: bool,
    pub files: fn() -> BTreeMap<String, Vec<u8>>,
}

pub const BUILTIN_THEMES: &[BuiltinThemeSpec] = &[
    BuiltinThemeSpec {
        theme_id: STARTER_THEME_ID,
        name: STARTER_THEME_NAME,
        version: STARTER_THEME_VERSION,
        default_active: true,
        required_fallback: true,
        files: builtin_starter_theme_files,
    },
    BuiltinThemeSpec {
        theme_id: STOREFRONT_THEME_ID,
        name: STOREFRONT_THEME_NAME,
        version: STOREFRONT_THEME_VERSION,
        default_active: false,
        required_fallback: false,
        files: builtin_storefront_theme_files,
    },
];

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
    pub const CATALOG_BODY_HTML: &str =
        include_str!("../../opendash-server/src/builtin_themes/commerce/_catalog-body.html");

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

pub const fn storefront_theme_json() -> &'static str {
    STOREFRONT_THEME_JSON
}

pub fn builtin_theme_files(theme_id: &str) -> Option<BTreeMap<String, Vec<u8>>> {
    BUILTIN_THEMES
        .iter()
        .find(|spec| spec.theme_id == theme_id)
        .map(|spec| (spec.files)())
}

pub fn is_builtin_theme_id(theme_id: &str) -> bool {
    BUILTIN_THEMES.iter().any(|spec| spec.theme_id == theme_id)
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
        "assets/fonts/FONT-LICENSES.txt",
        "assets/fonts/inter-latin-vietnamese.woff2",
        "assets/fonts/jetbrains-mono-latin-vietnamese.woff2",
        "assets/fonts/space-grotesk-latin-vietnamese.woff2",
        "assets/preferences.mjs",
        "assets/reader-tools.mjs",
        "assets/screenshot.webp",
        "assets/starter.mjs",
        "assets/style.css",
        "index.html",
        "languages/opendash-starter-vi.po",
        "languages/opendash-starter.pot",
        "page-layouts/canvas.html",
        "page-layouts/default.html",
        "page-layouts/full-width.html",
        "page.html",
        "patterns/blog-hero.json",
        "patterns/contact-intro.json",
        "patterns/feature-grid.json",
        "patterns/showcase-grid.json",
        "patterns/tools-grid.json",
        "search.html",
        "single-post.html",
        "single.html",
        "taxonomy.html",
        "template-part/archive-heading.html",
        "template-part/article-breadcrumb.html",
        "template-part/article-cover.html",
        "template-part/article-meta.html",
        "template-part/article-related.html",
        "template-part/article-sidebar.html",
        "template-part/article-tags-profile.html",
        "template-part/article-toc.html",
        "template-part/article-tools.html",
        "template-part/contact-cta.html",
        "template-part/editorial-profile.html",
        "template-part/footer.html",
        "template-part/header.html",
        "template-part/home-featured.html",
        "template-part/home-hero.html",
        "template-part/home-latest-heading.html",
        "template-part/not-found-0.html",
        "template-part/not-found-1.html",
        "template-part/not-found-2.html",
        "template-part/not-found-3.html",
        "template-part/not-found-4.html",
        "template-part/page-context.html",
        "template-part/search-heading.html",
    ]
}

/// Returns a full map of built-in OpenDash Storefront V1 theme files, with compiled `.mo` catalogs built in `build.rs`.
pub fn builtin_storefront_theme_files() -> BTreeMap<String, Vec<u8>> {
    macro_rules! storefront_files {
        ($( $rel:literal ),* $(,)?) => {
            BTreeMap::from([
                $(
                    (
                        $rel.to_owned(),
                        include_bytes!(concat!(
                            "../../opendash-server/src/builtin_themes/opendash-storefront/",
                            $rel
                        ))
                        .to_vec(),
                    ),
                )*
                ("theme.json".to_owned(), STOREFRONT_THEME_JSON.as_bytes().to_vec()),
                ("languages/opendash-storefront-vi.mo".to_owned(), STOREFRONT_VI_MO.to_vec()),
                ("languages/opendash-storefront-en.mo".to_owned(), STOREFRONT_EN_MO.to_vec()),
            ])
        };
    }

    storefront_files![
        "404.html",
        "archive-product.html",
        "archive.html",
        "assets/screenshot.png",
        "assets/style.css",
        "index.html",
        "languages/opendash-storefront-en.po",
        "languages/opendash-storefront-vi.po",
        "languages/opendash-storefront.pot",
        "page-layouts/canvas.html",
        "page-layouts/default.html",
        "page-layouts/full-width.html",
        "page.html",
        "patterns/featured_categories.json",
        "patterns/product_showcase.json",
        "patterns/product_cards.json",
        "patterns/store_hero.json",
        "search.html",
        "single-product.html",
        "single.html",
        "taxonomy.html",
        "template-part/footer.html",
        "template-part/header.html",
    ]
}
