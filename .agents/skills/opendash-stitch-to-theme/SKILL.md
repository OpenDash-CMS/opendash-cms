---
name: opendash-stitch-to-theme
description: Orchestrates converting Google Stitch UI designs and screens into production-ready OpenDash CMS themes with dynamic templates, Studio blocks, responsive reflow, and visual QA.
---

# Stitch to OpenDash Theme Orchestrator (`opendash-stitch-to-theme`)

Use this skill whenever the user provides a Google Stitch project URL, project ID, screen IDs, or exported Stitch HTML/screenshots and asks to convert that design into an **OpenDash CMS theme** (either on disk in a workspace or on a live OpenDash instance via MCP).

## Companion Skills & Progressive Disclosure

This skill coordinates a 6-phase conversion pipeline and pairs with two sibling skills:
- **`opendash-theme-authoring`**: Load at **Phase 3** for the exact directory layout, `theme.json` (including `"tailwind": "runtime"` offline Tailwind CSS v4), 69 `core/*` blocks (plus 20 `core/*` `use_field_set` presets, including 9 Commerce blocks + 9 built-in Core Commerce views with optional `templates/commerce/*.html` overrides; reference built-in `cms/crates/opendash-server/src/builtin_themes/opendash-storefront/`), custom `blocks/*`, MiniJinja query helpers, `functions.js`, l10n, and `blueprint.json` contract.
- **`opendash-theme-qa`**: Load at **Phase 6** for isolated browser verification across 4 viewports (`1440×900`, `1024×768`, `390×844`, `320px`) and OpenDash Studio Mode 1 & Mode 2 checks.

Read local references only when entering their phase:
- Phase 1 rules & Stitch caveats: [stitch-extraction-rules.md](./references/stitch-extraction-rules.md)
- Phase 2 route/block/CPT decomposition: [ia-mapping-matrix.md](./references/ia-mapping-matrix.md)
- End-to-end remote live assembly (`/mcp` + `/api/v1/*`, `full_stack_developer`): [remote-site-assembly.md](../opendash-theme-authoring/references/remote-site-assembly.md)
- Automated Stitch HTML parser: [audit_stitch_html.py](./scripts/audit_stitch_html.py)

---

## Execution Mode Selection

Choose the authoring transport before writing files:

1. **Local Filesystem / CLI Mode (Preferred when workspace or local `opendash` binary is available):**
   - Target path: `themes/<slug>/` (or `cms/examples/themes/<slug>/` inside the OpenDash repository).
   - Supports direct UTF-8 + binary assets (`.woff2`, `.webp`, `.png`, `.svg`), `opendash check theme`, `opendash seed`, `opendash serve --dev --dev-theme`, and `opendash pack theme`.
2. **Remote Live CMS Mode (When connected via `/mcp` or REST `/api/v1/*` using `full_stack_developer` / `OPENDASH_TOKEN`):**
   - Inspect `opendash://docs/ai`, `opendash://schemas/theme`, `opendash://schemas/blueprint`, and follow [remote-site-assembly.md](../opendash-theme-authoring/references/remote-site-assembly.md).
   - Never mutate built-in themes directly; call `create_theme` or `fork_theme`, write UTF-8 text or `content_base64` binary files atomically via `write_theme_files` (`<= 2.5 MiB` decoded binaries via MCP; use REST `PUT/POST /api/v1/themes/{slug}/files/*` for up to `16 MiB` binary / `24 MiB` HTTP payloads; writing/deleting `languages/*.po` auto-compiles sibling `.mo`), validate via `validate_theme`, and preview via `preview_theme_route` + `visual_qa_runner.py --preview-theme <slug>` before asking the owner to activate.
   - Use remote `blueprint_apply` (`POST /api/v1/blueprint/apply` with `media[].data_base64` or `media_id`) and Contact Forms CRUD (`create_contact_form` / `/api/v1/contact/forms*`) for live seeding.
   - Watch for `shadowed_by_studio_override` warnings when updating templates/parts on disk; use `reset_theme_studio_overrides` (with `confirm: true` or `target_keys`) when revealing updated theme templates.

---

## 6-Phase Conversion Workflow

### Phase 1 — Stitch Capture, Sanitization & Token Audit
1. Read [stitch-extraction-rules.md](./references/stitch-extraction-rules.md).
2. Retrieve Stitch metadata read-only via Stitch MCP (`get_project`, `list_design_systems`, `list_screens`, `get_screen`, `download_file`). Never overwrite or mutate the user's Stitch project unless explicitly requested.
3. Save exported HTML files into a temporary scratch folder (outside Git-tracked directories; never commit raw Stitch exports or signed download URLs).
4. Run the deterministic HTML analyzer to extract tokens, CDN dependencies, custom `tailwind.config`, dead links, fake forms, and section landmarks without wasting LLM context:
   ```bash
   python3 .agents/skills/opendash-stitch-to-theme/scripts/audit_stitch_html.py --html <exported_html_dir_or_file> --json
   ```
5. **Context & Image Hygiene:**
   - Treat **HTML exports** as the source of truth for copy, tokens, and DOM hierarchy (Stitch screenshots occasionally drop text regions or render broken logos).
   - Treat **screenshots** as visual layout/proportion references. If inspecting `<= 2` screenshots in a fresh session, read directly; if auditing `>= 3` high-resolution Stitch screens or past `150k` context tokens, delegate screenshot inspection to a read-only `flash` subagent returning concise text notes.
