macro_rules! declarative_tpl {
    ($id:literal) => {
        Some(include_str!(concat!(
            "../../opendash-server/src/builtin_blocks/",
            $id,
            "/render.html"
        )))
    };
}

macro_rules! define_core_blocks {
    ($( $id:literal => $tpl:expr ),* $(,)?) => {
        /// 100 Core Blocks: 89 `NativeRust` (`None` template) + 11 `CompiledTemplate` (`Some(render.html)`).
        pub const EMBEDDED_CORE_BLOCK_SOURCES: &[(&str, Option<&str>)] = &[
            $(
                (
                    include_str!(concat!(
                        "../../opendash-server/src/builtin_blocks/",
                        $id,
                        "/block.json"
                    )),
                    $tpl,
                ),
            )*
        ];

        /// Returns all embedded core block `(block.json, Option<render.html>)` definitions.
        pub const fn embedded_core_block_sources() -> &'static [(&'static str, Option<&'static str>)] {
            EMBEDDED_CORE_BLOCK_SOURCES
        }

        /// Looks up a single core block's raw `block.json` schema by short id or `core/<id>`.
        pub fn core_block_json(id: &str) -> Option<&'static str> {
            let short = id.strip_prefix("core/").unwrap_or(id);
            match short {
                $(
                    $id => Some(include_str!(concat!(
                        "../../opendash-server/src/builtin_blocks/",
                        $id,
                        "/block.json"
                    ))),
                )*
                _ => None,
            }
        }
    };
}

define_core_blocks! {
    // Layout (4 NativeRust)
    "section" => None,
    "row" => None,
    "column" => None,
    "stack" => None,
    // Core Leaf (10 NativeRust)
    "heading" => None,
    "text" => None,
    "html" => None,
    "image" => None,
    "video" => None,
    "button" => None,
    "badge" => None,
    "icon" => None,
    "divider" => None,
    "spacer" => None,
    // Runtime & Template (25 NativeRust)
    "list" => None,
    "term-list" => None,
    "contact-form" => None,
    "search-form" => None,
    "search-results" => None,
    "pattern-ref" => None,
    "template-part" => None,
    "site-brand" => None,
    "language-switcher" => None,
    "menu" => None,
    "breadcrumbs" => None,
    "entry-title" => None,
    "entry-featured-image" => None,
    "entry-meta" => None,
    "entry-excerpt" => None,
    "entry-content" => None,
    "entry-terms" => None,
    "entry-field" => None,
    "entry-related" => None,
    "entry-nav" => None,
    "archive-title" => None,
    "archive-description" => None,
    "archive-featured-image" => None,
    "archive-loop" => None,
    "loop-item" => None,
    "archive-pagination" => None,
    // CompiledTemplate (9 blocks)
    "banner" => declarative_tpl!("banner"),
    "card" => declarative_tpl!("card"),
    "accordion" => declarative_tpl!("accordion"),
    "accordion-item" => declarative_tpl!("accordion-item"),
    "social-follow" => declarative_tpl!("social-follow"),
    "stats" => declarative_tpl!("stats"),
    "testimonial" => declarative_tpl!("testimonial"),
    "logo-strip" => declarative_tpl!("logo-strip"),
    "feature-list" => declarative_tpl!("feature-list"),
    // Interactive & Embedded (10 NativeRust)
    "tabs" => None,
    "tab-panel" => None,
    "slider" => None,
    "slide" => None,
    "gallery" => None,
    "social-share" => None,
    "popup" => None,
    "toc" => None,
    "embed" => None,
    "countdown" => None,
    // Commerce (10 NativeRust)
    "product-card" => None,
    "product-price" => None,
            "customer-downloads" => None,
            "customer-addresses" => None,
            "customer-orders" => None,
            "customer-account" => None,
            "checkout-form" => None,
            "order-tracking" => None,
            "order-confirmation" => None,
            "cart-summary" => None,
            "cart-coupon" => None,
            "cart-items" => None,
            "checkout-submit" => None,
            "checkout-summary" => None,
            "payment-methods" => None,
            "shipping-methods" => None,
            "checkout-address" => None,
            "checkout-contact" => None,
            "commerce-condition" => None,
            "product-field" => None,
    "product-rating" => None,
    "product-stock" => None,
    "product-variants" => None,
    "product-quantity" => None,
    "product-add-to-cart" => None,
    "product-attributes" => None,
    "product-filters" => None,
    "product-sort" => None,
    "product-active-filters" => None,
    "product-list" => None,
    "product-categories" => None,
    "product-search" => None,
    "product-gallery" => None,
    "product-buy-box" => None,
    "cart-badge" => None,
    "wishlist-badge" => None,
    "mini-cart" => None,
    "related-products" => None,
    "product-reviews" => None,
    // CompiledTemplate (2 more blocks -> 11 total)
    "pricing-card" => declarative_tpl!("pricing-card"),
    "spec-list" => declarative_tpl!("spec-list"),
}
