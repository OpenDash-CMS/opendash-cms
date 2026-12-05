# OpenDash Studio Core Blocks Catalog (55 Built-in Blocks) & Custom `BlockSchema`

## 1. All 55 Built-in `core/*` Blocks (Reuse First!)

Always compose layouts and dynamic CMS surfaces from these **55 native core blocks** before inventing custom `blocks/<slug>/` components.

<!-- contract:core-blocks:start -->
| Group | Block IDs | Notes & Context Rules |
| --- | --- | --- |
| **Layout & Structure (7)** | `core/section`, `core/row`, `core/column`, `core/stack`, `core/card`, `core/divider`, `core/spacer` | Canonical 4-layer hierarchy: `core/section` (`bleed`, `content_width`, `--od-sec-bg`) → `core/row` (12-col responsive grid, `stack_below`) → `core/column` (`span` 1..12) → leaf blocks. |
| **Content & Actions (6)** | `core/heading`, `core/text`, `core/html`, `core/button`, `core/banner`, `core/pattern-ref` | `core/html` supports custom HTML/embeds up to 4 MiB (`allowed_contexts: ["*"]`); `core/pattern-ref` is **not** allowed inside `patterns/*.json`. |
| **Media (3)** | `core/image`, `core/video`, `core/gallery` | `core/gallery` uses conditional `/assets/opendash-blocks.js` lightbox when enabled (`0` JS on static pages). |
| **Interactive & Share (9)** | `core/tabs`, `core/tab-panel`, `core/accordion`, `core/accordion-item`, `core/slider`, `core/slide`, `core/popup`, `core/social-share`, `core/social-follow` | Powered automatically by server-flagged `/assets/opendash-blocks.js` (`< 12 KiB`). |
| **Site Chrome & Forms (6)** | `core/site-brand`, `core/menu`, `core/language-switcher`, `core/search-form`, `core/contact-form`, `core/template-part` | Ideal for `template-part/header.html`, `footer.html`, contact pages, and embedding reusable theme parts (`core/template-part` is unlocked in Page/Entry Builder & Patterns with `allowed_contexts: ["*", "!loop_item"]`, max depth `8`). |
| **Dynamic Loops (2)** | `core/list`, `core/loop-item` | `core/list` queries any public CPT (`type_key`, `sort`, `page_size`, `show_pagination`, responsive `columns`) and projects `entry.fields`, `terms`, `all_terms`, `cover_url` / `featured_image` into `core/loop-item`. |
| **Single Entry Context (10)** | `core/breadcrumbs`, `core/entry-title`, `core/entry-excerpt`, `core/entry-content`, `core/entry-featured-image`, `core/entry-meta`, `core/entry-terms`, `core/entry-field`, `core/entry-nav`, `core/entry-related` | Use in `single*.html`, `page*.html`, `page-layouts/*.html`, and (where supported) `core/loop-item`. |
| **Archive & Search Context (6)** | `core/archive-title`, `core/archive-description`, `core/archive-featured-image`, `core/archive-loop`, `core/archive-pagination`, `core/search-results` | Use in `archive*.html`, `taxonomy*.html`, `index.html`, and `search.html`. |
| **Commerce (6)** | `core/product-grid`, `core/product-gallery`, `core/product-buy-box`, `core/cart-badge`, `core/mini-cart`, `core/related-products` | Storefront catalog grid, product media gallery, variant buy-box, header cart badge/mini-cart, and related products; active when `commerce_enabled = true` and served with `/assets/opendash-commerce.js`. |
<!-- contract:core-blocks:end -->

### 22 Core Blocks Disallowed Inside `patterns/*.json` (`ThemePattern` Context)

