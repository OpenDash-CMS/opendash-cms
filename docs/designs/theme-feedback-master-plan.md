# Theme Authoring Ergonomics, Storefront Polish & Commerce Capabilities Master Plan

- **Document ID:** theme-feedback-master-plan
- **Date:** 2026-12-17
- **Author:** Nova
- **Status:** Verified ([Tier-2 2026-12-18](../verification/2026-12-18-tier2-theme-feedback-batch-verified.md))
- **Approved By:** Owner
- **Approval Evidence:** Owner approval in session chat (2026-12-17)
- **Scope:** Core, Engine, Server, Admin, Commerce, Public JS/CSS, Contracts, L10n
- **Goldfish Review:** Round 1 (`egm-structural`, `egm-codebase-details`, `egm-design`, `egm-implementation-readiness`) · 2026-12-17 · baseline `31812ecc` · resolved Wave 2 public JS/CSS ownership, Wave 3 Flash Sale concurrency & Wishlist CSRF/dedup safeguards, migration-profile gate, and Wave 1 architecture.

---

## 1. Overview & Motivation

Production theme builds across editorial publications, multi-service corporate showcases, specialty food & beverage catalogs, and multi-category home retail storefronts exposed recurring platform friction across three layers:

1. **Theme Packaging, Upload & Portability (P0/P1):** High-resolution demo media regularly exceeds the legacy `64 KiB` / `4 MiB` REST and MCP JSON limits; `theme.json` requires repetitive manual `assets.styles`/`assets.scripts` declarations despite filesystem files already existing; custom CSS resets collide unpredictably with `#od-theme-tokens` and Commerce CSS injection ordering; and `blueprint_import` lacks deterministic permalink updates (`permalinks`), fails when demo entries or products form reciprocal links (`post <-> page`, `product <-> product`), or fails when forms must be bound cleanly by portable `form_slug`.
2. **Storefront Archive, Chrome & Builder Ergonomics (P1/P2):** Vertical and popup-hosted `core/menu` navigation submenus lack public runtime `opendash-blocks.js` loading and dialog-safe `Escape` handling; `core/search-form` is awkward inside shared header/footer `template-part` chrome; breadcrumb home labels and Commerce special routes (`cart`, `checkout`, `account`, `order-received`, etc.) remain untranslated or emit empty breadcrumbs; `taxonomy-product_cat` targets fall back to raw blog archive markup without main-catalog runtime hydration or Studio preview parity; and public `.od-prose` defaults strip vertical spacing from rich editorial HTML.
3. **Interactive Sections & Retail Conversion Features (P2/P3):** Theme authors repeatedly invent one-off custom blocks for universal UI patterns (`slider`, `tabs`, `accordion`, `marquee`, `countdown`, `modal`, category showcase grids/sliders) and storefront conversion mechanics (hybrid wishlist sync, client-side comparison, quick view overlays, scheduled flash sales, and order-driven `sold_count`).

This Master Plan organizes those approved capabilities into **three cohesive implementation waves** with strict compatibility, zero-downtime migration guarantees where applicable, and isolated release boundaries.

---

## 2. Locked Product Decisions

| Decision Area | Locked Choice | Rationale |
| --- | --- | --- |
| Scope tiers | All P0–P3 improvements included across Waves 1–3 | Balances immediate authoring blockers first (`Wave 1`), UI block reuse second (`Wave 2`), and stateful retail capabilities third (`Wave 3`). |
| `core/comments` | **Excluded (dropped)** | Storefronts and company showcases do not require nested blog comment threads; keeps public surface lean and avoids moderation/anti-spam debt. |
| `core/product-categories` | **Enhanced in Wave 2** with term thumbnails + `grid` / `slider` / `pills` layouts | Aligns category showcases directly with `core/product-list` carousel/grid ergonomics so themes do not build custom category carousels. |
| Wishlist | **Hybrid** (`localStorage` for guests + SQLite merge on `/account` login) | Delivers instant zero-friction hearts for guests while preserving favorites across devices once signed in. |
| Product Compare | **Client-side** (`localStorage` queue + comparison drawer/modal) | Avoids server session bloat and DB tables while supporting up to 4 side-by-side products via public REST product metadata. |
| Commerce Merchandising | **Flash Sale** config/quota + **order-driven `sold_count`** | Replaces static placeholder progress bars with transactional campaign windows, atomic inventory/quota reservation, and real paid-order counts. |
| Migrations | **Zero DB migrations in Waves 1–2**; additive migrations isolated to **Wave 3** | Ships Wave 1 and Wave 2 with zero schema upgrade risk and clean rollback on existing sites. |

---

## 3. Requirements

### 3.1 Functional Requirements

