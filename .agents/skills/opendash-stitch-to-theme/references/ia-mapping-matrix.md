# Stitch-to-OpenDash Information Architecture (IA) Mapping Matrix

Use this matrix during **Phase 2** to decompose flat Stitch screens into idiomatic OpenDash CMS primitives before writing code.

## 1. Surface & Route Mapping

| Stitch Screen / UI Region | OpenDash Target Artifact | Authoring & Studio Editability Notes |
| --- | --- | --- |
| **Global sticky header / navbar** | `template-part/header.html` + `"part_formats": { "header": "blocks" }` + `"part_editor"` | Compose with `core/section` (`tag: "header"`) → `core/row` → `core/column` + `core/site-brand` (or custom brand block) + `core/menu` (`slot_key: "primary"`) + CTA/actions block so admins can edit it in **Studio Mode 1**. |
| **Global multi-column footer** | `template-part/footer.html` + `"part_formats": { "footer": "blocks" }` + `"part_editor"` | Compose with `core/section` (`tag: "footer"`) + `core/menu` slots (`footer_*`) + `core/language-switcher` / `core/social-follow` + brand block. |
| **Shared non-Studio UI chrome** (search modal, docs sidebar, article TOC, breadcrumbs strip) | `template-part/<kebab-name>.html` (`html` format default) | Pure MiniJinja HTML fragment (**no** `<!doctype>` or `<html>`). Render via `{{ od_part("<kebab-name>") }}`. Register `"part_editor"` with `"group": "advanced"` if previewable. |
| **Marketing / Product Landing Home (`/`)** | `page-layouts/landing.html` + `patterns/home-landing.json` + `index.html` fallback | Wire `/` via Reading Settings (`home_page_slug` in `blueprint.json`) to a CMS `page` using `page_layout: "landing"` whose body holds the pattern blocks (editable in **Studio Mode 2**). Always keep `index.html` clean and functional for fresh/unconfigured sites! |
| **Feature / About / Pricing / Download static pages** | `page.html` or `page-layouts/full-width.html` + `patterns/<key>.json` | Store reusable section trees in `patterns/*.json` and instantiate real `page` entries in `blueprint.json` so owners can edit every copy/CTA block visually without touching theme code. |
| **Blog / News / Changelog index (`/blog` or `/`)** | `archive-post.html` + `index.html` | Use real server-paginated `entries` / `pagination`, `core/archive-loop` + `core/archive-pagination`, or `od_query_page(...)` + rich `od_query(where=..., sort="field:...", include_ids=...)`. Optional featured post via `entry_ref` Theme Option; optional sidebar rails via repeater Theme Options. |
| **Blog article detail** | `single-post.html` (and generic `single.html`) | Render real `entry.title`, `od_content()`, `entry.cover_url` (`od_image`), `breadcrumbs`, `entry.terms`, `related_entries`, and accessible JS progressive enhancements (live heading TOC, `pre > code` copy). |
| **Structured directories** (Docs, Showcase, Portfolio, Services, Courses, Products) | `declarations.content_types` + `declarations.taxonomy_definitions` + `declarations.field_groups` in `theme.json` + `archive-<cpt>.html` / `single-<cpt>.html` / `taxonomy-<tax>.html` | Model recurring structured items as real CPTs (`snake_case` key, `draft_publish`, FTS5/sitemap-aware) with typed ACF-style fields (`public_exposure: "public"` for fields rendered on public templates). |
| **Customer / Member Header State & Account Portal** | `od_customer()` in templates + `/api/customer/{register,login,me,logout}` + companion plugin routes | Use `od_customer()` to render conditional signed-in/guest links in `header` without breaking anonymous page caches; build custom account dashboards/workflows via a companion OpenDash Plugin and skin them in the theme. |
| **Plugin Storefront / App Screens (Tier-1 Overrides)** | `templates/plugins/<plugin_id>/<rel>.html` (and `single-<cpt>.html` / `archive-<cpt>.html`) | Override companion plugin templates inside the theme (`PluginFallback` serves plugin defaults when unoverridden). Keep shared chrome via `{% extends %}` / `od_part()` and never place `<!-- od:layout -->` inside `templates/plugins/*.html`. |
| **Search & Not Found states** (often omitted in Stitch!) | `search.html` + `404.html` | **Always author both** matching the Stitch visual system (`core/search-form`, `core/search-results`, helpful recovery CTAs) even when the Stitch project did not include dedicated screens. |

---

## 2. Component Reuse Decision Tree (Core Block vs Pattern vs Custom Block)

Follow strict **Reuse-First** ordering to keep themes lean and fully editable in OpenDash Studio:

1. **Can it be built with `core/*` Structural, Marketing & Leaf Blocks?** → **Compose directly in Template/Pattern (`0` custom block files).**
   - Layout wrappers: `core/section` (`surface`, `full_screen`, `bg_gradient`, `bg_video`, `reveal`, `spacing_y`, `border`, `sticky`, `content_width: narrow`) → `core/row` (12-col responsive grid, `stack_below`) → `core/column` (`span`, `row_span`, `order`, `z_index`, `sticky_offset`, `surface`, `min-w-0`) → `core/stack` (`surface`, `z_index`, `radius`, `max_width`, `center_box`) / `core/card` / `core/spacer` / `core/divider`.
   - Content, Marketing & CTAs: `core/heading` (`font_family`, `tracking`, `line_height`, `italic`, `uppercase`, `margin`), `core/text`, `core/badge` (valid everywhere incl. `loop_item`), `core/stats`, `core/feature-list`, `core/logo-strip` (`row|grid|marquee`), `core/testimonial`, `core/pricing-card`, `core/spec-list`, `core/countdown`, `core/toc`, `core/html` (up to 4 MiB custom HTML/embeds), `core/button` (`align`, `link_source: "custom"|"option"`), `core/image`, `core/video`, `core/gallery`, `core/embed`, `core/banner`, `core/template-part`.
   - Interactive UI (`opendash-blocks.js` auto-enqueued on demand, `0` custom JS needed): `core/tabs` + `core/tab-panel`, `core/accordion` + `core/accordion-item`, `core/slider` + `core/slide`, `core/popup`, `core/social-share`.
   - Dynamic & Curated CMS Loops & Chrome: `core/list` (`query_mode: "dynamic"|"manual"`, `columns: 1..6`, 3 `presets`) + `core/loop-item` (supports mixed CPT `entry.fields`, `terms`, `cover_url`), `core/contact-form` (manage forms remotely via `list/create/update/delete_contact_form` or `/api/v1/contact/forms*`), `core/menu` (`mobile_trigger`, `item_style`), `core/site-brand` (`logo_inverse`, `badge_text`), `core/language-switcher`, `core/breadcrumbs`, `core/entry-*`, `core/archive-*` (`columns: 1..6`).
2. **Is it a multi-block section layout reused across pages?** → **Save as `patterns/<snake_key>.json`.**
   - Important: Do **not** place any of the **25** `theme_pattern`-incompatible core blocks (`core/list`, `core/contact-form`, `core/toc`, `core/archive-*`, `core/entry-*`, `core/breadcrumbs`, `core/language-switcher`, `core/menu`, `core/pattern-ref`, `core/search-results`, `core/site-brand`) inside `patterns/*.json`; attach those directly on page `builder_blocks` in `blueprint.json` or inside root/archive/part templates. (`core/html` and `core/template-part` are valid inside patterns and Page Builder.)
3. **Does it have bespoke visual geometry (e.g. dual terminal + IDE mockup, architecture schematic, custom interactive pricing matrix) where nested generic blocks become brittle?** → **Create `blocks/<kebab-slug>/{block.json,render.html}` (plus optional `<helper>.html` partials).**
   - Expose all text, links, toggles, and repeatable items as typed `fields` in `block.json` with sensible `default` values so the block renders cleanly on first insert in Studio (inline `<style>`/`<script>` and `{% include "blocks/<slug>/_helper.html" %}` are fully supported for theme blocks).
   - Support `"theme"` vs `"custom"` link sources when CTAs share global URLs (e.g. GitHub / Download / Booking link stored in Theme `options`).

---

## 3. Token & Settings Partitioning

| Kind of Value | Where It Belongs | Why |
| --- | --- | --- |
| Brand colors, font stacks, border radii, container widths, shadows | `theme.json` → `design_tokens` (`colors`, `fonts`, `radii`, `spacing`, `shadows`) | Auto-compiled into singular `<style id="od-theme-tokens">:root { --od-{color,font,radius,spacing,shadow}-<key>: ... }</style>` (bridged to `--od-token-*`) and customizable via Studio / Blueprint `design_tokens_override`. |
| Site-wide external CTA links, announcement badge, social URLs, footer attribution, featured entry ref | `theme.json` → `options` (`FieldSpec[]`) | Editable by non-technical site owners in **Customize Studio → Options** without touching templates. |
| Sample articles, hero images, navigation items, taxonomy terms, demo contact forms | `blueprint.json` (`SiteBlueprintV1`) + `/api/v1/contact/forms*` | Keeps theme package reusable across sites, supports remote `media[].{media_id,data_base64}` + Contact Forms CRUD, and preserves user data across theme switches. |