`patterns/*.json` files are reusable static/marketing compositions (`BuilderContextTarget::ThemePattern`). The engine rejects any pattern containing these **22** context-bound or negated core blocks:
- Negated (`!theme_pattern`): `core/list`, `core/contact-form`
- Context-specific (lack `*` or `theme_pattern` in `allowed_contexts`):
  - `core/archive-description`, `core/archive-featured-image`, `core/archive-loop`, `core/archive-pagination`, `core/archive-title`
  - `core/entry-content`, `core/entry-excerpt`, `core/entry-featured-image`, `core/entry-field`, `core/entry-meta`, `core/entry-nav`, `core/entry-related`, `core/entry-terms`, `core/entry-title`
  - `core/breadcrumbs`, `core/language-switcher`, `core/menu`, `core/pattern-ref`, `core/search-results`, `core/site-brand`

Place those 22 blocks inside **root templates** (`index.html`, `single*.html`, `archive*.html`), **`template-part/*.html`**, or **entry `builder_blocks` in `blueprint.json`** — never inside `patterns/*.json`. (`core/html` and `core/template-part` **are** valid inside `patterns/*.json`!)

---

## 2. Custom Theme Block Schema (`blocks/<slug>/block.json`)

Custom theme blocks live at `blocks/<kebab-slug>/block.json` + `blocks/<kebab-slug>/render.html` (plus optional `blocks/<kebab-slug>/<helper>.html` helper partials included via `{% include %}`; up to `256` blocks per theme). Theme blocks run under trusted theme validation (inline `<style>`/`<script>` permitted; only unclosed `<style>`/`</style`, NUL bytes, and `OD_*` internal nonce prefixes blocked), whereas plugin blocks remain isolated under `csec` (max `32` blocks). `BlockSchema` uses `#[serde(deny_unknown_fields)]`.

> **Schema Sync Note:** `opendash schema block` matches `BlockSchema` V1 (`schema_version: 1`, `id`, `render: "render.html"`) from PR #697 onward (minor note: older hosts or `schemas.rs` `category` enum may list `"data"` instead of `"interactive"`/`"plugin"`, whereas live `BlockCategory` validates `"layout"`, `"media"`, `"interactive"`, `"content"`, `"marketing"`, `"template"`, and `"plugin"`). **Never use `block_id` or `template` in `block.json`!** Inside `patterns/*.json` and `blueprint.json` `BlockNode` trees, each node instance uses `{"id": "<unique-node-id>", "block_id": "<owner>/<slug>", "props": {...}, "children": [...]}`.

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
| `allowed_children` | No | Optional allowlist of child block IDs (max `128` constraint tokens across parent/child/context lists) |
| `allowed_contexts` | No | Optional context tokens (`["*"]`, `["loop_item"]`, `["!loop_item"]`, `["theme_pattern"]`) |
| `default_children` | No | Up to depth `6` / `64` nodes inserted automatically (`{ block_id, props?, children? }`) |
| `presets` | No | Up to `64` Studio presets (`{ key, title, icon?, props?, children? }`) |
| `fields` | No | Array of Unified `FieldSpec` items (`text`, `textarea`, `richtext`, `number`, `toggle`, `select`, `color`, `media`, `gallery`, `url`, `link`, `repeater`, `entry_ref`, `term_ref`) |
<!-- contract:block-schema-fields:end -->

### Hard Validation Rules for `block.json`
1. **4 Reserved Field Keys (Forbidden in `fields[].key`):**
   - `children_html`, `children_meta`, `parent_ctx`, `site_options`
2. **Using a Custom Block Inside `core/loop-item` (`is_loop_schema_compatible`):**
   - Must explicitly include `"loop_item"` (and not `"!loop_item"`) in `allowed_contexts`.
   - Cannot use `repeater`, `richtext`, `gallery`, `entry_ref`, `term_ref`, or `options_source` fields (to guarantee Zero-N+1 query execution).
3. **HTML Comment Serialization in Templates & `template-part/*.html`:**
   - Self-closing leaf block: `<!-- od:my-theme/hero-card {"id":"hero-1","props":{"title":"Hello"}} /-->`
   - Container block: `<!-- od:core/section {"id":"sec-1","props":{"tag":"section"}} -->...<!-- /od:core/section -->`
   - Every `id` inside a serialized block tree must be unique within that file.
