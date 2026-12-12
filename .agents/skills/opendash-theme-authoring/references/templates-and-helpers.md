# OpenDash HTML5 Templates, Layout Regions & MiniJinja Helpers

## 1. Canonical Full-Document Root Template & `<!-- od:layout -->` Rules

Every root template (`index.html`, `page.html`, `single*.html`, `archive*.html`, `taxonomy*.html`, `search.html`, `404.html`) and every `page-layouts/*.html` file is a **complete HTML5 document**:

```html
<!doctype html>
<html lang="{{ locale.language_tag }}" dir="{{ locale.direction }}" data-theme-locale="{{ locale.code }}">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width,initial-scale=1">
  {{ od_head() }}
</head>
<body>
  {{ od_part("header") }}
  <main id="main-content" class="site-main">
    <!-- od:layout {"key":"main"} -->
    <!-- od:core/section {"id":"sec-main","props":{"tag":"section","content_width":"boxed"}} -->
    <!-- od:core/row {"id":"row-main","props":{"columns":1,"gap":24}} -->
    <!-- od:core/column {"id":"col-main","props":{"span":12}} -->
    <!-- od:core/entry-content {"id":"entry-body"} /-->
    <!-- /od:core/column -->
    <!-- /od:core/row -->
    <!-- /od:core/section -->
    <!-- /od:layout -->
  </main>
  {{ od_part("footer") }}
  {{ od_footer() }}
</body>
</html>
```

### Flexible `<!-- od:layout {"key":"main"} -->` & Pure MiniJinja Rules (`layout_regions.rs`, Post-PR #690)
1. **Optional Layout Region:** Pure MiniJinja templates using `{{ od_content() }}` or `{% extends "layouts/base.html" %}` work **without** `<!-- od:layout -->` (such templates render directly; Studio marks them `editable: false`). Include `<!-- od:layout {"key":"main"} -->` on `page-layouts/*.html`, `index.html`, and `page.html` whenever Studio Mode 2 visual block editing is desired.
2. **Flexible Container Placement:** When present, `<!-- od:layout {"key":"main"} -->...<!-- /od:layout -->` may sit inside `<main>`, `<div>`, `<section>`, `<article>`, `{% block %}`, `{% if %}`, or `{% with %}`.
3. **Hard Rejections:**
   - Only `{"key":"main"}` is valid (`#[serde(deny_unknown_fields)]`).
   - Never duplicate or nest `<!-- od:layout -->`, and never leave an unmatched open/close marker.
   - Never place `<!-- od:layout -->` inside rawtext tags (`<script>`, `<style>`, `<textarea>`, `<title>`).
   - Never split an HTML tag or MiniJinja control block across the open and close markers (e.g. `<div><!-- od:layout --></div><!-- /od:layout -->` or `{% if x %}<!-- od:layout -->{% endif %}<!-- /od:layout -->`).
4. **Template Inheritance (`{% extends %}` / `{% include %}`):** `{{ od_head() }}` and `{{ od_footer() }}` may live inside a shared base layout (`layouts/base.html`) extended by child templates, and markup (scripts, modals) may safely follow `{{ od_footer() }}` before `</body>`.
5. **Plugin Template Overrides (`templates/plugins/<plugin_id>/*.html`) & `PluginFallback`:**
   - Do **not** place `<!-- od:layout -->` inside `templates/plugins/*.html`.
   - Any `{% extends %}` / `{% include %}` target starting with `layouts/`, `partials/`, `macros/`, or `__part/` must exist in the active theme; plugin-relative targets fall back to the plugin's `templates/` directory. Custom blocks under `blocks/<slug>/` can include `partials/`, `layouts/`, `macros/`, and `blocks/*/*.html` helpers, but **never** `templates/plugins/*`.

### Strict `template-part/*.html` Invariants
1. **Never** include `<!doctype html>`, `<html>`, `<head>`, or `<body>` inside `template-part/*.html`.
2. If `"part_formats": { "<key>": "blocks" }` is set in `theme.json`, the part file must contain **only** valid `<!-- od:... -->` block comment trees (no raw HTML outside block comments).
3. If `"part_formats"` omits `<key>` (or sets `"html"`), the part is compiled as a trusted MiniJinja HTML fragment.

---

## 2. Built-in MiniJinja Functions & Filters

