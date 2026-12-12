---
name: opendash-theme-authoring
description: Guides authoring, customizing, and validating OpenDash CMS Theme Format V1 packages, Studio blocks, patterns, templates, functions.js, localization, and demo blueprints.
---

# OpenDash Theme Authoring (`opendash-theme-authoring`)

Use this skill whenever creating a new OpenDash CMS theme from scratch, converting a UI design (such as Google Stitch) into OpenDash Theme code, or customizing an existing folder theme locally or over MCP.

## Step 0 — Runtime Contract Probe (Zero-Drift Guard)

Because OpenDash evolves actively, always check the target host's live contract first:
1. **Local CLI Mode:** Run `opendash docs --ai` and `opendash schema theme` (if an `opendash` binary is available).
2. **Remote MCP Mode:** Read `opendash://docs/ai`, `opendash://blocks/digest`, `opendash://schemas/theme`, and `opendash://schemas/builder` (or call `list_blocks` + `get_block_schema`).
3. Fetch the [remote recipes and field discovery guide](./references/remote-site-assembly.md). Query list_field_types, get_field_type_schema, list_field_sets and get_field_set_schema before composing a new block. Select a variant by context and flags. Read schema_get for field and field-set. Validate on the target host.
4. **Precedence & Contract Note on `block.json`:** `BlockSchema` V1 requires `"schema_version": 1`, `"id": "<theme_id>/<slug>"`, and `"render": "render.html"` as documented in [studio-blocks-catalog.md](./references/studio-blocks-catalog.md). If connecting to an older pre-PR #697 remote host whose `opendash schema block` still outputs legacy `block_id` / `template`, ignore those two keys and always follow [studio-blocks-catalog.md](./references/studio-blocks-catalog.md) (`block.category` uses `"layout"`, `"media"`, `"interactive"`, `"content"`, `"marketing"`, `"template"`, or `"plugin"`).
5. **In-Repo Maintainer Check:** Inside the OpenDash repository, run [sync_contract_check.py](./scripts/sync_contract_check.py) to verify zero drift against `cms/crates/`.

---

## Modular Reference Map (Load Only What You Need)

- Package layout, `theme.json` fields, auto-discovery, `templates/plugins/` & asset paths: [theme-contract.md](./references/theme-contract.md)
- All **`core/*` blocks**, 25 `ThemePattern` exclusions & custom `block.json`: [studio-blocks-catalog.md](./references/studio-blocks-catalog.md)
- Full HTML5 templates, flexible `<!-- od:layout {"key":"main"} -->`, `template-part/`, optional `templates/{plugins,commerce}/` overrides & MiniJinja helpers (`od_query`, `od_query_page`, `od_customer`, `od_products`, `od_product`, `od_product_reviews`, `od_cart`, `od_money`): [templates-and-helpers.md](./references/templates-and-helpers.md)
- `design_tokens` (`--od-{color,font,radius,spacing,shadow}-*` + `--od-token-*`), `"tailwind": "runtime"`, self-hosted fonts/CSS/JS, `functions.js` & auto `.po` → `.mo`: [assets-js-and-functions.md](./references/assets-js-and-functions.md)
- Separating sample content, menus, media & forms into `blueprint.json` / `opendash seed` / `/api/v1/blueprint/apply`: [blueprint-and-seed.md](./references/blueprint-and-seed.md)
- End-to-end remote live website assembly (`/mcp` + `/api/v1/*` with `full_stack_developer`): [remote-site-assembly.md](./references/remote-site-assembly.md)
- Commerce schema, bindings, icons, diagnostics and transport coverage [commerce-remote.md](./references/commerce-remote.md)

---

## Standard Authoring Procedure

