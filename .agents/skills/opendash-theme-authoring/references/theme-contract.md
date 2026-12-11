# OpenDash Theme Package & Manifest Contract (Format V1)

## 1. Canonical Folder Layout (`themes/<slug>/`)

```text
<slug>/
├── theme.json                         # Required: ThemeManifest V1 (manifest_version: 1)
├── index.html                         # Required fallback root template
├── single.html                        # Recommended generic single entry template
├── page.html                          # Generic static page template
├── archive.html                       # Generic archive template
├── taxonomy.html                      # Generic taxonomy archive template
├── search.html                        # Search results route (?s=...)
├── 404.html                           # Not Found route
├── single-<cpt>.html                  # Optional CPT single (or single-<cpt>--<slug>.html)
├── archive-<cpt>.html                 # Optional CPT archive
├── page-<slug>.html                   # Optional slug-targeted page template
├── taxonomy-<tax>.html                # Optional taxonomy (or taxonomy-<tax>--<slug>.html)
├── templates/
│   ├── plugins/
│   │   └── <plugin-id>/
│   │       └── <view>.html              # Optional Tier-1 theme override for plugin & CPT templates
│   └── commerce/
│       └── <view>.html                  # Optional 9 storefront commerce overrides (shop, taxonomy-product, cart, checkout, order-received, order-lookup, account, account-orders, download-claim)
├── functions.js                       # Optional Boa JS hooks/filters/routes (must match "functions" in theme.json; <= 2 MiB)
├── template-part/
│   ├── header.html                    # Shared header (blocks or html fragment; NEVER <!doctype>/<html>)
│   ├── footer.html                    # Shared footer
│   └── <kebab-part>.html              # Additional parts (rendered via {{ od_part("<kebab-part>") }})
├── page-layouts/
│   ├── default.html                   # Full HTML5 wrapper with <main><!-- od:layout {"key":"main"} -->
│   ├── full-width.html                # Auto-normalizes hyphen to key "full_width"
│   ├── landing.html
│   └── canvas.html                    # Optional chrome: "none" in theme.json
├── blocks/
│   └── <kebab-slug>/
│       ├── block.json                 # BlockSchema V1 (id: "<theme_id>/<kebab-slug>", up to 256 blocks)
│       ├── render.html                # Trusted MiniJinja block template (supports {% include %})
│       └── _helper.html               # Optional helper partial included by theme/block templates
├── patterns/
│   └── <snake_or_declared>.json       # ThemePatternFile (schema_version: 1, blocks: [...])
├── assets/
│   ├── screenshot.webp                # Or .png (referenced by "screenshot" in theme.json)
│   ├── style.css
│   ├── site.mjs
│   └── fonts/
│       ├── FONT-LICENSES.txt
│       └── *.woff2
└── languages/
    ├── <text_domain>.pot
    ├── <text_domain>-<locale>.po
    └── <text_domain>-<locale>.mo
```

## 2. `ThemeManifest` Top-Level Fields (`theme.json`)

`ThemeManifest` uses `#[serde(deny_unknown_fields)]` — any unknown key fails validation immediately.

