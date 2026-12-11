# Storefront Demo Fixture

Deterministic `SiteBlueprintV1` (`blueprint.json`) pairing pre-installed built-in `opendash-storefront` (`cms/crates/opendash-server/src/builtin_themes/opendash-storefront/`) with OpenDash Commerce English USD demo data.

Provisioned items:
- Active theme: `opendash-storefront` (`en`, `America/New_York`) + primary & footer navigation menus + `store-home`, `about`, and `contact` (`core/contact-form`) pages composed with 100% built-in `core/*` blocks
- Commerce configuration: enabled in USD (`$`, US domestic Standard `$6.00` (free over `$75.00`) / Express `$18.00` & International `$18.00`), English COD & Bank Transfer, `WELCOME10` (`10%`, `value_minor: 1000`, min `$50`) and `FREESHIP75` (free shipping, min `$75`)
- Taxonomy terms (`apparel`, `accessories`, `workspace`, `digital-kits`; `bestseller`, `new-arrival`, `featured`) and optimized `640×640` WebP inline base64 product media (`8` images)
- `8` English products across all core catalog shapes:
  1. Variable apparel (`opendash-heavyweight-tee` — Size `S`/`M`/`L` × Color `Obsidian`/`Chalk`; `opendash-field-hoodie` — Size `M`/`L`/`XL` × Color `Slate`/`Charcoal`)
  2. Simple physical accessories & workspace gear (`opendash-twill-cap`, `opendash-canvas-tote`, `opendash-insulated-tumbler`, `opendash-merino-desk-mat`, `opendash-aluminum-stand`)
  3. Instant digital product (`opendash-commerce-starter-kit`, `requires_shipping: false`)