- **FR-1 (Wave 1):** Raise JSON body upload ceiling for `POST /api/v1/media` (`12 MiB`) and `/mcp` (`12 MiB` with `<= 4 MiB` early payload guard on non-media/non-blueprint MCP tools); unify recursive `assets/` auto-discovery across theme validation, installation registration, activation, and block CSS/JS allowlisting without mutating disk/DB raw `theme.json`.
- **FR-2 (Wave 1):** Localize breadcrumbs via `core_l10n.home_label` across public routes and Studio placeholders; populate full multi-level `.od-breadcrumbs` & `BreadcrumbList` JSON-LD across all 8 `StorefrontRoute` variants; enable vertical & popup-hosted `core/menu` submenu runtime JS + dialog-aware capture-phase `Escape`; support `core/search-form` in shared header/footer `template-part`s; add portable `form_slug` lookup & builder validation to `core/contact-form`.
- **FR-3 (Wave 1):** Enforce deterministic document `<head>` stylesheet cascade (`#od-theme-tokens` -> `opendash-tailwind.css` -> Commerce CSS slot -> theme `styles[]` -> `head_scripts`); sanitize `COMMERCE_CSS_MARKER` (`css_trust.rs`) and restore `.od-prose` editorial spacing.
- **FR-4 (Wave 1):** Hydrate `MainCatalogRuntimeContext` (`locked_taxonomy`, `catalog_base_url`) for `taxonomy-product_cat` and `taxonomy-product_tag` builders across public SSR and Studio preview; extend `blueprint_import` to support V1.2 optional `permalinks` (with `SchemaWrite` scope and non-starter guard), schema-typed reference resolution (`$entry:`, `$post:`, `$term:`, `$menu:`) with 2-stage cycle upsert across `bp.entries` & `bp.commerce.products`, and narrowed `MutationLease` outside `dry_run` and media decoding.
- **FR-5 (Wave 2):** Upgrade `core/product-categories` (`grid`, `row`, `slider`, `pills`, legacy `cards`, term thumbnails, arrows/dots, responsive columns matching `core/product-list`) and extend `blueprint.terms[]` with optional `description` and `featured_image` (`$media:<key>`). *(Codebase audit note: the 7 interactive/utility blocks originally anticipated—`core/slider`, `core/tabs`, `core/accordion`, `core/logo-strip` marquee, `core/countdown`, `core/popup` modal/drawer, and `core/spec-list`—already exist in OpenDash Core's 99-block catalog and are reused directly without duplication; see [`theme-feedback-wave2.md`](theme-feedback-wave2.md).)*
- **FR-6 (Wave 3):** Deliver Hybrid Wishlist (guest `localStorage` + CSRF-protected `POST` merge into SQLite on `/account` login), Client-side Compare (`localStorage` up to 4 items), Quick View (`<dialog>` overlay), Flash Sale campaigns (scheduled window, promotional price, quota/per-customer cap), and order-driven `sold_count` exposed on `core/product-list` / product badges.

### 3.2 Non-Functional Requirements

- **NFR-1 (Backward Compatibility):** Existing `theme.json`, Blueprint V1.0/V1.1 payloads, `form_id`-bound contact forms, and existing public routes behave identically without breaking overrides or serialized HTML snapshots.
- **NFR-2 (Security & Concurrency — Wave 1 & Wave 3):**
  - Wave 1 `blueprint.permalinks` requires `SchemaWrite` + baseline `DesignWrite` + Admin check; `dry_run=true` acquires zero `MutationLease`.
  - Wave 3 **Flash Sale** checkout uses `BEGIN IMMEDIATE` atomic inventory & campaign quota reservation, deterministic rollback on cancelled/expired/unpaid orders, and strict per-customer purchase caps.
  - Wave 3 **Wishlist merge** requires authenticated customer session + CSRF validation on `POST`, runs inside `AdmittedMutation`, performs idempotent `(customer_id, product_id, variant_id)` deduplication, and enforces a bounded per-account cap (`100` items).
- **NFR-3 (Performance & Bundle Hygiene):** Public JS (`opendash-blocks.js` & modular block runtime chunks) remains zero-dependency vanilla ESM loaded conditionally only when interactive blocks appear on the rendered page (`budget.needs_blocks_js`).
- **NFR-4 (Schema Stability):** Waves 1 & 2 introduce zero SQLite schema changes. Wave 3 additive migrations must pass the workspace migration compatibility profile check before merge.

---

## 4. Non-Goals

- **No `core/comments` block:** Excluded by Owner decision.
- **No livestream commerce or video streaming backend:** Out of scope for OpenDash core.
- **No server-side Compare database tables:** Compare stays client-side in Wave 3.
- **No forced replacement of existing Studio themes:** Upgrades opt in via `theme.json` / block attributes / optional Blueprint V1.2 keys.

---

## 5. 3-Wave Delivery Architecture

```
Wave 1 (Platform Foundation, CSS Cascade, Blueprint V1.2 & Core DX)
  ├── S01: Media Upload Limits & Unified assets/ Auto-Discovery
  ├── S02: Localized Breadcrumbs & All-Route Commerce Trails
  ├── S03: core/menu Submenu JS (Vertical/Popup + Dialog Escape) & core/search-form Parts
  ├── S04: core/contact-form Portable form_slug Binding
  ├── S05: CSS Cascade Determinism (#od-theme-tokens & Commerce Slot) + .od-prose
  └── S06: Commerce taxonomy-product_cat Runtime/Studio Parity & Blueprint V1.2 Portability
        │
        ▼
Wave 2 (core/product-categories Media & Carousel Parity & Blueprint Term Portability)
  ├── S01: core/product-categories Term Thumbnail Hydration & Limit Alignment (1..48)
  ├── S02: core/product-categories grid/row/slider/pills/cards, Controls, JS/CSS & Contracts
  ├── S03: Blueprint V1.2 terms[].description & featured_image ($media:) Portability
  └── S04: Integration Tests, Public Commerce Slider JS Tests & Governance Verification
        │
        ▼
Wave 3 (Hybrid Wishlist, Client Compare, Quick View, Flash Sale & sold_count)
  ├── S01: Additive Migration (0002), V1 Conversion Alignment, Restore/Purge & Core DTOs
  ├── S02: Order-Driven sold_count, Analytics Alignment & Admin Flash Sale CRUD + UI
  ├── S03: Flash Sale Hydration, Facet Filtering, Atomic Checkout Reservation & Rollback
  ├── S04: Hybrid Wishlist API, Customer Hint Cookie & Quick View / Batch Product JSON
  ├── S05: Field Sets, core/wishlist-badge (#100), Block Renderers, L10n & Contracts
  └── S06: Storefront ESM JS, Responsive CSS, Tailwind & End-to-End Verification
```

---

## Detailed Implementation Plan

### Slice W1: Wave 1 — Platform Foundation, CSS Cascade, Blueprint V1.2 & Core DX

- **Goal:** Ship S01–S06 in [`theme-feedback-wave1.md`](theme-feedback-wave1.md) with zero DB migrations, eliminating upload/cascade/menu/contact/taxonomy/blueprint blockers across `opendash-core`, `opendash-engine`, `opendash-server`, `opendash-template-sec`, public JS/CSS bundles, and contracts/l10n.
- **Dependencies:** None (first wave from clean `main`).
- **File Ownership:** Full exact file list defined per slice (`S01`–`S06`) and in `Target Files to Create / Modify` of [`theme-feedback-wave1.md`](theme-feedback-wave1.md).
- **Acceptance Criteria:**
  - `cargo test --workspace` and `node cms/admin/scripts/test-public-blocks-js.mjs` pass after rebuilding `opendash-blocks.js` and `opendash-tailwind.css`.
  - Every item in S01–S06 meets its automated unit, integration, and security invariants without touching existing SQLite schema migrations.
- **Rollback:** Revert the single Wave 1 feature merge commit on `main`; zero SQLite schema migrations exist in Wave 1.

### Slice W2: Wave 2 — `core/product-categories` Grid/Slider/Thumbnails & Blueprint Term Portability

- **Goal:** Detailed in [`theme-feedback-wave2.md`](theme-feedback-wave2.md): upgrade `core/product-categories` with term thumbnail hydration and `grid`/`row`/`slider`/`pills` (plus legacy `cards`) carousel parity matching `core/product-list`, and add portable `description`/`featured_image` support to `blueprint.terms[]`. *(Audit note: `core/slider`, `core/tabs`, `core/accordion`, `core/logo-strip` marquee, `core/countdown`, `core/popup`, and `core/spec-list` already exist in the 99-block core catalog and are intentionally not duplicated.)*
- **Dependencies:** `Slice W1` (reuses Wave 1 CSS cascade ordering, Blueprint V1.2 media/preflight foundations, and Commerce CSS/JS shell).
- **File Ownership:** Full exact file list defined per slice (`S01`–`S04`) and in `Target Files to Create / Modify` of [`theme-feedback-wave2.md`](theme-feedback-wave2.md).
- **Acceptance Criteria:**
  - `core/product-categories` supports `grid`, `cards`, `row`, `slider`, and `pills` with active term thumbnail rendering, responsive columns, and carousel controls parity-matched with `core/product-list`.
  - `blueprint.terms[]` seeds `description` and `featured_image` (`$media:<key>`) safely during import/preflight; zero duplicate core blocks and zero SQLite schema migrations.
- **Rollback:** Revert the Wave 2 feature merge commit and rebuilt assets; zero DB migrations exist in Wave 2.

### Slice W3: Wave 3 — Hybrid Wishlist, Client Compare, Quick View, Flash Sale & Order-Driven `sold_count`

- **Goal:** Detailed in [`theme-feedback-wave3.md`](theme-feedback-wave3.md): add full-stack retail conversion mechanics (hybrid SQLite + `localStorage` Wishlist, client-side Compare, `<dialog>` Quick View, Flash Sale campaign windows/quotas, and transactional `sold_count`).
- **Dependencies:** `Slice W2` (uses Wave 2 slider/modal/card primitives and conditional runtime bundle loader).
- **File Ownership:** Full exact file list defined per slice (`S01`–`S06`) and in `Target Files to Create / Modify` of [`theme-feedback-wave3.md`](theme-feedback-wave3.md).
- **Acceptance Criteria:**
  - **Flash Sale concurrency & caps:** Checkout uses `BEGIN IMMEDIATE` atomic reservation against campaign quota + stock, rolls back cleanly on expired/cancelled/failed payments, and enforces per-customer quantity caps under concurrent test load.
  - **Wishlist security & idempotency:** `/account` sync merges guest `localStorage` items via CSRF-protected `POST` inside `AdmittedMutation`, deduplicates `(customer_id, product_id, variant_id)`, and enforces a 100-item per-account ceiling.
  - **Migration verification:** Passes `python cms/scripts/check-v1-migration-profiles.py`, `cargo test --workspace`, and end-to-end storefront integration tests.
- **Rollback:** Feature-flag or revert Wave 3 application code while preserving backward-compatible additive SQLite tables; restore pre-migration DB snapshot if downgrading schema.

---

### Verification Plan

| Wave | Verification Commands | Required Pass Criteria |
| --- | --- | --- |
| Design Docs (All Waves) | `python cms/scripts/check-plans.py` ; `git diff --check` | Clean markdown links, valid EGM slices, zero whitespace errors, strict public-repo privacy hygiene. |
| Wave 1 | `cargo test --workspace` ; `node cms/admin/scripts/test-public-blocks-js.mjs` ; `npm --prefix cms/admin run build:public-css` & `build:public-js` | All Rust unit/integration suites + public JS tests pass; regenerated public assets committed cleanly; zero DB migrations. |
| Wave 2 | `cargo test --locked` (commerce + ops + changed workspace) ; `node cms/admin/scripts/test-public-commerce-js.mjs` ; `python cms/scripts/check-studio-blocks.py` ; `npm --prefix cms/admin run build:public-tailwind` & `typecheck` | Category slider/grid/thumbnails & Blueprint `terms[]` seeding verified; contracts/l10n/Tailwind rebuilt & synced. |
| Wave 3 | `cargo test --workspace` ; `python cms/scripts/check-v1-migration-profiles.py` ; `python cms/scripts/check-studio-blocks.py` ; `python cms/scripts/check-standards.py` ; `node cms/scripts/check-i18n.mjs --strict` ; `node --test cms/admin/scripts/test-public-commerce-js.mjs` ; `npm --prefix cms/admin run build:public-tailwind` & `build` | Additive `0002` migration & `100` core blocks (`core/wishlist-badge`) verified across V1 profiles; Flash Sale atomic reservation/rollback, `sold_count`, Wishlist CSRF/merge, Quick View & Compare invariants hold. |

---

## 6. Risks & Mitigations

| Risk | Likelihood | Mitigation |
| --- | --- | --- |
| Wave 1 blueprint/media scope bloat delays urgent CSS & upload fixes | Medium | Strictly limit Wave 1 to `S01`–`S06`; defer interactive blocks to Wave 2 and SQLite Wishlist/Flash Sale to Wave 3. |
| Rebuilt `opendash-blocks.js` / `opendash-tailwind.css` drifts from `cms/admin/src/` | Medium | Enforce bundling commands in Wave 1/2/3 verification checklists and assert built assets match source behavior in tests. |
| Wave 3 Flash Sale overselling under concurrent checkouts | Medium | Require SQLite `BEGIN IMMEDIATE` quota reservation + rollback test harness as mandatory Wave 3 acceptance criteria. |
| Wishlist merge CSRF or unbounded payload abuse on login | Low | Require authenticated CSRF `POST` inside `AdmittedMutation` and hard-cap merged items per account (`<= 100`). |

---

## 7. Reference Links

- [Wave 1 Detailed Design Specification (`theme-feedback-wave1`)](theme-feedback-wave1.md)
- [Wave 2 Detailed Design Specification (`theme-feedback-wave2`)](theme-feedback-wave2.md)
- [Wave 3 Detailed Design Specification (`theme-feedback-wave3`)](theme-feedback-wave3.md)
- [EGM Design Document Sitemap](SITEMAP.md)
- [M8 Writer & Transaction Inventory](../contracts/M8_WRITER_INVENTORY.md)
