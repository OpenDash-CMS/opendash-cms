# Wave 3 — Standard Public & Storefront `od_hook` Convention Slots & Extended Commerce Lifecycle Hooks

- **Document ID:** extensibility-hooks-wave3
- **Parent Master Plan:** [`extensibility-hooks-master-plan.md`](extensibility-hooks-master-plan.md)
- **Date:** 2026-12-25
- **Author:** Orion
- **Status:** Implemented
- **Approved By:** Owner
- **Approval Evidence:** Owner chat approval ("duyệt") · 2026-12-25
- **Reserved Migration:** None (0 SQL migrations)
- **Scope:** Core, Engine, Server, Template Sec, Embedded Assets, Plugin SDK, JS SDK, Contracts
- **Goldfish Review:** Round 1 & Round 2 (`egm-structural`, `egm-style`, `egm-design`, `egm-codebase-details`, `egm-implementation-readiness`) · 2026-12-25 · baseline `1dcac6dc` · all R1/R2 findings resolved in Draft (0 Blockers, 0 Majors remaining)

---

## Overview

Wave 3 completes the final milestone (`Slice W3`) of [`extensibility-hooks-master-plan.md`](extensibility-hooks-master-plan.md), delivering **16 standard `od_hook` convention slots** across public editorial & Commerce storefront templates and **5 extended Commerce lifecycle hooks/filters** on the `commerce` custom bus—with **zero SQLite migrations**:

1. **Domain 2 — Standard Public & Storefront `od_hook` Convention Slots (`16` slots):**
   - **Editorial & Global (`6` slots):** `body_open`, `header_after`, `footer_before`, `entry_before_content`, `entry_after_content`, `archive_before_loop`.
   - **Storefront & Commerce (`10` slots):** `shop_before_loop`, `shop_after_loop`, `product_before_summary`, `product_after_price`, `product_after_add_to_cart`, `product_after_summary`, `cart_before_items`, `cart_after_totals`, `checkout_before_submit`, `order_received_after`.
2. **Domain 7 — Extended Commerce Lifecycle & Cart Validation (`1` custom filter + `4` custom async hooks):**
   - `filter:commerce/cart_validation` (synchronous read-only preflight `HookExecutionMode::FilterCommerceCartValidation` on a dedicated `4`-permit `cart_validation_semaphore`, releasing `MutationLease` before worker IPC and re-acquiring before DB writes, failing open on runtime timeout/error, returning HTTP `422` on explicit rejection, and bypassing validation on `qty == 0` line removals).
   - `commerce/order_refunded` (post-commit partial or full refund event from `transition_order_payment`).
   - `commerce/low_stock` (post-commit alert when a tracked variant on a non-trashed product decreases stock to `<= 5` across checkout, admin inventory adjustment, quick variant update, or product save).
   - `commerce/review_submitted` & `commerce/review_approved` (post-commit review lifecycle events across public submission—including immediate auto-approved verified reviews—and Admin / REST API v1 / MCP moderation transitions, strictly excluding `author_email` and lookup tokens).

Starting from the pre-Wave-1 baseline (`18` core `HookEvent` variants + `7` existing `commerce` custom events = `25` hooks/filters), adding Wave 1 (`19` core), Wave 2 (`13` core), and Wave 3 (`5` `commerce` custom events) brings OpenDash to **50 core `HookEvent` variants + 12 `commerce` custom events (`62` total hooks/filters) + 16 standard `od_hook` template slots**, matching [`extensibility-hooks-master-plan.md`](extensibility-hooks-master-plan.md).

---

## The Problem

### Codebase Audit Findings on `main` (`1dcac6dc`)

