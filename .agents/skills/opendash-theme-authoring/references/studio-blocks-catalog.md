# OpenDash Studio Core Blocks Catalog (Built-in Blocks) & Custom `BlockSchema`

See [Commerce layout, fields and responsive examples](theme-layout.md) before composing product templates.

## 1. Shipped Core blocks

Use [core-catalog.json](core-catalog.json) as an offline index. Search one ID at a time. Each blocks record has a raw manifest (distinguish omitted defaults and explicit null) and an expanded schema (nested field sets resolved by Core). Read field_types variants by context and flags, and field_sets by ID. Preserve array order. Ignore internal od_fs_* presentation markers when assembling props. Inspect allowed_parents, allowed_children, allowed_contexts, requires_context and provides_context before composing. Check [bindings and Commerce conditions](commerce-remote.md) and [layout](theme-layout.md).

For writes intersect candidates with the active catalog and use the target's schema, including theme and plugin extensions. A missing Commerce block stays unavailable even if listed here. Resolve icons for the target theme with list_theme_icons or GET /api/v1/themes/{slug}/icons. Follow revision and cursor, verify by name, restart pagination on conflicts. Never infer availability from block icon metadata.

Always compose layouts and dynamic CMS surfaces from available Core blocks before inventing custom `blocks/<slug>/` components. Discover them in MCP via `list_blocks` (returns cached Compact Digest by default; call `get_block_schema` for full `BlockSchema` V1 details of selected IDs).