<!-- contract:theme-manifest-fields:start -->
| Field | Required | Type & Rules |
| --- | --- | --- |
| `manifest_version` | Yes | Integer `1` |
| `theme_id` | Yes | Package ID (`^[a-z0-9][a-z0-9_-]{1,62}$`). **Important:** When `blocks/` is non-empty, `theme_id` must be `<= 64` lowercase `kebab-case` characters (`[a-z0-9-]`) so `<theme_id>/<block>` stays valid! |
| `name` | Yes | Display title (`1..=128` chars) |
| `version` | Yes | SemVer string (`"1.0.0"`) |
| `default_locale` | No | Lowercase locale code (`"en"`, `"vi"`) |
| `text_domain` | No | Translation catalog domain (usually matches `theme_id`) |
| `description` | No | Concise theme summary |
| `author` | No | String or `{ "name", "url" }` object |
| `homepage` | No | `https://...` URL |
| `license` | No | License identifier or `"Open Source"` |
| `tags` | No | Array of lowercase category tags |
| `screenshot` | No | Relative asset path (`"assets/screenshot.webp"` or `.png`) |
| `core_tailwind` | No | Boolean (default `true`; injects static `opendash-tailwind.css` when `tailwind` is omitted). |
| `tailwind` | No | `"core" \| "runtime" \| "none"`. Set `"runtime"` to enable OpenDash's **offline zero-Node Tailwind CSS v4 browser runtime** (`/assets/opendash-tailwind-runtime.js`) supporting arbitrary utilities and `<style type="text/tailwindcss">@theme { ... }</style>` (ideal for Stitch themes!). |
| `recent_posts_limit` | No | Optional integer cap (`1..=200`) for global `recent_posts` template context |
| `design_tokens` | No | `{ colors, fonts, radii, spacing, shadows }` (max `1000` tokens) compiled to `:root { --od-<group>-<key>: ... }`. Four canonical `spacing` keys (`container-narrow`, `container-boxed`, `container-wide`, `container-gutter`, supporting `-` or `_`) control `core/section` and `.od-container` globally without CSS overrides against `.max-w-7xl`. Do not wrap `narrow`/`boxed`/`wide` `core/section` nodes inside `.od-container`; use `"bleed": true` or `"content_width": "full"` for edge-to-edge rows. |
| `templates` | No* | Explicit `ThemeTemplateDecl[]` (merged with root `.html` auto-discovery) |
| `parts` | No* | Map `part_key -> "template-part/<kebab>.html"` (merged with `template-part/*.html` auto-discovery) |
| `part_formats` | No | Map `part_key -> "blocks" \| "html"` (`"blocks"` enables visual editing in Studio Mode 1) |
| `part_editor` | No | Map `part_key -> { label, group: "primary"\|"advanced", data_context: "site"\|"entry", preview_target }` |
| `page_layouts` | No* | Array of `{ key, label, file, chrome?: "default"\|"none" }` (merged with `page-layouts/*.html`) |
| `patterns` | No* | Array of `{ key, title, category, description?, preview_asset?, file }` |
| `assets` | No* | Allowlisted `assets/...` paths (auto-discovered for folder themes; explicitly populated on pack) |
| `styles` | No | Enqueued stylesheets (max `256`, `{ handle, src, media? }`) injected by `{{ od_head() }}` |
| `scripts` | No | Enqueued scripts (max `256`, `{ handle, src, location?: "head"\|"footer", strategy?: "defer"\|"async"\|"blocking", module?: bool }`) |
| `options` | No | Array of Unified `FieldSpec` items exposed in **Customize Studio → Options** |
| `menus` | No | Array of menu slot keys (`["primary", "footer_links"]`) or slot descriptor objects |
| `declarations` | No | `{ content_types, taxonomy_definitions, field_groups }` registered while theme is active (data preserved on switch!) |
| `field_groups` | No | Optional top-level field group declarations |
| `admin_extensions` | No | Optional declarative Admin UI customizations |
| `functions` | No | `ThemeFunctionsSpec` object (`{}` minimum). **Bidirectional rule:** `"functions"` must be present in `theme.json` **iff** `functions.js` exists at the theme root! |
| `block_field_sets` | No | Optional map of reusable field sets (`snake_key -> { title, description?, fields }`, max `64` sets) referenced via `{"use_field_set": "<owner>/<set_key>"}` inside `blocks/*/block.json` |
<!-- contract:theme-manifest-fields:end -->

## 3. Auto-Discovery & Naming Pitfalls

1. **Root Templates:** `index.html`, `single.html`, `archive.html`, `page.html`, `singular.html`, `search.html`, `404.html`, `taxonomy.html`, `single-<cpt>.html`, `single-<cpt>--<slug>.html`, `archive-<cpt>.html`, `page-<slug>.html`, `taxonomy-<tax>.html`, `taxonomy-<tax>--<slug>.html` are auto-discovered.
   - Do **not** create both `page-about.html` and `single-page--about.html` without explicit disambiguation (both target `single:type:page:slug:about`).
   - Root `header.html` / `footer.html` are **ignored** by root template discovery — place parts inside `template-part/header.html` and `template-part/footer.html`.
