---
name: opendash-theme-qa
description: Verifies OpenDash CMS themes in a real browser across Desktop, Tablet, Mobile, and 320px viewports, checking zero overflow, network/CSP cleanliness, Stitch fidelity, and Studio editing.
---

# OpenDash Theme Visual & Studio QA (`opendash-theme-qa`)

Start with the [verification matrix](references/verification-matrix.md) and optional [report tool](scripts/verification.py). Keep technical and design evidence separate. Test writes only on confirmed isolated, authorized data. Otherwise mark them BLOCKED. Respect the parent workflow. For a read-only audit skip all writes, including edits, resets, seeding and test submissions. Report missing checks as NOT RUN or BLOCKED.

Use this skill after authoring or modifying an OpenDash theme (especially conversions from Google Stitch) to verify responsive rendering, asset/CSP hygiene, Studio Mode 1 & Mode 2 compatibility, and visual fidelity in a real browser.

## References & Automation

- Detailed 4-viewport, accessibility & Studio round-trip checklist: [visual-qa-checklist.md](./references/visual-qa-checklist.md)
- Automated multi-viewport Playwright surface runner: [visual_qa_runner.py](./scripts/visual_qa_runner.py)

---

## Isolated QA Execution Protocol

### 1. Never Pollute a Shared Demo or Production Site
For remote or read-only reviews use authorized existing pages, GET operations and non-mutating preview/validation only. Skip local setup and all stateful checks for an audit. If browser tools are missing report browser QA as BLOCKED. If the user supplies a test environment, respect its lifecycle.

Only for a local test that needs a new disposable server, use a temporary directory and a free port:
- Initialize isolated temporary sites cleanly with `opendash init <temp_dir> --port <free_port> --lang en --title "<Site Title>"` before `opendash --site <temp_dir> blueprint apply blueprint.json --assets-dir <dir>` so locale, search index (`entry_search_fts`), and permalink route claims sync in one step without post-seed workarounds.
- Mount or copy the candidate theme into `<temp_dir>/themes/<slug>/` (or pass `--dev --dev-theme <theme_dir>`).
- Seed representative pages, posts, CPT items, menus, media, and contact forms via `opendash seed` or `opendash blueprint apply` so every template surface renders real data.

### 2. Run Multi-Viewport Automated Browser Checks
With local browser tooling, run these examples from the installed opendash-theme-qa skill directory. Inject OPENDASH_TOKEN from a secret store for authenticated preview. Execute [visual_qa_runner.py](./scripts/visual_qa_runner.py) against all principal routes (`/`, static pages, blog archive, single post, CPT archive/single, taxonomy archive, `/search?s=test`, and a 404 route such as `/missing-404:404`):

- **Local Active Theme (Isolated Temporary Site):**
  ```bash
  python3 scripts/visual_qa_runner.py \
    --base-url http://127.0.0.1:<port> \
    --routes /,/blog,/search?s=open,/missing-404:404 \
    --out-dir <temp_screenshot_dir>
  ```
- **Remote Live CMS Preview (Non-Active Candidate Theme via `--preview-theme`):**
  ```bash
  python3 scripts/visual_qa_runner.py \
    --base-url https://site.example \
    --preview-theme <folder_slug> \
    --locale en \
    --routes /,/blog,/search?s=open,/missing-404:404 \
    --out-dir /tmp/qa-preview
  ```
  - `--preview-theme` intercepts same-origin document navigations in Playwright via `page.route(...)` (`POST /api/v1/themes/{slug}/preview`) and preview theme assets via `GET /api/v1/themes/{slug}/assets/{*path}` — preserving real `location.origin`, HTTP status, and server `Content-Security-Policy` headers without sending your Bearer token in page headers. Prefer `OPENDASH_TOKEN` env var over `--token`.

Every tested surface must pass at all 4 default viewports (`1440×900`, `1024×768`, `390×844`, `320×568`):
- Expected HTTP status per route (200 for normal pages, 404 for missing routes), fonts ready, and `100%` of `<img>` elements loaded (`naturalWidth > 0`, after `visual_qa_runner.py` pre-scrolls through the full page with `behavior: 'instant'` to trigger `loading="lazy"` images and decode before resetting to `(0, 0)`).
- `0px` horizontal document overflow (`scrollWidth <= clientWidth`).
- `0` JS `pageerror` exceptions, `0` `console.error` messages, and `0` CSP violations.
- `0` unexpected external HTTP(S) requests (confirming all fonts, icons, styles, and media are self-hosted).

### 3. Stitch Visual Comparison, Customer Isolation & Studio Round-Trip
Read [visual-qa-checklist.md](./references/visual-qa-checklist.md) and complete:
1. **Visual Fidelity Diff:** Compare captured screenshots against the Stitch reference screens (delegating bulk `>= 3`-image comparisons to a `flash` subagent if session context is large).
2. **Override Awareness (`shadowed_by_studio_override`):** If template/part updates on disk do not appear on rendered routes, inspect Studio overrides. Preserve them. Only reset approved keys on a disposable site after backup and explicit permission.
3. **Customer & Plugin Template Isolation (when `od_customer()` or `templates/plugins/` is used):** Verify guest vs authenticated `od_customer_session` states render distinctly with `Vary: Cookie` / no cross-user leakage and zero access to `/admin`.
4. **OpenDash Studio Mode 1:** Open `#/studio`, verify `Header` / `Footer` parts and Theme `Options` preview cleanly without console/CORS errors, save an option tweak, and confirm public HTML updates.
5. **OpenDash Studio Mode 2:** Open a seeded page or template in the visual builder, insert or edit a theme/core block, save, reload, and verify `0` markup loss.
6. **Commerce Storefront Gate (when `commerce` enabled / `templates/commerce/` overridden):** Verify `/shop`, `/products/<slug>`, `/cart`, `/checkout`, `/orders/lookup`, and `/account` maintain `0px` horizontal overflow (`390×844` and `320×568`), preserve `data-od-*` hooks and `AggregateRating` JSON-LD, and show approved product reviews without leaking `author_email` or `customer_id`.

### Remote discovery acceptance

Only for explicitly authorized disposable integration tests, check the installed service and shop recipes on fresh sites via REST and MCP separately. Record the active selection before and after preview. Compare both the heading and repeater caption. With an isolated admin harness, save a changed heading in the index template, reopen it and compare the canonical AST, node order, caption and public output. Browser preview via REST is independent of the MCP authoring pass. Never log credentials or attach private seed data.

### Commerce context and attributes

On a disposable fixture, test two cards of the same item, switching SKU on only one. Verify price, stock, image, disabled controls, cart quantity, keyboard and a native submission with scripts disabled. Check a missing combination (only red/S and blue/XL exist), a sold-out red and an available blue. Confirm the filter count is by distinct product, that changing sort retains the selection and that Back restores it. Do not place a test order on a working shop.

### Icon QA for themes with custom artwork

Compare the named result of `list_theme_icons` with an unpublished route preview.
Test both a theme-only name and an intentional override. Search in the shared
picker using a Vietnamese keyword without accents, filter by source and category,
select with the keyboard, save and reload. Check geometry at 16/20/24/32 px and
verify accessible control labels. In a disposable fixture only, switch themes
and back. Confirm the original name survives and missing geometry does not
leave an empty public link. Confirm the Admin shell keeps its own icons.
