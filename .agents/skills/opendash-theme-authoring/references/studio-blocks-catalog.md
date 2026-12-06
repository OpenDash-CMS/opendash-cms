# OpenDash Studio Core Blocks Catalog (59 Built-in Blocks) & Custom `BlockSchema`

## 1. All 59 Built-in `core/*` Blocks (Reuse First!)

Always compose layouts and dynamic CMS surfaces from these **59 native core blocks** before inventing custom `blocks/<slug>/` components. Discover them in MCP via `list_blocks` (returns cached Compact Digest by default; call `get_block_schema` for full `BlockSchema` V1 details of selected IDs).

<!-- contract:core-blocks:start -->
| Group | Block IDs | Notes & Context Rules |
| --- | --- | --- |
| **Layout & Structure (7)** | `core/section`, `core/row`, `core/column`, `core/stack`, `core/card`, `core/divider`, `core/spacer` | Canonical Token-First & Bento 2D hierarchy: `core/section` (`content_width`, `full_screen`, `surface` incl. `glass`, `bg_gradient`, `bg_video`, `reveal`, `spacing_y`, `border`, `sticky` on header) → `core/row` (12-col responsive grid) → `core/column` (`span` 1..12, `row_span` 1..4, `order`, `z_index`, `sticky_offset`, `surface`) / `core/stack` (`surface`, `z_index`, `radius`, `max_width`, `center_box`) → `core/card` (`surface_style: "glass"`, `reveal`) / leaf blocks. |
| **Content, Actions & Marketing (14)** | `core/heading`, `core/text`, `core/html`, `core/button`, `core/badge`, `core/banner`, `core/stats`, `core/testimonial`, `core/logo-strip`, `core/feature-list`, `core/pricing-card`, `core/spec-list`, `core/countdown`, `core/pattern-ref` | Token-First surfaces/text (`--od-token-*` incl. `font-od-mono`), `core/heading` (`font_family`/`tracking`/`line_height`/`italic`/`uppercase`/`margin`), `core/button` (`align` + `option_key`), `core/logo-strip` (`layout: "marquee"`), `core/pricing-card` & `core/spec-list` (`specs\|menu\|cards\|table`), `core/countdown` (`needs_blocks_js`); `core/pattern-ref` is disallowed in `patterns/*.json`. |
| **Media (4)** | `core/image`, `core/video`, `core/gallery`, `core/embed` | `core/gallery` lightbox + `core/embed` HTTPS Privacy Facade / `richtext_nonces` iframe (`sandbox`/`allow`) use conditional `/assets/opendash-blocks.js` (`0` JS when unused). |
| **Interactive & Share (9)** | `core/tabs`, `core/tab-panel`, `core/accordion`, `core/accordion-item`, `core/slider`, `core/slide`, `core/popup`, `core/social-share`, `core/social-follow` | Powered automatically by server-flagged `/assets/opendash-blocks.js` (`< 16 KiB`); `core/slider` supports `1..6` `slides_per_view`. |
| **Site Chrome & Forms (7)** | `core/site-brand`, `core/menu`, `core/language-switcher`, `core/search-form`, `core/contact-form`, `core/template-part`, `core/toc` | Ideal for `template-part/header.html` (`core/site-brand`, `core/menu` `mobile_style: "inline\|drawer_right\|drawer_left"`), `footer.html`, contact pages, reusable theme parts (`core/template-part`), and article table of contents (`core/toc` is disallowed in `patterns/*.json` and `loop_item`). |
| **Dynamic & Curated Loops (2)** | `core/list`, `core/loop-item` | `core/list` supports both `query_mode: "dynamic"` and `query_mode: "manual"` (`entry_ids` up to 24 mixed public CPT entries with locale translation & dedupe), `columns: 1..6`, and 3 presets (`cards_3col`, `minimal_list`, `featured_2col`). |
| **Single Entry Context (10)** | `core/breadcrumbs`, `core/entry-title`, `core/entry-excerpt`, `core/entry-content`, `core/entry-featured-image`, `core/entry-meta`, `core/entry-terms`, `core/entry-field`, `core/entry-nav`, `core/entry-related` | Use in `single*.html`, `page*.html`, `page-layouts/*.html`, and (where supported) `core/loop-item` (`core/entry-field` adapts to each mixed CPT item). |
| **Archive & Search Context (6)** | `core/archive-title`, `core/archive-description`, `core/archive-featured-image`, `core/archive-loop`, `core/archive-pagination`, `core/search-results` | Use in `archive*.html`, `taxonomy*.html`, `index.html`, and `search.html` (`core/archive-loop` supports `columns: 1..6`). |
<!-- contract:core-blocks:end -->

### 23 Core Blocks Disallowed Inside `patterns/*.json` (`ThemePattern` Context)

`patterns/*.json` files are reusable static/marketing compositions (`BuilderContextTarget::ThemePattern`). The engine rejects any pattern containing these **23** context-bound or negated core blocks:
- Negated (`!theme_pattern`): `core/list`, `core/contact-form`, `core/toc`
- Context-specific (lack `*` or `theme_pattern` in `allowed_contexts`):
  - `core/archive-description`, `core/archive-featured-image`, `core/archive-loop`, `core/archive-pagination`, `core/archive-title`
  - `core/entry-content`, `core/entry-excerpt`, `core/entry-featured-image`, `core/entry-field`, `core/entry-meta`, `core/entry-nav`, `core/entry-related`, `core/entry-terms`, `core/entry-title`
  - `core/breadcrumbs`, `core/language-switcher`, `core/menu`, `core/pattern-ref`, `core/search-results`, `core/site-brand`

Place those 23 blocks inside **root templates** (`index.html`, `single*.html`, `archive*.html`), **`template-part/*.html`**, or **entry `builder_blocks` in `blueprint.json`** — never inside `patterns/*.json`. (`core/html` and `core/template-part` **are** valid inside `patterns/*.json`!)

---

## 2. Custom Theme Block Schema (`blocks/<slug>/block.json`)

Custom theme blocks live at `blocks/<kebab-slug>/block.json` + `blocks/<kebab-slug>/render.html` (plus optional `blocks/<kebab-slug>/<helper>.html` helper partials included via `{% include %}`; up to `256` blocks per theme). Theme blocks run under trusted theme validation (inline `<style>`/`<script>` permitted; only unclosed `<style>`/`</style`, NUL bytes, and `OD_*` internal nonce prefixes blocked), whereas plugin blocks remain isolated under `csec` (max `32` blocks). `BlockSchema` uses `#[serde(deny_unknown_fields)]`.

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
