# OpenDash Theme Visual, Responsive & Studio QA Checklist

## 1. 4-Viewport Responsive & Layout Gate

| Viewport | Dimensions | Required Checks |
| --- | --- | --- |
| **Desktop** | `1440 × 900` | Container alignment (`1140px`–`1280px`), multi-column hero/bento/archive grids balanced, sticky header & sticky sidebar/TOC behave cleanly on scroll. |
| **Tablet** | `1024 × 768` | 3/4-column grids step down to 2 columns without crushed cards; right TOC collapses into inline `<details>` where needed; navbar links neither wrap awkwardly nor clip. |
| **Mobile** | `390 × 844` | Clean single-column rhythm (`16px`–`20px` side padding), scaled display headings, working mobile drawer (`aria-expanded`, `Escape`, backdrop click, focus restoration), tap targets `>= 44 × 44px`. |
| **Narrow Reflow** | `320 × 568` | `document.documentElement.scrollWidth <= clientWidth` (`0px` overflow); wide `<table>` and `<pre><code>` blocks scroll inside bounded `overflow-x: auto` wrappers with visible scrollbars. |

## 2. Asset, Security & Content Integrity Gate

- **Zero External Leaks:** `performance.getEntriesByType("resource")` shows only same-origin (`location.origin`) or `data:` URLs — zero `cdn.tailwindcss.com`, `fonts.googleapis.com`, `fonts.gstatic.com`, or hotlinked Stitch image URLs. Any packaged audio (`mp3`/`wav`/`ogg`), 3D (`glb`/`gltf`), or `pdf` assets return `200`, `X-Content-Type-Options: nosniff`, and render without `sandbox` blocking on PDFs.
- **Customer Session & Plugin Template Isolation:** When using `od_customer()` or `templates/plugins/<plugin_id>/*.html`, verify guest requests do not see signed-in customer data (`Vary: Cookie`, no stale cached HTML across users), and `od_customer_session` never authenticates against `/admin`.
- **Design Token Wiring:** Verified rendered `:root` contains singular `--od-{color,font,radius,spacing,shadow}-*` variables matching `theme.json` (and bridged `--od-token-*` classes apply expected contrast/colors).
- **Non-Active Preview Integrity (`--preview-theme`):** When verifying a newly forked or authored theme prior to owner-approved activation, Playwright keeps real origin + HTTP status (incl. `404` checks) + exact server CSP headers via `POST /api/v1/themes/{slug}/preview` and fetches unhashed assets via `GET /api/v1/themes/{slug}/assets/{*path}` with `0` asset `404`s and `0` Bearer headers exposed on subresources.
- **Draft Isolation:** Unpublished `draft` posts/pages (`draft_publish` types) never appear on public archives, sitemaps, or related-entry strips.
- **Empty-Site Resilience:** Fresh site without seeded menus, featured post refs, or static homepage still renders HTTP `200` on `/` and `/search?s=test`, and HTTP `404` on `/nonexistent-404` without template runtime errors.
- **Honest Interactive Controls:** Search submits to real `?s=...` (or FTS5 endpoint), `core/contact-form` persists real submissions with accessible status feedback, and code-copy buttons copy actual `pre > code` text.
- **Commerce Storefront & Reviews (when Commerce active):** Variable product selector + `[data-od-add-to-cart]`, `/cart` coupon & quantity updates, `/checkout` VietQR / COD, `[data-od-review-form]` + merchant reply display (`0px` overflow at `390×844`/`320×568`), and `<script type="application/ld+json">` `Product` with valid `AggregateRating` (`<= 12 KiB`, zero `author_email`/`customer_id`).

## 3. OpenDash Studio Compatibility Gate

- **Mode 1 (`#/studio`):**
  - `Header` and `Footer` (when `part_formats: "blocks"`) render inside the Studio preview iframe with `0` console errors and `0` font CORS errors.
  - Theme `options` declared in `theme.json` appear with clean labels/defaults and live-preview changes before saving.
  - `design_tokens` overrides update `--od-*` variables live on the page.
- **Mode 2 (Page / Template Visual Builder):**
  - Theme `patterns/*.json` appear in the Pattern Library with accurate titles/categories and insert cleanly.
  - Custom `blocks/<slug>/` appear in the Block Inserter, render default props immediately on insert, and persist edits across Save + reload.

## Commerce transaction layouts

Check /cart, /checkout, /order-received, /orders/lookup, /account, /account/orders and /downloads/claim. Verify the correct final route and components at all four widths. Test two independent product pickers, stock and discount transitions, keyboard navigation, private cache headers and anonymous versus authenticated visibility. Keep receipt and download credentials out of screenshots and logs.

Only on a disposable shop, complete COD, QR, mixed and digital orders and test a second customer against the first customer's resources. Reopen each saved document, try an invalid checkout and confirm the previous version remains. Verify the exported files on a fresh destination. Empty and anonymous states alone do not establish successful checkout or authorization.