<!-- contract:core-blocks:start -->
| Group | Block IDs | Notes & Context Rules |
| --- | --- | --- |
| **Layout & Structure (7)** | `core/section`, `core/row`, `core/column`, `core/stack`, `core/card`, `core/divider`, `core/spacer` | Canonical Token-First & Bento 2D hierarchy: `core/section` (`content_width`, `full_screen`, `surface` incl. `glass`, `bg_gradient`, `bg_video`, `reveal`, `spacing_y`, `border`, `sticky` on header) → `core/row` (12-col responsive grid) → `core/column` (`span` 1..12, `row_span` 1..4, `order`, `z_index`, `sticky_offset`, `surface`) / `core/stack` (`surface`, `z_index`, `radius`, `max_width`, `center_box`) → `core/card` (`surface: "glass"`, `reveal`) / leaf blocks. |
| **Content, Actions & Marketing (15)** | `core/heading`, `core/text`, `core/html`, `core/icon`, `core/button`, `core/badge`, `core/banner`, `core/stats`, `core/testimonial`, `core/logo-strip`, `core/feature-list`, `core/pricing-card`, `core/spec-list`, `core/countdown`, `core/pattern-ref` | Token-First surfaces/text (`--od-token-*` incl. `font-od-mono`), `core/icon` (200 core icons + theme `icons/*.svg`), `core/heading` (`font_family`/`tracking`/`line_height`/`italic`/`uppercase`/`margin`), `core/button` (`align` + `option_key`), `core/logo-strip` (`layout: "marquee"`), `core/pricing-card` & `core/spec-list` (`specs\|menu\|cards\|table`), `core/countdown` (`needs_blocks_js`, custom unit labels); `core/pattern-ref` is disallowed in `patterns/*.json`. |
| **Media (4)** | `core/image`, `core/video`, `core/gallery`, `core/embed` | `core/gallery` lightbox + `core/embed` HTTPS Privacy Facade / `richtext_nonces` iframe (`sandbox`/`allow`) use conditional `/assets/opendash-blocks.js` (`0` JS when unused). |
| **Interactive & Share (9)** | `core/tabs`, `core/tab-panel`, `core/accordion`, `core/accordion-item`, `core/slider`, `core/slide`, `core/popup`, `core/social-share`, `core/social-follow` | Powered automatically by server-flagged `/assets/opendash-blocks.js` (`< 16 KiB`); `core/slider` supports `1..6` `slides_per_view`. |
| **Site Chrome & Forms (7)** | `core/site-brand`, `core/menu`, `core/language-switcher`, `core/search-form`, `core/contact-form`, `core/template-part`, `core/toc` | Ideal for `template-part/header.html` (`core/site-brand`, `core/menu` `mobile_style: "inline\|drawer_right\|drawer_left"`), `footer.html`, contact pages, reusable theme parts (`core/template-part`), and article table of contents (`core/toc` is disallowed in `patterns/*.json` and `loop_item`). |
| **Dynamic & Curated Loops (2)** | `core/list`, `core/loop-item` | `core/list` supports both `query_mode: "dynamic"` and `query_mode: "manual"` (`include_ids` up to 24 mixed public CPT entries with locale translation & dedupe), `columns: 1..6`, and 3 presets (`cards_3col`, `minimal_list`, `featured_2col`). |
| **Single Entry Context (10)** | `core/breadcrumbs`, `core/entry-title`, `core/entry-excerpt`, `core/entry-content`, `core/entry-featured-image`, `core/entry-meta`, `core/entry-terms`, `core/entry-field`, `core/entry-nav`, `core/entry-related` | Use in `single*.html`, `page*.html`, `page-layouts/*.html`, and (where supported) `core/loop-item` (`core/entry-field` adapts to each mixed CPT item). |
| **Archive & Search Context (6)** | `core/archive-title`, `core/archive-description`, `core/archive-featured-image`, `core/archive-loop`, `core/archive-pagination`, `core/search-results` | Use in `archive*.html`, `taxonomy*.html`, `index.html`, and `search.html` (`core/archive-loop` supports `columns: 1..6`). |
| **Storefront views** | `core/product-list`, `core/product-categories`, `core/product-search`, `core/product-gallery`, `core/product-buy-box`, `core/cart-badge`, `core/mini-cart`, `core/related-products`, `core/product-reviews` | Storefront catalog list (`grid` / `row` / `slider`), category directory (`cards` / `pills`), live search input, zoom gallery lightbox, variant matrix buy-box (`Buy Now`, sticky mobile bar), slide-over cart drawer badge/mini-cart, related products, and customer reviews; active when `commerce_enabled = true` with global `/assets/opendash-commerce.{css,js}` shell. |
| Product cards | `core/product-card`, `core/product-field`, `core/product-price`, `core/product-rating`, `core/product-stock`, `core/product-attributes`, `core/product-variants`, `core/product-quantity`, `core/product-add-to-cart` | Resolve product context first. |
| Filtering and visibility | `core/product-active-filters`, `core/product-filters`, `core/product-sort`, `core/commerce-condition` | Match the active query and predicate context. |
| Cart and checkout | `core/cart-coupon`, `core/cart-items`, `core/cart-summary`, `core/checkout-address`, `core/checkout-contact`, `core/checkout-form`, `core/checkout-submit`, `core/checkout-summary`, `core/payment-methods`, `core/shipping-methods` | Preserve form ownership and route constraints. |
| Account and orders | `core/customer-account`, `core/customer-addresses`, `core/customer-downloads`, `core/customer-orders`, `core/order-confirmation`, `core/order-tracking` | Use corresponding transaction templates. |
<!-- contract:core-blocks:end -->

> **Legacy Alias Note:** Existing templates/blueprints using `core/product-grid` automatically render, validate, and edit identically via canonical alias to `core/product-list`. Prefer `core/product-list` for all new themes and patterns.

### Pattern eligibility

Check allowed_contexts for theme_pattern. A negation wins. A positive list needs theme_pattern or *. An absent list does not remove parent, child, data context or transaction rules. Check nested blocks too. Validate on the host before saving. Put route-bound components in the relevant template.

## 2. Custom Theme Block Schema (`blocks/<slug>/block.json`)