### A. Local Filesystem / CLI Workflow
1. Scaffold or create `themes/<slug>/` (`opendash new theme <slug>` when binary is built). Keep `<slug>` `<= 64` lowercase `kebab-case` characters (`[a-z0-9-]`) whenever shipping custom `blocks/`.
2. Define `design_tokens`, `menus`, `options`, `part_formats`, `part_editor`, `page_layouts`, `patterns`, `styles`, `scripts`, and optional `declarations` (CPTs, taxonomies, field groups) in `theme.json`.
3. Compose `template-part/header.html` and `template-part/footer.html` (prefer `"blocks"` format for Studio Mode 1 editability; **never** place `<!doctype>` or `<html>` in `template-part/*.html`).
4. Author root templates (`index.html`, `page.html`, `single.html`, `archive.html`, `taxonomy.html`, `search.html`, `404.html`, plus CPT/taxonomy variants), optional `templates/plugins/<plugin_id>/*.html` or optional `templates/commerce/*.html` overrides (when customizing beyond the 9 built-in Core Commerce views + global `/assets/opendash-commerce.{css,js}` shell; see built-in `cms/crates/opendash-server/src/builtin_themes/opendash-storefront/`), and `page-layouts/*.html` (either pure MiniJinja with `{{ od_content() }}` / `{% extends %}` / `od_customer()` or with `<!-- od:layout {"key":"main"} -->` for Studio Mode 2 editing). Both inline `<style>` / `style="..."` and `<script>` / event attributes remain unrestricted on theme templates and theme blocks.
5. Reuse the **`core/*` blocks** first (including `core/icon`, Bento 2D/Glass/Gradient/Video surfaces, editorial/mono typography, off-canvas drawer `core/menu`, marquee `core/logo-strip`, `1..6` slides `core/slider`, `core/{badge,stats,testimonial,feature-list,pricing-card,spec-list,toc,embed,countdown}`, `core/{product-list,product-categories,product-search,product-gallery,product-buy-box,cart-badge,mini-cart,related-products,product-reviews}`, `core/list` `query_mode: "manual"`, `core/html`, and `core/template-part`); create `blocks/<kebab-slug>/{block.json,render.html}` (up to `256` theme blocks, optional `blocks/<kebab-slug>/_helper.html` partials for `{% include %}`) only for bespoke visual sections. Keep the 25 context-bound core blocks out of `patterns/*.json`.
6. Package self-hosted `.woff2` fonts (`FONT-LICENSES.txt`), `assets/style.css`, progressive-enhancement `.mjs` modules, and optional audio/3D/PDF (`mp3`, `wav`, `ogg`, `glb`, `gltf`, `pdf`) under `assets/` with **zero external CDN loads**. If adding `functions.js` (Boa script mode — **no** `export`/`import` syntax), declare `"functions": {}` in `theme.json`.
7. Extract & compile translations (`--l10n-extract` / `--l10n-compile`) if localizing strings.
8. Validate before previewing (supports both theme folders and `.zip` archives):
   ```bash
   python3 .agents/skills/opendash-theme-authoring/scripts/check_theme_quality.py <theme_dir_or_zip>
   ```
   And when the `opendash` binary is available, pass `--opendash-bin <path_to_opendash>`.

### B. Remote Live CMS Workflow (`/mcp` or REST `/api/v1/*` with `full_stack_developer`)
See [remote-site-assembly.md](./references/remote-site-assembly.md) for the full live assembly flow (`Admin` + `full_stack_developer` PAT in `OPENDASH_TOKEN`):
1. Call `create_theme` or `fork_theme` (never edit built-in themes directly).
2. Batch-write UTF-8 text or `content_base64` binary files (`theme.json`, `*.html`, `blocks/**`, `patterns/**`, `assets/*`, `languages/*.po`, optional `functions.js`) atomically via `write_theme_files` (up to `200` files / `16 MiB`; binary assets `<= 2.5 MiB` via MCP, up to `16 MiB` binary / `24 MiB` HTTP body via REST `PUT/POST /api/v1/themes/{slug}/files/*`). Writing, deleting, or reloading `languages/*.po` automatically compiles & syncs the sibling `.mo` catalog in `CatalogRegistry`. Watch for `shadowed_by_studio_override` warnings on `list_theme_files` / writes and use `reset_theme_studio_overrides` (`confirm: true` or `target_keys`) when revealing disk template edits.
3. Call `validate_theme` and fix any `file:line:col` diagnostics until `valid: true` (`diagnostics: []`).
4. Preview via `preview_theme_route` (`POST /api/v1/themes/{slug}/preview`) and run `visual_qa_runner.py --preview-theme <slug>` (which fetches preview assets via `GET /api/v1/themes/{slug}/assets/{*path}`), seed content with `blueprint_apply` (`POST /api/v1/blueprint/apply`) + Contact Forms CRUD (`list/create/update/delete_contact_form`), and obtain owner confirmation before calling `activate_theme`.
