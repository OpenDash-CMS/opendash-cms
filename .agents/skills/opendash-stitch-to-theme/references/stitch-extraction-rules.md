# Stitch Extraction, Sanitization & Responsive Rules

Apply these rules during **Phase 1** before writing any OpenDash template or CSS file.

## 1. Stitch MCP Read-Only Extraction Protocol

1. **Inspect Project & Design System First:**
   - Call `get_project` and `list_design_systems` (passing `projectId` without the `projects/` prefix) to capture canonical color palettes, typography scales, border radii, and theme intent.
   - Call `list_screens` and `get_screen` (`name: "projects/<id>/screens/<screen_id>"`) to collect every screen's HTML export and screenshot asset metadata.
   - If Stitch MCP returns a transient transport timeout (`context canceled`) on bulk listing, retry per screen ID or inspect already-returned generation payloads.
2. **Never Commit Credentials or Signed URLs:**
   - Signed Stitch download URLs and temporary tokens must stay in ephemeral scratch directories outside Git tracking. Record only project IDs, screen titles, screen IDs, dimensions, and UTF-8 HTML SHA-256 digests when writing design notes.

## 2. Reconciling HTML Exports vs Screenshots

Real-world Stitch exports exhibit predictable discrepancies that must be normalized:

| Discrepancy | Observed Behavior in Stitch | Required Resolution |
| --- | --- | --- |
| **Missing text or broken emblem in screenshot** | Long full-page PNG/JPEG captures (`2560×10000+`) sometimes render blank hero headings or broken SVG logos while the HTML export contains the complete copy. | Always treat **HTML export** as canonical for text, headings, code samples, and SVG paths; use screenshots for spatial proportions, card rhythm, and surface contrast. |
| **Mismatched export widths** | Screens in the same project may export at `1280px` JPEG on one screen and `2560px` PNG on another. | Normalize around a single container token (`1140px`–`1280px`, e.g. `--od-spacing-container`) declared in `theme.json` `design_tokens`. |
| **Customized Tailwind classes** | Stitch injects `<script>tailwind.config = { ... }</script>` overriding standard utilities (e.g. redefining `rounded-full`, `bg-surface`, `text-on-surface`). | Extract exact hex/px values via [audit_stitch_html.py](../scripts/audit_stitch_html.py) and map them to semantic CSS custom properties (`--od-*`) rather than assuming stock Tailwind defaults. |

## 3. Mandatory De-Prototyping & Sanitization Checklist

Every Stitch HTML export is a static client-side prototype. Strip and replace all prototype artifacts:

1. **External CDNs (`0` external runtime dependencies allowed by default):**
   - Remove `<script src="https://cdn.tailwindcss.com...">`. Use OpenDash's built-in **offline zero-Node Tailwind CSS v4 runtime** (`"tailwind": "runtime"` in `theme.json` + `<style type="text/tailwindcss">@theme { ... }</style>`) for full Stitch arbitrary-utility parity, or `core_tailwind: true` (`opendash-tailwind.css`) plus packaged `assets/style.css`.
   - Remove `fonts.googleapis.com` and `fonts.gstatic.com`. Package self-hosted `.woff2` subsets (including Latin + Vietnamese glyphs when supporting `en`/`vi`) under `assets/fonts/` alongside `FONT-LICENSES.txt`.
   - Remove Google Material Symbols / FontAwesome CDN links. Use built-in `od_icon("<name>")` or package clean inline/sprite SVGs (`icons/*.svg` or `assets/*.svg`) with accessible labels.
   - Replace hotlinked external `<img>` URLs (`lh3.googleusercontent.com`, `images.unsplash.com`, etc.) with CMS-managed media (`od_image()`, `entry.cover_url`, `core/image`) seeded through `blueprint.json`.
2. **Prototype Links, Fake Filters & Dead Forms:**
   - Replace `href="#"` and `data-path` JS routing with real CMS route URLs, menu slots (`core/menu`), taxonomy archive links, or configurable `link` Theme Options.
   - Replace in-memory JS filtering over 4–6 hardcoded cards with real server-backed `archive-*.html` / `taxonomy-*.html` pagination (or clearly scoped progressive enhancement that never breaks pagination).
   - Replace fake contact/newsletter `<form>` tags (which only toggle a hidden `<div>` in JS) with `core/contact-form` backed by persistent OpenDash submissions, pending/error/success states, and honest privacy copy.
   - Replace hardcoded clipboard snippets in JS copy buttons with real DOM extraction (`pre > code` `textContent`).
3. **Honesty & Unverified Claims Policy:**
   - Never carry over invented Stitch placeholder metrics: fake GitHub star counts, subscriber counts (`1,840+`), view/like counters (`2.4k views`, `142 likes`) without a backend counter, fake customer logos/testimonials, or unmeasured `"100/100 Lighthouse"` badges.
   - Do not hardcode software licenses (`MIT`, `GPL`) or unsupported tech-stack claims (`Next.js`, `MDX`) from Stitch filler copy unless verified in the target project.

## 4. Desktop-to-Responsive 4-Tier Reflow Contract

Because Stitch typically generates Desktop-only screens, every converted theme must explicitly engineer and test 4 viewport tiers:

| Tier | Reference Viewport | Mandatory Layout & UX Rules |
| --- | --- | --- |
| **Desktop** | `1440 × 900` (`> 1120px`) | Full multi-column grids (`3`–`4` cols), split heroes, sticky sidebars/TOCs (`minmax(0, 1fr)` on main tracks to prevent wide `<pre>`/`<table>` blowout). |
| **Tablet** | `1024 × 768` (`<= 1120px`) | 3/4-column grids step down to 2 columns; 3-column docs/article layouts collapse right TOC into an inline `<details>` disclosure above prose; horizontal header nav compacts cleanly into drawer toggle if crowded. |
| **Mobile** | `390 × 844` (`<= 768px`) | Single-column (`16px`–`20px` horizontal padding); display typography scales smoothly (`clamp(...)`, e.g. `56px` → `34px`); accessible slide-over navigation drawer (`aria-expanded`, `Escape` close, backdrop click, focus return); all interactive tap targets `>= 44 × 44px`. |
| **Narrow Reflow** | `320 × 568` | `document.documentElement.scrollWidth <= clientWidth` (`0px` horizontal overflow); comparison tables and `<pre><code>` blocks scroll inside bounded `overflow-x: auto` containers with visible scrollbars (never `scrollbar-width: none` on scrollable data). |