| Helper / Filter | Signature & Usage | Purpose |
| --- | --- | --- |
| `od_head()` | `{{ od_head() }}` inside `<head>` | Injects SEO `<title>`, canonical/meta/OG/JSON-LD tags, `<style id="od-theme-tokens">`, `opendash-tailwind.css`, and head styles/scripts. |
| `od_footer()` | `{{ od_footer() }}` before `</body>` | Injects conditional `/assets/opendash-blocks.js`, deferred footer scripts, and the 0-JS Public Admin Bar for logged-in editors/admins. |
| `od_part(key)` | `{{ od_part("header") }}` | Renders a declared or auto-discovered `template-part/<key>.html` (respecting active Studio Mode 1 overrides). |
| `od_content()` | `{{ od_content() }}` | Renders sanitized entry body HTML + embedded Builder blocks on single/page routes. |
| `theme_assets[path]` | `{{ theme_assets["assets/logo.svg"] }}` | Resolves cache-busted public URL for a packaged file under `assets/` (if `theme.json` declares a non-empty `"assets"` array, the path must be listed in `"assets"`). |
| `od_image(media, ...)` | `{{ od_image(entry.cover_url, alt=entry.title, class="...", picture_class="...", sizes="...", loading="lazy") }}` | Emits responsive `<picture>` / `<img>` with `-thumbnail`/`-medium`/`-large` `srcset` and verified image nonces (`picture_class: "contents"` supported for flex/grid children). |
| `od_icon(name, ...)` | `{{ od_icon("search", class="w-4 h-4") }}` | Renders safe inline SVG icon from built-in icon set or theme `icons/*.svg`. |
| `__(msgid, domain?, params?)` | `{{ __("Read more", "my-theme") }}` | Translates string via `languages/<domain>-<locale>.mo` with optional `{"count": n}` interpolation. |
| `_x(msgid, ctx, domain?, params?)` | `{{ _x("Post", "noun", "my-theme") }}` | Context-disambiguated translation. |
| `_n(sing, plur, n, domain?, params?)` | `{{ _n("{count} post", "{count} posts", total, "my-theme") }}` | Pluralized translation. |
| `od_query(type, ...)` | `{% set items = od_query(type="product", where={"price": {"gte": 100}}, sort="field:price:asc", limit=24, include_ids=[1,2], exclude_ids=[3], taxonomy="category", term="featured") %}` | Global read-only query helper (`limit` `1..=200`, `64` queries/req; `random` uncached). Using `where`/`field_filters` or `sort="field:<key>"` requires an explicit `type` and only authorizes active `PublicExposure::Public` non-secret fields. |
| `od_query_page(...)` | `{% set p = od_query_page(type="post", page=1, per_page=12, sort="title_desc") %}` | Paginated query returning `{ items, total, page, per_page, total_pages, has_prev, has_next }` (`per_page` `1..=200`, same fail-closed `where`/ACL guarantees as `od_query`). |
| `od_entry(type?, slug?, id?, ...)` | `{% set hero = od_entry(type="page", slug="about") %}` | Fetches a single published entry by `(type, slug)` or `id` (`include_body=false` default). |
| `od_terms(taxonomy, ...)` | `{% set cats = od_terms("category", limit=20) %}` | Lists public taxonomy terms for navigation/filter directories. |
| `od_menu(slot)` | `{% set nav = od_menu("primary") %}` | Fetches a menu tree by slot key from templates or blocks. |
| `od_option(key)` / `od_site_option(key)` | `{{ od_option("cta_link") }}` / `{{ od_site_option("site_title") }}` | Reads theme option or public site option globally. |
| `od_customer()` | `{% set cust = od_customer() %}` | Returns the signed-in storefront customer (`{ id, email, display_name, status, email_verified, meta }`) from isolated `od_customer_session`, or `none`/falsy when anonymous (bypasses shared extension render cache per request; always guard fields with `{% if cust %}`). |
| `od_products(...)` | `{% for p in od_products(limit=4, sort="newest") %}` | Queries published Commerce products (`category`, `tag`, `sort`, `limit`, `in_stock`) returning price/stock/URL summaries. |
| `od_product(id_or_slug)` | `{% set p = od_product("ao-thun-opendash") %}` | Loads a single published Commerce product by entry ID or slug (options, variants, gallery). |
| `od_product_reviews(entry_id, limit?)` | `{% set rv = od_product_reviews(entry.id, 10) %}` | Returns approved storefront reviews `{ average_rating, review_count, reviews[] }` (stripped of `author_email` / `customer_id`, limit `1..=20`). |
| `od_cart()` | `{% set cart = od_cart() %}` | Reads the current visitor's session Commerce cart (`items`, `item_count`, `subtotal_minor`, `total_minor`, `coupon_code`). |
| `od_money(minor)` | `{{ od_money(item.price_minor) }}` | Formats integer currency minor units using the store's `CurrencyConfig`. |
| `date_format` | `{{ entry.published_at \| date_format("%b %d, %Y") }}` | Timezone- & locale-aware date filter (uses site timezone/format when args omitted). |
| `tojson` / `default` / `safe` | `{{ data \| tojson }}`, `{{ val \| default("Fallback", true) }}`, `{{ html \| safe }}` | JSON serialization, empty fallback (`true` handles `""`/`null`), and trusted raw HTML output (enabled in both themes and declarative blocks). |