| Component | Current Implementation on `main` | Gap for Wave 3 |
| --- | --- | --- |
| Built-in hybrid themes & Commerce templates | [`opendash-starter`](../../cms/crates/opendash-server/src/builtin_themes/opendash-starter), [`opendash-storefront`](../../cms/crates/opendash-server/src/builtin_themes/opendash-storefront), [`commerce/*.html`](../../cms/crates/opendash-server/src/builtin_themes/commerce) | Zero `{{ od_hook(...) }}` calls exist in any root shell, `page-layouts/*.html`, `_catalog-body.html`, `cart.html`, `checkout.html`, or `order-received.html`; interior `<!-- od:layout {"key":"main"} -->` sections are pure Studio Block AST (`87` Core blocks). |
| Studio block renderers & render budgets | [`nonces.rs`](../../cms/crates/opendash-template-sec/src/template_sec/nonces.rs#L118-L312), [`preview.rs`](../../cms/crates/opendash-template-sec/src/template_sec/policy/preview.rs#L3-L71), [`public_render.rs`](../../cms/crates/opendash-engine/src/storage/overrides/public_render.rs#L14-L25), [`entry_lookup.rs`](../../cms/crates/opendash-engine/src/storage/public_content/entry_lookup.rs#L302-L350), [`blocks_entry_nav.rs`](../../cms/crates/opendash-engine/src/page/blocks_entry_nav.rs#L104-L157), [`blocks_archive_filters.rs`](../../cms/crates/opendash-engine/src/page/blocks_archive_filters.rs#L140-L221), [`blocks_commerce/buy_box.rs`](../../cms/crates/opendash-engine/src/page/blocks_commerce/buy_box.rs#L32-L366), [`blocks_commerce/product_list.rs`](../../cms/crates/opendash-engine/src/page/blocks_commerce/product_list.rs#L89-L417), [`blocks_commerce/mod.rs`](../../cms/crates/opendash-engine/src/page/blocks_commerce/mod.rs#L147-L285) | `RenderBudget` lacks a public-only `enable_convention_slots` switch and per-render deduplication (`register_slot_once`); single-entry SSR initializes `RenderBudget::new()` in `entry_lookup.rs#L304`; `render_entry_content`, `render_product_buy_box_with_opts`, and `render_default_single_product_section` do not accept `budget` (or `is_preview` for buy box) to emit `entry_*` / `product_*` nonces. |
| Server HTML pipelines missing hook resolution & nonce clearing | [`public_storefront.rs`](../../cms/crates/opendash-server/src/routes/commerce/public_storefront.rs#L382-L425), [`storefront_document.rs`](../../cms/crates/opendash-server/src/routes/commerce/storefront_document.rs#L133-L172), [`shop_builder_render.rs`](../../cms/crates/opendash-server/src/routes/commerce/shop_builder_render.rs#L114-L160), [`html_sitemap.rs`](../../cms/crates/opendash-server/src/routes/public_content/html_sitemap.rs#L23-L55), [`html_sitemap_chrome.rs`](../../cms/crates/opendash-server/src/routes/public_content/html_sitemap_chrome.rs#L117-L160), [`plugin_templates.rs`](../../cms/crates/opendash-engine/src/storage/plugin_templates.rs#L430-L461), [`theme_layout.rs`](../../cms/crates/opendash-server/src/routes/extensions/theme_layout.rs#L55-L82,L371-L404), [`cache.rs`](../../cms/crates/opendash-engine/src/cache.rs#L186-L214) | Four pipelines (`public_storefront.rs`, `storefront_document.rs`, `html_sitemap_chrome.rs`, `theme_layout.rs`) skip `apply_public_render_hooks` or `apply_render_hooks_to_document`; `html_sitemap.rs` has no `Extension<PublicRenderServices>` layer; `plugin_templates.rs` mutates the caller's `&mut PublicCompositionBudget` (`tpl_budget` in `handlers.rs` / `template_ops.rs`) without finalizing/clearing emitted nonces on `RenderedPluginTemplate.html`; `public_storefront.rs` & `shop_builder_render.rs` check `data-od-product-context` after hooks and use `QueryScope::ContentArchive` (which drops Commerce catalog params). |
| Cart mutation, Standards guard & custom filter isolation | [`public_cart.rs`](../../cms/crates/opendash-server/src/routes/commerce/public_cart.rs#L112-L234), [`dispatch_custom.rs`](../../cms/crates/opendash-engine/src/hooks/types/dispatch_custom.rs#L167-L315), [`runtime_lifecycle.rs`](../../cms/crates/opendash-engine/src/plugin/runtime/store_limits/runtime_lifecycle.rs#L162-L207), [`cart.rs`](../../cms/crates/opendash-engine/src/storage/commerce/cart.rs) (`583 / 600` LOC) | `check-standards.py#L84-L85,L591-L596` mandates `admit_public_commerce_mutation` as the first statement of `add_cart_item_handler` / `update_cart_item_handler`; `apply_commerce_custom_filter_with_timeout` forces `RoutePost -> Standard` (`dispatch_depth = 1`), sharing semaphores and logging failures to SQLite via `record_owner_hook_failure`; `cart.rs` sits at `583 / 600` LOC. |
| Commerce refunds, stock decrements & reviews | [`orders.rs`](../../cms/crates/opendash-engine/src/storage/commerce/orders.rs#L244-L402), [`checkout.rs`](../../cms/crates/opendash-engine/src/storage/commerce/checkout.rs) (`584 / 600` LOC), [`inventory.rs`](../../cms/crates/opendash-engine/src/storage/commerce/inventory.rs#L222-L299), [`product_ops.rs`](../../cms/crates/opendash-engine/src/storage/commerce/product_ops.rs#L393-L520), [`products.rs`](../../cms/crates/opendash-engine/src/storage/commerce/products.rs#L350-L495), [`reviews.rs`](../../cms/crates/opendash-engine/src/storage/commerce/reviews.rs#L262-L433), [`reviews_admin.rs`](../../cms/crates/opendash-engine/src/storage/commerce/reviews_admin.rs#L124-L258) | `transition_order_payment` omits `commerce/order_refunded`, scopes `already_refunded` locally, and ignores `restock_order_items_in_tx`'s `bool` return; checkout/inventory/quick-update/product-save decrease stock without `commerce/low_stock` (`checkout.rs` at `584 / 600` LOC); `reviews.rs` and `reviews_admin.rs` lack product `locale` and emit no review lifecycle hooks. |

---

## Goals

1. **Deliver All 16 Convention Slots Without New Core Blocks or Broken Overrides:** Place shell slots in MiniJinja theme files (`body_open`, `header_after`, `footer_before`), fallback/transaction slots in `commerce/*.html` (`shop_before_loop`/`shop_after_loop` in `_catalog-body.html`, `cart_before_items`/`cart_after_totals` in `cart.html`, `checkout_before_submit` in `checkout.html`, `order_received_after` in `order-received.html`), and public-only block convention emitters (`entry_before_content`, `entry_after_content`, `archive_before_loop`, `shop_before_loop`/`shop_after_loop` for `main_catalog`, and `product_*` for `core/product-buy-box` & fallback single-product view) gated behind `RenderBudget::enable_convention_slots` and `HookNonceTable::register_slot_once` so Studio Visual Builder customizations keep working while `EXPECTED_CORE_COUNT` remains `87`.
2. **Close Every Public HTML Render & Cache Key Pipeline:** Wire `apply_public_render_hooks` across `public_storefront.rs`, `storefront_document.rs`, and `html_sitemap_chrome.rs` (constructing `PublicRenderServices` explicitly in `html_sitemap.rs`); strip nonces/markers cleanly in `plugin_templates.rs` and both layout branches of `extensions/theme_layout.rs` without nested `FilterRender` IPC; detect `data-od-product-context` and personalized routes before hook execution; canonicalize `/shop` & `/product-category/*` cache keys with `canonicalize_commerce_catalog_query`; and guard `core/entry-content` with `td.entry.is_some()`.
3. **Guarantee Zero Worker IPC When Unsubscribed:** Preserve `dispatch_render_hooks_with_options`'s empty-subscriber fast path and add an early `has_commerce_cart_validation_subscribers()` check so sites with no subscribers incur zero `--plugin-worker` IPC.
4. **Enforce Read-Only, Lease-Free & Starvation-Free `filter:commerce/cart_validation`:** Execute `filter:commerce/cart_validation` under `HookExecutionMode::FilterCommerceCartValidation` on an isolated `4`-permit `cart_validation_semaphore` (`200ms` bounded wait), temporarily dropping and re-acquiring the handler's `MutationLease` cleanly after `admit_public_commerce_mutation` (`check-standards.py` compliant), forbidding `record_owner_hook_failure` SQLite writes, failing open on timeout/error, enforcing HTTP `422` on explicit rejections, and bypassing validation on `qty == 0` line removals.
5. **Ship Complete, PII-Safe Commerce Lifecycle Hooks Within Strict LOC Budgets:** Implement `commerce/order_refunded`, `commerce/low_stock` (`LOW_STOCK_THRESHOLD = 5` across all 4 stock-decrease mutation paths), and `commerce/review_submitted` / `commerce/review_approved` (including auto-approved verified reviews, strictly omitting `author_email` and lookup tokens), isolating shared DB query helpers into `storage/commerce/wave3_hooks.rs` (`<= 260` LOC) so every modified file stays `<= 600` LOC (`cart.rs` untouched at `583`, `entry_lookup.rs` at `598`).

---

## Non-Goals

- **No SQLite Schema Migrations:** Zero edits to `cms/migrations/` or `compiled_schema_budget`.
- **No New Studio Core Block Types:** `EXPECTED_CORE_COUNT = 87` stays unchanged.
- **No Nested Render Hook IPC in Extension Routes or Plugin Templates:** `plugin_templates.rs` and `extensions/theme_layout.rs` clear `hook_nonces` with `0` worker calls rather than executing `FilterRender` inside extension routes.
- **No `commerce/low_stock` Emission During Bulk CSV / Importer Ingestion:** Bulk importers (`csv_io.rs::import_products_csv` and `data_import/commerce_write.rs::upsert_commerce_product_chunk_in_tx`) continue calling `upsert_product_commerce_in_tx` directly without emitting per-row `commerce/low_stock` alerts.
- **No Changes to Pre-Wave-3 Custom Bus Quarantine Semantics:** Existing `commerce/*` checkout/payment hooks keep existing dispatch semantics; only Wave 3's synchronous `filter:commerce/cart_validation` filters subscribers through `load_healthy_enabled_plugin_ids`.

---

## Open Questions

None.

---

## Critical User Journeys (CUJs)

### CUJ-W3-1: Standard Slots Render Safely Across Editorial, Catalog, Transaction, Sitemap & Extension Pages
- **Given** a plugin or theme `functions.js` (`manifest_schema: 4`, `min_host_version: "0.7.1"`) subscribes to `filter:render/slot` (or no render subscriber is installed).
- **When** visitors browse `/`, `/blog`, `/posts/hello`, `/shop?sort=price_asc`, `/product-category/shoes`, `/products/sneaker`, `/cart`, `/checkout`, `/order-received`, `/sitemaps/html`, or `/p/<ext>/*`.
- **Then** subscribed renderers inject sanitized HTML into all 16 designated slots (once per page via `register_slot_once`), `core/entry-content` does not fire `entry_*` slots on synthetic transaction/extension wrappers, personalized storefront routes always set `bypass_cache = true`, `/shop` filter queries never collide in cache, `/sitemaps/html` and `/p/*` never leak raw `OD_HOOK_*` tokens, and sites without render subscribers execute zero `--plugin-worker` IPC.

### CUJ-W3-2: Custom Cart Validation Preflight Enforces Business Rules Without Holding Writer Leases
- **Given** a plugin subscribes to `filter:commerce/cart_validation` (`min_host_version: "0.7.1"`).
- **When** a shopper submits `POST /api/public/commerce/cart/items` (`add`, JSON or URL-encoded form) or `PATCH /api/public/commerce/cart/items/{variant_id}` (`update`).
- **Then** `qty == 0` removals skip the filter immediately; invalid quantities (`!(1..=999)` on `add`, `!(0..=999)` on `update`) fail fast with `422`; valid published-variant updates release the handler lease before running `filter:commerce/cart_validation` (`FilterCommerceCartValidation`, `cart_validation_semaphore`, `0` HTTP/writes/Argon2, `<= 1500ms`), returning HTTP `422` without DB writes on explicit rejection or re-acquiring `admit_mutation()` and persisting the cart item on approval or fail-open runtime error/timeout.

### CUJ-W3-3: Refund, Low-Stock & Review Automations Fire Post-Commit Without PII Leaks
- **Given** plugins subscribe to `commerce/order_refunded`, `commerce/low_stock`, `commerce/review_submitted`, or `commerce/review_approved`.
- **When** an order is partially/fully refunded, a tracked non-trashed product variant's stock decreases to `<= 5` (`checkout`, `adjust_variant_stock`, `quick_update_variant`, or `save_product_commerce`), a public review is submitted (manual moderation or `auto_approve_verified`), or a review is approved via Admin / API v1 / MCP.
- **Then** the host spawns the matching post-commit `commerce` custom hook holding `MutationLease`, including `restocked` boolean / cumulative refund totals on refunds, `crossed_threshold` / `out_of_stock` / `reason` on low stock, and `auto_approved` + product `locale` on reviews—strictly omitting `customer_email`, `customer_phone`, `author_email`, and `lookup_token`—without re-firing `commerce/review_approved` on later `admin_reply` edits.

---

## Technical Plan (Architecture)

```
Public / Storefront / Sitemap / Extension Request
  ├─ MiniJinja shells (body_open, header_after, footer_before)
  ├─ commerce/*.html (shop_before_loop/shop_after_loop fallback, cart_*, checkout_before_submit, order_received_after)
  └─ RenderBudget::enable_convention_slots
       ├─ Public SSR (PublicCompositionBudget::default, entry_lookup::new_public) ─► true
       └─ Preview, html_sitemap_chrome, plugin_templates, extension theme_layout ────► false
       │
       ▼
compose_document_with_seo_with_assets(..., allow_trusted_theme_markup)
  ├─ /p/* extension (both standalone & theme layout) ─► apply_render_hooks_to_document(..., cleared) (0 nested IPC)
  └─ Public / Storefront / Sitemap (build_public_render_services)
       ├─ Pre-hook bypass check: non-Shop storefront OR data-od-product-context present => cart_used = true
       ├─ Cache key: canonicalize_commerce_catalog_query (Shop/Tax) or canonicalize_public_query
       └─ apply_public_render_hooks -> finalize_document_{icons,images,richtext,blocks_js,commerce_shell}

Cart Mutation (POST /items, PATCH /items/{vid})
  └─ let lease = admit_public_commerce_mutation(...).await?;   // satisfies check-standards.py PUBLIC_COMMERCE_MUTATIONS
       ├─ qty == 0 on PATCH -> upsert_cart_item directly with lease
       ├─ out-of-range qty or proposed_qty > 999 -> Err(422) before worker IPC
       ├─ missing/unpublished variant -> upsert_cart_item returns canonical 404
       └─ valid published variant + has_commerce_cart_validation_subscribers()
            ├─ drop(lease)                                      // active_writers == 0 during IPC
            ├─ apply_commerce_cart_validation_filter (FilterCommerceCartValidation, cart_validation_semaphore, 422 reject / fail-open err)
            └─ let _lease = coordinator.admit_mutation()? -> upsert_cart_item

Order Refund / Stock Decrease / Review Submission & Moderation
  └─ BEGIN IMMEDIATE ... COMMIT -> spawn_commerce_custom_hook holding MutationLease
       ├─ transition_order_payment (PartiallyRefunded | Refunded) ────────► commerce/order_refunded
       ├─ checkout / adjust / quick_update / product_save (dec to <= 5) ──► commerce/low_stock
       └─ submit_product_review / moderate_product_review ────────────────► commerce/review_submitted / commerce/review_approved
```

---

### 1. Domain 2 — 16 Standard `od_hook` Convention Slots (`S01`, `S02`)

#### 1.1. Canonical Slot Inventory & Placement Matrix

| # | Slot Name (`od_hook`) | Category | Exact Placement / Emitter | Scope / Guard |
| --- | --- | --- | --- | --- |
| 1 | `body_open` | Editorial / Global | `{{ od_hook("body_open") }}` immediately after `<body...>` (before `<a class="ods-skip"...>` in `opendash-starter`) across all `12` files of `opendash-starter` (`9` root `.html` + `page-layouts/{default,full-width,canvas}.html`) and all `12` files of `opendash-storefront` (`9` root `.html` + `page-layouts/{default,full-width,canvas}.html`) | `filter:render/slot` |
| 2 | `header_after` | Editorial / Global | `{{ od_hook("header_after") }}` immediately after `{{ od_part("header") }}` across the `11` non-canvas templates each of `opendash-starter` & `opendash-storefront` | `filter:render/slot` |
| 3 | `footer_before` | Editorial / Global | `{{ od_hook("footer_before") }}` immediately before `{{ od_part("footer") }}` across the `11` non-canvas templates each of `opendash-starter` & `opendash-storefront` | `filter:render/slot` |
| 4 | `entry_before_content` | Editorial / Global | Emitted immediately before `<div class="od-entry-content...">` inside [`render_entry_content`](../../cms/crates/opendash-engine/src/page/blocks_entry_nav.rs#L104-L157) on both the `raw_html` and `fallback_to_fields` branches (omitted when returning `None`) | `budget.enable_convention_slots && !is_preview && td.and_then(\|d\| d.entry).is_some()`, via `register_slot_once(..., Value::Null)` |
| 5 | `entry_after_content` | Editorial / Global | Emitted immediately after `</div>` of `.od-entry-content` inside [`render_entry_content`](../../cms/crates/opendash-engine/src/page/blocks_entry_nav.rs#L104-L157) on both `raw_html` and `fallback_to_fields` branches (omitted when returning `None`) | Same guard as `entry_before_content`, via `register_slot_once(..., Value::Null)` |
| 6 | `archive_before_loop` | Editorial / Global | Emitted inside [`render_archive_loop_block`](../../cms/crates/opendash-engine/src/page/blocks_archive_filters.rs#L140-L221) immediately before `body_html` (inside `.od-archive-loop-wrap` after `nav_opt` if present) | `budget.enable_convention_slots && !is_preview`, skipped when `capped.is_empty() && hide_if_empty` returns early (nav-only or `None`), via `register_slot_once(..., Value::Null)` |
| 7 | `shop_before_loop` | Storefront | (a) In `core/product-list` ([`render_product_list_node`](../../cms/crates/opendash-engine/src/page/blocks_commerce/product_list.rs#L266-L417)) immediately before `<section class="od-product-list...">` (inside `wrap_margin_if_needed`); (b) in [`_catalog-body.html`](../../cms/crates/opendash-server/src/builtin_themes/commerce/_catalog-body.html#L99-L106) before `{% if commerce.products \| length == 0 %}` | Block emitter fires only when `budget.enable_convention_slots && !is_preview && is_main_catalog && !html.is_empty()`, via `register_slot_once(..., Value::Null)` |
| 8 | `shop_after_loop` | Storefront | (a) In `core/product-list` immediately after `</section>` (inside `wrap_margin_if_needed`); (b) in [`_catalog-body.html`](../../cms/crates/opendash-server/src/builtin_themes/commerce/_catalog-body.html#L145-L152) immediately after the catalog grid `{% endif %}` (before pagination `<nav>`) | Same `main_catalog`, `!html.is_empty()`, & `enable_convention_slots` guard + `register_slot_once(..., Value::Null)` |
| 9 | `product_before_summary` | Storefront | In [`render_product_buy_box_with_opts`](../../cms/crates/opendash-engine/src/page/blocks_commerce/buy_box.rs#L59-L304) immediately before `<div class="od-buy-box ...">` (covers `core/product-buy-box` in `opendash-storefront` and [`render_default_single_product_section_with_budget`](../../cms/crates/opendash-engine/src/page/blocks_commerce/mod.rs#L147-L285) fallback in `opendash-starter`) | Emitted only when `!is_preview && budget.as_deref().is_some_and(\|b\| b.enable_convention_slots)`, via `register_slot_once(..., Value::Null)` |
| 10 | `product_after_price` | Storefront | Inside `.od-buy-box` immediately after `<div class="flex flex-wrap items-baseline gap-3">...data-od-price...</div>` | Same `!is_preview && enable_convention_slots` guard + `register_slot_once(..., Value::Null)` |
| 11 | `product_after_add_to_cart` | Storefront | Inside `.od-buy-box` immediately after `<div class="flex flex-wrap items-center gap-3 pt-2">...data-od-add-to-cart...</div>` (before `<p ... data-od-buy-msg>`) | Same `!is_preview && enable_convention_slots` guard + `register_slot_once(..., Value::Null)` |
| 12 | `product_after_summary` | Storefront | Immediately after closing `</div>` of `.od-buy-box` (inside `wrap_margin_if_needed`) | Same `!is_preview && enable_convention_slots` guard + `register_slot_once(..., Value::Null)` |
| 13 | `cart_before_items` | Storefront | `{{ od_hook("cart_before_items") }}` inside `[data-od-cart-items]` immediately before `{% for item in commerce.cart.items %}` in [`cart.html`](../../cms/crates/opendash-server/src/builtin_themes/commerce/cart.html#L26-L28) | `filter:render/slot` (`bypass_cache = true` on `/cart`) |
| 14 | `cart_after_totals` | Storefront | `{{ od_hook("cart_after_totals") }}` inside `[data-od-commerce-panel]` immediately after `</dl>` and before `proceed_checkout` link in [`cart.html`](../../cms/crates/opendash-server/src/builtin_themes/commerce/cart.html#L79-L80) | `filter:render/slot` (`bypass_cache = true` on `/cart`) |
| 15 | `checkout_before_submit` | Storefront | `{{ od_hook("checkout_before_submit") }}` inside `[data-od-checkout-summary]` immediately before `<p ... data-od-checkout-msg>` and submit button in [`checkout.html`](../../cms/crates/opendash-server/src/builtin_themes/commerce/checkout.html#L171-L173) | `filter:render/slot` (`bypass_cache = true` on `/checkout`) |
| 16 | `order_received_after` | Storefront | `{{ od_hook("order_received_after") }}` inside `{% if commerce.receipt %}` immediately after the receipt action links `</div>` (never in the `{% else %}` lookup prompt) in [`order-received.html`](../../cms/crates/opendash-server/src/builtin_themes/commerce/order-received.html#L77-L85) | `filter:render/slot` (`bypass_cache = true` on `/order-received`) |

#### 1.2. `RenderBudget::new_public()`, Slot Deduplication & Block Emitters (`S01`, `S02`)

- **Flag isolation & single-entry propagation ([`nonces.rs#L118-L312`](../../cms/crates/opendash-template-sec/src/template_sec/nonces.rs#L118-L312), [`preview.rs#L3-L71`](../../cms/crates/opendash-template-sec/src/template_sec/policy/preview.rs#L3-L71), [`public_render.rs#L14-L25`](../../cms/crates/opendash-engine/src/storage/overrides/public_render.rs#L14-L25), [`entry_lookup.rs#L302-L350`](../../cms/crates/opendash-engine/src/storage/public_content/entry_lookup.rs#L302-L350)):**
  - Add `pub enable_convention_slots: bool` to `RenderBudget` (`nonces.rs#L186`).
  - In `template_sec/policy/preview.rs`, initialize `enable_convention_slots: false` inside `impl Default for RenderBudget` and add `pub fn new_public() -> Self { Self { enable_convention_slots: true, ..Self::default() } }` on `RenderBudget`.
  - In `nonces.rs`, initialize `enable_convention_slots: false` in `PreviewCompositionBudget::as_render_budget`, and keep `enable_convention_slots` unchanged in `PreviewCompositionBudget::with_render_budget` and `sync_from_render_budget`, guaranteeing Studio Visual Builder previews never emit convention slots.
  - Set `render_budget: page::RenderBudget::new_public()` in `PublicCompositionBudget::default()` (`public_render.rs#L15-L25`) and replace `crate::page::RenderBudget::new()` with `crate::page::RenderBudget::new_public()` in `entry_lookup.rs#L304` (`load_entry_render_snapshot_with_options_and_visitor`, +0 net LOC preserving `598 / 600` LOC). That ensures `/posts/*`, `/pages/*`, `/products/*`, and homepage-as-page (both Builder body and `render_entry_response_with_cache.rs#L333`) all have `enable_convention_slots == true`.
  - Note: in `render_default_single_product_section_with_budget` (`blocks_commerce/mod.rs#L147-L285`), pass `budget` (`Some(budget)`, `is_preview = false`) into `buy_box::render_product_buy_box_with_opts` so `product_*` slots fire on fallback single-product pages, and pass `&mut RenderBudget::default()` into `product_list::render_product_collection` for related products (matching unrelated-list isolation and keeping `shop_*_loop` strictly limited to `main_catalog`). Keep `render_product_buy_box_html` and `render_default_single_product_section` as thin wrappers passing `None` / `&mut RenderBudget::default()` so existing unit tests are untouched.
- **Deduplication (`HookNonceTable` in `nonces.rs#L125-L140`):**
  ```rust
  impl HookNonceTable {
      pub fn has_slot(&self, slot: &str) -> bool {
          self.entries.iter().any(|entry| entry.slot == slot)
      }

      pub fn register_slot_once(&mut self, slot: &str, args: serde_json::Value) -> Option<String> {
          if !valid_hook_slot_name(slot)
              || self.has_slot(slot)
              || self.entries.len() >= MAX_HOOKS_PER_REQUEST
          {
              return None;
          }
          let nonce = new_hook_nonce().ok()?;
          self.entries.push(HookSlotInvocation {
              nonce: nonce.clone(),
              slot: slot.to_owned(),
              args,
          });
          Some(nonce)
      }
  }
  ```
  - Calling `register_slot_once(slot, Value::Null)` ensures each convention slot executes at most once per page render, even when a custom MiniJinja theme explicitly includes `{{ od_hook("...") }}` outside Studio block layouts.
  - Because `opendash-embedded-assets` embeds `opendash-starter`, `opendash-storefront`, and `commerce/*.html` at compile time, the 9 Core-block convention slots (`entry_*`, `archive_before_loop`, `shop_*_loop`, `product_*`) and the `commerce/*.html` slots activate immediately on all sites (including previously materialized disk themes), while `body_open`, `header_after`, and `footer_before` take effect on fresh installs and upgraded themes.

#### 1.3. Server HTML Render Pipeline Closure, Cache Keys & Extension Finalization (`S02`)

1. **Commerce Query Canonicalizer (`cms/crates/opendash-engine/src/cache.rs`):**
   - Currently `public_storefront.rs` and `shop_builder_render.rs` call `canonicalize_public_query(raw_query, QueryScope::ContentArchive)`, which drops Commerce filter params (`?q=`, `?sort=`, `?category=`, `?tag=`, `?brand=`, `?collection=`, `?min_price=`, `?max_price=`, `?in_stock=`, `?on_sale=`, `?flash_sale_only=`, `?stars=`, `attr.*`) to `""`, collapsing distinct catalog filter URLs in `ExtensionRenderCache`.
   - Add `pub fn canonicalize_commerce_catalog_query(raw_query: Option<&str>) -> String` in `cache.rs` normalizing `page > 1` (`1..=10_000`), single-valued catalog keys (`brand`, `category`, `collection`, `flash_sale_only`, `in_stock`, `max_price`, `min_price`, `on_sale`, `q`, `sort`, `stars`, `tag`), and sorted repeatable `attr.*` pairs, returning `""` if total length exceeds `512` bytes.
2. **`routes/commerce/public_storefront.rs` (`#L382-L430`):**
   - Compute `preview = services.preview_theme.is_some()`.
   - Before calling `apply_public_render_hooks`: force `services.cart_used.store(true, Ordering::Relaxed)` when `!matches!(route, StorefrontRoute::Shop)` **or** `wrapped.contains("data-od-product-context")`. That guarantees `/cart`, `/checkout`, `/order-received`, `/order-lookup`, `/account`, `/account/orders`, `/downloads/claim`, and any product-context fragment always evaluate `bypass_cache = true` inside [`pages_and_render.rs#L85`](../../cms/crates/opendash-server/src/routes/public_content/pages_and_render.rs#L85), while anonymous `StorefrontRoute::Shop` pages stay cacheable per canonical catalog query.
   - Keep `compose_document_with_seo_with_assets(..., true)` (`allow_trusted_theme_markup = true`), compute `canonical_query = crate::cache::canonicalize_commerce_catalog_query(if preview { None } else { raw_query })`, await `crate::routes::public_content::apply_public_render_hooks(doc, Some(services), "commerce", &canonical_path, &canonical_query, false, &resolved_locale, &theme_context, &budget).await?`, and then chain `finalize_document_icons`, `finalize_document_images`, `finalize_document_richtext`, `finalize_document_blocks_js`, and `finalize_document_commerce_shell`.
3. **`routes/commerce/shop_builder_render.rs` (`#L114-L160`):**
   - Replace `canonicalize_public_query(..., ContentArchive)` with `canonicalize_commerce_catalog_query(raw_query)` and run `if doc.contains("data-od-product-context") { services.cart_used.store(true, ...); }` **before** calling `apply_public_render_hooks`.
4. **`routes/commerce/storefront_taxonomy.rs` (`#L106-L240`), `storefront_document.rs` (`#L72-L172`) & `public_content/taxonomy_render.rs` (`#L306-L325`):**
   - Pass `raw_query: Option<&str>` from `taxonomy_render.rs#L306` into `render_commerce_taxonomy_shell_response` (`storefront_taxonomy.rs`) -> `wrap_commerce_fragment_to_response` (`storefront_document.rs`).
   - Inside `wrap_commerce_fragment_to_response`, preserve `allow_trusted_theme_markup = active.is_some()` on `compose_document_with_seo_with_assets`, check `if let Some(svc) = services && doc.contains("data-od-product-context") { svc.cart_used.store(true, Ordering::Relaxed); }` before hooks, compute `canonical_query = crate::cache::canonicalize_commerce_catalog_query(raw_query)`, and call `crate::routes::public_content::apply_public_render_hooks(doc, services, "commerce_taxonomy", canonical_base, &canonical_query, false, resolved_locale, theme_context, &budget).await?` immediately before `finalize_document_icons`.
5. **`routes/public_content/html_sitemap.rs` (`#L23-L170`) & `html_sitemap_chrome.rs` (`#L3-L160`):**
   - Extract `State(csp_policy): State<crate::routes::public::PublicCspPolicy>` in `html_sitemap_default` / `html_sitemap_locale` (since `seo_authoring::router()` does not wrap `/sitemaps/html*` in `Extension<PublicRenderServices>`), build `let services = match super::build_public_render_services(&db, root.as_ref().map(|Extension(r)| r.0.as_path()), hooks, render_cache, csp_policy, &headers, query.as_deref()).await { Ok(s) => s, Err(resp) => return Ok(resp) };` (converting `Result<PublicRenderServices, Response>` inside `ApiResult<Response>`), and pass `Some(&services)` + `page` canonical query into `sitemap_document` and `resolve_services_csp_policy(&db, Some(&services))`.
   - Inside `html_sitemap_chrome::sitemap_document`: set `budget.render_budget.enable_convention_slots = false;`, derive `menu_filter` from `services.map(PublicRenderServices::menu_filter_ctx)`, keep `allow_trusted_theme_markup = active.is_some()`, and call `super::apply_public_render_hooks(html, services, "sitemap", path, canonical_query, false, locale, &context, &budget).await?` before `finalize_document_icons`. When `services` is `None` in direct helper calls, `apply_public_render_hooks` still strips all `OD_HOOK_*` nonces with zero worker IPC.
6. **Extension Named Templates & Theme Layouts (`storage/plugin_templates.rs#L430-L461`, `routes/extensions/theme_layout.rs#L55-L82,L365-L404`):**
   - Inside `plugin_templates::render_plugin_template_for_route` (covering both `extensions/handlers.rs` and `template_ops.rs`), set `budget.render_budget.enable_convention_slots = false;` before rendering, finalize `icon_nonces`, `image_nonces`, and `richtext_nonces` on the rendered HTML, and replace any template `hook_nonces` via `apply_render_hooks_to_document(..., &cleared)` before returning `RenderedPluginTemplate`.
   - Inside `extensions/theme_layout.rs`: set `budget.render_budget.enable_convention_slots = false;` and run `content_render::apply_render_hooks_to_document` on **both** `!use_theme_layout` (`&[]`, removing `HEAD_END_MARKER` and any residual markers) and `use_theme_layout` (`&cleared`, removing `HEAD_END_MARKER`, `FULL_FOOTER_MARKER`, and every `OD_HOOK_*` shell nonce) before `finalize_document_icons`, with zero nested `FilterRender` worker IPC.

---

### 2. Domain 7 — Extended Commerce Lifecycle & Cart Validation (`S01`, `S03`)

#### 2.1. Manifest & Host Version Gate (`min_host_version >= "0.7.1"`) & JS/Rust ABI

- All 5 Domain 7 events execute on the existing `commerce` custom bus (`RuntimeOwner { kind: ExtensionOwnerKind::Plugin, id: "commerce" }`):
  - `filter:commerce/cart_validation`
  - `commerce/order_refunded`
  - `commerce/low_stock`
  - `commerce/review_submitted`
  - `commerce/review_approved`
- In [`cms/crates/opendash-core/src/hooks.rs`](../../cms/crates/opendash-core/src/hooks.rs), export `pub const WAVE3_COMMERCE_CUSTOM_EVENTS: [&str; 5]` and `pub fn is_wave3_v071_commerce_event(wire_name: &str) -> bool`.
- Update [`uses_v071_hook_features`](../../cms/crates/opendash-core/src/plugin/routes_actions.rs#L135-L141) and [`ThemeFunctionsSpec::validate`](../../cms/crates/opendash-core/src/theme/manifest.rs#L95-L107) so any `hooks` or `filters` subscription matching `is_wave3_v071_commerce_event` requires `manifest_schema >= 4` + `min_host_version >= "0.7.1"` (on themes: when `min_host_version` is specified), updating [`permissions_validate.rs#L439`](../../cms/crates/opendash-core/src/plugin/permissions_validate.rs#L439) and `theme/manifest.rs#L104` error messages to reference `"Wave 1–3 hooks/filters..."`.
- Subscribers do **not** declare `permissions.custom_hooks_emit`; `"commerce"` is a host runtime emitter. Subscribers calling `od.commerce.getOrder` or `od.customer.get` still require `commerce_read` / `customer_read`.
- **JS Handler Signature ([`bootstrap_js.rs#L502-L517`](../../cms/crates/opendash-engine/src/plugin/js_runtime/bootstrap_js.rs#L502-L517)):** Custom filters are omitted from `_CORE_FILTERS`, so Boa invokes `od.addFilter("filter:commerce/cart_validation", (decision, context, env) => nextDecision, priority)` where `decision` starts as `{ "valid": true }`, `context` is `OdCartValidationContext`, and `env.payload` holds `{ value, context, emitter_plugin_id: "commerce" }` (returning `undefined` preserves `decision`). Async hooks invoke `od.on("commerce/...", (env) => ..., priority)` with `emitter_plugin_id: "commerce"` in `env.payload`.

#### 2.2. `filter:commerce/cart_validation` (Read-Only Preflight Mode, Isolated Semaphore & Lease-Free Dispatch)

1. **Execution Mode `HookExecutionMode::FilterCommerceCartValidation` & Isolated Semaphore:**
   - Add `HookExecutionMode::FilterCommerceCartValidation` (`hooks.rs#L219-L256`), returning `true` from `skips_db_execution_logs()`.
   - In [`store_limits/types.rs`](../../cms/crates/opendash-engine/src/plugin/runtime/store_limits/types.rs#L16-L180), [`runtime_exec.rs#L22-L35`](../../cms/crates/opendash-engine/src/plugin/runtime/store_limits/runtime_exec.rs#L22-L35), and [`runtime_lifecycle.rs#L162-L207`](../../cms/crates/opendash-engine/src/plugin/runtime/store_limits/runtime_lifecycle.rs#L162-L207):
     - Add `pub const MAX_CART_VALIDATION_INVOCATIONS: usize = 4;` and `cart_validation_semaphore: Arc<Semaphore>` on `PluginRuntime` (`runtime_exec.rs` stays `<= 718 / 743` LOC).
     - Route `HookExecutionMode::FilterCommerceCartValidation` (`dispatch_depth == 0`) to `tokio::time::timeout(PUBLIC_RENDER_SEMAPHORE_WAIT, self.cart_validation_semaphore.clone().acquire_owned())` (`200ms` bounded wait), preventing both SSR `public_render_semaphore` starvation and silent `0ms` drops on `background_public_semaphore`.
   - Policy enforcement across [`wave1_policy.rs`](../../cms/crates/opendash-engine/src/plugin/host_ops/wave1_policy.rs#L1-L199), [`policy.rs#L33-L48`](../../cms/crates/opendash-engine/src/plugin/host_ops/policy.rs#L33-L48), [`commerce_ops.rs#L21-L55`](../../cms/crates/opendash-engine/src/plugin/host_ops/commerce_ops.rs#L21-L55), and [`customer_ops.rs#L42-L85`](../../cms/crates/opendash-engine/src/plugin/host_ops/customer_ops.rs#L42-L85):
     - `is_wave1_readonly_mode(mode)` includes `FilterCommerceCartValidation` (blocking KV/DB/content/media/taxonomy/customer/commerce/mail writes, custom hook/filter re-emission, and jobs).
     - `http_call_cap` is **`0`** (`check_http_request_mode` rejects HTTP calls); `argon2_allowed` is **`false`** (blocks password hashing/verification & `CustomerVerifyPassword`); `max_host_calls` is `MAX_RENDER_HOST_CALLS` (`128`); `kv_list_max_limit` is `50`; `KvList` is allowed in `policy.rs`.
     - Permitted read ops in `FilterCommerceCartValidation`: `is_general_readonly_host_read(req)` (`kv_get`, `kv_list`, `content_get`, `content_list`, `taxonomy_list`, `media_get`, `site_options_get`, `plugin_settings_get`, `db_query`, `l10n_*`), PLUS `CustomerGet` / `CustomerList` (`customer_read`) and `CommerceGetOrder` (`commerce_read`). In `commerce_ops.rs#L24`, explicitly carve out `!(execution_mode == HookExecutionMode::FilterCommerceCartValidation && matches!(req, HostReadRequest::CommerceGetOrder(_)))` before the `is_wave1_readonly_mode` rejection. `PluginSecretGet` remains forbidden.
2. **Dispatcher Helper (`plugin/manager/subscriptions/custom_hooks.rs` & `hooks/types/dispatch_custom.rs`):**
   - In `custom_hooks.rs`: add `owner_healthy_custom_filter_subscriptions(&self, event: &str) -> Result<Vec<ExtensionSubscriber>, String>`, gating plugin subscribers through `load_healthy_enabled_plugin_ids` (bypassed for active `DevOverlayConfig::global().has_dev_plugin(&id)`) plus active theme `functions.js`, sorted by `(priority, owner)`.
   - In `dispatch_custom.rs`: add `has_commerce_cart_validation_subscribers(&self) -> bool` and `apply_commerce_cart_validation_filter(&self, context: Value, locale: &str) -> Result<(), ApiError>`:
     - Returns `Ok(())` with zero worker IPC when `self.plugin_manager.is_safe_mode()` or `subs.is_empty()`.
     - Runs up to `MAX_HANDLERS` healthy subscribers sequentially at `dispatch_depth = 0`, `ExecutionPrincipal::Public`, `HookExecutionMode::FilterCommerceCartValidation`, with per-subscriber timeout `rem.min(Duration::from_millis(800))` under a `1500ms` total deadline.
     - **Rejects vs Fail-Open:** Explicit rejection (`valid == Some(false)` or `decision == Some("reject")`) sanitizes `code` (ASCII `[a-z0-9_:-]`, `<= 64` chars, default `"cart_validation_rejected"`) and `message` (`sanitize_plain_text`, `<= 240` chars, defaulting when blank to `"Không thể cập nhật giỏ hàng theo quy tắc cửa hàng."` if `opendash_core::commerce::is_vi_locale(locale)` else `"Cart item rejected by store validation rule."`) and immediately returns `Err(ApiError::unprocessable(format!("{code}: {message}")))` (`422`).
     - Runtime errors, timeouts, or `ConcurrencyLimit` **never** call `PluginManager::record_owner_hook_failure` (avoiding SQLite `plugin_logs` writes on un-leased public requests); they log via `tracing::warn!` and fail open, preserving `current` (`{ "valid": true }`) for the next subscriber.
3. **Call Sites, Lease-Free Worker IPC & Standards Compliance (`public_cart.rs`, `storage/commerce/wave3_hooks.rs`):**
   - `cms/scripts/check-standards.py` (`PUBLIC_COMMERCE_MUTATIONS`) enforces `let _lease = admit_public_commerce_mutation(...).await?;` as the first statement of `add_cart_item_handler` and `update_cart_item_handler`. Keep `let lease = admit_public_commerce_mutation(...).await?;` at line 1 of both handlers (preserving `check-standards.py` unmodified and failing fast in `503` if maintenance drain is active).
   - **Sequence in `add_cart_item_handler` (`operation = "add"`, `is_delta = true`) & `update_cart_item_handler` (`operation = "update"`, `is_delta = false`):**
     1. Immediately after `admit_public_commerce_mutation`, `update_cart_item_handler` checks `input.qty`: if `input.qty == 0`, skip `load_cart_validation_context` and `filter:commerce/cart_validation` and proceed directly to `upsert_cart_item` (line removal never invokes validation); if `!(1..=999).contains(&input.qty)`, return `Err(ApiError::unprocessable("Số lượng sản phẩm phải từ 0..=999."))` (`422`) before DB reads or worker IPC. `add_cart_item_handler` enforces `(1..=999).contains(&input.qty)` upfront similarly (`422` for both JSON and `native_form == true`).
     2. Determine `locale`: inspect the first path segment of `Referer` via `settings::enabled_secondary_locale_for_segment(&state.db, first)`, falling back to `settings::get_default_locale_code(&state.db)` (default `"vi"`).
     3. Call `commerce_storage::load_cart_validation_context(&state.db, raw_token.as_deref(), customer_id, variant_id, input.qty, is_delta, operation, &locale).await?`:
        - Returns `Ok(None)` when the variant/product does not exist, is trashed, or is not published (execution falls through to `upsert_cart_item`, which emits the canonical `404`).
        - If `operation == "add"` and `proposed_qty > 999`, return `Err(ApiError::unprocessable("Số lượng sản phẩm phải từ 1..=999."))` (`422`) immediately before worker IPC.
     4. Bind the active writer lease in the outer handler scope:
        ```rust
        let _lease = if let Some(ctx) = ctx_opt
            && state.hooks.has_commerce_cart_validation_subscribers().await
        {
            drop(lease); // active_writers drops to 0 prior to <= 1500ms worker IPC
            state
                .hooks
                .apply_commerce_cart_validation_filter(ctx, &locale)
                .await?;
            state
                .coordinator
                .admit_mutation()
                .map_err(|_| ApiError::service_unavailable("Máy chủ đang bận xử lý giao dịch khác."))?
        } else {
            lease
        };
        ```
        keeping `_lease` alive across `commerce_storage::upsert_cart_item(...)`.
   - **Trade-off note:** Releasing the writer lease across worker IPC avoids blocking backups/upgrades during plugin evaluation; two concurrent `POST/PATCH /cart/items` requests for the same cart may observe the same pre-write snapshot, while checkout's `BEGIN IMMEDIATE` stock/Flash Sale enforcement remains authoritative.
   - **`CartValidationContext` schema (`wave3_hooks.rs`):**
     - `item.unit_price_minor`: active flash-sale price if active, else `variant.price_minor`.
     - `item.available_qty`: `None` (`null` in JSON) when `track_inventory == false`; `Some((stock_qty - active_holds).max(0))` subtracting active un-expired `commerce_inventory_reservations` holds (`cart.rs#L379-L384`) when `track_inventory == true`.
     - `cart`: when `cart_exists == false`, `{ line_count: 0, total_items: 0, subtotal_minor: 0, currency_code: settings.currency.code }`.
     ```json
     {
       "operation": "add",
       "locale": "en",
       "customer_id": 42,
       "cart_exists": true,
       "item": {
         "entry_id": 101,
         "product_slug": "classic-tee",
         "product_title": "Classic Tee",
         "variant_id": 205,
         "variant_title": "M / Black",
         "sku": "CT-M-BLK",
         "unit_price_minor": 1990,
         "track_inventory": true,
         "available_qty": 12,
         "existing_qty": 1,
         "requested_qty": 2,
         "proposed_qty": 3
       },
       "cart": {
         "line_count": 2,
         "total_items": 4,
         "subtotal_minor": 5490,
         "currency_code": "USD"
       }
     }
     ```
     *(Raw `cart_token` cookie, `customer_email`, and PII are never included.)*

#### 2.3. `commerce/order_refunded` (`orders.rs#L223-L402` & `admin_orders.rs#L226`)

- Update the `match input.action` in `orders.rs::transition_order_payment` (`orders.rs#L223-L274`) to yield `(to, pay_row_status, rec_amount, prev_refunded)` (`prev_refunded` equals `already_refunded` in `PaymentAction::MarkRefunded`, `0` in `MarkPaid` / `MarkFailed`).
- Capture `let restocked: bool = if matches!(to, PaymentStatus::PartiallyRefunded | PaymentStatus::Refunded) && let Some(ref items) = input.restock_items && !items.is_empty() { restock_order_items_in_tx(&mut tx, order_id, "return_restock", &actor.user.username, Some(items)).await? } else { false };` (`orders.rs#L320-L331`), honoring `restock_order_items_in_tx`'s actual `ApiResult<bool>` return value.
- After `tx.commit().await?;` (`orders.rs#L358`):
  ```rust
  let hook_event = match to {
      PaymentStatus::Paid => Some("commerce/order_paid"),
      PaymentStatus::PartiallyRefunded | PaymentStatus::Refunded => Some("commerce/order_refunded"),
      _ => None,
  };
  let hook_payload = if matches!(to, PaymentStatus::PartiallyRefunded | PaymentStatus::Refunded) {
      let refund_note = input.note.as_deref().map(str::trim).filter(|s| !s.is_empty());
      json!({
          "order_id": detail.order.id,
          "order_number": &detail.order.order_number,
          "locale": &detail.order.locale,
          "customer_id": detail.order.customer_id,
          "currency_code": &detail.order.currency_code,
          "total_minor": detail.order.total_minor,
          "refunded_amount_minor": rec_amount,
          "cumulative_refunded_minor": prev_refunded.saturating_add(rec_amount),
          "is_full_refund": to == PaymentStatus::Refunded,
          "payment_method": &detail.order.payment_method,
          "payment_status": &detail.order.payment_status,
          "fulfillment_status": &detail.order.fulfillment_status,
          "restocked": restocked,
          "note": refund_note,
      })
  } else {
      json!({
          "order_id": detail.order.id,
          "order_number": &detail.order.order_number,
          "payment_status": &detail.order.payment_status,
          "amount_minor": rec_amount,
      })
  };
  ```
- Omit `customer_email`, `customer_phone`, addresses, `internal_note`, and lookup tokens. [`admin_orders.rs#L226`](../../cms/crates/opendash-server/src/routes/commerce/admin_orders.rs#L226) already spawns `state.hooks.spawn_commerce_custom_hook(event, outcome.hook_payload, lease.clone())`.

#### 2.4. `commerce/low_stock` (`LOW_STOCK_THRESHOLD = 5`, All 4 Stock-Decrease Paths)

- Define `pub const LOW_STOCK_THRESHOLD: i64 = 5;` in `storage/commerce/wave3_hooks.rs` (matching `analytics.rs#L110` & `product_ops.rs#L164`).
- **Strict Decrease Trigger Predicate:** emit `commerce/low_stock` once per affected variant **iff**:
  1. Parent `content_entries` row satisfies `content_type_key = 'product' AND trashed_at IS NULL` (enforced inside both `wave3_hooks::load_variant_low_stock_payload_in_conn` and `wave3_hooks::collect_checkout_low_stock_in_conn`),
  2. `prev_track && next_track` (inventory tracking was enabled before and after the write),
  3. `next_stock < prev_stock` (stock strictly decreased), and
  4. `next_stock <= LOW_STOCK_THRESHOLD` (`5`).
- **`LowStockPayload` field formulas & example:**
  - `crossed_threshold`: `previous_stock > LOW_STOCK_THRESHOLD && stock_qty <= LOW_STOCK_THRESHOLD`
  - `out_of_stock`: `stock_qty == 0`
  - `next_stock` in checkout: `(row.stock_qty - row.qty).max(0)`
  ```json
  {
    "entry_id": 101,
    "product_title": "Classic Tee",
    "product_slug": "classic-tee",
    "locale": "en",
    "variant_id": 205,
    "variant_title": "M / Black",
    "sku": "CT-M-BLK",
    "previous_stock": 7,
    "stock_qty": 4,
    "threshold": 5,
    "crossed_threshold": true,
    "out_of_stock": false,
    "reason": "checkout",
    "order_id": 88,
    "order_number": "OD-2026-000088"
  }
  ```
- **All 4 Stock-Decrease Mutation Paths & Callers:**
  1. **Checkout (`checkout.rs` -> `public_checkout.rs`):** inside `execute_checkout` prior to `tx.commit()`, call `wave3_hooks::collect_checkout_low_stock_in_conn(&mut conn, &state.rows, order_id, &order_number).await?` and carry `low_stock_hooks: Vec<Value>` on `CheckoutExecutionOutcome::Created` (`public_checkout.rs` spawns each holding `lease.clone()`).
  2. **Inventory Adjustment (`inventory.rs` -> `admin_inventory.rs`, `api_v1/commerce.rs::adjust_inventory`, `mcp_http/tools_commerce.rs::commerce_adjust_inventory`):** populate `#[serde(skip_serializing)] pub low_stock_hook: Option<Value>` on `AdjustInventoryResponse` via `wave3_hooks::load_variant_low_stock_payload_in_conn` when `next_stock < prev_stock && next_stock <= LOW_STOCK_THRESHOLD` (`reason = "admin_adjustment"`), and bind `lease` (replacing `let Ok(_lease)` with `let Ok(lease)` in MCP `tools_commerce.rs` and `AdmittedMutation(lease)` in handlers) to spawn `commerce/low_stock`.
  3. **Variant Quick Update (`product_ops.rs` -> `admin_products.rs::quick_update_variant_handler`):** populate `#[serde(skip_serializing)] pub low_stock_hook: Option<Value>` on `VariantQuickUpdateDto` when `prev_track && track_inventory && stock_qty < prev_stock && stock_qty <= LOW_STOCK_THRESHOLD` (`reason = "quick_update"`), and bind `AdmittedMutation(lease)` on `quick_update_variant_handler` to spawn `commerce/low_stock`.
  4. **Product Commerce Save (`products.rs` -> `admin_products.rs::put_product_commerce_handler`, `api_v1/commerce.rs::update_product`, `mcp_http/tools_commerce.rs::commerce_upsert_product`):** add `save_product_commerce_with_hooks(...) -> ApiResult<(ProductCommerceDetail, Vec<Value>)>` (keeping `save_product_commerce` as a backwards-compatible wrapper discarding hook payloads) emitting for each existing updated variant with `was_trk && v.track_inventory && v.stock_qty < prev_qty && v.stock_qty <= LOW_STOCK_THRESHOLD` (`reason = "product_save"`). `api_v1/commerce.rs::create_product` only inserts initial product variants (`prev_stock_map` empty) and does not emit `low_stock`.

#### 2.5. `commerce/review_submitted` & `commerce/review_approved` (Privacy-Safe & Auto-Approve Parity)

- **PII-Safe Payload (`CommerceReviewHookPayload`):**
  `{ review_id, entry_id, product_title, product_slug, locale, customer_id, order_id, rating, author_name, title, body, verified_purchase, status, auto_approved, admin_reply, created_at }`.
  **Never includes `author_email` or receipt `lookup_token`**. `customer_id: Option<i64>` is intentionally included on internal plugin hook envelopes so loyalty/CRM subscribers can attribute verified customer reviews without exposing email addresses (documented in `PLUGIN_ABI.md`). `auto_approved` is `true` only when `verified_purchase && rev_settings.auto_approve_verified` approves a new review inline upon submission, and `false` for manual moderation.
- **Public Review Submission (`reviews.rs` + `public_reviews.rs`):**
  - Query `(e.title, e.slug, e.locale)` inside `submit_product_review`'s transaction (joining `content_entries`), commit to returning `#[serde(skip_serializing)] pub hook_payloads: Option<ReviewSubmissionHookPayloads>` (`submitted: Value`, `approved: Option<Value>`) on `SubmitProductReviewResponse`, leaving existing `submit_product_review` callers source-compatible and JSON output unchanged.
  - [`public_reviews.rs::post_product_review_handler`](../../cms/crates/opendash-server/src/routes/commerce/public_reviews.rs#L68-L104) binds `let lease = admit_public_commerce_mutation(...)`, spawns `commerce/review_submitted` (`lease.clone()`), and when `approved` is `Some(...)` (`initial_status == "approved"`), spawns `commerce/review_approved` (`lease`).
- **Admin / API v1 / MCP Moderation (`reviews_admin.rs` -> `admin_reviews.rs`, `api_v1/commerce_reviews.rs`, `mcp_http/tools_commerce.rs`):**
  - Add `moderate_product_review_with_hooks(...) -> ApiResult<(AdminProductReviewDto, Option<Value>)>` (keeping `moderate_product_review` as a thin wrapper). Query `e.locale` alongside `load_admin_review_in_conn` inside the transaction without altering `AdminProductReviewDto` JSON fields, and emit `Some(approved_payload)` (`auto_approved: false`) **only when `prev_status != "approved" && final_status == "approved"`** (so updating `admin_reply` on an already-approved review never re-fires `commerce/review_approved`).
  - Bind `MutationLease` and spawn `commerce/review_approved` in `admin_reviews.rs::moderate_review_handler`, `api_v1/commerce_reviews.rs::moderate_review`, and `mcp_http/tools_commerce.rs::moderate_commerce_review`.

---

### 3. SDK Parity, `PLUGIN_ABI.md` & LOC Budget (`S01`, `S04`)

- **Rust Plugin SDK (`cms/crates/opendash-plugin-sdk/src/wave3_hooks.rs` + `lib.rs`):**
  - Export `SLOT_*` constants for all 16 convention slots (`pub const ALL_STANDARD_RENDER_SLOTS: [&str; 16]`), Commerce bus constants (`FILTER_COMMERCE_CART_VALIDATION`, `EVENT_COMMERCE_ORDER_REFUNDED`, `EVENT_COMMERCE_LOW_STOCK`, `EVENT_COMMERCE_REVIEW_SUBMITTED`, `EVENT_COMMERCE_REVIEW_APPROVED`), and typed serde DTOs (`CartValidationContext`, `CartValidationItem`, `CartValidationSummary`, `CartValidationDecision`, `OrderRefundedPayload`, `LowStockPayload`, `CommerceReviewHookPayload`).
- **JS/TS SDK (`cms/sdk/js/opendash.d.ts` + byte-identical `cms/packages/opendash-sdk/index.d.ts`):**
  - Export `OdStandardRenderSlotName` union (`16` convention slot string literals + `(string & {})`), update `OdRenderPayload.slot?: OdStandardRenderSlotName` ([`opendash.d.ts#L254-L265`](../../cms/sdk/js/opendash.d.ts#L254-L265)), add `OdCustomFilterEnvelope<TValue, TContext>`, add the 4 typed `od.on(...)` Commerce event overloads + `OdCartValidation*` interfaces, and add the typed 3-argument `addFilter("filter:commerce/cart_validation", (decision, context, env) => ...)` overload.
- **`docs/contracts/PLUGIN_ABI.md` Section 9:**
  - Document all 16 convention `od_hook` slots (names, placements, `register_slot_once` `args: null`, `bypass_cache`, zero-IPC behavior) and all 5 Wave 3 `commerce` custom events (`FilterCommerceCartValidation` capability matrix, `cart_validation_semaphore`, `(decision, context, env)` JS signature, PII exclusions including `customer_id` note, and `LOW_STOCK_THRESHOLD = 5`).

---

## Alternatives Considered

| Alternative | Why Rejected |
| --- | --- |
| **Add 9+ new Studio Core Block types inside built-in templates instead of block-level convention emitters** | Increments `EXPECTED_CORE_COUNT` (`87`) with boilerplate slot blocks, fails when users customize templates in Studio Visual Builder, and misses fallback single-product pages (`render_default_single_product_section`). |
| **Edit `check-standards.py` or `rate_limit.rs` to split `admit_public_commerce_mutation` upfront** | Weakens strict static analysis on `PUBLIC_COMMERCE_MUTATIONS` (`public_commerce_guarded`); dropping `lease` temporarily right before worker IPC and re-acquiring before `upsert_cart_item` keeps `check-standards.py` 100% intact while holding zero writer locks across IPC. |
| **Reuse `background_public_semaphore` (`2` permits, `0ms` try-acquire) for `filter:commerce/cart_validation`** | Causes silent fail-open bypasses of store cart rules whenever 2 background async hooks are in flight; adding an isolated `4`-permit `cart_validation_semaphore` with `200ms` bounded wait protects cart rule enforcement without risking SSR `public_render_semaphore` stalls. |
| **Emit `commerce/low_stock` on new product creation (`stock_qty = 0`), restocks, or bulk CSV imports** | Triggers false-positive alert floods on variant drafting, imports (`csv_io.rs` / `data_import`), and stock replenishments; restricting to transactional decrements (`prev_track && next_track && next_stock < prev_stock && next_stock <= 5`) targets genuine inventory depletion only. |

---

## Non-Functional Requirements

- **LOC Budget Compliance (`<= 600` LOC hard limit, `check-standards.py` ratchet):**
  - `storage/commerce/cart.rs` (`583 / 600`): `+0` LOC (untouched; validation query lives in `wave3_hooks.rs`).
  - `storage/public_content/entry_lookup.rs` (`598 / 600`): `+0` net LOC (`RenderBudget::new()` -> `RenderBudget::new_public()`).
  - `plugin/host_ops/policy.rs` (`583 / 600`): `+1` LOC (`584 / 600`).
  - `storage/commerce/checkout.rs` (`584 / 600`): `+6` LOC (`<= 592 / 600`, calling `wave3_hooks::collect_checkout_low_stock_in_conn`).
  - `plugin/runtime/store_limits/runtime_exec.rs` (`715 / 743` baseline cap): `+2` LOC (`717 / 743`).
  - `routes/api_v1/commerce.rs` (`564 / 600`): `+12` LOC (`<= 578 / 600`, updating `update_product` & `adjust_inventory` only).
  - `render_entry_response_with_cache.rs` (`555 / 600`): `+4` LOC (`559 / 600`).
  - `storage/commerce/orders.rs` (`538 / 600`), `product_ops.rs` (`541 / 600`), `cache.rs` (`519 / 600`), `product_list.rs` (`506 / 600`), `plugin_templates.rs` (`501 / 600`), `taxonomy_render.rs` (`500 / 600`): all stay `<= 565` LOC.
  - New files (`storage/commerce/wave3_hooks.rs` `<= 270` LOC, `opendash-plugin-sdk/src/wave3_hooks.rs` `<= 220` LOC, integration test files under `opendash-server/tests/` each `<= 500` LOC) stay strictly `<= 600` LOC.
- **Security & Privacy Invariants:** `--safe-mode` bypasses convention slot dispatch and `filter:commerce/cart_validation`; `commerce/order_refunded` and `commerce/review_*` omit `customer_email`, `customer_phone`, `author_email`, and `lookup_token`; `FilterCommerceCartValidation` forbids outbound HTTP (`0`), Argon2, writes, `plugin_logs` DB writes (`record_owner_hook_failure` forbidden), and secret reads; personalized Commerce routes force `bypass_cache = true`.
- **Layer Boundaries:** `opendash-core` contains pure Rust names/gates only; SQLite queries live exclusively in `opendash-engine/src/storage/`; `opendash-server` manages lease admission, worker IPC lease handoff, and async post-commit spawning.

---

## Detailed Implementation Plan

### Target Files to Create/Modify

| File Path | Action | Slice | Responsibility / Exact Target Mapping |
| --- | --- | --- | --- |
| `cms/crates/opendash-core/src/hooks.rs` | Modify | S01 | Add `WAVE3_COMMERCE_CUSTOM_EVENTS`, `is_wave3_v071_commerce_event`, and `HookExecutionMode::FilterCommerceCartValidation` (`skips_db_execution_logs() == true`) |
| `cms/crates/opendash-core/src/plugin/routes_actions.rs` | Modify | S01 | Extend `uses_v071_hook_features` to require `manifest_schema >= 4` + `min_host_version` for Wave 3 `commerce` events |
| `cms/crates/opendash-core/src/plugin/permissions_validate.rs` | Modify | S01 | Enforce `min_host_version >= "0.7.1"` for Wave 3 `commerce` events and update error string to `Wave 1–3` |
| `cms/crates/opendash-core/src/theme/manifest.rs` | Modify | S01 | Enforce `min_host_version >= "0.7.1"` when specified alongside Wave 3 `commerce` events in `ThemeFunctionsSpec::validate` |
| `cms/crates/opendash-core/src/hooks_tests.rs` | Modify | S01 | Unit tests for `is_wave3_v071_commerce_event`, `FilterCommerceCartValidation::skips_db_execution_logs`, and `0.7.1` manifest gates |
| `cms/crates/opendash-engine/src/plugin/host_ops/wave1_policy.rs` | Modify | S01 | Configure `FilterCommerceCartValidation` across all 7 helpers (read-only + `CustomerGet/List` + `CommerceGetOrder`, `0` HTTP, no Argon2, no `PluginSecretGet`) |
| `cms/crates/opendash-engine/src/plugin/host_ops/policy.rs` | Modify | S01 | Permit `KvList` for `FilterCommerceCartValidation` (`+1` LOC -> `584 / 600`) |
| `cms/crates/opendash-engine/src/plugin/host_ops/commerce_ops.rs` | Modify | S01 | Carve out `CommerceGetOrder` under `FilterCommerceCartValidation` (`commerce_read`) before `is_wave1_readonly_mode` rejection while blocking mutations |
| `cms/crates/opendash-engine/src/plugin/host_ops/customer_ops.rs` | Modify | S01 | Permit `CustomerGet`/`CustomerList` (`customer_read`) under `FilterCommerceCartValidation` while blocking `CustomerVerifyPassword` & mutations |
| `cms/crates/opendash-engine/src/plugin/runtime/store_limits/types.rs` | Modify | S01 | Add `MAX_CART_VALIDATION_INVOCATIONS = 4` (`208 -> 210 / 600` LOC) |
| `cms/crates/opendash-engine/src/plugin/runtime/store_limits/runtime_exec.rs` | Modify | S01 | Initialize `cart_validation_semaphore: Arc<Semaphore>` on `PluginRuntime` (`715 -> 717 / 743` LOC) |
| `cms/crates/opendash-engine/src/plugin/runtime/store_limits/runtime_lifecycle.rs` | Modify | S01 | Route `FilterCommerceCartValidation` (`dispatch_depth == 0`) to `cart_validation_semaphore` (`200ms` wait) and route top-level `AsyncPostCommit` (`dispatch_depth <= 1`) before `dispatch_depth > 0` with `8s` bounded wait |
| `cms/crates/opendash-engine/src/plugin/manager/subscriptions/custom_hooks.rs` | Modify | S01 | Add `owner_healthy_custom_filter_subscriptions` filtering plugins via `load_healthy_enabled_plugin_ids` + `DevOverlayConfig` |
| `cms/crates/opendash-template-sec/src/template_sec/nonces.rs` | Modify | S01 | Add `RenderBudget::enable_convention_slots`, `HookNonceTable::{has_slot, register_slot_once}`, and `PreviewCompositionBudget` field sync |
| `cms/crates/opendash-template-sec/src/template_sec/policy/preview.rs` | Modify | S01 | Set `enable_convention_slots: false` in `RenderBudget::default()` and add `RenderBudget::new_public()` |
| `cms/crates/opendash-engine/src/storage/overrides/public_render.rs` | Modify | S01 | Use `page::RenderBudget::new_public()` in `PublicCompositionBudget::default()` |
| `cms/crates/opendash-plugin-sdk/src/wave3_hooks.rs` | Create | S01 | Export constants (`16` convention slot names, `5` Wave 3 commerce events) and serde DTOs (`<= 220` LOC) |
| `cms/crates/opendash-plugin-sdk/src/lib.rs` | Modify | S01 | Declare and re-export `pub mod wave3_hooks;` |
| `cms/sdk/js/opendash.d.ts` | Modify | S01 | Add `OdStandardRenderSlotName`, update `OdRenderPayload.slot`, add `OdCustomFilterEnvelope`, and add typed Wave 3 `od.on`/`od.addFilter` overloads |
| `cms/packages/opendash-sdk/index.d.ts` | Modify | S01 | Synchronize byte-for-byte with `cms/sdk/js/opendash.d.ts` |
| `cms/crates/opendash-server/src/builtin_themes/opendash-starter/*.html` | Modify | S02 | Insert `{{ od_hook("body_open") }}` (`9` root templates) plus `{{ od_hook("header_after") }}` & `{{ od_hook("footer_before") }}` |
| `cms/crates/opendash-server/src/builtin_themes/opendash-starter/page-layouts/*.html` | Modify | S02 | Insert `{{ od_hook("body_open") }}` (`default`, `full-width`, `canvas`) plus `header_after` & `footer_before` (`default`, `full-width`) |
| `cms/crates/opendash-server/src/builtin_themes/opendash-storefront/*.html` | Modify | S02 | Insert `{{ od_hook("body_open") }}` (`9` root templates) plus `{{ od_hook("header_after") }}` & `{{ od_hook("footer_before") }}` |
| `cms/crates/opendash-server/src/builtin_themes/opendash-storefront/page-layouts/*.html` | Modify | S02 | Insert `{{ od_hook("body_open") }}` (`default`, `full-width`, `canvas`) plus `header_after` & `footer_before` (`default`, `full-width`) |
| `cms/crates/opendash-server/src/builtin_themes/commerce/_catalog-body.html` | Modify | S02 | Insert `{{ od_hook("shop_before_loop") }}` and `{{ od_hook("shop_after_loop") }}` around catalog grid/empty state |
| `cms/crates/opendash-server/src/builtin_themes/commerce/cart.html` | Modify | S02 | Insert `{{ od_hook("cart_before_items") }}` and `{{ od_hook("cart_after_totals") }}` |
| `cms/crates/opendash-server/src/builtin_themes/commerce/checkout.html` | Modify | S02 | Insert `{{ od_hook("checkout_before_submit") }}` before `[data-od-checkout-msg]` and submit button |
| `cms/crates/opendash-server/src/builtin_themes/commerce/order-received.html` | Modify | S02 | Insert `{{ od_hook("order_received_after") }}` inside `commerce.receipt` panel |
| `cms/crates/opendash-engine/src/storage/public_content/entry_lookup.rs` | Modify | S02 | Switch `RenderBudget::new()` -> `RenderBudget::new_public()` (`+0` net LOC, stays `598 / 600`) |
| `cms/crates/opendash-engine/src/page/blocks_entry_nav.rs` | Modify | S02 | Accept `budget: &mut RenderBudget` in `render_entry_content`; emit `entry_before_content`/`entry_after_content` iff `budget.enable_convention_slots && !is_preview && td.and_then(\|d\| d.entry).is_some()` |
| `cms/crates/opendash-engine/src/page/blocks_entry.rs` | Modify | S02 | Pass `budget` into `render_entry_content` |
| `cms/crates/opendash-engine/src/page/blocks_archive_filters.rs` | Modify | S02 | Emit `archive_before_loop` via `register_slot_once` when `budget.enable_convention_slots && !is_preview` (skip empty `hide_if_empty` early exits) |
| `cms/crates/opendash-engine/src/page/blocks_commerce/product_list.rs` | Modify | S02 | Emit `shop_before_loop`/`shop_after_loop` inside `wrap_margin_if_needed` only when `budget.enable_convention_slots && !is_preview && is_main_catalog && !html.is_empty()` |
| `cms/crates/opendash-engine/src/page/blocks_commerce/buy_box.rs` | Modify | S02 | Accept `is_preview: bool` + `budget: Option<&mut RenderBudget>` in `render_product_buy_box_with_opts`; emit all 4 `product_*` slots when `!is_preview && enable_convention_slots` |
| `cms/crates/opendash-engine/src/page/blocks_commerce/mod.rs` | Modify | S02 | Add `render_default_single_product_section_with_budget` (`Some(budget)`, `is_preview = false` on buy box) and forward `is_preview` + `budget` in `core/product-buy-box` |
| `cms/crates/opendash-server/src/routes/public_content/assets_and_sitemap/render_entry_response_with_cache.rs` | Modify | S02 | Call `render_default_single_product_section_with_budget(..., &mut entry_render_budget)` (`L335`, prior to `L353` wrapping) |
| `cms/crates/opendash-engine/src/cache.rs` | Modify | S02 | Add `canonicalize_commerce_catalog_query` covering all `storefront_catalog.rs` query params |
| `cms/crates/opendash-server/src/routes/commerce/public_storefront.rs` | Modify | S02 | Detect non-`Shop` routes and pre-hook `data-od-product-context` before `apply_public_render_hooks` using `canonicalize_commerce_catalog_query` |
| `cms/crates/opendash-server/src/routes/commerce/shop_builder_render.rs` | Modify | S02 | Check `data-od-product-context` before `apply_public_render_hooks` and switch query key to `canonicalize_commerce_catalog_query` |
| `cms/crates/opendash-server/src/routes/public_content/taxonomy_render.rs` | Modify | S02 | Thread `raw_query` to `storefront_taxonomy::render_commerce_taxonomy_shell_response` |
| `cms/crates/opendash-server/src/routes/commerce/storefront_taxonomy.rs` | Modify | S02 | Forward `raw_query` to `wrap_commerce_fragment_to_response` |
| `cms/crates/opendash-server/src/routes/commerce/storefront_document.rs` | Modify | S02 | Keep `allow_trusted_theme_markup = active.is_some()`, detect `data-od-product-context`, and wire `apply_public_render_hooks` (`"commerce_taxonomy"`) |
| `cms/crates/opendash-server/src/routes/public_content/html_sitemap.rs` | Modify | S02 | Extract `State(csp_policy)`, construct `PublicRenderServices` via `build_public_render_services`, and pass `Some(&services)` + `canonical_query` to `sitemap_document` & `resolve_services_csp_policy` |
| `cms/crates/opendash-server/src/routes/public_content/html_sitemap_chrome.rs` | Modify | S02 | Force `enable_convention_slots = false`, keep `active.is_some()`, and wire `apply_public_render_hooks` (`"sitemap"`) before `finalize_document_icons` |
| `cms/crates/opendash-engine/src/storage/plugin_templates.rs` | Modify | S02 | Force `enable_convention_slots = false` and finalize/clear icon, image, richtext, and hook nonces in `render_plugin_template_for_route` |
| `cms/crates/opendash-server/src/routes/extensions/theme_layout.rs` | Modify | S02 | Force `enable_convention_slots = false` and clear markers/hook nonces via `apply_render_hooks_to_document` on both `!use_theme_layout` and `use_theme_layout` |
| `cms/crates/opendash-engine/src/hooks/types/dispatch_custom.rs` | Modify | S03 | Preserve `AsyncPostCommit` in `child_exec_mode` (`10s` phase budget), plus add `has_commerce_cart_validation_subscribers` & `apply_commerce_cart_validation_filter` (lease-free, `FilterCommerceCartValidation`, fail-open via `eprintln!` without SQLite writes, `422` on reject) |
| `cms/crates/opendash-engine/src/storage/commerce/mod.rs` | Modify | S03 | Declare and re-export `mod wave3_hooks;` |
| `cms/crates/opendash-engine/src/storage/commerce/wave3_hooks.rs` | Create | S03 | Implement `LOW_STOCK_THRESHOLD = 5`, `load_cart_validation_context`, `collect_checkout_low_stock_in_conn`, `load_variant_low_stock_payload_in_conn`, and `build_review_hook_payload` (`<= 270` LOC) |
| `cms/crates/opendash-server/src/routes/commerce/public_cart.rs` | Modify | S03 | Keep `admit_public_commerce_mutation` first (`check-standards.py`), handle `qty` bounds & `qty == 0` bypass, drop lease across `cart_validation` IPC, and re-acquire `admit_mutation` before `upsert_cart_item` |
| `cms/crates/opendash-engine/src/storage/commerce/orders.rs` | Modify | S03 | Propagate `prev_refunded`, capture `restocked = restock_order_items_in_tx(...).await?`, and emit `commerce/order_refunded` payload |
| `cms/crates/opendash-engine/src/storage/commerce/checkout_prep.rs` | Modify | S03 | Add `low_stock_hooks: Vec<Value>` field to `CheckoutExecutionOutcome::Created` |
| `cms/crates/opendash-engine/src/storage/commerce/checkout.rs` | Modify | S03 | Populate `low_stock_hooks` via `wave3_hooks::collect_checkout_low_stock_in_conn` in `CheckoutExecutionOutcome::Created` (`<= 592` LOC) |
| `cms/crates/opendash-server/src/routes/commerce/public_checkout.rs` | Modify | S03 | Spawn `commerce/low_stock` payloads post-commit holding `lease.clone()` |
| `cms/crates/opendash-engine/src/storage/commerce/inventory.rs` | Modify | S03 | Populate `#[serde(skip_serializing)] low_stock_hook` in `adjust_variant_stock` |
| `cms/crates/opendash-engine/src/storage/commerce/product_ops.rs` | Modify | S03 | Populate `#[serde(skip_serializing)] low_stock_hook` in `quick_update_variant` |
| `cms/crates/opendash-engine/src/storage/commerce/products.rs` | Modify | S03 | Add `save_product_commerce_with_hooks` collecting `commerce/low_stock` payloads (wrapper keeps `save_product_commerce` intact) |
| `cms/crates/opendash-server/src/routes/commerce/admin_inventory.rs` | Modify | S03 | Bind `lease` and spawn `commerce/low_stock` after `adjust_variant_stock` |
| `cms/crates/opendash-server/src/routes/commerce/admin_products.rs` | Modify | S03 | Bind `lease` and spawn `commerce/low_stock` after `save_product_commerce_with_hooks` & `quick_update_variant` |
| `cms/crates/opendash-server/src/routes/api_v1/commerce.rs` | Modify | S03 | Bind `lease` and spawn `commerce/low_stock` in `update_product` & `adjust_inventory` (`<= 578` LOC) |
| `cms/crates/opendash-server/src/routes/mcp_http/tools_commerce.rs` | Modify | S03 | Bind `let Ok(lease) = ...` and spawn `commerce/low_stock` / `commerce/review_approved` in MCP commerce tools |
| `cms/crates/opendash-engine/src/storage/commerce/reviews.rs` | Modify | S03 | Query product `title`/`slug`/`locale` inside `tx`; attach `#[serde(skip_serializing)] hook_payloads` (`submitted` + auto-`approved`) omitting `author_email` |
| `cms/crates/opendash-engine/src/storage/commerce/reviews_types.rs` | Modify | S03 | Add `ReviewSubmissionHookPayloads` and `#[serde(skip_serializing)] hook_payloads` on `SubmitProductReviewResponse` |
| `cms/crates/opendash-engine/src/storage/commerce/reviews_admin.rs` | Modify | S03 | Add `moderate_product_review_with_hooks` selecting `e.locale` and emitting `review_approved` (`auto_approved: false`) only on transition into `"approved"` |
| `cms/crates/opendash-server/src/routes/commerce/public_reviews.rs` | Modify | S03 | Bind `lease` and spawn `commerce/review_submitted` (+ `commerce/review_approved` when auto-approved) |
| `cms/crates/opendash-server/src/routes/commerce/admin_reviews.rs` | Modify | S03 | Bind `lease` and spawn `commerce/review_approved` on approval transition |
| `cms/crates/opendash-server/src/routes/api_v1/commerce_reviews.rs` | Modify | S03 | Bind `lease` and spawn `commerce/review_approved` on approval transition |
| `docs/contracts/PLUGIN_ABI.md` | Modify | S04 | Add Section 9 documenting Wave 3 convention slots, `FilterCommerceCartValidation` matrix, `(decision, context, env)` JS signature & Commerce payloads |
| `cms/crates/opendash-server/tests/wave3_hooks.rs` | Create | S04 | Root integration test harness entry declaring `slots_tests`, `cart_validation_tests`, and `commerce_hooks_tests` (`<= 120` LOC) |
| `cms/crates/opendash-server/tests/wave3_hooks/slots_tests.rs` | Create | S04 | End-to-end tests for all 16 convention slots, zero leaked `OD_HOOK_*`, `/shop` filter cache isolation, `/sitemaps/html` & `/p/*` (`<= 500` LOC) |
| `cms/crates/opendash-server/tests/wave3_hooks/cart_validation_tests.rs` | Create | S04 | End-to-end tests for `filter:commerce/cart_validation` (`0.7.1` gate, chaining, `422`/native form, `qty=0` bypass, fail-open with 0 `plugin_logs`, read-only policy) (`<= 300` LOC) |
| `cms/crates/opendash-server/tests/wave3_hooks/commerce_hooks_tests.rs` | Create | S04 | End-to-end tests for `order_refunded`, 4 `low_stock` paths, `review_submitted`/`review_approved`, and zero error logs (`<= 415` LOC) |
| `cms/scripts/run-tests.py` | Modify | S04 | Map `wave3_hooks` integration tests into `plugin` and `commerce` groups + `wave3_hooks/` directory routing |
| `cms/scripts/check-i18n-inventory.json` | Modify | S04 | Update stale `0.7.1`/auth-cart guard dispositions and classify Wave 3 `FilterCommerceCartValidation` errors |
| `cms/.config/nextest.toml` | Modify | S04 | Isolate `opendash_engine` `plugin::tests::*` and `wave3_hooks` with `heavy-ops` + `threads-required = "num-test-threads"` |

---

### Slice S01: Core `v0.7.1` Gate, Isolated Cart Validation Mode, Nonce Deduplication & SDKs

- **Goal:** Register Wave 3 Commerce custom events and `v0.7.1` manifest gates, add `HookExecutionMode::FilterCommerceCartValidation` with HostPolicy allowlists and dedicated `cart_validation_semaphore`, add `owner_healthy_custom_filter_subscriptions`, implement `RenderBudget::enable_convention_slots` (`new_public()` vs `default()` in `preview.rs`) + `HookNonceTable::register_slot_once`, and add Rust/JS SDK types.
- **Dependencies:** None.
- **File Ownership:**
  - `cms/crates/opendash-core/src/hooks.rs`
  - `cms/crates/opendash-core/src/plugin/routes_actions.rs`
  - `cms/crates/opendash-core/src/plugin/permissions_validate.rs`
  - `cms/crates/opendash-core/src/theme/manifest.rs`
  - `cms/crates/opendash-core/src/hooks_tests.rs`
  - `cms/crates/opendash-engine/src/plugin/host_ops/wave1_policy.rs`
  - `cms/crates/opendash-engine/src/plugin/host_ops/policy.rs`
  - `cms/crates/opendash-engine/src/plugin/host_ops/commerce_ops.rs`
  - `cms/crates/opendash-engine/src/plugin/host_ops/customer_ops.rs`
  - `cms/crates/opendash-engine/src/plugin/runtime/store_limits/types.rs`
  - `cms/crates/opendash-engine/src/plugin/runtime/store_limits/runtime_exec.rs`
  - `cms/crates/opendash-engine/src/plugin/runtime/store_limits/runtime_lifecycle.rs`
  - `cms/crates/opendash-engine/src/plugin/manager/subscriptions/custom_hooks.rs`
  - `cms/crates/opendash-template-sec/src/template_sec/nonces.rs`
  - `cms/crates/opendash-template-sec/src/template_sec/policy/preview.rs`
  - `cms/crates/opendash-engine/src/storage/overrides/public_render.rs`
  - `cms/crates/opendash-plugin-sdk/src/wave3_hooks.rs`
  - `cms/crates/opendash-plugin-sdk/src/lib.rs`
  - `cms/sdk/js/opendash.d.ts`
  - `cms/packages/opendash-sdk/index.d.ts`
- **Acceptance Criteria:**
  - [ ] `PluginManifest` and `ThemeFunctionsSpec` enforce `min_host_version >= "0.7.1"` for all 5 Wave 3 commerce events while `HookEvent::ALL` stays `50`.
  - [ ] `HookExecutionMode::FilterCommerceCartValidation` returns `skips_db_execution_logs() == true`, acquires from `cart_validation_semaphore` (`4` permits, `200ms` wait), forbids HTTP (`0`), Argon2, `PluginSecretGet`, writes, and `CustomerVerifyPassword`, while permitting `CommerceGetOrder` and `CustomerGet/List` per manifest permissions.
  - [ ] `RenderBudget::default()` sets `enable_convention_slots: false`, `RenderBudget::new_public()` sets `true`, `PreviewCompositionBudget::as_render_budget()` emits `false`, and `HookNonceTable::register_slot_once` deduplicates slots per render.
  - [ ] `wave3_hooks.rs`, `opendash.d.ts`, and `index.d.ts` match byte-for-byte on TS types and pass `python3 cms/scripts/run-tests.py --check`.
- **Rollback:** Revert Slice S01 commit on `feat/extensibility-hooks-wave3`.

### Slice S02: Domain 2 — 16 Convention Slots, Storefront/Sitemap/Extension Closure & Cache Canonicalization

- **Goal:** Insert shell and Commerce transaction `{{ od_hook(...) }}` calls across `opendash-starter`, `opendash-storefront`, and `commerce/*.html`; enable `new_public()` in `entry_lookup.rs`; emit block-level convention slots in `core/entry-content` (`td.entry.is_some()`), `core/archive-loop`, `core/product-list` (`main_catalog`), and `core/product-buy-box` + fallback single-product view; add `canonicalize_commerce_catalog_query`; and close `public_storefront.rs`, `shop_builder_render.rs`, `storefront_document.rs`, `html_sitemap*.rs`, `plugin_templates.rs`, and `theme_layout.rs`.
- **Dependencies:** `Slice S01`.
- **File Ownership:**
  - `cms/crates/opendash-server/src/builtin_themes/opendash-starter/*.html`
  - `cms/crates/opendash-server/src/builtin_themes/opendash-starter/page-layouts/*.html`
  - `cms/crates/opendash-server/src/builtin_themes/opendash-storefront/*.html`
  - `cms/crates/opendash-server/src/builtin_themes/opendash-storefront/page-layouts/*.html`
  - `cms/crates/opendash-server/src/builtin_themes/commerce/_catalog-body.html`
  - `cms/crates/opendash-server/src/builtin_themes/commerce/cart.html`
  - `cms/crates/opendash-server/src/builtin_themes/commerce/checkout.html`
  - `cms/crates/opendash-server/src/builtin_themes/commerce/order-received.html`
  - `cms/crates/opendash-engine/src/storage/public_content/entry_lookup.rs`
  - `cms/crates/opendash-engine/src/page/blocks_entry_nav.rs`
  - `cms/crates/opendash-engine/src/page/blocks_entry.rs`
  - `cms/crates/opendash-engine/src/page/blocks_archive_filters.rs`
  - `cms/crates/opendash-engine/src/page/blocks_commerce/product_list.rs`
  - `cms/crates/opendash-engine/src/page/blocks_commerce/buy_box.rs`
  - `cms/crates/opendash-engine/src/page/blocks_commerce/mod.rs`
  - `cms/crates/opendash-server/src/routes/public_content/assets_and_sitemap/render_entry_response_with_cache.rs`
  - `cms/crates/opendash-engine/src/cache.rs`
  - `cms/crates/opendash-server/src/routes/commerce/public_storefront.rs`
  - `cms/crates/opendash-server/src/routes/commerce/shop_builder_render.rs`
  - `cms/crates/opendash-server/src/routes/public_content/taxonomy_render.rs`
  - `cms/crates/opendash-server/src/routes/commerce/storefront_taxonomy.rs`
  - `cms/crates/opendash-server/src/routes/commerce/storefront_document.rs`
  - `cms/crates/opendash-server/src/routes/public_content/html_sitemap.rs`
  - `cms/crates/opendash-server/src/routes/public_content/html_sitemap_chrome.rs`
  - `cms/crates/opendash-engine/src/storage/plugin_templates.rs`
  - `cms/crates/opendash-server/src/routes/extensions/theme_layout.rs`
- **Acceptance Criteria:**
  - [ ] All 16 convention slots emit `filter:render/slot` output on their designated public editorial/storefront pages (`args: null`, once per render), including single-post/page/product routes (`entry_lookup.rs#L304` `new_public()` + `render_default_single_product_section_with_budget`).
  - [ ] `core/entry-content` does not fire `entry_*` slots on `/cart`, `/checkout`, `/shop`, or `/p/*` (`td.entry.is_none()`); `core/product-list` emits `shop_*_loop` only when `is_main_catalog && !html.is_empty()`.
  - [ ] `/shop`, `/product-category/*`, `/cart`, `/checkout`, `/order-received`, `/sitemaps/html`, and `/p/*` (named templates, `standalone`, and `theme` layouts) emit zero unresolved `OD_*` nonces or markers; `/shop?q=`/`?sort=`/`?category=` cache keys never collide; personalized routes always set `bypass_cache = true`; unsubscribed sites execute zero `--plugin-worker` IPC.
  - [ ] `entry_lookup.rs` stays `<= 598 / 600` LOC and `python3 cms/scripts/run-tests.py --check` passes cleanly.
- **Rollback:** Revert Slice S02 commit on `feat/extensibility-hooks-wave3`.

### Slice S03: Domain 7 — Cart Validation, Order Refund, Low Stock & Review Hooks

- **Goal:** Create `storage/commerce/wave3_hooks.rs`, implement `apply_commerce_cart_validation_filter` (without SQLite failure logging), wire `public_cart.rs` (`admit_public_commerce_mutation` first + `drop(lease)` across IPC + re-acquired `admit_mutation`), emit `commerce/order_refunded`, emit `commerce/low_stock` (`<= 5`) across all 4 stock-decrease paths, and emit PII-safe `commerce/review_submitted` / `commerce/review_approved`.
- **Dependencies:** `Slice S01`.
- **File Ownership:**
  - `cms/crates/opendash-engine/src/hooks/types/dispatch_custom.rs`
  - `cms/crates/opendash-engine/src/storage/commerce/mod.rs`
  - `cms/crates/opendash-engine/src/storage/commerce/wave3_hooks.rs`
  - `cms/crates/opendash-server/src/routes/commerce/public_cart.rs`
  - `cms/crates/opendash-engine/src/storage/commerce/orders.rs`
  - `cms/crates/opendash-engine/src/storage/commerce/checkout_prep.rs`
  - `cms/crates/opendash-engine/src/storage/commerce/checkout.rs`
  - `cms/crates/opendash-server/src/routes/commerce/public_checkout.rs`
  - `cms/crates/opendash-engine/src/storage/commerce/inventory.rs`
  - `cms/crates/opendash-engine/src/storage/commerce/product_ops.rs`
  - `cms/crates/opendash-engine/src/storage/commerce/products.rs`
  - `cms/crates/opendash-server/src/routes/commerce/admin_inventory.rs`
  - `cms/crates/opendash-server/src/routes/commerce/admin_products.rs`
  - `cms/crates/opendash-server/src/routes/api_v1/commerce.rs`
  - `cms/crates/opendash-server/src/routes/mcp_http/tools_commerce.rs`
  - `cms/crates/opendash-engine/src/storage/commerce/reviews.rs`
  - `cms/crates/opendash-engine/src/storage/commerce/reviews_types.rs`
  - `cms/crates/opendash-engine/src/storage/commerce/reviews_admin.rs`
  - `cms/crates/opendash-server/src/routes/commerce/public_reviews.rs`
  - `cms/crates/opendash-server/src/routes/commerce/admin_reviews.rs`
  - `cms/crates/opendash-server/src/routes/api_v1/commerce_reviews.rs`
- **Acceptance Criteria:**
  - [ ] `filter:commerce/cart_validation` preserves `admit_public_commerce_mutation` upfront (`check-standards.py` pass), releases `MutationLease` during worker IPC and re-acquires before `upsert_cart_item`, returns `422` on rejection, fails open without `record_owner_hook_failure` DB writes, and bypasses validation on `qty == 0`.
  - [ ] `commerce/order_refunded` propagates `prev_refunded` and uses the actual `bool` return from `restock_order_items_in_tx` on `PartiallyRefunded` / `Refunded` without PII fields.
  - [ ] `commerce/low_stock` fires post-commit (`prev_track && next_track && next_stock < prev_stock && next_stock <= 5` on non-trashed `product` entries) across `checkout`, `adjust_variant_stock`, `quick_update_variant`, and `save_product_commerce_with_hooks`.
  - [ ] `commerce/review_submitted` omits `author_email` and includes product `locale`; auto-approved verified reviews also fire `commerce/review_approved` (`auto_approved: true`); Admin / API v1 / MCP moderation fires `commerce/review_approved` (`auto_approved: false`) only upon transitioning into `"approved"`.
  - [ ] Every modified/new file stays `<= 600` LOC (`cart.rs` untouched at `583`, `checkout.rs <= 592`, `wave3_hooks.rs <= 270`) and `python3 cms/scripts/run-tests.py --check` passes.
- **Rollback:** Revert Slice S03 commit on `feat/extensibility-hooks-wave3`.

### Slice S04: `PLUGIN_ABI.md`, End-to-End Integration Suite & Full Tier 1 Verification

- **Goal:** Document Section 9 in `docs/contracts/PLUGIN_ABI.md`, implement HTTP/plugin integration tests in `cms/crates/opendash-server/tests/wave3_hooks.rs` (+ submodules), and execute full Tier 1 verification + `/egm-drift-report` prior to opening 1 Feature PR.
- **Dependencies:** `Slice S02`, `Slice S03`.
- **File Ownership:**
  - `docs/contracts/PLUGIN_ABI.md`
  - `cms/crates/opendash-server/tests/wave3_hooks.rs`
  - `cms/crates/opendash-server/tests/wave3_hooks/slots_tests.rs`
  - `cms/crates/opendash-server/tests/wave3_hooks/cart_validation_tests.rs`
  - `cms/crates/opendash-server/tests/wave3_hooks/commerce_hooks_tests.rs`
- **Acceptance Criteria:**
  - [ ] `docs/contracts/PLUGIN_ABI.md` Section 9 specifies all 16 slots (`args: null`), `bypass_cache`, and all 5 Wave 3 `commerce` events + `(decision, context, env)` JS signature.
  - [ ] Integration suite verifies all 16 convention slots across Editorial, Storefront, Cart, Checkout, Order-Received, and Sitemap routes; zero leaked `OD_HOOK_*` tokens across `/shop`, `/product-category/*`, `/sitemaps/html`, and `/p/*` (`standalone` + `theme` + named templates); `/shop` catalog query cache isolation; zero `entry_*` emissions on shared `page.html` transaction routes; and full Domain 7 assertions (`cart_validation` allow/`422`/native-form/`qty=0`/fail-open/readonly-ops/no-SQLite-failure-log, `order_refunded`, 4 `low_stock` paths, `review_submitted` + manual/auto `review_approved`).
  - [ ] Full Tier 1 (`check-tier1-fast.py`, `run-tests.py --changed`, `git diff --check`) and `/egm-drift-report` pass.
- **Rollback:** Revert Slice S04 commit on `feat/extensibility-hooks-wave3`.

---

### Verification Plan

| Stage | Verification Commands | Required Pass Criteria |
| --- | --- | --- |
| Intermediate Slices (`S01..S03`) | `python3 cms/scripts/run-tests.py --check` | Clean workspace compilation across all crates with zero mid-feature binary builds or test suites. |
| Final Feature Gate (`S04`) | `python3 cms/scripts/check-tier1-fast.py` ; `python3 cms/scripts/run-tests.py --changed` ; `git diff --check` | All 19 Tier 1 gates (`check-standards.py` + `PUBLIC_COMMERCE_MUTATIONS` + LOC ratchets, `check-plans.py`, `check-studio-blocks.py` `EXPECTED_CORE_COUNT = 87`, `cargo fmt --all --check`, `check-i18n.mjs --strict`, `sdk-package-parity` `4/4`, `check_public_docs.py`), `opendash-core`, `opendash-plugin-sdk`, `wave3_hooks`, and affected engine/server tests pass cleanly. |
| Targeted Smoke Verification | `TMPDIR=/private/tmp cargo test --manifest-path cms/Cargo.toml --locked -p opendash-server --test wave3_hooks` ; `TMPDIR=/private/tmp cargo test --manifest-path cms/Cargo.toml --locked -p opendash-server --test ops writer_barrier` | All Wave 3 integration cases and M8 writer admission invariants pass on macOS. |