Custom theme blocks live at `blocks/<kebab-slug>/block.json` + `blocks/<kebab-slug>/render.html` (plus optional `blocks/<kebab-slug>/<helper>.html` helper partials included via `{% include %}`; up to `256` blocks per theme). Both theme and plugin declarative blocks run under trusted template validation (inline `<style>`/`<script>` permitted; only unclosed `<style>`/`</style`, NUL bytes, and `OD_*` internal nonce prefixes blocked), with plugins capped at `32` blocks (and `manifest.id <= 32`, no `<helper>.html` partials). `BlockSchema` uses `#[serde(deny_unknown_fields)]`.

> **Contract & Schema Sync Note:** `opendash schema block` and `BlockSchema` V1 require `"schema_version": 1`, `"id": "<owner>/<slug>"`, and `"render": "render.html"` (if connecting to an older pre-PR #697 remote host, **never use `block_id` or `template` in `block.json`!** Live `BlockCategory` validates `"layout"`, `"media"`, `"interactive"`, `"content"`, `"marketing"`, `"template"`, and `"plugin"`). Inside `patterns/*.json`, `BuilderDocument` (`opendash://schemas/builder`), and `blueprint.json` `BlockNode` trees, each node instance uses `{"id": "<unique-node-id>", "block_id": "<owner>/<slug>", "props": {...}, "children": [...]}`.

<!-- contract:block-schema-fields:start -->
| Field | Required | Type & Validation Rules |
| --- | --- | --- |
| `schema_version` | Yes | Integer `1` |
| `id` | Yes | `"<theme_id>/<kebab-slug>"` (owner prefix **must** equal `theme.json` `theme_id`, and both segments must be `<= 64` lowercase kebab-case chars for themes; `<= 32` for plugins) |
| `title` | Yes | Human-readable label shown in Studio block inserter |
| `category` | Yes | One of: `"layout"`, `"media"`, `"interactive"`, `"content"`, `"marketing"`, `"template"`, `"plugin"` |
| `icon` | No | Built-in or theme SVG icon name (`"sparkles"`, `"layout"`, `"code"`, etc.) |
| `render` | Yes | `"render.html"` (relative to `blocks/<kebab-slug>/`) |
| `supports_children` | No | Boolean (default `false`; if `true`, render child markup via `{{ children_html \| safe }}`) |
| `allowed_parents` | No | Optional allowlist of parent block IDs |
| `provides_context` | Core only | List of context IDs supplied to descendants, currently product |
| `requires_context` | Core only | List of required context IDs, currently product |
| `allowed_children` | No | Optional allowlist of child block IDs (max `128` constraint tokens across parent/child/context lists) |
| `allowed_contexts` | No | Optional context tokens (`["*"]`, `["loop_item"]`, `["!loop_item"]`, `["theme_pattern"]`) |
| `default_children` | No | Up to depth `6` / `64` nodes inserted automatically (`{ block_id, props?, children? }`) |
| `presets` | No | Up to `64` Studio presets (`{ key, title, icon?, props?, children? }`) |
| `fields` | No | Array of Unified `FieldSpec` items (`text`, `textarea`, `richtext`, `number`, `boolean`, `select`, `color`, `media`, `gallery`, `url`, `link`, `repeater`, `entry_ref`, `term_ref`) |
<!-- contract:block-schema-fields:end -->

### Hard Validation Rules for `block.json`
1. **4 Reserved Field Keys (Forbidden in `fields[].key` or `od_fs_*`):**
   - `children_html`, `children_meta`, `parent_ctx`, `site_options`, plus internal accordion markers `od_fs_*`
2. **Reusable `use_field_set` Directives (Core Sets + Theme `block_field_sets`):**
   - Author reusable groups/presets via `{"use_field_set": "<owner>/<set_key>", "key"?, "label"?, "flatten"?, "open_by_default"?, "pick"?, "omit"?, "defaults"?, "conditions"?, "field_conditions"?, "field_css_vars"?}` where `<owner>` is `"core"` or the current `theme_id` (`<= 4` nesting depth, cycle-checked, static condition pruning when `defaults` satisfy constant predicates).
<!-- contract:core-field-sets:start -->
   - Available `core/*` sets: **Query & Target (4):** `core/entry_query`, `core/product_query`, `core/term_query`, `core/product_target`; **Layout & Style (7):** `core/grid_layout`, `core/carousel_controls`, `core/flex_alignment`, `core/box_spacing`, `core/box_surface`, `core/background_media`, `core/motion_reveal`; **Content, Filtering & Navigation (9):** `core/section_header`, `core/typography_style`, `core/cta_button`, `core/media_frame`, `core/product_card_display`, `core/entry_card_display`, `core/taxonomy_filter_bar`, `core/pagination_controls`, `core/empty_fallback`.
<!-- contract:core-field-sets:end -->
   - Inside `core/list` / theme custom blocks, pass Scoped query groups (e.g. `query` using `core/product_query` or `core/entry_query`) directly into `od_products(query)`, `od_query(query)`, `od_query_page(query)`, or `od_terms(query)` (`query_mode: "manual"` pins `include_ids`, `in_stock_only: false` leaves out-of-stock included).
3. **Using a Custom Block Inside `core/loop-item` (`is_loop_schema_compatible`):**
   - Must explicitly include `"loop_item"` (and not `"!loop_item"`) in `allowed_contexts`.
   - Cannot use `repeater`, `richtext`, `gallery`, `entry_ref`, `term_ref`, or `options_source` fields (nor `use_field_set` directives retaining any of those types after `pick`/`omit`, e.g., `core/entry_query`, `core/product_query`, `core/term_query`, `core/product_target`, or `core/taxonomy_filter_bar` unless `omit: ["filter_taxonomy"]`) to guarantee Zero-N+1 query execution.
4. **HTML Comment Serialization in Templates & `template-part/*.html`:**
   - Self-closing leaf block: `<!-- od:my-theme/hero-card {"id":"hero-1","props":{"title":"Hello"}} /-->`
   - Container block: `<!-- od:core/section {"id":"sec-1","props":{"tag":"section"}} -->...<!-- /od:core/section -->`
   - Every `id` inside a serialized block tree must be unique within that file.

---

## 3. Core Block Props Quick-Reference (Built-in `core/*` Blocks)

> **Public Route Note:** `/studio` is unlocked for public pages/entries (`RESERVED_SYSTEM_ROOTS` excludes `"studio"`, while `/admin/#/studio/...` handles Studio UI under `/admin` and language code `"studio"` + options page key `"studio"` remain reserved).

Use `get_block_schema` (up to `20` IDs/call) for full `FieldSpec` defaults and nested repeater schemas. Summary below covers verified prop keys & enums:

### Layout & Containers (`supports_children: true`)
- `core/section`: `tag` (`section|header|footer`), `content_width` (`narrow|boxed|wide|full` backed by `--od-token-container-{narrow,boxed,wide}` + `--od-token-container-gutter` on outer `od-section-{narrow,boxed,wide}`, targeting inner frame via `.od-section > .od-section-inner` rather than `.max-w-7xl`), `bleed`, `full_screen`, `surface` (`default|surface|alt|brand|contrast`), `spacing_y` (`none|sm|md|lg|xl`), `border` (`none|top|bottom|both`), `sticky`, `text_scheme` (`auto|dark|light`), `min_height`, `bg_color`, `bg_gradient`, `bg_image`, `bg_video`, `bg_overlay`, `bg_focal_x`, `bg_focal_y`, `reveal` (`none|fade_up|fade_in|zoom_in`), `reveal_delay` (`0|100|200|300`), `padding` (applies to `.od-section-inner` without removing outer viewport gutter), `margin`
- `core/row`: `layout_mode` (`equal|grid_12`), `columns`, `gap`, `v_align` (`stretch|start|center|end`), `h_align` (`start|center|end|between`), `reverse_mobile`, `stack_below` (`md|lg|none`), `padding`, `margin`
- `core/column`: `span`, `text_align` (`start|center|end|justify`), `v_align` (`start|center|end|stretch`), `bg_color`, `surface` (`none|flat|subtle|bordered|elevated|glass`), `radius` (`theme|none|sm|md|lg|xl|2xl|full`), `sticky`, `padding`, `margin`
- `core/stack`: `direction` (`column|row`), `wrap`, `justify` (`start|center|end|between`), `align` (`stretch|start|center|end`), `gap`, `surface` (`none|flat|subtle|bordered|elevated|glass`), `radius` (`theme|none|sm|md|lg|xl|2xl|full`), `max_width` (`none|sm|md|lg|xl`), `center_box`, `padding`, `margin`
- `core/card`: `image`, `media_position` (`top|left|right|none`), `aspect_ratio` (`auto|16_9|4_3|1_1|3_2|21_9|3_4|4_5`), `surface` (`none|flat|subtle|bordered|elevated|glass`), `tone` (`default|muted|accent|contrast|outline|ghost|neutral|brand`), `icon`, `icon_style` (`plain|badge|solid`), `align` (`start|center`), `hover_effect` (`none|lift|border|glow`), `featured`, `bg_color`, `radius` (`theme|none|sm|md|lg|xl|2xl|full`), `reveal`, `reveal_delay`, `padding`, `card_link`
- `core/banner`: `bg_image`, `bg_color`, `bg_gradient`, `bg_overlay`, `bg_focal_x`, `bg_focal_y`, `min_height`, `tone` (`contrast|brand|surface_alt|surface`), `content_layout` (`stacked|split`), `v_align` (`start|center|end`), `h_align` (`start|center|end`), `text_scheme` (`auto|dark|light`), `radius` (`theme|none|sm|md|lg|xl|2xl|full`), `reveal`, `reveal_delay`, `padding`, `margin`
- `core/spacer`: `height`
- `core/divider`: `line_style` (`solid|dashed|dotted`), `thickness`, `width_pct`, `align` (`left|center|right`), `color`, `margin`

### Typography, Marketing & Media
- `core/heading`: `level` (`h1..h6`), `text`, `size` (`xs|sm|md|lg|xl|2xl|3xl|4xl`), `weight` (`normal|medium|semibold|bold|extrabold`), `font_family` (`sans|serif|mono`), `tracking` (`tight|normal|wide`), `line_height` (`tight|snug|normal|relaxed`), `italic`, `uppercase`, `max_lines`, `max_width` (`none|narrow|medium|wide`), `align` (`left|center|right|justify`), `color`, `decoration` (`none|underline|line_side`), `link`, `margin`
- `core/text`: `content` (`richtext`), `font_size` (`sm|base|lg|xl`), `align` (`left|center|right|justify`), `tone` (`default|muted|lead`), `color`, `max_width` (`none|prose|2xl|4xl`), `margin`
- `core/button`: `link_source` (`custom|option`), `cta` (`link`), `option_key`, `option_label`, `open_in_new_tab`, `variant` (`primary|secondary|outline|ghost|contrast|link`), `size` (`xs|sm|md|lg|xl`), `radius` (`theme|none|md|lg|full`), `icon`, `icon_pos` (`left|right`), `align` (`inline|left|center|right`), `full_width`, `margin`
- `core/badge`: `text`, `variant` (`subtle|outline|solid|eyebrow`), `tone` (`primary|neutral|contrast|success|warning`), `size` (`sm|md`), `icon`, `link`
- `core/icon`: `icon`, `style` (`plain|soft|solid|bordered`), `size` (`xs|sm|md|lg|xl`), `color`, `bg_color`, `align`, `label`, `link`, `margin`
- `core/stats`: `items` (`repeater`), `columns`, `variant` (`cards|minimal|divided`), `align` (`center|start`), `reveal`, `reveal_delay`, `padding`
- `core/feature-list`: `columns`, `icon_default`, `variant` (`simple|cards|compact`), `items` (`repeater`), `reveal`, `reveal_delay`, `padding`
- `core/pricing-card`: `name`, `badge`, `price`, `period`, `description`, `features` (`repeater`), `cta`, `cta_variant`, `featured`, `tone`, `reveal`, `reveal_delay`, `padding`, `margin`
- `core/spec-list`: `heading`, `variant`, `columns`, `col_label`, `col_meta`, `col_value`, `items` (`repeater`), `padding`
- `core/logo-strip`: `eyebrow`, `layout` (`row|grid`), `columns`, `grayscale`, `logo_height`, `items` (`repeater`), `padding`
- `core/testimonial`: `quote`, `author_name`, `author_role`, `company`, `avatar`, `rating`, `variant` (`card|editorial|contrast`), `reveal`, `reveal_delay`, `padding`
- `core/countdown`: `target_datetime`, `label`, `expired_text`, `days_label`, `hours_label`, `minutes_label`, `seconds_label`, `variant` (`cards|minimal|pills`), `align` (`left|center|right`), `margin`
- `core/image`: `image`, `alt`, `caption`, `aspect_ratio` (`auto|16_9|4_3|1_1|3_2|21_9|3_4|4_5`), `object_fit` (`cover|contain`), `radius` (`theme|none|sm|md|lg|xl|2xl|full`), `link`
- `core/gallery`: `images`, `captions`, `layout` (`grid|masonry`), `columns` (`1..6`), `gap` (`0..64`), `aspect_ratio` (`auto|16_9|4_3|1_1|3_2|21_9|3_4|4_5`), `radius` (`theme|none|sm|md|lg|xl|2xl|full`), `lightbox`, `show_captions`, `padding`, `margin`
- `core/video`: `video`, `poster`, `controls`, `muted`, `loop`, `aspect_ratio`, `radius`
- `core/html`: `html` (`textarea`)

### Interactive UI (`supports_children: true` Containers + Children)
- `core/tabs` + `core/tab-panel`: `tabs` (`style`: `underline|pills|boxed`, `default_tab`, `aria_label`, `padding`, `margin`); `tab-panel` (`title`, `icon`, `padding`)
- `core/accordion` + `core/accordion-item`: `accordion` (`style`: `bordered|minimal|separated`, `allow_multiple`, `open_first`); `accordion-item` (`title`, `open_by_default`)
- `core/slider` + `core/slide`: `slider` (`slides_per_view`: `1..6`, `gap`: `0..64`, `show_arrows`, `show_dots`, `loop`, `autoplay_seconds`: `0..15`, `aria_label`, `margin`); `slide` (`min_height`, `bg_color`, `bg_gradient`, `bg_image`, `bg_video`, `bg_overlay`, `bg_focal_x`, `bg_focal_y`, `text_scheme`, `padding`)
- `core/popup`: `popup_id`, `aria_label`, `close_on_backdrop`, `show_close_button`, `open_on_hash`, `position` (`center|left|right|top|bottom`), `width`, `full_height`, `backdrop_style` (`blur|dark|light|none`), `bg_color`, `radius` (`theme|none|sm|md|lg|xl|2xl|full`), `padding`
- `core/social-follow` / `core/social-share`: `heading`, channel toggles, `display_style` (`pill|icon_only|minimal`), `align`, `padding` (`button_size`/`open_new_tab` on follow; `custom_url`/`margin` on share)

### Site Chrome, Dynamic Loops, Entry/Archive & Forms (check context before reuse)
- `core/template-part` *(allowed in `patterns/*.json`)*: `part_key`
- `core/site-brand`: `display_mode` (`logo_only|title_only|logo_and_title|title_and_tagline`), `logo_height`, `title_tag` (`span|p|h1`), `link_home`, `align`, `logo_inverse`, `use_inverse_logo`, `badge_text`, `color`
- `core/menu`: `source_mode` (`slot|menu`), `slot_key`, `menu_key`, `layout` (`horizontal|vertical`), `max_depth`, `mobile_drawer`, `mobile_trigger` (`icon_and_label|icon_only`), `item_style` (`plain|pills`), `align`, `gap`
- `core/language-switcher`: `style` (`dropdown|inline|pills`), `label_mode` (`code|native_name`), `align`
- `core/breadcrumbs`: `separator` (`chevron|slash|dot`), `show_home_icon`, `hide_on_home`, `align`, `color`
- `core/contact-form`: `form_id`, `submit_label`, `select_placeholder`, `style` (`default|compact`)
- `core/search-form`: `placeholder`, `submit_label`, `show_type_filter`, `preserve_type_filter`, `label`, `label_source` (`custom|theme`)
- `core/search-results`: `show_facets`, `show_excerpt`, `empty_message`, `empty_message_source` (`custom|theme`), `pagination_style` (`prev_next|numbers`)
- `core/list` + `core/loop-item`: `list` (`core/entry_query`: `query_mode`: `dynamic|manual`, `include_ids`, `type_key`, `taxonomy_key`, `term_ids`, `include_descendants`, `exclude_ids`, `exclude_current`, `sort`: `published_at_desc|id_desc|id_asc|menu_order_asc|title_asc|title_desc|random`, `limit`, `offset`; scoped `taxonomy_filter`: `show_taxonomy_filter`, `filter_taxonomy`, `filter_all_label`, `filter_all_url`, `filter_hide_empty`; `core/pagination_controls` minus `align`: `pagination_mode`: `numbers|prev_next|compact|none`, `prev_label`, `next_label`, `appearance`: `outlined|plain`; scoped `empty_state`: `hide_if_empty`, `empty_message`; `layout`: `grid|list`, `core/grid_layout`: `columns`, `gap`; `core/entry_card_display`, `core/box_spacing`: `padding`, `margin`); `loop-item` (`layout`: `vertical|horizontal`, `core/box_surface`: `surface`: `none|flat|subtle|bordered|elevated|glass`, `tone`, `bg_color`, `radius`, `hover_effect`; `padding`, `card_link_to_entry`)
- `core/entry-title` (`tag`, `size`, `weight`, `font_family`, `align`, `color`, `link_to_entry`, `max_lines`, `margin`), `core/entry-content` (`prose_style`, `fallback_to_fields`), `core/entry-excerpt` (`font_size`, `align`, `color`, `max_chars`, `max_lines`, `hide_if_empty`), `core/entry-featured-image` (`aspect_ratio`, `object_fit`, `radius`, `link_to_entry`, `hide_if_empty`, `margin`), `core/entry-field` (`field_key`, `label_mode`, `custom_label`, `display_format`, `badge_tone` (`neutral|primary|contrast|success|warning|danger`), `badge_tone_map`, `prefix`, `suffix`, `fallback`, `hide_if_empty`), `core/entry-meta` (`items`, `date_format`, `separator`, `show_icons`, `align`), `core/entry-terms` (`taxonomy_key`, `style`, `prefix_label`, `max_items`, `link_to_term`, `align`, `hide_if_empty`, `primary_only`), `core/entry-nav` (`same_taxonomy`, `show_thumbnail`, `prev_label`, `next_label`, `style`), `core/entry-related` (`heading`, `limit`, `columns`: `1..6`, `gap`, `hide_if_empty`, `empty_message`, `margin`, `supports_children: true`)
- `core/archive-title` (`tag`, `show_prefix`, `show_total_count`, `size`, `weight`, `font_family`, `align`, `color`, `max_lines`, `margin`), `core/archive-description` (`font_size`, `align`, `color`, `hide_if_empty`), `core/archive-featured-image` (`aspect_ratio`, `object_fit`, `radius`, `hide_if_empty`, `margin`), `core/archive-loop` (`columns`, `gap`, `hide_if_empty`, `empty_message`, `show_taxonomy_filter`, `filter_taxonomy`, `filter_all_label`, `filter_all_url`, `filter_hide_empty`, `padding`, `margin`, `supports_children: true`), `core/archive-pagination` (`pagination_mode`: `numbers|prev_next|compact|none`, `prev_label`, `next_label`, `align`, `appearance`, `margin`)
- `core/pattern-ref`: `pattern_id`

### Storefront examples (Active When `commerce_enabled = true`)
- `core/product-list` *(legacy alias `core/product-grid`)*: `core/product_query` (`query_mode`: `dynamic|manual`, `include_ids`, `category_ids`, `tag_ids`, `exclude_ids`, `on_sale_only`, `in_stock_only`, `sort`: `newest|best_selling|price_asc|price_desc|rating_desc|title_asc`, `limit`: `1..24`, `offset`), scoped `taxonomy_filter` (`core/taxonomy_filter_bar`), `core/empty_fallback` (`hide_if_empty`, `empty_message`), `layout` (`grid|row|slider`), `core/grid_layout` (`columns` `1..6`, `gap`), `core/carousel_controls` (`show_arrows`, `show_dots`, `loop`, `autoplay_seconds`), `core/product_card_display` (`aspect_ratio`: `1_1|3_4|4_5|4_3|16_9`, `show_category`, `show_rating`, `show_badges`, `show_quick_add`, `card_surface`: `flat|bordered|elevated`), `core/box_spacing`
- `core/product-categories`: `core/term_query` (`query_mode`, `parent_only`, `hide_empty`, `limit`), `include_ids` (`product_cat`), `show_count`, `layout` (`cards|pills`), `core/grid_layout` (`columns`, `gap`), `core/box_spacing`
- `core/product-search`: `placeholder`, `show_live_suggestions`, `show_button`, `button_label`, `margin`
- `core/product-gallery`: `core/product_target` (`source_mode`: `current|specific`, `product_id`), `core/media_frame` (`aspect_ratio`, `radius`), `show_thumbnails`, `enable_lightbox`, `core/box_spacing`
- `core/product-buy-box`: `core/product_target`, `button_label`, `show_sku`, `show_stock`, `show_buy_now`, `buy_now_label`, `sticky_mobile`, `core/box_surface` (sans `hover_effect`), `core/box_spacing`
- `core/cart-badge`: `label`, `href`, `show_icon`, `open_drawer`, `show_subtotal`, `margin`
- `core/mini-cart`: `heading`, `checkout_label`, `display_mode` (`dropdown|inline`), `core/box_surface` (`surface`, `bg_color`, `radius`), `core/box_spacing`
- `core/related-products`: `core/product_target`, `limit` (`1..12`), `core/grid_layout`, `core/product_card_display` (sans `show_category`), `core/box_spacing`
- `core/product-reviews`: `core/product_target`, `heading`, `limit` (`1..20`), `show_form`, `core/box_spacing`

### Resolving a field set on the host

Call get_field_set_schema with {"id":"core/section_header"} and verify heading is present in fields before picking it. Use {"use_field_set":"core/section_header","flatten":true,"pick":["heading"]} for a direct heading value. A scoped group with key header uses header.heading instead. Read the [remote recipes](./remote-site-assembly.md) for a repeater in the same block. Active block discovery does not include a new inactive fork. Validate that fork with validate_theme.

### Bind the template to declared fields

For a flattened section_header with heading and a text field named invitation, the document node stores {"props":{"heading":"Join our pottery workshop","invitation":"Saturday at 10 AM"}}. Inside blocks/workshop/render.html the renderer binds these keys directly.

```html
<aside class="workshop">
  <h2>{{ heading }}</h2>
  <p>{{ invitation }}</p>
</aside>
```

Do not use {{ props.heading }} here. Missing template variables may render empty even when validate_theme succeeds. In preview_theme_route, check both strings inside the intended aside and compare again after a Studio edit. For scoped groups read the named group, for example {{ header.heading }}.