*(Trusted themes & declarative blocks under ADR-0020 Package 1 also include Jinja2 filters `batch`, `dict`, `select`, `reject`, `selectattr`, `rejectattr`, `map`, `sort`, `unique`, `pprint`, `truncate`, `slugify`, `nl2br`, plus `{% macro %}`, `{% include %}`, `{% extends %}`, `range()`, `namespace()`, `cycler()`, and `od_part` nesting up to depth `8` / `128` expansions.)*

---

## 3. Public Template Context Variables

- **Global (all routes):**
  - `site`: `{ title, tagline, url, home_url }`
  - `theme_assets`: `{ "<rel_path>": "/themes/<slug>/assets/..." }` map for declared/auto-discovered theme `assets/*` files (or `/theme/package/<key>/...` for fallback/package assets)
  - `locale`: `{ code, language_tag, direction, is_default, available_locales }`
  - `options`: Active Theme Options keyed by `options[].key` (plus `options_pages.<page_key>` if registered)
  - `menus`: `{ "<slot_key>": [{ label, url, target, is_current, children }] }`
  - `taxonomies`: Public taxonomy directory summaries
  - `recent_posts`: Up to `recent_posts_limit` latest published posts
- **Single / Page (`single*.html`, `page*.html`, `page-layouts/*.html`):**
  - `entry`: `{ id, type_key, slug, title, url, excerpt, published_at, updated_at, reading_time_minutes, author: { id, username }, cover_url, cover_media, featured_image, fields: { ... }, terms: { "<tax>": [...] }, all_terms: [...] }` (`featured_image` mirrors `cover_media` for `od_image()`)
  - `breadcrumbs`: `[{ label, url }]`
  - `related_entries`: Bounded related published entries of the same type
- **Archive / Taxonomy / Index / Search (`archive*.html`, `taxonomy*.html`, `index.html`, `search.html`):**
  - `entries`: Array of projected entry summaries (`title`, `url`, `excerpt`, `published_at`, `reading_time_minutes`, `cover_url`, `fields`, `terms`)
  - `pagination`: `{ current_page, total_pages, total_items, prev_url, next_url, pages }`
  - `term` (on `taxonomy*.html`): `{ id, taxonomy, slug, name, description, url, featured_image }`
  - `search_query` (on `search.html`): Sanitized query string `?s=...`

## Icon discovery and artwork (T13)

For a folder theme, inspect the effective catalog before selecting names. Call
`GET /api/v1/themes/{slug}/icons?limit=30` with `site:read` or MCP
`list_theme_icons({"slug":"my-shop","limit":30})` with additional `mcp:access`.
Check whether the tool exists on older installations. Follow `next_cursor` until
null, passing the returned `revision` unchanged on every page. Use `name=mail`
for a single sanitized SVG. A 409 invalidates the previous pages, a 403 means
the caller or preview is not authorized, and a 404 means the folder or icon was
not found. Never use the active theme's catalog as fallback for an expired preview.

Save the name as the field value. For example, use `{"icon":"shopping-cart"}`
in core/icon props. Template helpers accept `{{ od_icon("mail", "h-4 w-4") }}`
or `{{ od_icon("mail", class="h-4 w-4") }}`. Supply the class once.
Use text or an accessible label on the enclosing control for decorative SVGs.

Add original geometry under `icons/my-shop-gift.svg`. Use a distinctive prefix
because a matching theme name overrides Core in this theme. Submit artwork and
optional root `icons.json` together in one batch. No JS registration is needed.

```json
{"my-shop-gift":{"label":{"vi":"Quà tặng","en":"Gift"},"category":"commerce","keywords":["quà","gift"]}}
```

The metadata file is limited to 128 KiB. Each key needs a corresponding valid SVG.
Use up to 16 keywords (48 characters each), labels up to 80 characters and one
of navigation, commerce, delivery, payments, account, contact, editorial, services,
status, controls or other. Unknown keys or duplicate entries invalidate the file.