2. **Patterns (`patterns/*.json`):**
   - Auto-discovery only picks up `patterns/<snake_key>.json` where `<snake_key>` is `valid_snake_key` (`[a-z0-9_]+`).
   - If you name files with hyphens (e.g. `patterns/home-landing.json`), you **must** declare them explicitly in `theme.json` `patterns[]` with a `snake_case` `key` (`"key": "home_landing", "file": "patterns/home-landing.json"`).
3. **Static Asset Paths & Package Ceilings (`valid_theme_asset_path`):**
   - Package ceilings: `64 MiB` ZIP (`128 MiB` decoded, `4096` files), `2 MiB` templates/`templates/plugins/`/patterns/`block.json`/`functions.js`/`assets/*.txt`/`languages/*`, `8 MiB` `assets/*.{css,js,mjs,json,map,gltf}`, `512 KiB` `assets/*.{svg,webmanifest}` (with SVG XSS sanitization), `128 KiB` per custom `icons/*.svg` (max `1024` icons), and `16 MiB` binary media (`2.5 MiB` decoded over MCP, `24 MiB` REST body limit). Root documentation files (`*.md`/`*.txt`) are auto-ignored while subdirectories (`assets/*.md`) remain rejected.
   - Must start with `assets/`, ASCII only, max 240 chars after `assets/`, directories `[A-Za-z0-9_-]+`, filenames `[A-Za-z0-9_.-]` (not starting with `.`, no `..`, case-folding unique), and allowed extensions: `css`, `txt`, `js`, `mjs`, `svg`, `png`, `jpg`, `jpeg`, `webp`, `gif`, `avif`, `ico`, `webmanifest`, `mp4`, `webm`, `mp3`, `wav`, `ogg`, `glb`, `gltf`, `pdf`, `json`, `map`, `woff2`, `woff`, `ttf`, `otf`.
4. **Theme-Overridable Plugin & Commerce Templates (`templates/{plugins,commerce}/`):**
   - OpenDash resolves plugin views in 3 tiers: **Tier 1** active theme `templates/plugins/<plugin_id>/<rel>.html` → **Tier 2** plugin default `plugins/<slug>/templates/<rel>.html` → **Tier 3** core/generic theme fallback (`PluginFallback` also covers plugin-owned CPT `single-<cpt>.html` / `archive-<cpt>.html` routes).
   - `<plugin_id>` must satisfy `validate_package_id` (`3..=64` lowercase `[a-z0-9-]`, not `core`/`legacy`), `<rel>` must be a safe lowercase relative `.html` path (no `<!-- od:layout -->`), and `templates/plugins/` files are excluded from the custom `blocks/<slug>/` loader.
   - Inside `templates/plugins/*.html`, `{% extends %}`/`{% include %}` references to `layouts/`, `partials/`, `macros/`, or `__part/` must resolve to files in the active theme, while plugin-local base templates fall back cleanly to the plugin's own template directory.
   - Built-in OpenDash Commerce routes ship responsive, interactive Core views out of the box (styled with global `/assets/opendash-commerce.{css,js}` + `--od-*` theme tokens); themes may optionally override `templates/commerce/<view>.html` for any of the **9 exact slugs**: `shop.html`, `taxonomy-product.html`, `cart.html`, `checkout.html`, `order-received.html`, `order-lookup.html`, `account.html`, `account-orders.html`, and `download-claim.html`. Unless full-document `<!doctype html>`, Commerce fragments automatically wrap into `page.html`/`index.html` `main` layout; never put `<!-- od:layout -->` in overrides, and preserve `data-od-*` interactive hooks plus `{{ commerce.vietqr_placeholder }}` (reference Core-first storefront theme: `cms/crates/opendash-server/src/builtin_themes/opendash-storefront/`).
