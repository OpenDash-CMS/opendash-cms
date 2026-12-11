# OpenDash Storefront Theme

Slim production reference storefront theme for OpenDash Commerce (`theme_id: "opendash-storefront"`).

Includes:
- Token-First V2 design tokens with `tailwind: "runtime"` and zero external CDNs
- Header (`template-part/header.html`) with off-canvas right mobile drawer menu, `core/product-search` live catalog search, and `core/cart-badge` slide-over drawer trigger
- Home (`index.html`) and Studio patterns featuring `core/product-categories` and `core/product-list` (`grid` / `row` / `slider` — 100% built-in `core/*` blocks in active templates and patterns)
- Studio product single template (`single-product.html`) with breadcrumbs, zoomable `core/product-gallery`, variant matrix `core/product-buy-box` (Buy Now + sticky mobile bar), customer reviews, and related products
- 100% Core Commerce pages (`/shop`, `/cart`, `/checkout`, `/orders/*`, `/account*`, `/downloads/claim`) powered automatically by Core built-in templates and global `/assets/opendash-commerce.{css,js}` shell (zero duplicate `templates/commerce/` overrides needed)
- Bilingual EN + VI gettext catalogs (`languages/`) and retained `blocks/featured-drop/` compatibility fixture for upgrade E2E coverage