6. Record an explicit **Honesty & Production Deviations** list (strip fabricated star counts, subscriber totals, fake Lighthouse scores, static in-memory card filters, and non-submitting prototype forms).

### Phase 2 — OpenDash Information Architecture (IA) & Reuse Mapping
1. Read [ia-mapping-matrix.md](./references/ia-mapping-matrix.md).
2. Map Stitch visual tokens (`colors`, `fonts`, `radii`, `spacing`, `shadows`) to `design_tokens` in `theme.json` using singular prefixes `--od-{color,font,radius,spacing,shadow}-<key>` bridged via `--od-token-*`.
3. Decompose every Stitch screen into:
   - **Shared Chrome (`template-part/`):** `header.html` and `footer.html` (`part_formats: "blocks"` so site owners can edit them in Studio Mode 1), plus reusable HTML fragments (`sidebar`, `toc`, `search-modal`).
   - **Dynamic Route Templates:** `index.html`, `page.html`, `single.html` (`single-<cpt>.html`), `archive.html` (`archive-<cpt>.html`), `taxonomy.html` (`taxonomy-<tax>.html`), `search.html`, and `404.html`.
   - **Page Layouts & Studio Patterns:** `page-layouts/{default,full-width,landing,canvas}.html` + `patterns/*.json` for rich marketing/landing pages.
   - **Reuse-First Block Selection:** Call `list_blocks` (compact digest by default) + `get_block_schema` and map standard sections/icons/grids/badges/stats/testimonials/logo-strips/feature-lists/pricing-cards/spec-lists/curated-lists/commerce/menus/forms/tabs/accordions/embeds/countdowns/TOC to the **69 built-in `core/*` blocks** first; create custom `blocks/<slug>/{block.json,render.html}` only for signature visual components that cannot be cleanly composed from core blocks.
   - **Dynamic Schemas, Customers & Companion Plugins:** Put CPTs, taxonomies, and ACF-style `field_groups` in `theme.json` `declarations`; keep sample posts, pages, menus, media, and contact forms strictly separate in `blueprint.json`. When a Stitch screen includes member/customer accounts or app workflows (`login`, account dashboard, custom DB tables), pair theme `od_customer()` + `/api/customer/*` or `templates/plugins/<plugin_id>/*.html` overrides with a companion OpenDash plugin (`opendash-plugin-authoring`) rather than stuffing backend logic into theme HTML.
4. Define the **4-Tier Responsive Reflow Contract** (`1440px` Desktop, `1024px` Tablet, `390px` Mobile, `320px` narrow reflow) because Stitch exports are typically Desktop-only (`1280px` or `2560px`).

### Phase 3 — Theme Code Generation (`opendash-theme-authoring`)
1. Activate **`opendash-theme-authoring`** and run its **Runtime Contract Probe** (`opendash docs --ai` / `opendash schema` or `opendash://` MCP resources) so code matches the exact host CMS version.
2. Author `theme.json` (prefer `"tailwind": "runtime"` when preserving Stitch arbitrary Tailwind classes offline), self-hosted fonts/CSS/JS/audio/3D/PDF under `assets/` (zero Google Fonts / Tailwind CDN / external icon CDN requests), full HTML5 templates (with optional `<!-- od:layout {"key":"main"} -->` or pure MiniJinja `{{ od_content() }}` / `{% extends %}` / `od_query` & `od_query_page` / `od_customer()`), `template-part/*`, optional `templates/plugins/<plugin_id>/*`, custom `blocks/*` (including `<helper>.html` partials and inline `<style>`/`<script>`), `patterns/*`, optional `functions.js`, and `.pot`/`.po`/`.mo` catalogs.

### Phase 4 — Demo Seed & Content Wiring (`blueprint.json`)
1. Author a reproducible `blueprint.json` (and optional seed media assets) so every Stitch screen has real published entries, menus, taxonomy terms, and working `core/contact-form` definitions.
2. Verify the theme also degrades gracefully on an **empty/unconfigured site** (e.g., `index.html` fallback when Reading Settings has no static homepage assigned; optional Theme Options guarded with `{% if options.foo %}`).

### Phase 5 — Static & Engine Validation Gate
1. Run the static theme quality gate from `opendash-theme-authoring`:
   ```bash
   python3 .agents/skills/opendash-theme-authoring/scripts/check_theme_quality.py <theme_dir>
   ```
2. Run `opendash check theme <theme_dir>` (or MCP `validate_theme`) until diagnostics reach **0 errors**. If distributing a ZIP archive, verify `opendash pack theme <theme_dir>` and re-check the packed `.zip`.

### Phase 6 — Live Browser, Responsive & Studio QA (`opendash-theme-qa`)
1. Activate **`opendash-theme-qa`**.
2. In Local Mode, boot an isolated temporary site (`OPENDASH_SITE_ROOT` + dynamic port) and apply `blueprint.json` / `opendash seed`; in Remote Live Mode (while the candidate theme is still inactive), run `OPENDASH_TOKEN="$OPENDASH_TOKEN" python3 .agents/skills/opendash-theme-qa/scripts/visual_qa_runner.py --base-url <url> --preview-theme <slug> --routes /,/blog,/search?s=open` across `1440×900`, `1024×768`, `390×844`, and `320px`.
3. Verify `0` horizontal overflow, `0` console/page/CSP errors, `0` unexpected external network requests, working Studio Mode 1 (Header/Footer/Options) and Mode 2 (Page/Pattern edit & save), and visual fidelity against the Stitch reference screens.
