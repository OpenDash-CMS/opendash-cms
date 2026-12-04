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

### Strict `<!-- od:layout {"key":"main"} -->` Invariants (`layout_regions.rs`)
When using an editable Studio layout region in a template or `page-layouts/*.html`:
1. Only `{"key":"main"}` is valid (`#[serde(deny_unknown_fields)]`).
2. The template must have **exactly one** `<main>...</main>` element (never nested `<main>`, never two `<main>` landmarks).
3. `<!-- od:layout {"key":"main"} -->` and `<!-- /od:layout -->` **must be direct children of `<main>`** — wrapping them inside `<main><div class="container">...</div></main>` fails compile-time validation! Put container classes on `<main>` itself or use `core/section` inside the region.
4. Never wrap `<!-- od:layout {"key":"main"} -->` inside `{% if ... %}` or `<script>`.
5. Note: Bespoke data-driven templates (such as complex 3-column `single-doc.html` or `archive-showcase.html`) may use standard MiniJinja markup inside `<main>` without `<!-- od:layout -->` when full-template MiniJinja control is preferable to block-tree overrides, while `page-layouts/*.html`, `index.html`, and `page.html` should include `<!-- od:layout {"key":"main"} -->` for Studio Mode 2 editing.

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
| `od_asset(path)` | `{{ od_asset("assets/logo.svg") }}` | Resolves cache-busted slug-based public URL for a packaged file under `assets/`. |
| `od_image(media, ...)` | `{{ od_image(entry.cover_url, alt=entry.title, class="...", picture_class="...", sizes="...", loading="lazy") }}` | Emits responsive `<picture>` / `<img>` with `-thumbnail`/`-medium`/`-large` `srcset` and C-SEC image nonces (`picture_class: "contents"` supported for flex/grid children). |
| `od_icon(name, ...)` | `{{ od_icon("search", class="w-4 h-4") }}` | Renders safe inline SVG icon from built-in icon set or theme `icons/*.svg`. |
| `__(msgid, domain?, params?)` | `{{ __("Read more", "my-theme") }}` | Translates string via `languages/<domain>-<locale>.mo` with optional `{"count": n}` interpolation. |
| `_x(msgid, ctx, domain?, params?)` | `{{ _x("Post", "noun", "my-theme") }}` | Context-disambiguated translation. |
| `_n(sing, plur, n, domain?, params?)` | `{{ _n("{count} post", "{count} posts", total, "my-theme") }}` | Pluralized translation. |
| `date_format` | `{{ entry.published_at \| date_format("%b %d, %Y") }}` | Timezone- & locale-aware date filter (uses site timezone/format when args omitted). |
| `tojson` / `default` | `{{ data \| tojson }}`, `{{ val \| default("Fallback", true) }}` | Safe JSON serialization and empty-value fallback (`true` treats `""`/`null` as default). |

*(Trusted themes under ADR-0020 also support standard MiniJinja `{% macro %}`, `{% include %}`, `{% extends %}`, `range()`, `namespace()`, `cycler()`, and lenient undefined access.)*

---

## 3. Public Template Context Variables

- **Global (all routes):**
  - `site`: `{ title, tagline, url, home_url }`
  - `locale`: `{ code, language_tag, direction, is_default, available_locales }`
  - `options`: Active Theme Options keyed by `options[].key` (plus `options_pages.<page_key>` if registered)
  - `menus`: `{ "<slot_key>": [{ label, url, target, is_current, children }] }`
  - `taxonomies`: Public taxonomy directory summaries
  - `recent_posts`: Up to `recent_posts_limit` latest published posts
- **Single / Page (`single*.html`, `page*.html`, `page-layouts/*.html`):**
  - `entry`: `{ id, type_key, slug, title, url, excerpt, published_at, updated_at, reading_time_minutes, author: { id, username }, cover_url, fields: { ... }, terms: { "<tax>": [...] }, all_terms: [...] }`
  - `breadcrumbs`: `[{ label, url }]`
  - `related_entries`: Bounded related published entries of the same type
- **Archive / Taxonomy / Index / Search (`archive*.html`, `taxonomy*.html`, `index.html`, `search.html`):**
  - `entries`: Array of projected entry summaries (`title`, `url`, `excerpt`, `published_at`, `reading_time_minutes`, `cover_url`, `fields`, `terms`)
  - `pagination`: `{ current_page, total_pages, total_items, prev_url, next_url, pages }`
  - `term` (on `taxonomy*.html`): `{ id, taxonomy, slug, name, description, url, featured_image }`
  - `search_query` (on `search.html`): Sanitized query string `?s=...`
