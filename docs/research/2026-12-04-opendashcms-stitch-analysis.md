# `opendashcms.com` — Stitch Design Analysis & Responsive Contract (2026-12-04)

- **Author:** Orion / Elephant
- **Source:** [opendashcms.com — OpenDash CMS Official Website](https://stitch.google.com/projects/9435667224375726008) (`projects/9435667224375726008`), Design System `OpenDash Hybrid Precision Craft` (`assets/4752756536525361821`, v2).
- **Code Baseline:** `origin/main@6126d3f9a` (post PR #672 TinyMCE).
- **Method:** Created the formal Stitch design system and generated 6 full-length Desktop screens (`deviceType: "DESKTOP"`, `2560px` export width), verified `screenMetadata.status = "COMPLETE"` and bound design system `assets/4752756536525361821` on all 6 generation payloads.

## 1. Source Screen Inventory

| # | Route Target | Screen Title | Screen ID | Export Size |
|---|---|---|---|---|
| 1 | `/` | `OpenDash CMS — Desktop Landing Page (Home)` | `547ff7164324494394dd43baaada7eb3` | `2560 × 10900` |
| 2 | `/features` | `OpenDash CMS — Desktop Features & Architecture (/features)` | `f8a63fac8537460da5a011c40df76f39` | `2560 × 7764` |
| 3 | `/docs` | `OpenDash CMS — Desktop Documentation & Quickstart (/docs)` | `192a1ae17dce421d97352a7f1483339b` | `2560 × 4978` |
| 4 | `/showcase` | `OpenDash CMS — Desktop Showcase, Themes & Live Demo (/showcase)` | `fb4e8cc92e0344278ccdc1f840762435` | `2560 × 5006` |
| 5 | `/blog` | `OpenDash CMS — Desktop Blog, Changelog & Roadmap (/blog)` | `873487c68cbe4886898d81cb75aa3c9e` | `2560 × 4358` |
| 6 | `/download` | `OpenDash CMS — Desktop Download & Self-Host (/download)` | `cec4d5c142c6489ea096b96865c72ec6` | `2560 × 5580` |

> **MCP Inspection Note:** `list_screens` / `list_design_systems` returned a transient Stitch MCP transport error (`sending "tools/call": failed to read body: context canceled`) after generation completed; exact Screen IDs, dimensions, themes, and screenshot/HTML resource identifiers were recorded directly from the 6 canonical `generate_screen_from_text` tool outputs.

## 2. Shared Visual System ("Hybrid Precision Craft")

The 6 screens unify around the **Hybrid Precision Craft** system:

- **Light Architectural Surfaces:**
  - Page canvas `#f7f9fb` (`--odc-surface`), elevated cards `#ffffff` (`--odc-surface-card`), subtle alternating bands `#f2f4f6` (`--odc-surface-subtle`), 1px hairline borders `#e2e8f0` (`--odc-border`).
  - Ink navy primary headings & primary CTA `#091426` (`--odc-primary`), muted slate body `#45474c` (`--odc-muted`), body text `#191c1e` (`--odc-ink`), precision blue interactive accent `#2563eb` (`--odc-accent`), soft blue pill background `#eff6ff` (`--odc-accent-soft`).
- **Dark Obsidian Showcase Bands:**
  - Background `#091426`, elevated code/terminal/Studio panels `#111c2d` and `#1e293b`, crisp 1px borders `#334155`, light text `#f8fafc`, secondary muted `#94a3b8`, blue highlight `#60a5fa`, emerald healthy/runtime highlight `#34d399` / `#10b981`.
- **Typography & Self-Hosted Fonts:**
  - Display & Headings: **Space Grotesk** (`56px/1.08` hero display, `48px` page hero, `36px/1.2`, `24px/1.3`, `18px/1.4`).
  - Body Prose: **Inter** (`18px/1.65` lead, `16px/1.65` prose, `14px/1.5` UI copy).
  - CLI, Code & Mono Badges: **JetBrains Mono** (`13px/1.4`, `11px/1.3` uppercase eyebrows).
  - **Provenance Reuse:** Reuse the 3 verified OFL-1.1 Latin+Vietnamese `.woff2` subsets (`inter-latin-vietnamese.woff2`, `space-grotesk-latin-vietnamese.woff2`, `jetbrains-mono-latin-vietnamese.woff2`) and `FONT-LICENSES.txt` already packaged in [`opendash-starter-theme`](../../cms/examples/themes/opendash-starter-theme/README.md). Zero external CDN requests.
- **Shared Chrome:**
  - Sticky `64px` header (`max-width: 1200px` on marketing/content routes, `1280px` on `/docs` reader): square geometric emblem (`#091426` with `#2563eb` open-frame stroke) + `OpenDash` wordmark + `v0.1` mono pill (or `DOCS` badge), 5 center nav links (`Features`, `Docs`, `Showcase`, `Blog`, `Download`), right `GitHub` outline link + `#091426` `Download` button (+ `Cmd+K` search trigger and mobile drawer toggle).
  - Structured `#f2f4f6` light footer (`1px solid #e2e8f0` top border): 4 columns (`OpenDash` brand summary via `footer-brand` block + `Product`, `Developers`, `Community` vertical `core/menu` slots `footer_product`/`footer_developers`/`footer_community`) + bottom bar (`Powered by OpenDash CMS` | `EN / VI` `core/language-switcher`).

## 3. Responsive Breakpoint Contract (No Separate Mobile Stitch Required)

Because Stitch screens were generated at Desktop (`2560px`), implementation enforces explicit responsive reflow across 3 tiers:

| Breakpoint | Viewport Reference | Layout Behavior |
|---|---|---|
| **Desktop (`> 1120px`)** | Tested at `1440×900` | `1200px` container (`1280px` on `/docs`). Full multi-column hero proof split (`45% / 55%`), 4-pillar strip, 3-col Bento/Showcase grids, 2-col JS/Wasm code compare, 3-col `/docs` reader (`260px` sidebar + `minmax(0, 1fr)` content + `220px` sticky TOC), and `65% / 35%` Blog + Changelog/Roadmap split. |
| **Tablet (`<= 1120px`)** | Tested at `1024×768` | Hero proof splits & 3-column OS/Showcase grids reflow to 2 columns (or stacked where code readability requires). On `/docs` and `single-doc`, the grid switches to 2 columns (`240px minmax(0, 1fr)`), moving the right TOC into an inline collapsible `<details>` disclosure above article content while keeping the left sidebar visible. Header compacts into search trigger + drawer menu where horizontal nav exceeds width. |
| **Mobile (`<= 768px`)** | Tested at `390×844` & `320px` reflow | Single-column (`minmax(0, 1fr)`), `16px–20px` side padding, display font scales from `56px` down to `34px/1.15`, comparison tables scroll horizontally inside an explicit `overflow-x: auto` container (never overflowing `documentElement`), code blocks wrap/scroll internally without clipping, `/docs` left sidebar collapses into an accessible slide-over drawer (`Escape`, backdrop click, focus return), all interactive tap targets `>= 44×44px`, and scrollbars remain visible (`0` hidden scrollbars). |

## 4. Honesty & CMS Production Deviations

Per OpenDash product requirements and Owner decisions (2026-12-04):

1. **No Fabricated Telemetry or Claims:** Zero invented GitHub star counts, customer logo strips, user testimonials, Lighthouse scores, or latency/RPS benchmark figures.
2. **License Labeling:** Use `"Open Source"` across UI copy, footer attribution, and `options.footer_attribution` until Owner finalizes a specific license identifier (avoid hardcoding `MIT` or `GPL`).
3. **Real Dynamic Routes & Reading Settings:**
   - `/` renders the Landing Page via Reading Settings (`homepage_page_id` → `page-layouts/landing.html`), falling back cleanly to `index.html` on unconfigured sites.
   - `/features` and `/download` are real published CMS `page` entries assigned to `page_layout: "full_width"` (customizable in Studio Mode 2).
   - `/docs`, `/docs/<slug>`, and `/docs-section/<slug>` use real `doc` CPT + `doc_section` taxonomy + `docs_sidebar` menu (`menu_order_asc`).
   - `/showcase`, `/showcase/<slug>`, and `/showcase-type/<slug>` use real `showcase_item` CPT + `showcase_category` taxonomy (with interactive JS progressive enhancement or canonical taxonomy URLs, never discarding pagination).
   - `/blog` uses Reading Settings (`posts_page_id` → `archive-post.html`) with real categories, `featured_post` `entry_ref`, and Studio-editable `changelog_entries` / `roadmap_items` Theme Options.
4. **Editable External Links:** GitHub repository URL (`https://github.com/thientran2359/opendash-cms` default), Releases URL, and Live Demo URL are public `link` Theme Options configurable in OpenDash Studio without code edits.
