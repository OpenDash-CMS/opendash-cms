# Wave 3 — Hybrid Wishlist, Client Compare, Quick View, Flash Sale & Order-Driven `sold_count`

- **Document ID:** theme-feedback-wave3
- **Parent Plan:** [Theme Authoring Ergonomics, Storefront Polish & Commerce Capabilities Master Plan](theme-feedback-master-plan.md)
- **Date:** 2026-12-18
- **Author:** Nova
- **Status:** Implemented
- **Approved By:** Owner
- **Approval Evidence:** Owner approval in session chat (2026-12-18)
- **Scope:** Core, Migrations, Engine, Server, Admin, Public JS/CSS, Contracts, L10n
- **Goldfish Review:** Round 1 (`egm-structural`, `egm-codebase-details`, `egm-design`, `egm-implementation-readiness`) · 2026-12-18 · baseline `c6ba63ed` · resolved `## Detailed Implementation Plan` & Master Plan symmetry, `0002` `v1_migration`/`target.rs`/`rehearse-v1-migration.py` updates, `ON DELETE SET NULL` on `commerce_flash_sale_allocations` (eliminating product/variant purge & delete deadlocks), `jiff` isolation to `opendash-engine` with fixed `%Y-%m-%dT%H:%M:%SZ` formatting, `/reserve` `cart_token_hash` dedup + TTL cap + `CheckoutExecutionOutcome::PriceChanged` JSON `409`, canonical phone/email/customer `OR`-matching & GDPR delete scrub, blocking `Failed -> Paid` after released promo quota (releasing quota solely on `Cancelled`/`Returned`/`Refunded`), net `(qty - restocked_qty)` `sales_count` + `analytics.rs` alignment, `storefront_filters.rs` + `attribute_filters.rs` Flash Sale predicates, coupon zero-discount & `CartView` fixes, guest `401`-free `od_customer_logged_in` hint + active-only `100` Wishlist cap + strict `DELETE ?variant_id=`, full DTO/DOM/label specs (`labels.rs` vs `storefront_labels.rs`), `PUBLIC_COMMERCE_MUTATIONS` & `error_codes.json` registration, `99 -> 100` test updates, and `<= 600`-LOC module splits (`router.ts`, `commerceFlashSales.ts`, `checkout.rs`, `storefront.rs`, `storefront_labels.rs`).

---

## 1. Problem Statement & Codebase Audit Findings

Following Waves 1 and 2 (`S01`–`S06` in [`theme-feedback-wave1.md`](theme-feedback-wave1.md) and `S01`–`S04` in [`theme-feedback-wave2.md`](theme-feedback-wave2.md), both merged on `main` at baseline `c6ba63ed`), a codebase audit across Commerce storage, HTTP routes, Studio block schemas, migrations, and storefront runtime JS/CSS established the baseline constraints and gaps for Wave 3 (`FR-6` in [the Master Plan](theme-feedback-master-plan.md)):

### 1.1 Existing Platform Building Blocks Verified in `cms/`

| Capability Area | Existing Implementation Verified in Repo | Gap Left for Wave 3 |
| --- | --- | --- |
| SQLite migrations & V1 conversion | [`cms/migrations/0001_v1_baseline.sql`](../../cms/migrations/0001_v1_baseline.sql) embedded via [`opendash-migrations/src/lib.rs`](../../cms/crates/opendash-migrations/src/lib.rs); [`check-v1-migration-profiles.py`](../../cms/scripts/check-v1-migration-profiles.py) verifies historical V1 profiles against `0001`; [`restore.rs`](../../cms/crates/opendash-engine/src/storage/restore.rs#L176) and [`upgrade_checks.rs`](../../cms/crates/opendash-engine/src/storage/upgrade_checks.rs#L66) already iterate multiple compiled migrations dynamically, whereas [`v1_migration/mod.rs`](../../cms/crates/opendash-engine/src/storage/v1_migration/mod.rs#L41-L45), [`v1_migration/target.rs`](../../cms/crates/opendash-engine/src/storage/v1_migration/target.rs#L110-L113), [`rehearse-v1-migration.py`](../../cms/scripts/rehearse-v1-migration.py#L112), and migration unit/integration tests currently assert single-migration count/version `== 1`. | Add `cms/migrations/0002_commerce_wave3_wishlist_flash_sales.sql` (leaving `0001_v1_baseline.sql` untouched) and update `v1_migration` / `migration_and_restore.rs` / test assertions to allow additive `0002+` migrations while still pinning `m[0].version == 1` checksum against `p.baseline`. (`MAX_SCHEMA_OBJECTS = 1024`, current baseline `385` + `14` new objects = `399`). |
| Customer sessions & CSRF | [`routes/customer_auth.rs`](../../cms/crates/opendash-server/src/routes/customer_auth.rs) provides `require_customer_session` and `require_customer_session_with_csrf` (`od_customer_session` + `X-Customer-CSRF`). [`public_account.rs`](../../cms/crates/opendash-server/src/routes/commerce/public_account.rs) + [`rate_limit.rs`](../../cms/crates/opendash-server/src/routes/commerce/rate_limit.rs) pair `admit_public_commerce_mutation` with customer CSRF, enforced by `PUBLIC_COMMERCE_MUTATIONS` in [`check-standards.py`](../../cms/scripts/check-standards.py#L85-L100). `customer_me` returns `401` for anonymous requests. | Add `commerce_wishlists`, CSRF-guarded Wishlist HTTP API registered in `PUBLIC_COMMERCE_MUTATIONS`, a non-HttpOnly `od_customer_logged_in=1` hint cookie (eliminating `401` probes on guest page loads), `/account#wishlist`, and `core/wishlist-badge`. |
| Order `sales_count` metric | `commerce_product_meta.sales_count` exists ([`0001_v1_baseline.sql`](../../cms/migrations/0001_v1_baseline.sql#L1286)) with zero triggers; [`checkout.rs`](../../cms/crates/opendash-engine/src/storage/commerce/checkout.rs#L363) passes `sales_deltas` into [`checkout_prep.rs`](../../cms/crates/opendash-engine/src/storage/commerce/checkout_prep.rs#L93-L125) (`sales_count = sales_count + ?` at `L113`) even on unpaid COD / pending VietQR orders, while [`orders.rs`](../../cms/crates/opendash-engine/src/storage/commerce/orders.rs) and [`orders_gateway.rs`](../../cms/crates/opendash-engine/src/storage/commerce/orders_gateway.rs) never adjust `sales_count`, and [`analytics.rs`](../../cms/crates/opendash-engine/src/storage/commerce/analytics.rs#L156) omits `fulfillment_status NOT IN ('cancelled', 'returned')`. | Replace unconditional checkout increment with idempotent `order_accounting::sync_order_sales_count_in_tx` using net `(oi.qty - oi.restocked_qty)`, add `commerce_orders.sales_counted` + `0002` backfill, fix `analytics.rs#L156`, remove `sales_deltas` parameter (updating callers in `inventory.rs`, `order_ops.rs`, `product_ops.rs`), expose `sales_count` on `ProductView`, and add opt-in `show_sold_count`. |
| Public Commerce catalog API & runtime | [`public_catalog.rs`](../../cms/crates/opendash-server/src/routes/commerce/public_catalog.rs) exposes `GET /api/public/commerce/products` (`ProductSummaryView` only). [`opendash-commerce.js`](../../cms/crates/opendash-server/src/builtin_themes/opendash-commerce.js) owns native `<dialog>` cart drawer & [`labels.rs`](../../cms/crates/opendash-core/src/commerce/labels.rs#L120) provides `#od-commerce-config.labels`, while [`storefront_labels.rs`](../../cms/crates/opendash-server/src/routes/commerce/storefront_labels.rs) provides SSR Jinja `commerce.labels`. | Add `GET /api/public/commerce/products/{entry_id}` & `/products/batch`, define unified `ProductAttributeRow` & `ProductBatchItemDto`, expand `labels.rs` cleanly, and implement Quick View, Compare, Wishlist & countdown controllers in `opendash-commerce.js`. |
| Crate boundaries & `600`-LOC headroom | [`CORE_FOUNDATION.md`](../contracts/CORE_FOUNDATION.md#L53) restricts `opendash-core` strictly to `{serde, serde_json, url}` (banning `jiff` or SQL); [`check-standards.py`](../../cms/scripts/check-standards.py#L773-L810) enforces `600` LOC on all Rust/TS files not in [`loc-baseline.json`](../../cms/scripts/loc-baseline.json). Tight files: `router.ts` (`597`), `api/commerce.ts` (`592`), `checkout.rs` (`591`), `page/read.rs` (`583`), `main_catalog_hydration.rs` (`581`), `storefront.rs` (`580`), `storefront_labels.rs` (`579`). | Isolate pure Flash Sale structs in `opendash-core` (zero `jiff`), isolate timestamp normalization/SQL in `opendash-engine`, extract TS client to `commerceFlashSales.ts` + router helper to `commerceRoutes.ts`, and split new Rust logic into sub-modules (`order_accounting.rs`, `flash_sales.rs`, `flash_sale_hydrate.rs`, `flash_sale_checkout.rs`, `wishlist.rs`, `wishlist_widgets.rs`, `public_wishlist.rs`, `public_batch.rs`, `admin_flash_sales.rs`). |

---

## 2. Requirements & Architecture

### 2.1 Functional Requirements (FR)

- **FR-3.1 — Hybrid Wishlist (`localStorage` + Authenticated SQLite Merge):**
  - Guests toggle product hearts (`localStorage["od_wishlist_v1"]`, up to `100` `{ entry_id, variant_id }`), view/remove/quick-add saved items inside a slide-over `.od-wishlist-drawer`, and jump via `core/wishlist-badge` (core block `#100`).
  - Signed-in customers use persistent SQLite rows (`GET`/`POST`/`DELETE` in `commerce_wishlists`), manage saved favorites under `/account#wishlist` in [`account.html`](../../cms/crates/opendash-server/src/builtin_themes/commerce/account.html), and automatically merge non-empty `od_wishlist_v1` guest items via `POST /api/public/commerce/account/wishlist/merge` upon customer login/registration or authenticated init (using non-HttpOnly `od_customer_logged_in=1` hint cookie so guests emit zero `401` fetches), clearing `od_wishlist_v1` on `200 OK`.
- **FR-3.2 — Client-Side Product Compare (`localStorage`, Max 4 Items):**
  - Shoppers toggle up to `4` published products in `localStorage["od_compare_v1"]` (`number[]`), see a compact `.od-compare-tray` non-overlapping with mobile sticky bars or `.od-floating-cart`, and compare attributes/specs side-by-side inside `<dialog class="od-compare-dialog">` hydrated via `GET /api/public/commerce/products/batch`.
- **FR-3.3 — Product Quick View `<dialog>` Overlay:**
  - Product cards (when enabled) open a native `<dialog class="od-quick-view-dialog">` hydrated via `GET /api/public/commerce/products/{entry_id}?locale=...`, supporting gallery thumbnails, variant option pills with live SKU/price/Flash Sale/stock switching, quantity stepper, Add to Cart, Wishlist/Compare toggles, full-page link, Escape/backdrop dismissal, and trigger focus restoration.
- **FR-3.4 — Scheduled Flash Sale Campaigns, Quotas & Per-Customer Caps:**
  - Admins manage campaigns in `#/commerce/flash-sales` (`CommerceFlashSalesPage.tsx` + `FlashSaleEditorForm.tsx`) with UTC start/end windows (`ends_at > starts_at`), status (`draft`, `active`, `ended`), priority, item `sale_price_minor` (`>= 1`), `quota_total` (`1..=1_000_000`), and optional `per_customer_limit`.
  - Active Flash Sales lower effective prices across product listings, facet filters/sorting, single-product views, carts, and checkout; checkout enforces `BEGIN IMMEDIATE` quota reservation + deduction, `per_customer_limit` (`OR`-matched across customer ID, canonical phone key, normalized email, and concurrent holds), optional `expected_total_minor` (`409 price_changed`), and deterministic quota release on Cancel/Return/Refund.
- **FR-3.5 — Order-Driven `sold_count` (`commerce_product_meta.sales_count`):**
  - `sales_count` reflects paid, non-cancelled, non-returned net shipped units (`qty - restocked_qty`), updated idempotently via `commerce_orders.sales_counted`, surfaced on `ProductSummaryView` + `ProductView` (`#[serde(default)]`) + batch items, and rendered opt-in (`show_sold_count: false` default) on cards and Buy Box.

### 2.2 Non-Functional Security, Concurrency & Compatibility Requirements (NFR)

1. **Public Mutation Security & Standards Registration:** Every mutating wishlist route invokes `let _lease = admit_public_commerce_mutation(...).await?;` BEFORE `require_customer_session_with_csrf`, and is registered in `PUBLIC_COMMERCE_MUTATIONS` ([`check-standards.py`](../../cms/scripts/check-standards.py#L85-L97)). All public Wishlist, Quick View, and Batch responses include `Cache-Control: no-store`.
2. **Error Codes & I18n Registration:** All new `ApiError::*` literals (`price_changed`, `flash_sale_quota_exhausted`, `flash_sale_customer_limit_exceeded`, `flash_sale_has_allocations`, `variant_in_active_flash_sale`, `wishlist_limit_exceeded`, etc.) are registered cleanly in [`error_codes.json`](../../cms/l10n/error_codes.json) / [`check-i18n-inventory.json`](../../cms/scripts/check-i18n-inventory.json) and EN/VI strings synced into `.pot`/`.po` (`check-i18n.mjs --strict` clean).
3. **Draft & Trashed Product Isolation:** Wishlist reads/writes, `/products/{entry_id}`, `/products/batch`, cart loading, and Flash Sale storefront hydration enforce `e.content_type_key = 'product' AND e.publication_status = 'published' AND e.trashed_at IS NULL`.
4. **Canonical Fixed-Width UTC Timestamps (`%Y-%m-%dT%H:%M:%SZ`):** Unlike `discounts.rs` (which compares `jiff::Timestamp` in Rust), Flash Sale SQL predicates compare timestamps lexicographically. Therefore `flash_sales.rs` and `flash_sale_hydrate.rs` format EVERY stored `starts_at`/`ends_at` AND every `now_iso` SQL parameter to fixed-width whole seconds `YYYY-MM-DDTHH:MM:SSZ` (`ts.as_second()`, zero fractional decimals) via `jiff`, avoiding ASCII `.5Z < Z` boundary inversion.
5. **Cascade-Safe Schema & Restore/Purge Hygiene:** Historical allocations never block `DELETE FROM commerce_variants` or physical `DELETE FROM content_entries` (`ON DELETE SET NULL`), [`customers.rs`](../../cms/crates/opendash-engine/src/storage/customers.rs#L402) scrubs deleted customer identity fields on `commerce_flash_sale_allocations`, [`sanitize_restored_commerce_in_conn`](../../cms/crates/opendash-engine/src/storage/commerce/mod.rs#L77) purges `commerce_flash_sale_reservations` safely, and [`purge_commerce_data`](../../cms/crates/opendash-engine/src/storage/commerce/provisioning.rs#L287) cleans all 5 Wave 3 tables cleanly.

---

### 2.3 Database Schema & Migration (`0002_commerce_wave3_wishlist_flash_sales.sql`)

```sql
-- 1. Hybrid Customer Wishlist
CREATE TABLE commerce_wishlists (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    customer_id INTEGER NOT NULL REFERENCES customers(id) ON DELETE CASCADE,
    entry_id INTEGER NOT NULL REFERENCES content_entries(id) ON DELETE CASCADE,
    variant_id INTEGER REFERENCES commerce_variants(id) ON DELETE CASCADE,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);

CREATE UNIQUE INDEX idx_commerce_wishlists_unique
    ON commerce_wishlists (customer_id, entry_id, COALESCE(variant_id, 0));

CREATE INDEX idx_commerce_wishlists_customer_created
    ON commerce_wishlists (customer_id, created_at DESC, id DESC);

-- 2. Scheduled Flash Sale Campaigns
CREATE TABLE commerce_flash_sales (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL CHECK (length(trim(name)) BETWEEN 1 AND 120),
    slug TEXT NOT NULL UNIQUE CHECK (length(slug) BETWEEN 1 AND 80),
    starts_at TEXT NOT NULL,
    ends_at TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'active', 'ended')),
    priority INTEGER NOT NULL DEFAULT 0,
    version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    CHECK (ends_at > starts_at)
);

CREATE INDEX idx_commerce_flash_sales_window
    ON commerce_flash_sales (status, starts_at, ends_at, priority DESC);

-- 3. Flash Sale Campaign Items
CREATE TABLE commerce_flash_sale_items (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    flash_sale_id INTEGER NOT NULL REFERENCES commerce_flash_sales(id) ON DELETE CASCADE,
    entry_id INTEGER NOT NULL REFERENCES content_entries(id) ON DELETE CASCADE,
    variant_id INTEGER NOT NULL REFERENCES commerce_variants(id) ON DELETE CASCADE,
    sale_price_minor INTEGER NOT NULL CHECK (sale_price_minor > 0),
    quota_total INTEGER NOT NULL CHECK (quota_total BETWEEN 1 AND 1000000),
    quota_sold INTEGER NOT NULL DEFAULT 0 CHECK (quota_sold >= 0 AND quota_sold <= quota_total),
    per_customer_limit INTEGER CHECK (per_customer_limit IS NULL OR (per_customer_limit > 0 AND per_customer_limit <= quota_total)),
    position INTEGER NOT NULL DEFAULT 0 CHECK (position >= 0),
    UNIQUE (flash_sale_id, variant_id)
);

CREATE INDEX idx_commerce_flash_sale_items_variant
    ON commerce_flash_sale_items (variant_id, flash_sale_id);
CREATE INDEX idx_commerce_flash_sale_items_entry
    ON commerce_flash_sale_items (entry_id, flash_sale_id);

-- 4. Short-Lived Checkout Quota Reservations
CREATE TABLE commerce_flash_sale_reservations (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    checkout_token TEXT NOT NULL,
    cart_token_hash TEXT NOT NULL,
    flash_sale_item_id INTEGER NOT NULL REFERENCES commerce_flash_sale_items(id) ON DELETE CASCADE,
    customer_key TEXT NOT NULL,
    qty INTEGER NOT NULL CHECK (qty > 0),
    expires_at INTEGER NOT NULL
);

CREATE INDEX idx_commerce_flash_sale_reservations_item
    ON commerce_flash_sale_reservations (flash_sale_item_id, expires_at);
CREATE INDEX idx_commerce_flash_sale_reservations_token
    ON commerce_flash_sale_reservations (checkout_token);
CREATE INDEX idx_commerce_flash_sale_reservations_cart
    ON commerce_flash_sale_reservations (cart_token_hash);

-- 5. Committed Order Allocations (decoupled from live catalog cascades via ON DELETE SET NULL)
CREATE TABLE commerce_flash_sale_allocations (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    order_id INTEGER NOT NULL REFERENCES commerce_orders(id) ON DELETE CASCADE,
    order_item_id INTEGER NOT NULL REFERENCES commerce_order_items(id) ON DELETE CASCADE,
    flash_sale_id INTEGER REFERENCES commerce_flash_sales(id) ON DELETE SET NULL,
    flash_sale_item_id INTEGER REFERENCES commerce_flash_sale_items(id) ON DELETE SET NULL,
    variant_id INTEGER REFERENCES commerce_variants(id) ON DELETE SET NULL,
    customer_id INTEGER REFERENCES customers(id) ON DELETE SET NULL,
    buyer_phone_key TEXT NOT NULL DEFAULT '',
    buyer_email TEXT,
    qty INTEGER NOT NULL CHECK (qty > 0),
    released_qty INTEGER NOT NULL DEFAULT 0 CHECK (released_qty >= 0 AND released_qty <= qty),
    unit_regular_price_minor INTEGER NOT NULL CHECK (unit_regular_price_minor >= 0),
    unit_sale_price_minor INTEGER NOT NULL CHECK (unit_sale_price_minor > 0),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    UNIQUE (order_item_id)
);

CREATE INDEX idx_commerce_flash_sale_allocations_order
    ON commerce_flash_sale_allocations (order_id);
CREATE INDEX idx_commerce_flash_sale_allocations_item_phone
    ON commerce_flash_sale_allocations (flash_sale_item_id, buyer_phone_key);
CREATE INDEX idx_commerce_flash_sale_allocations_item_email
    ON commerce_flash_sale_allocations (flash_sale_item_id, buyer_email)
    WHERE buyer_email IS NOT NULL;
CREATE INDEX idx_commerce_flash_sale_allocations_item_customer
    ON commerce_flash_sale_allocations (flash_sale_item_id, customer_id)
    WHERE customer_id IS NOT NULL;

-- 6. Order-Driven sales_count Tracking + One-Time Backfill
ALTER TABLE commerce_orders
    ADD COLUMN sales_counted INTEGER NOT NULL DEFAULT 0 CHECK (sales_counted IN (0, 1));

UPDATE commerce_orders
   SET sales_counted = CASE
       WHEN payment_status IN ('paid', 'partially_refunded')
        AND fulfillment_status NOT IN ('cancelled', 'returned')
       THEN 1 ELSE 0
   END;

UPDATE commerce_product_meta
   SET sales_count = COALESCE((
       SELECT SUM(MAX(0, oi.qty - oi.restocked_qty))
         FROM commerce_order_items oi
         JOIN commerce_orders o ON o.id = oi.order_id
        WHERE oi.entry_id = commerce_product_meta.entry_id
          AND o.sales_counted = 1
   ), 0);
```

Schema & Lifecycle Rules:
1. **`ON DELETE SET NULL` on `commerce_flash_sale_allocations`:** Decouples immutable historical order savings records from `commerce_flash_sales`, `commerce_flash_sale_items`, and `commerce_variants`, eliminating FK `500` deadlocks when editing variants (`products.rs#L298`) or permanently purging trashed products (`physical_delete_cleanup_in_tx`). Application logic instead enforces:
   - `admin_flash_sales` (`PUT` removing item / `DELETE` campaign): rejects with `409 flash_sale_has_allocations` while any linked item has active unexpired holds or rows in `commerce_flash_sale_allocations` (`ORDER` audit history protected; Admin can always transition `status = 'ended'`).
   - [`products.rs`](../../cms/crates/opendash-engine/src/storage/commerce/products.rs#L296) variant delete: rejects with `409 variant_in_active_flash_sale` if a variant being deleted belongs to a `draft` or `active` Flash Sale item (`status IN ('draft', 'active')`); variants only attached to `'ended'` campaigns or unreferenced rows cascade-remove `commerce_flash_sale_items` cleanly while `commerce_flash_sale_allocations.variant_id`/`flash_sale_item_id` become `NULL`.
2. **`sale_price_minor > 0`:** Ensures a Flash Sale line item cannot drop a digital/physical order to `total_minor == 0` where auto-delivery conflicts with cancel/refund workflows.
3. **`0002` + `v1_migration` Compatibility:** Update [`v1_migration/mod.rs`](../../cms/crates/opendash-engine/src/storage/v1_migration/mod.rs#L41-L45) (`m.first().is_some_and(|x| x.version == 1)` instead of `m.len() == 1`), [`v1_migration/target.rs`](../../cms/crates/opendash-engine/src/storage/v1_migration/target.rs#L110-L113) (`SELECT count(*) FROM _sqlx_migrations == migrator().migrations.len() as i64`), [`rehearse-v1-migration.py`](../../cms/scripts/rehearse-v1-migration.py#L112) (`all compiled migrations present`), and migration version assertions in [`migration_and_restore.rs`](../../cms/crates/opendash-engine/src/storage/search/tests/migration_and_restore.rs#L21), [`phase3_storefront_and_upgrade.rs`](../../cms/crates/opendash-server/tests/commerce/phase3_storefront_and_upgrade.rs#L131), [`provider_taxonomy_and_routes.rs`](../../cms/crates/opendash-server/tests/content/provider_taxonomy_and_routes.rs#L2003), and [`site_coordinator.rs`](../../cms/crates/opendash-server/tests/ops/site_coordinator.rs#L249). `v1_migration::transfer::compare` inspects only `p.tables` (baseline tables), and `0002` defines **zero** SQL triggers (`triggers == p.triggers`).
4. **Customer Deletion PII Scrub (`customers.rs#L402`):** `customers::delete_customer` adds `UPDATE commerce_flash_sale_allocations SET buyer_phone_key = '', buyer_email = NULL WHERE customer_id = ?` inside its `BEGIN IMMEDIATE` transaction before deleting the `customers` row.
5. **Backup Restore & Commerce Purge:**
   - [`sanitize_restored_commerce_in_conn`](../../cms/crates/opendash-engine/src/storage/commerce/mod.rs#L77) checks `sqlite_schema` for `commerce_flash_sale_reservations` (safe for pre-`0002` backups) and runs `DELETE FROM commerce_flash_sale_reservations`.
   - [`purge_commerce_data`](../../cms/crates/opendash-engine/src/storage/commerce/provisioning.rs#L287) deletes `commerce_flash_sale_reservations`, `commerce_flash_sale_allocations`, `commerce_flash_sale_items`, `commerce_flash_sales`, and `commerce_wishlists` **before** `commerce_orders` / `commerce_variants` / `content_entries`.

---

### 2.4 Flash Sale Pricing, Filters, Concurrency, Coupons & Rollback

#### Active Campaign Selection & Effective Catalog Filtering
- Eligibility predicate (`flash_sale_hydrate.rs`):
  `fs.status = 'active' AND fs.starts_at <= ? AND fs.ends_at > ? AND fsi.quota_sold < fsi.quota_total` (both bounds and `?` formatted identically as 20-char UTC `%Y-%m-%dT%H:%M:%SZ`).
- Winner when multiple campaigns target the same `variant_id`: `ORDER BY fs.priority DESC, fsi.sale_price_minor ASC, fs.id ASC LIMIT 1`.
- Effective unit price: `effective_price_minor = variant.price_minor.min(fsi.sale_price_minor)`.
- `discount_percent`: `compute_discount_percent(effective_price_minor, effective_compare_at_minor)` where `effective_compare_at_minor` uses `variant.compare_at_minor.max(regular_price_minor_if_discounted)`.
- **Filter & Sort Parity (`storefront_filters.rs` & `attribute_filters.rs`):**
  - `flash_sale_only: Option<bool>` on `ProductCatalogQuery` applies unconditionally in **both** `storefront_filters::push_product_where` (outside `if !f.facet_variant && f.selection.attrs.is_empty()`) and `attribute_filters::apply`!
  - `on_sale = true` matches `(existing compare_at_minor > price_minor) OR EXISTS(active qualifying Flash Sale item on variant with sale_price_minor < v.price_minor)`.
  - `min_price` / `max_price` filtering and `price_asc` / `price_desc` sorting evaluate each variant's live effective minimum price (`MIN(v.price_minor, COALESCE(active_sale_price_minor, v.price_minor))`) via shared SQL helper predicates in `storefront_filters.rs` and `attribute_filters.rs` so `/shop?sort=price_asc` and `/shop?max_price=...` never contradict displayed Flash Sale card prices.

#### Coupons, Cart Display & Quota Checks
- [`cart.rs`](../../cms/crates/opendash-engine/src/storage/commerce/cart.rs) hydrates `unit_price_minor` with active Flash Sale price and carries `unit_regular_price_minor: i64` + `flash_sale_item_id: Option<i64>` on `CartSnapshotRow` and `regular_price_minor` + `regular_price_formatted` + `active_flash_sale: Option<ActiveFlashSaleVariantDto>` on `CartItemView` (with `#[serde(default)]` where needed).
- When `commerce_carts.coupon_code` no longer meets `min_subtotal_minor` after a Flash Sale lowers line prices, `CartView` keeps `applied_coupon: None` cleanly; if the Flash Sale ends before checkout, normal coupon rules apply at checkout. In [`checkout.rs`](../../cms/crates/opendash-engine/src/storage/commerce/checkout.rs#L273-L284), increment `commerce_discounts.used_count` and store `coupon_code` on `commerce_orders` **only** when `calc.discount_minor > 0 || disc.kind == DiscountKind::FreeShipping` (avoiding burning limited coupon uses on `0` discount).

#### Canonical Identity, Atomic Reservation & `execute_checkout`
1. **Identity keys:**
   - `canonical_phone_key(raw_phone)`: strips whitespace/separators, collapses leading `+84`/`0084`/`84` and local `0[35789]` prefix to canonical numeric digits (`84...` for VN 9-digit mobile numbers; otherwise normalized leading `+`-stripped digits) in `order_rules.rs` + used in `flash_sale_checkout.rs` (`per_customer_limit` cannot be bypassed via `090...` vs `+8490...` vs `8490...`).
   - Normalized email: `lower(trim(buyer_email))` checked strictly when non-empty.
   - Reservation `customer_key`: `customer_id.map(|id| format!("c:{id}")).unwrap_or_else(|| format!("cart:{cart_token_hash}"))`. Guest `per_customer_limit` additionally enforces canonical phone/email `OR`-matching at `execute_checkout` time.
2. **`POST /api/public/commerce/checkout/reserve` (`public_checkout.rs#L71` & `checkout_prep.rs#L244`):**
   - `reserve_checkout_handler` resolves optional `customer_id` via `resolve_customer_session_from_headers` and passes `customer_id: Option<i64>` into `reserve_checkout_stock`.
   - Inside `BEGIN IMMEDIATE`: purges expired inventory/Flash Sale holds (`expires_at <= now`), clears all prior `commerce_flash_sale_reservations` matching EITHER `checkout_token` OR `cart_token_hash`, enforces `quota_total` (`409 flash_sale_quota_exhausted: ...`) and `per_customer_limit` (`422 flash_sale_customer_limit_exceeded: ...`), and inserts Flash Sale holds with short bounded TTL `now + settings.checkout.reservation_ttl_secs.clamp(60, 120)` (preventing 15-min guest hold DoS).
   - `cart.rs` mutators (`upsert_cart_item`, `remove_cart_item`) also purge `commerce_flash_sale_reservations` for `cart_token_hash` so edited carts never retain stale holds.
3. **`POST /api/public/commerce/checkout` (`checkout.rs` & `public_checkout.rs#L157`):**
   - Adds `#[serde(default)] pub expected_total_minor: Option<i64>` on `CheckoutInput` (reject `< 0` with `422`). `expected_total_minor` is **excluded** from `checkout_payload_hash`, so idempotency replay checks (`checkout.rs#L159-L175`) run *first* and preserve safe duplicate retries.
   - After `calc.total_minor` computation, if `input.expected_total_minor.is_some_and(|exp| exp != calc.total_minor)`, roll back and return `CheckoutExecutionOutcome::PriceChanged { expected_total_minor, updated_total_minor, updated_total_formatted, message, cart }` -> HTTP **`409 Conflict` JSON**:
     `{ "code": "price_changed", "message": "...", "expected_total_minor": i64, "updated_total_minor": i64, "updated_total_formatted": "...", "cart": CartView }`.
     *(Distinct from standard `ApiError` plain-text `text/plain` error responses such as `409 "flash_sale_quota_exhausted: ..."` and `422 "flash_sale_customer_limit_exceeded: ..."`.)*
   - For each line referencing an active `flash_sale_item_id`, inside `BEGIN IMMEDIATE`:
     1. Compute `held_by_others = SUM(qty)` where `flash_sale_item_id = ? AND expires_at > ? AND (? = '' OR checkout_token != ?) AND cart_token_hash != ?`. Verify `(quota_sold + held_by_others + line.qty) <= quota_total` else `409 flash_sale_quota_exhausted: ...`.
     2. Compute `customer_used = SUM(qty - released_qty)` on `commerce_flash_sale_allocations` matching `flash_sale_item_id = ? AND released_qty < qty AND ((? IS NOT NULL AND customer_id = ?) OR (? != '' AND buyer_phone_key = ?) OR (? != '' AND buyer_email IS NOT NULL AND buyer_email = ?))`, PLUS `held_same_customer = SUM(qty)` on unexpired `commerce_flash_sale_reservations` matching `customer_key = ?` and not already superseded by caller's token/cart. Verify `(customer_used + held_same_customer + line.qty) <= limit` else `422 flash_sale_customer_limit_exceeded: ...`.
     3. Atomically execute `UPDATE commerce_flash_sale_items SET quota_sold = quota_sold + ? WHERE id = ? AND quota_sold + ? <= quota_total` (`rows_affected() == 1` else `409 flash_sale_quota_exhausted: ...`).
     4. Delete caller's `commerce_flash_sale_reservations` (`checkout_token` / `cart_token_hash`) and insert `commerce_flash_sale_allocations`.
4. **Idempotent Quota Release & State Safety (`flash_sale_checkout.rs`, `orders.rs`, `orders_gateway.rs`):**
   - `release_order_flash_sale_allocations_in_tx(tx, order_id)` runs ONLY when transitioning to **`FulfillmentStatus::Cancelled`**, **`FulfillmentStatus::Returned`**, or **`PaymentStatus::Refunded`** (full refund). Releasing on `PaymentStatus::Failed` alone is intentionally NOT performed so `validate_payment_transition` `Failed -> Paid` can never resurrect an order whose quota was already re-sold to another shopper!
   - Guard `orders::transition_order_payment` (`MarkPaid` / `MarkFailed`) against `fulfillment_status IN ('cancelled', 'returned')` (matching `orders_gateway::mark_order_paid_from_gateway`) returning `409 invalid_payment_transition: ...`.
   - For each allocation on `order_id` with `released_qty < qty`: set `released_qty = qty WHERE id = ? AND released_qty < qty`, then `UPDATE commerce_flash_sale_items SET quota_sold = MAX(0, quota_sold - ?) WHERE id = ?`. Zero risk of double-decrement on repeated transitions.

---

### 2.5 Order-Driven `sold_count` State Machine & Analytics Alignment

Remove `sales_deltas` parameter and `sales_count = sales_count + ?` SQL from `recompute_product_meta_stock_in_conn` (`checkout_prep.rs#L93-L125`, updating all callers: `checkout.rs#L382`, `inventory.rs#L289`, `order_ops.rs#L333`, `product_ops.rs#L506`). Add `storage::commerce::order_accounting::sync_order_sales_count_in_tx(tx, order_id)`:

1. Queries `(payment_status, fulfillment_status, sales_counted)` from `commerce_orders WHERE id = ?`.
2. Target state: `let should_count = matches!(payment_status.as_str(), "paid" | "partially_refunded") && !matches!(fulfillment_status.as_str(), "cancelled" | "returned");`.
3. When `i64::from(should_count) != sales_counted`:
   - `UPDATE commerce_orders SET sales_counted = ? WHERE id = ? AND sales_counted = ?` (`rows_affected() == 1`).
   - Aggregate net un-restocked line quantities: `SELECT entry_id, SUM(MAX(0, qty - restocked_qty)) FROM commerce_order_items WHERE order_id = ? AND entry_id IS NOT NULL GROUP BY entry_id`.
   - Flip `0 -> 1`: add each delta to `commerce_product_meta.sales_count`; flip `1 -> 0`: subtract each delta clamped via `MAX(0, sales_count - ?)`.
4. Additionally, when `orders.rs#L304-L318` (`MarkRefunded` -> `PartiallyRefunded`) calls `restock_order_items_in_tx` on an order where `sales_counted == 1` stays `1`, invoke `adjust_sales_count_for_restock_in_tx(tx, restocked_by_entry)` so restocked units decrement `sales_count` immediately in lockstep with `restocked_qty`.
5. Invoked inside existing `BEGIN IMMEDIATE` transactions across:
   - `checkout.rs::execute_checkout` (handles `total_minor == 0` instant-paid orders; COD / pending VietQR start at `sales_counted = 0`)
   - `orders.rs::transition_order_fulfillment` & `transition_order_payment`
   - `orders_gateway.rs::mark_order_paid_from_gateway` & `update_fulfillment_from_gateway`
6. Update [`analytics.rs`](../../cms/crates/opendash-engine/src/storage/commerce/analytics.rs#L150-L161) `top_products` query to filter `o.sales_counted = 1` (and net `SUM(MAX(0, oi.qty - oi.restocked_qty))`) so Overview analytics matches product `sales_count`.

---

### 2.6 Complete API Contracts, DTOs, Guards & Status Codes

#### Public Wishlist Endpoints (`routes/commerce/public_wishlist.rs`)

- **Struct Schemas (`#[serde(deny_unknown_fields)]`):**
  - `WishlistLocaleQuery { #[serde(default)] locale: Option<String> }`
  - `WishlistDeleteQuery { #[serde(default)] variant_id: Option<i64>, #[serde(default)] locale: Option<String> }`
  - `WishlistWriteInput { entry_id: i64, #[serde(default)] variant_id: Option<i64> }`
  - `WishlistMergeInput { items: Vec<WishlistWriteInput> }`
  - `WishlistItemView { entry_id: i64, variant_id: Option<i64>, variant_title: Option<String>, sku: Option<String>, product: ProductSummaryView, added_at: String }`

| Method & Path | Exact Middleware / Guard Order | Validation, Behavior & Error Codes | `200 OK` Response (`Cache-Control: no-store`) |
| --- | --- | --- | --- |
| `GET /api/public/commerce/account/wishlist` | `ensure_commerce_active` (`404`) -> `require_customer_session` (`401`) -> `HostQuery<WishlistLocaleQuery>` | Resolves `?locale=` (fallback default locale); returns active `published`, `trashed_at IS NULL` products only (`ON DELETE CASCADE` handles purged products/variants). | `{ "items": [WishlistItemView], "total": n, "max_items": 100 }` |
| `POST /api/public/commerce/account/wishlist` | `admit_public_commerce_mutation("wishlist_write", 60, 60s)` (`404`/`503`/`403`/`429`) -> `require_customer_session_with_csrf` (`401`/`403`) -> `HostQuery` + `HostJson<WishlistWriteInput>` | Reject `entry_id <= 0` or `variant_id == Some(v) && v <= 0` (`422`); verify `e` published & non-trashed (and `v.entry_id == entry_id` when `Some(vid)`) else `404 product_not_found`; prune customer's hidden draft/trashed wishlist rows before checking active count `>= 100` -> `422 wishlist_limit_exceeded` (unless duplicate already saved); idempotent insert. | `{ "added": bool, "items": [WishlistItemView], "total": n, "max_items": 100 }` |
| `DELETE /api/public/commerce/account/wishlist/{entry_id}` | `admit_public_commerce_mutation("wishlist_write", 60, 60s)` -> `require_customer_session_with_csrf` -> `HostPath<i64>` + `HostQuery<WishlistDeleteQuery>` | Reject `entry_id <= 0` or `variant_id == Some(v) && v <= 0` (`422`). Strict matching: `variant_id: Some(vid)` deletes ONLY `AND variant_id = ?` (zero `NULL` fallback); `variant_id: None` deletes `customer_id = ? AND entry_id = ?`. Missing row returns `removed: false` cleanly. | `{ "removed": bool, "items": [WishlistItemView], "total": n, "max_items": 100 }` |
| `POST /api/public/commerce/account/wishlist/merge` | `admit_public_commerce_mutation("wishlist_merge", 20, 60s)` -> `require_customer_session_with_csrf` -> `HostQuery` + `HostJson<WishlistMergeInput>` | Reject `items.len() > 100` (`422 wishlist_merge_too_many`). Prune stale unpublished/trashed rows first; iterate input cleanly inserting unique published items up to active cap `100`; invalid/duplicate/unpublished/over-cap entries increment `skipped_count` without aborting valid login merge. | `{ "merged_count": n, "skipped_count": n, "items": [WishlistItemView], "total": n, "max_items": 100 }` |

#### Public Product Detail & Batch Hydration (`routes/commerce/public_batch.rs`)

Registered **before** `/api/public/commerce/products/{entry_id}` and `/api/public/commerce/products/{entry_id}/reviews` in `routes/commerce/mod.rs`:
- **Shared Guards:** `is_commerce_enabled` (`404 commerce_disabled`), `PublicCatalogRateLimiter` (`"commerce:public_catalog:{ip}"`, `120` / `60s`, `429 rate_limited`), `no_store_headers(None)`.
- **New Unified DTOs (in `storefront.rs` / sibling DTO helper):**
  - `ProductAttributeRow { code: String, name: String, unit: Option<String>, values: Vec<String> }` (localized attribute/value label fallback: `resolved_locale` -> default locale -> `"en"` -> raw `code`).
  - `ActiveFlashSaleVariantDto { flash_sale_id: i64, flash_sale_item_id: i64, campaign_name: String, starts_at: String, ends_at: String, regular_price_minor: i64, regular_price_formatted: String, sale_price_minor: i64, sale_price_formatted: String, quota_total: i64, quota_sold: i64, quota_remaining: i64, per_customer_limit: Option<i64> }`
  - `ProductView` additions (`#[serde(default)]` so existing JSON test fixtures stay intact): `pub sales_count: i64`, `pub regular_price_min_minor: Option<i64>`, `pub active_flash_sale: Option<ActiveFlashSaleVariantDto>`.
  - `ProductVariantView` additions (`#[serde(default)]`): `pub regular_price_minor: Option<i64>`, `pub regular_price_formatted: Option<String>`, `pub active_flash_sale: Option<ActiveFlashSaleVariantDto>`.
  - `ProductSummaryView` additions (`#[serde(default)]`): `pub regular_price_min_minor: Option<i64>`, `pub regular_price_min_formatted: Option<String>`, `pub active_flash_sale: Option<ActiveFlashSaleVariantDto>`.
  - `ProductBatchItemDto { #[serde(flatten)] pub summary: ProductSummaryView, pub default_sku: Option<String>, pub categories: Vec<ProductTermChip>, pub attributes: Vec<ProductAttributeRow>, pub options: Vec<ProductOptionView> }`.
- **Endpoints:**
  1. `GET /api/public/commerce/products/{entry_id}` (`HostPath<i64>`, `HostQuery<PublicProductDetailQuery { #[serde(default)] locale: Option<String> }>`):
     If `entry_id <= 0` return `404`; if `locale` provided validate via `resolve_requested_locale`, else look up the published non-trashed entry's own `e.locale` (so Quick View on `/en` and `/vi` routes never fails lookup). Returns `200 OK { "product": ProductView, "attributes": [ProductAttributeRow] }`, or `404` if missing/draft/trashed/locale mismatch.
  2. `GET /api/public/commerce/products/batch` (`HostQuery<PublicProductBatchQuery { ids: String, #[serde(default)] locale: Option<String> }>`):
     Rejects empty `ids`, empty comma segment (`"1,,2"`), `> 64` raw segments, non-positive integers (`<= 0`), or `> 24` deduplicated IDs with `400 invalid_batch_ids`. Preserves deduplicated ID order; silently omits missing, draft, trashed, or non-matching-locale items -> `200 OK { "items": [ProductBatchItemDto] }`.

#### Admin Flash Sale CRUD (`routes/commerce/admin_flash_sales.rs`)

- **Handlers & Guards:**
  - `GET /api/admin/commerce/flash-sales` (`require_admin`) -> `200 OK { "items": [FlashSaleSummaryDto] }`.
  - `GET /api/admin/commerce/flash-sales/{id}` (`require_admin`, `no_store_headers(Some(detail.version))`) -> `200 OK FlashSaleDetailDto` (`ETag: "v{version}"`) or `404`.
  - `POST /api/admin/commerce/flash-sales` (`AdmittedMutation` + `require_admin_with_csrf` + Safe Mode `503` + `HostJson<FlashSaleInput>`) -> `201 Created FlashSaleDetailDto` + `SiteCacheEpoch::global().bump()`.
  - `PUT /api/admin/commerce/flash-sales/{id}` (`AdmittedMutation` + `require_admin_with_csrf` + Safe Mode `503` + `resolve_cas_version(&headers, input.expected_version)` [`428`/`400`/`412`, parity with `admin_orders.rs#L29`] + `HostJson<FlashSaleInput>`) -> `200 OK FlashSaleDetailDto` (`ETag: "v{version}"`) + `SiteCacheEpoch::global().bump()`.
  - `DELETE /api/admin/commerce/flash-sales/{id}` (`AdmittedMutation` + `require_admin_with_csrf` + Safe Mode `503`) -> `204 No Content` (if zero allocation references) + `SiteCacheEpoch::global().bump()`.
- **Validation & `PUT` Reconciliation Rules:**
  - `FlashSaleInput` (`#[serde(deny_unknown_fields)]`): `name` (`1..=120`), `slug` (`valid_kebab_segment_with_limit(&slug, 80)`, `422 invalid_flash_sale_slug`, `409 duplicate_flash_sale_slug`), `starts_at` / `ends_at` (RFC3339 or `YYYY-MM-DD` parsed & truncated to fixed `%Y-%m-%dT%H:%M:%SZ`, `ends_at > starts_at` else `422 invalid_flash_sale_window`), `status` (`draft` | `active` | `ended`), `priority` (`-1000..=1000`), `expected_version: Option<i64>`, `items: Vec<FlashSaleItemInput>` (`1..=200`, distinct `variant_id`, each belonging to non-trashed `content_type_key = 'product'` else `422 invalid_flash_sale_variant`, `sale_price_minor > 0`, `quota_total` in `1..=1_000_000`, optional `per_customer_limit` in `1..=quota_total`).
  - `PUT` keys `commerce_flash_sale_items` strictly by `variant_id` inside `BEGIN IMMEDIATE` (updates surviving items in-place preserving `id` and `quota_sold`; rejects `quota_total < existing.quota_sold` with `422`; rejects removing an item that has rows in `commerce_flash_sale_allocations` with `409 flash_sale_has_allocations`; clears stale `commerce_flash_sale_reservations` on changed/removed/deactivated items cleanly).

---

### 2.7 Studio Field Sets, Core Block `core/wishlist-badge`, DOM/CSS Contracts & Caching

1. **Field Sets (`core_content_sets.rs`, `core_query_sets.rs`) & Blocks:**
   - `core/product_card_display` adds `show_wishlist`, `show_compare`, `show_quick_view`, `show_sold_count` (`FieldType::Boolean`, `default: false`).
   - `core/product_query` adds `flash_sale_only` (`FieldType::Boolean`, `default: false`, `conditions: [[{"field": "query_mode", "op": "eq", "value": "dynamic"}]]`). Mapped strictly on **`core/product-list`** (`storefront_block_collectors.rs::collect_recursive`), **NOT** `core/related-products` (`related-products/block.json` uses `core/product_target`, receiving only the 4 `core/product_card_display` toggles; composable `core/product-card` children remain out of scope).
   - `core/product-buy-box` adds `show_wishlist`, `show_compare`, `show_sold_count` (`default: false`).
   - **New Core Block `core/wishlist-badge` (`wishlist-badge/block.json`, `EXPECTED_CORE_COUNT: 99 -> 100`):**
     Schema fields (`schema_version: 1`, `id: "core/wishlist-badge"`, `title: "Wishlist Badge"`, `category: "interactive"`, `icon: "heart"`, `render: "native"`, `supports_children: false`): `label` (`"Wishlist"`), `href` (`""`, falls back to locale `Account` + `"#wishlist"`), `show_icon` (`true`), `open_drawer` (`true`), `core/box_spacing` (`omit: ["padding"]`).
     Registered in [`builtin_blocks.rs`](../../cms/crates/opendash-embedded-assets/src/builtin_blocks.rs#L13) (`89 NativeRust + 11 CompiledTemplate`), [`storage/page/read.rs`](../../cms/crates/opendash-engine/src/storage/page/read.rs#L69), [`blocks_commerce/mod.rs`](../../cms/crates/opendash-engine/src/page/blocks_commerce/mod.rs), [`blockCatalogGroups.ts`](../../cms/admin/src/studio/blockCatalogGroups.ts#L39) (`customer_account` group), [`schemas.rs`](../../cms/crates/opendash-core/src/schemas.rs), [`check-studio-blocks.py`](../../cms/scripts/check-studio-blocks.py#L22), [`core-catalog.json`](../../cms/contracts/core-catalog.json), [`studio-block-consumers.json`](../../cms/scripts/fixtures/studio-block-consumers.json) (both `core/product-list` AND `core/related-products` consumers + `core/wishlist-badge`), plus assertions updated from `99` to `100` in [`test-studio-components.mjs`](../../cms/admin/scripts/test-studio-components.mjs#L277), [`interactive_blocks_test.rs`](../../cms/crates/opendash-server/tests/builder/interactive_blocks_test.rs#L26), [`studio_template_blocks.rs`](../../cms/crates/opendash-server/tests/builder/studio_template_blocks.rs#L36), and [`s02_block_registry_tests.rs`](../../cms/crates/opendash-engine/src/storage/page/tests/s02_block_registry_tests.rs#L530).

2. **Exact HTML/DOM Attributes & `.od-product-variants-json` Contract:**
   - **Card / Buy Box triggers** (when enabled; initial `aria-pressed="false"` on SSR so HTML remains customer-agnostic/cache-safe; JS syncs state):
     - Wishlist toggle: `<button type="button" class="od-wishlist-btn" data-od-wishlist-toggle data-entry-id="{eid}" [data-variant-id="{vid}"] aria-pressed="false" aria-label="{label}">`
     - Compare toggle: `<button type="button" class="od-compare-btn" data-od-compare-toggle data-entry-id="{eid}" aria-pressed="false" aria-label="{label}">`
     - Quick View trigger: `<button type="button" class="od-quick-view-btn" data-od-quick-view="{eid}" aria-haspopup="dialog">{label}</button>`
     - Sold count badge/text: `<span class="od-sold-count" data-od-sold-count="{sales_count}">{formatted}</span>` (rendered only when `show_sold_count && sales_count > 0`).
     - Flash Sale badge on card: `<span class="od-status-badge od-badge-flash" data-od-flash-sale-badge>{campaign_name}</span>` + `<time class="od-flash-countdown" datetime="{ends_at}" data-od-countdown-end="{ends_at}" data-regular-price="{regular_price_formatted}"></time>`.
     - Flash Sale strip inside `buy_box.rs`: `<div class="od-flash-sale-strip" data-od-flash-sale-strip ...>` with `[data-od-countdown-end="{ends_at}"]` and `[data-od-flash-sale-quota]`; `.od-product-variants-json` embeds `active_flash_sale`, `regular_price_minor`, `regular_price_formatted` per variant so selecting another variant toggles/updates price, countdown, and quota live.
   - **Wishlist Badge (`wishlist_widgets.rs`):** `<button type="button" class="od-wishlist-badge ..." data-od-wishlist-badge data-od-wishlist-trigger="drawer" data-href="{href}">` (or `<a href="{href}">` when `!open_drawer`), with `<span data-od-wishlist-badge-count>0</span>`.
   - **Account Template ([`account.html`](../../cms/crates/opendash-server/src/builtin_themes/commerce/account.html)):** Add `<section id="wishlist" class="od-account-wishlist space-y-4 rounded-lg border border-od-border bg-od-surface p-5" data-od-account-wishlist>` containing `[data-od-wishlist-list]`, `[data-od-wishlist-empty]`, and `[data-od-wishlist-msg]`, populated client-side via `GET /api/public/commerce/account/wishlist` (zero SSR leakage of customer wishlist into cached HTML).
   - **Global Runtime Containers (`opendash-commerce.js` + `opendash-commerce.css`):** Singleton overlays `<dialog class="od-wishlist-drawer" data-od-wishlist-drawer>`, `<aside class="od-compare-tray" data-od-compare-tray>`, `<dialog class="od-compare-dialog" data-od-compare-dialog>`, and `<dialog class="od-quick-view-dialog" data-od-quick-view-dialog>` carry complete standalone CSS rules outside `[data-od-transaction]` (backdrop, touch-target sizes >= `40x40px`, focus outlines). Below `640px`, `.od-compare-tray` stacks cleanly above `.od-floating-cart` / `[data-od-sticky-buy-bar]` (`left: 0.75rem; right: 0.75rem`) with zero horizontal overlap on `320px–375px` viewports.

3. **Labels & Auth Hint Lifecycle:**
   - All runtime storefront labels live in [`opendash-core/src/commerce/labels.rs`](../../cms/crates/opendash-core/src/commerce/labels.rs#L120) (`commerce_shell_labels_json` powering `#od-commerce-config.labels`), adding keys for Wishlist, Compare, Quick View, Flash Sale, countdown (`{count}` templates), stock/SKU/categories, `compare_limit_reached`, `wishlist_limit_reached`, `price_changed_retry`, and `quick_view_error`. [`storefront_labels.rs`](../../cms/crates/opendash-server/src/routes/commerce/storefront_labels.rs) delegates/reuses a helper or wave-3 sub-module staying strictly `<= 600` LOC.
   - [`routes/customer_auth.rs`](../../cms/crates/opendash-server/src/routes/customer_auth.rs) sets non-HttpOnly `od_customer_logged_in=1; SameSite=Lax; Path=/` on customer login/register and clears `Max-Age=0` on logout (`me` `401` also clears JS hint). `opendash-commerce.js` checks `od_customer_logged_in` before calling `/api/public/commerce/account/wishlist` (zero anonymous `401` noise), fixes shallow `headers` merge inside `apiJson`, merges `od_wishlist_v1` via CSRF `POST /merge` ONLY clearing localStorage on `200 OK` (and capping localStorage writes at `100`), leaves `od_compare_v1` intact on logout, refreshes product/batch state when `[data-od-countdown-end]` hits `<= 0` so expired promo prices revert cleanly, and uses the refreshed cart quote + new `idempotency_key` if `409 price_changed` occurs at checkout.
   - **Caching (`shop_builder_render.rs` / `storefront_taxonomy.rs`):** Retain existing `public, no-cache` headers so `storefront_and_blocks.rs#L170` stays green, rely on `SiteCacheEpoch::global().bump()` on Admin Flash Sale `POST`/`PUT`/`DELETE`, live SSR `flash_sale_hydrate`, client countdown auto-refresh at `ends_at`, and checkout `expected_total_minor` (`409 price_changed`) across wall-clock boundaries.

---

## 3. Non-Goals

- **No server-side `commerce_compare` SQLite tables:** Comparison remains `localStorage["od_compare_v1"]`-backed (`<= 4` IDs) hydrated via read-only `GET /api/public/commerce/products/batch`.
- **No category/cart-wide automated Flash Sale overrides:** Wave 3 targets variant-level scheduled Flash Sale pricing, quota, and per-customer caps; cart-wide coupons stay on `commerce_discounts`.
- **No automatic rewriting of existing theme templates or `core/product-card` children:** Themes opt in explicitly via block props / `core/wishlist-badge`; all new card/Buy Box toggles default `false`.
- **No `core/comments` block:** Excluded by locked Owner directive.

---

## Detailed Implementation Plan

### Slice S01: Additive Migration (`0002`), V1 Conversion Alignment, Restore/Purge & Core DTOs

- **Goal:** Add `0002_commerce_wave3_wishlist_flash_sales.sql` (including `sales_counted` & net `(qty - restocked_qty)` backfill), align `v1_migration`, restore sanitization, commerce purge ordering, deleted-customer PII scrubbing, and variant-deletion Flash Sale guard, plus pure domain types (`zero jiff`) in `opendash-core`.
- **Dependencies:** None (baseline `c6ba63ed`).
- **File Ownership:**
  - `cms/migrations/0002_commerce_wave3_wishlist_flash_sales.sql` (new)
  - `cms/crates/opendash-core/src/commerce/flash_sale.rs` (new)
  - [`cms/crates/opendash-core/src/commerce/mod.rs`](../../cms/crates/opendash-core/src/commerce/mod.rs)
  - [`cms/crates/opendash-core/src/commerce/order_rules.rs`](../../cms/crates/opendash-core/src/commerce/order_rules.rs) (`canonical_phone_key`)
  - [`cms/crates/opendash-engine/src/storage/commerce/mod.rs`](../../cms/crates/opendash-engine/src/storage/commerce/mod.rs) (`sanitize_restored_commerce_in_conn`)
  - [`cms/crates/opendash-engine/src/storage/commerce/provisioning.rs`](../../cms/crates/opendash-engine/src/storage/commerce/provisioning.rs) (`purge_commerce_data`)
  - [`cms/crates/opendash-engine/src/storage/commerce/products.rs`](../../cms/crates/opendash-engine/src/storage/commerce/products.rs) (active campaign variant delete guard `409 variant_in_active_flash_sale`)
  - [`cms/crates/opendash-engine/src/storage/customers.rs`](../../cms/crates/opendash-engine/src/storage/customers.rs) (`delete_customer` scrub on `commerce_flash_sale_allocations`)
  - [`cms/crates/opendash-engine/src/storage/v1_migration/mod.rs`](../../cms/crates/opendash-engine/src/storage/v1_migration/mod.rs)
  - [`cms/crates/opendash-engine/src/storage/v1_migration/target.rs`](../../cms/crates/opendash-engine/src/storage/v1_migration/target.rs)
  - [`cms/crates/opendash-engine/src/storage/upgrade_checks.rs`](../../cms/crates/opendash-engine/src/storage/upgrade_checks.rs)
  - [`cms/scripts/rehearse-v1-migration.py`](../../cms/scripts/rehearse-v1-migration.py)
  - [`cms/crates/opendash-engine/src/storage/restore/budget_tests.rs`](../../cms/crates/opendash-engine/src/storage/restore/budget_tests.rs)
  - [`cms/crates/opendash-engine/src/storage/revisions/capture_tests.rs`](../../cms/crates/opendash-engine/src/storage/revisions/capture_tests.rs)
  - [`cms/crates/opendash-engine/src/storage/theme_tests/suite_02.rs`](../../cms/crates/opendash-engine/src/storage/theme_tests/suite_02.rs)
  - [`cms/crates/opendash-engine/src/storage/search/tests/migration_and_restore.rs`](../../cms/crates/opendash-engine/src/storage/search/tests/migration_and_restore.rs)
  - [`cms/crates/opendash-server/tests/commerce/phase3_storefront_and_upgrade.rs`](../../cms/crates/opendash-server/tests/commerce/phase3_storefront_and_upgrade.rs)
  - [`cms/crates/opendash-server/tests/content/provider_taxonomy_and_routes.rs`](../../cms/crates/opendash-server/tests/content/provider_taxonomy_and_routes.rs)
  - [`cms/crates/opendash-server/tests/ops/site_coordinator.rs`](../../cms/crates/opendash-server/tests/ops/site_coordinator.rs)
- **Acceptance Criteria:**
  - `init_db`, `baseline_0001.sqlite` upgrades, `restore::validate_restored_db_read_only`, and `check-v1-migration-profiles.py` all pass cleanly under `0002` (`<= 450` objects `< MAX_SCHEMA_OBJECTS`).
  - Purging a trashed product (`physical_delete_cleanup_in_tx`) or deleting an ended/unused variant cleanly detaches historical allocations (`ON DELETE SET NULL`), while deleting a variant in a live campaign returns `409 variant_in_active_flash_sale`.
  - `sanitize_restored_commerce_in_conn` clears `commerce_flash_sale_reservations` safely (including pre-`0002` backups); `purge_commerce_data` removes all 5 Wave 3 tables FK-safely; `delete_customer` scrubs `buyer_phone_key`/`buyer_email`.
- **Rollback:** Revert `S01` commit; untouched `0001_v1_baseline.sql` preserves pre-Wave-3 schema.

### Slice S02: Order-Driven `sold_count`, Analytics Fix & Admin Flash Sale CRUD + UI

- **Goal:** Ship `order_accounting::sync_order_sales_count_in_tx` across checkout/Admin/gateway transitions, align `analytics.rs` `top_products`, build Admin Flash Sale CRUD + CAS routes, and add Admin `#/commerce/flash-sales` Style A management UI staying under `600` LOC per file.
- **Dependencies:** `Slice S01`.
- **File Ownership:**
  - `cms/crates/opendash-engine/src/storage/commerce/order_accounting.rs` (new)
  - `cms/crates/opendash-engine/src/storage/commerce/flash_sales.rs` (new)
  - [`cms/crates/opendash-engine/src/storage/commerce/checkout.rs`](../../cms/crates/opendash-engine/src/storage/commerce/checkout.rs)
  - [`cms/crates/opendash-engine/src/storage/commerce/checkout_prep.rs`](../../cms/crates/opendash-engine/src/storage/commerce/checkout_prep.rs)
  - [`cms/crates/opendash-engine/src/storage/commerce/inventory.rs`](../../cms/crates/opendash-engine/src/storage/commerce/inventory.rs)
  - [`cms/crates/opendash-engine/src/storage/commerce/order_ops.rs`](../../cms/crates/opendash-engine/src/storage/commerce/order_ops.rs)
  - [`cms/crates/opendash-engine/src/storage/commerce/product_ops.rs`](../../cms/crates/opendash-engine/src/storage/commerce/product_ops.rs)
  - [`cms/crates/opendash-engine/src/storage/commerce/orders.rs`](../../cms/crates/opendash-engine/src/storage/commerce/orders.rs)
  - [`cms/crates/opendash-engine/src/storage/commerce/orders_gateway.rs`](../../cms/crates/opendash-engine/src/storage/commerce/orders_gateway.rs)
  - [`cms/crates/opendash-engine/src/storage/commerce/analytics.rs`](../../cms/crates/opendash-engine/src/storage/commerce/analytics.rs)
  - `cms/crates/opendash-server/src/routes/commerce/admin_flash_sales.rs` (new)
  - [`cms/crates/opendash-server/src/routes/commerce/mod.rs`](../../cms/crates/opendash-server/src/routes/commerce/mod.rs)
  - `cms/admin/src/api/commerceFlashSales.ts` (new, avoiding `commerce.ts` `592`-LOC cap)
  - `cms/admin/src/shell/commerceRoutes.ts` (new, extracted for `router.ts` `597`-LOC cap)
  - [`cms/admin/src/shell/router.ts`](../../cms/admin/src/shell/router.ts)
  - [`cms/admin/src/shell/AdminShellMenu.tsx`](../../cms/admin/src/shell/AdminShellMenu.tsx)
  - [`cms/admin/src/shell/CommerceOutlet.tsx`](../../cms/admin/src/shell/CommerceOutlet.tsx)
  - [`cms/admin/scripts/test-admin-navigation.mjs`](../../cms/admin/scripts/test-admin-navigation.mjs)
  - `cms/admin/src/features/commerce/CommerceFlashSalesPage.tsx` (new, Style A)
  - `cms/admin/src/features/commerce/FlashSaleEditorForm.tsx` (new, Style A)
  - [`cms/l10n/error_codes.json`](../../cms/l10n/error_codes.json) & [`cms/scripts/check-i18n-inventory.json`](../../cms/scripts/check-i18n-inventory.json)
- **Acceptance Criteria:**
  - Creating an unpaid COD / pending VietQR order leaves `sales_counted = 0`; marking paid flips `sales_counted` `0 -> 1`; cancelling/returning/full-refunding flips `1 -> 0` (with restock decrements on partial refunds) and blocks Admin `MarkPaid` on already cancelled/returned orders (`409`); `analytics.rs` excludes cancelled/returned orders.
  - Admin Flash Sale CRUD passes Style A lint, `If-Match`/`expected_version` CAS (`428`/`400`/`412`), `409 flash_sale_has_allocations` on item removal/delete, bumps `SiteCacheEpoch` on `POST`/`PUT`/`DELETE`, keeps all `.rs`/`.ts`/`.tsx` files `<= 600` LOC (`check-standards.py`), and passes `test-admin-navigation.mjs` + Admin `typecheck` & `build`.
- **Rollback:** Revert `S02` commit and rebuild Admin dist.

### Slice S03: Flash Sale Hydration, Facet Filtering, Atomic Checkout Reservation & Rollback

- **Goal:** Hydrate deterministic Flash Sale pricing on storefronts/carts, integrate effective promo pricing into `storefront_filters.rs` + `attribute_filters.rs`, wire `reserve_checkout_stock` + `execute_checkout` (`expected_total_minor` JSON `409 price_changed`, atomic `quota_sold` & `per_customer_limit`), and release quota idempotently on Cancel/Return/Refund.
- **Dependencies:** `Slice S02`.
- **File Ownership:**
  - `cms/crates/opendash-engine/src/storage/commerce/flash_sale_hydrate.rs` (new)
  - `cms/crates/opendash-engine/src/storage/commerce/flash_sale_checkout.rs` (new)
  - [`cms/crates/opendash-engine/src/storage/commerce/storefront.rs`](../../cms/crates/opendash-engine/src/storage/commerce/storefront.rs)
  - [`cms/crates/opendash-engine/src/storage/commerce/storefront_enrich.rs`](../../cms/crates/opendash-engine/src/storage/commerce/storefront_enrich.rs)
  - [`cms/crates/opendash-engine/src/storage/commerce/storefront_filters.rs`](../../cms/crates/opendash-engine/src/storage/commerce/storefront_filters.rs)
  - [`cms/crates/opendash-engine/src/storage/commerce/attribute_filters.rs`](../../cms/crates/opendash-engine/src/storage/commerce/attribute_filters.rs)
  - [`cms/crates/opendash-engine/src/storage/commerce/related.rs`](../../cms/crates/opendash-engine/src/storage/commerce/related.rs)
  - [`cms/crates/opendash-engine/src/storage/commerce/main_catalog_hydration.rs`](../../cms/crates/opendash-engine/src/storage/commerce/main_catalog_hydration.rs)
  - [`cms/crates/opendash-engine/src/storage/commerce/cart.rs`](../../cms/crates/opendash-engine/src/storage/commerce/cart.rs)
  - [`cms/crates/opendash-engine/src/storage/commerce/cart_cookies.rs`](../../cms/crates/opendash-engine/src/storage/commerce/cart_cookies.rs)
  - [`cms/crates/opendash-engine/src/storage/commerce/checkout.rs`](../../cms/crates/opendash-engine/src/storage/commerce/checkout.rs)
  - [`cms/crates/opendash-engine/src/storage/commerce/checkout_prep.rs`](../../cms/crates/opendash-engine/src/storage/commerce/checkout_prep.rs)
  - [`cms/crates/opendash-engine/src/storage/commerce/orders.rs`](../../cms/crates/opendash-engine/src/storage/commerce/orders.rs)
  - [`cms/crates/opendash-engine/src/storage/commerce/orders_gateway.rs`](../../cms/crates/opendash-engine/src/storage/commerce/orders_gateway.rs)
  - [`cms/crates/opendash-server/src/routes/commerce/public_checkout.rs`](../../cms/crates/opendash-server/src/routes/commerce/public_checkout.rs)
- **Acceptance Criteria:**
  - Active Flash Sales override `ProductSummaryView`, `ProductView` (with `sales_count`), `ProductVariantView`, `CartItemView`, `on_sale=1`/`min_price`/`max_price`/`price_asc`/`price_desc`, `flash_sale_only`, and checkout totals; coupons only burn `used_count` when `discount_minor > 0 || FreeShipping`.
  - Parallel checkout load against `quota_total = 2` succeeds for at most `2` units (`409 flash_sale_quota_exhausted`), `per_customer_limit` rejects bypass attempts with `422 flash_sale_customer_limit_exceeded`, `expected_total_minor` mismatch returns JSON `409 price_changed`, and Cancel/Return/Full-Refund releases `quota_sold` cleanly without allowing `Failed -> Paid` overselling.
- **Rollback:** Revert `S03` commit; standard non-campaign pricing and inventory flows stay unchanged.

### Slice S04: Hybrid Wishlist API, Customer Hint Cookie & Quick View / Batch Product JSON

- **Goal:** Ship `commerce_wishlists` storage (`100` active cap, strict `DELETE ?variant_id=`), CSRF-protected `public_wishlist.rs` registered in `PUBLIC_COMMERCE_MUTATIONS`, `od_customer_logged_in` hint cookie, and `public_batch.rs` (`GET /api/public/commerce/products/{entry_id}` & `/products/batch`).
- **Dependencies:** `Slice S03`.
- **File Ownership:**
  - `cms/crates/opendash-engine/src/storage/commerce/wishlist.rs` (new)
  - `cms/crates/opendash-server/src/routes/commerce/public_wishlist.rs` (new)
  - `cms/crates/opendash-server/src/routes/commerce/public_batch.rs` (new)
  - [`cms/crates/opendash-server/src/routes/commerce/public_catalog.rs`](../../cms/crates/opendash-server/src/routes/commerce/public_catalog.rs)
  - [`cms/crates/opendash-server/src/routes/commerce/mod.rs`](../../cms/crates/opendash-server/src/routes/commerce/mod.rs)
  - [`cms/crates/opendash-server/src/routes/customer_auth.rs`](../../cms/crates/opendash-server/src/routes/customer_auth.rs) (`od_customer_logged_in` hint cookie on login/register/logout)
  - [`cms/crates/opendash-engine/src/storage/commerce/mod.rs`](../../cms/crates/opendash-engine/src/storage/commerce/mod.rs)
  - [`cms/scripts/check-standards.py`](../../cms/scripts/check-standards.py) (`PUBLIC_COMMERCE_MUTATIONS`)
- **Acceptance Criteria:**
  - `admit_public_commerce_mutation` precedes `require_customer_session_with_csrf` on all 3 Wishlist mutations; `check-standards.py` passes cleanly; `GET`/`POST`/`DELETE`/`merge` honor `?locale=`, exclude hidden draft/trashed items from `100` count, preserve strict variant deletion, and return `Cache-Control: no-store`.
  - `/products/{entry_id}` and `/products/batch` obey `PublicCatalogRateLimiter`, resolve `?locale=` cleanly (defaulting detail lookup to the product's own locale), validate bounded batch IDs (`400`), and hide unpublished/trashed records (`404`/omission).
- **Rollback:** Revert `S04` commit and `PUBLIC_COMMERCE_MUTATIONS` entries.

### Slice S05: Field Sets, `core/wishlist-badge`, Block Renderers, L10n & Contracts

- **Goal:** Register `core/wishlist-badge` (core block `#100`), extend `core/product_card_display`, `core/product_query` (`core/product-list` only), `core/product-buy-box`, SSR renderers, [`account.html`](../../cms/crates/opendash-server/src/builtin_themes/commerce/account.html), [`labels.rs`](../../cms/crates/opendash-core/src/commerce/labels.rs), Studio fixtures, `.pot`/`.po`, and update the four `99 -> 100` tests.
- **Dependencies:** `Slice S04`.
- **File Ownership:**
  - [`cms/crates/opendash-core/src/block_schema/field_sets/core_content_sets.rs`](../../cms/crates/opendash-core/src/block_schema/field_sets/core_content_sets.rs)
  - [`cms/crates/opendash-core/src/block_schema/field_sets/core_query_sets.rs`](../../cms/crates/opendash-core/src/block_schema/field_sets/core_query_sets.rs)
  - [`cms/crates/opendash-core/src/commerce/labels.rs`](../../cms/crates/opendash-core/src/commerce/labels.rs)
  - [`cms/crates/opendash-core/src/schemas.rs`](../../cms/crates/opendash-core/src/schemas.rs)
  - `cms/crates/opendash-server/src/builtin_blocks/wishlist-badge/block.json` (new)
  - [`cms/crates/opendash-server/src/builtin_blocks/product-buy-box/block.json`](../../cms/crates/opendash-server/src/builtin_blocks/product-buy-box/block.json)
  - [`cms/crates/opendash-embedded-assets/src/builtin_blocks.rs`](../../cms/crates/opendash-embedded-assets/src/builtin_blocks.rs)
  - [`cms/crates/opendash-engine/src/storage/page/read.rs`](../../cms/crates/opendash-engine/src/storage/page/read.rs)
  - [`cms/crates/opendash-engine/src/storage/commerce/storefront_block_collectors.rs`](../../cms/crates/opendash-engine/src/storage/commerce/storefront_block_collectors.rs)
  - [`cms/crates/opendash-engine/src/page/blocks_commerce/mod.rs`](../../cms/crates/opendash-engine/src/page/blocks_commerce/mod.rs)
  - `cms/crates/opendash-engine/src/page/blocks_commerce/wishlist_widgets.rs` (new)
  - [`cms/crates/opendash-engine/src/page/blocks_commerce/product_card.rs`](../../cms/crates/opendash-engine/src/page/blocks_commerce/product_card.rs)
  - [`cms/crates/opendash-engine/src/page/blocks_commerce/product_list.rs`](../../cms/crates/opendash-engine/src/page/blocks_commerce/product_list.rs)
  - [`cms/crates/opendash-engine/src/page/blocks_commerce/buy_box.rs`](../../cms/crates/opendash-engine/src/page/blocks_commerce/buy_box.rs)
  - [`cms/crates/opendash-server/src/routes/commerce/storefront_labels.rs`](../../cms/crates/opendash-server/src/routes/commerce/storefront_labels.rs)
  - [`cms/crates/opendash-server/src/builtin_themes/commerce/account.html`](../../cms/crates/opendash-server/src/builtin_themes/commerce/account.html)
  - [`cms/admin/src/studio/blockCatalogGroups.ts`](../../cms/admin/src/studio/blockCatalogGroups.ts)
  - [`cms/scripts/check-studio-blocks.py`](../../cms/scripts/check-studio-blocks.py)
  - [`cms/admin/scripts/test-studio-components.mjs`](../../cms/admin/scripts/test-studio-components.mjs)
  - [`cms/crates/opendash-engine/src/storage/page/tests/s02_block_registry_tests.rs`](../../cms/crates/opendash-engine/src/storage/page/tests/s02_block_registry_tests.rs)
  - [`cms/crates/opendash-server/tests/builder/interactive_blocks_test.rs`](../../cms/crates/opendash-server/tests/builder/interactive_blocks_test.rs)
  - [`cms/crates/opendash-server/tests/builder/studio_template_blocks.rs`](../../cms/crates/opendash-server/tests/builder/studio_template_blocks.rs)
  - [`cms/contracts/core-catalog.json`](../../cms/contracts/core-catalog.json)
  - [`cms/scripts/fixtures/studio-block-consumers.json`](../../cms/scripts/fixtures/studio-block-consumers.json)
  - [`cms/l10n/opendash.pot`](../../cms/l10n/opendash.pot)
  - [`cms/l10n/vi.po`](../../cms/l10n/vi.po)
- **Acceptance Criteria:**
  - `theme_catalog -- --check`, `python cms/scripts/check-studio-blocks.py` (`core_count: 100`, `errors: 0`), `node --test cms/admin/scripts/test-studio-components.mjs`, `node cms/scripts/check-i18n.mjs --strict`, and `python cms/scripts/check-standards.py` all pass.
  - Default-prop `core/product-list`, `core/related-products`, and `core/product-buy-box` SSR outputs remain unchanged (`commerce_theme_baseline.py` untouched); opted-in toggles emit exact documented `data-od-*` markup and `.od-product-variants-json` campaign payloads.
- **Rollback:** Revert `S05` commit and regenerate catalog/consumer fixtures.

### Slice S06: Storefront ESM JS, Responsive CSS, Tailwind & End-to-End Verification

- **Goal:** Ship CSP-safe vanilla JS controllers, responsive non-overlapping modal/drawer/tray CSS rules, rebuilt `opendash-tailwind.css`, and full unit, integration, concurrency, CSRF, and JS DOM test coverage.
- **Dependencies:** `Slice S05`.
- **File Ownership:**
  - [`cms/crates/opendash-server/src/builtin_themes/opendash-commerce.js`](../../cms/crates/opendash-server/src/builtin_themes/opendash-commerce.js)
  - [`cms/crates/opendash-server/src/builtin_themes/opendash-commerce.css`](../../cms/crates/opendash-server/src/builtin_themes/opendash-commerce.css)
  - [`cms/crates/opendash-server/src/builtin_themes/opendash-tailwind.css`](../../cms/crates/opendash-server/src/builtin_themes/opendash-tailwind.css)
  - `cms/crates/opendash-server/tests/commerce/wave3_wishlist_flash_sales.rs` (new, declared in [`commerce.rs`](../../cms/crates/opendash-server/tests/commerce.rs))
  - [`cms/crates/opendash-server/tests/commerce.rs`](../../cms/crates/opendash-server/tests/commerce.rs)
  - [`cms/admin/scripts/test-public-commerce-js.mjs`](../../cms/admin/scripts/test-public-commerce-js.mjs)
- **Acceptance Criteria:**
  - `test-public-commerce-js.mjs` covers Wishlist guest toggle + `100`-cap + hint-gated login/register auto-merge (only clearing localStorage on `200`), Compare `4`-item limit + modal DOM rendering, Quick View variant switching + focus restoration, Flash Sale countdown expiry refresh, `409 price_changed` quote reload, and safe header merge in `apiJson`.
  - `wave3_wishlist_flash_sales.rs` proves end-to-end: `0002` backfill, concurrent Flash Sale reservation/checkout preventing oversell, `per_customer_limit` (`090...`/`+8490...`/email `OR`), `409 price_changed`, Cancel/Return/Refund quota rollback & `sales_counted` transitions, `Failed -> Paid` guard, Wishlist CSRF/origin/cap/strict-delete/merge, draft-product `404`/omission, `core/wishlist-badge`, `od_customer_logged_in` hint zero-`401` guarantee, deleted-customer PII scrub, backup restore, and commerce purge.
  - All Tier 1 checks (`run-tests.py --changed`, `check-standards.py`, `check-plans.py`, `check-studio-blocks.py`, `check-i18n.mjs --strict`, `cargo fmt --all --check`) pass cleanly.
- **Rollback:** Revert `S06` commit alongside rebuilt CSS assets.

---

### Target Files to Create / Modify

#### New Files
- `cms/migrations/0002_commerce_wave3_wishlist_flash_sales.sql` — Additive SQLite tables, `commerce_orders.sales_counted`, and paid-order `sales_count` backfill.
- `cms/crates/opendash-core/src/commerce/flash_sale.rs` — Pure Rust Flash Sale & Wishlist DTOs and bounds validators (zero `jiff`).
- `cms/crates/opendash-engine/src/storage/commerce/order_accounting.rs` — Idempotent `sync_order_sales_count_in_tx` & restock `sales_count` decrement helpers.
- `cms/crates/opendash-engine/src/storage/commerce/flash_sales.rs` — Admin Flash Sale CRUD, fixed `%Y-%m-%dT%H:%M:%SZ` formatting, CAS versioning, allocation checks.
- `cms/crates/opendash-engine/src/storage/commerce/flash_sale_hydrate.rs` — Batched active campaign hydration (`0` N+1 queries).
- `cms/crates/opendash-engine/src/storage/commerce/flash_sale_checkout.rs` — `BEGIN IMMEDIATE` reservation, `OR`-matched per-customer cap, atomic `quota_sold`, and idempotent release.
- `cms/crates/opendash-engine/src/storage/commerce/wishlist.rs` — Customer wishlist CRUD, active `100`-item cap enforcement, and atomic merge.
- `cms/crates/opendash-engine/src/page/blocks_commerce/wishlist_widgets.rs` — SSR HTML + Studio placeholder renderer for `core/wishlist-badge`.
- `cms/crates/opendash-server/src/builtin_blocks/wishlist-badge/block.json` — Built-in Core block schema `100` (`core/wishlist-badge`).
- `cms/crates/opendash-server/src/routes/commerce/admin_flash_sales.rs` — Admin CRUD handlers with `If-Match`/`ETag` & `SiteCacheEpoch::bump()`.
- `cms/crates/opendash-server/src/routes/commerce/public_wishlist.rs` — Authenticated Wishlist `GET`/`POST`/`DELETE`/`merge` handlers.
- `cms/crates/opendash-server/src/routes/commerce/public_batch.rs` — Public read-only product detail (`/{entry_id}`) and batch (`/batch?ids=...`) JSON endpoints.
- `cms/admin/src/api/commerceFlashSales.ts` & `cms/admin/src/shell/commerceRoutes.ts` — Flash Sale TS API client and extracted `#/commerce/*` routing/RBAC helpers (keeping `commerce.ts` & `router.ts` `<= 600` LOC).
- `cms/admin/src/features/commerce/CommerceFlashSalesPage.tsx` & `cms/admin/src/features/commerce/FlashSaleEditorForm.tsx` — Style A Flash Sale admin UI (`#/commerce/flash-sales`).
- `cms/crates/opendash-server/tests/commerce/wave3_wishlist_flash_sales.rs` — End-to-end Wave 3 integration, concurrency, security, migration, and lifecycle test suite.

#### Modified Files
- Core, Contracts & Scripts: [`commerce/mod.rs`](../../cms/crates/opendash-core/src/commerce/mod.rs), [`labels.rs`](../../cms/crates/opendash-core/src/commerce/labels.rs), [`order_rules.rs`](../../cms/crates/opendash-core/src/commerce/order_rules.rs), [`core_content_sets.rs`](../../cms/crates/opendash-core/src/block_schema/field_sets/core_content_sets.rs), [`core_query_sets.rs`](../../cms/crates/opendash-core/src/block_schema/field_sets/core_query_sets.rs), [`schemas.rs`](../../cms/crates/opendash-core/src/schemas.rs), [`core-catalog.json`](../../cms/contracts/core-catalog.json), [`studio-block-consumers.json`](../../cms/scripts/fixtures/studio-block-consumers.json), [`check-studio-blocks.py`](../../cms/scripts/check-studio-blocks.py), [`check-standards.py`](../../cms/scripts/check-standards.py), [`rehearse-v1-migration.py`](../../cms/scripts/rehearse-v1-migration.py), [`check-i18n-inventory.json`](../../cms/scripts/check-i18n-inventory.json), [`error_codes.json`](../../cms/l10n/error_codes.json), [`opendash.pot`](../../cms/l10n/opendash.pot), [`vi.po`](../../cms/l10n/vi.po).
- Engine: [`storage/commerce/mod.rs`](../../cms/crates/opendash-engine/src/storage/commerce/mod.rs), [`provisioning.rs`](../../cms/crates/opendash-engine/src/storage/commerce/provisioning.rs), [`products.rs`](../../cms/crates/opendash-engine/src/storage/commerce/products.rs), [`inventory.rs`](../../cms/crates/opendash-engine/src/storage/commerce/inventory.rs), [`order_ops.rs`](../../cms/crates/opendash-engine/src/storage/commerce/order_ops.rs), [`product_ops.rs`](../../cms/crates/opendash-engine/src/storage/commerce/product_ops.rs), [`analytics.rs`](../../cms/crates/opendash-engine/src/storage/commerce/analytics.rs), [`storefront.rs`](../../cms/crates/opendash-engine/src/storage/commerce/storefront.rs), [`storefront_enrich.rs`](../../cms/crates/opendash-engine/src/storage/commerce/storefront_enrich.rs), [`storefront_filters.rs`](../../cms/crates/opendash-engine/src/storage/commerce/storefront_filters.rs), [`attribute_filters.rs`](../../cms/crates/opendash-engine/src/storage/commerce/attribute_filters.rs), [`related.rs`](../../cms/crates/opendash-engine/src/storage/commerce/related.rs), [`main_catalog_hydration.rs`](../../cms/crates/opendash-engine/src/storage/commerce/main_catalog_hydration.rs), [`storefront_block_collectors.rs`](../../cms/crates/opendash-engine/src/storage/commerce/storefront_block_collectors.rs), [`cart.rs`](../../cms/crates/opendash-engine/src/storage/commerce/cart.rs), [`cart_cookies.rs`](../../cms/crates/opendash-engine/src/storage/commerce/cart_cookies.rs), [`checkout.rs`](../../cms/crates/opendash-engine/src/storage/commerce/checkout.rs), [`checkout_prep.rs`](../../cms/crates/opendash-engine/src/storage/commerce/checkout_prep.rs), [`orders.rs`](../../cms/crates/opendash-engine/src/storage/commerce/orders.rs), [`orders_gateway.rs`](../../cms/crates/opendash-engine/src/storage/commerce/orders_gateway.rs), [`customers.rs`](../../cms/crates/opendash-engine/src/storage/customers.rs), [`v1_migration/mod.rs`](../../cms/crates/opendash-engine/src/storage/v1_migration/mod.rs), [`v1_migration/target.rs`](../../cms/crates/opendash-engine/src/storage/v1_migration/target.rs), [`upgrade_checks.rs`](../../cms/crates/opendash-engine/src/storage/upgrade_checks.rs), [`storage/page/read.rs`](../../cms/crates/opendash-engine/src/storage/page/read.rs), [`blocks_commerce/mod.rs`](../../cms/crates/opendash-engine/src/page/blocks_commerce/mod.rs), [`product_card.rs`](../../cms/crates/opendash-engine/src/page/blocks_commerce/product_card.rs), [`product_list.rs`](../../cms/crates/opendash-engine/src/page/blocks_commerce/product_list.rs), [`buy_box.rs`](../../cms/crates/opendash-engine/src/page/blocks_commerce/buy_box.rs).
- Server, Admin, Assets & Tests: [`builtin_blocks.rs`](../../cms/crates/opendash-embedded-assets/src/builtin_blocks.rs), [`product-buy-box/block.json`](../../cms/crates/opendash-server/src/builtin_blocks/product-buy-box/block.json), [`routes/commerce/mod.rs`](../../cms/crates/opendash-server/src/routes/commerce/mod.rs), [`public_catalog.rs`](../../cms/crates/opendash-server/src/routes/commerce/public_catalog.rs), [`public_checkout.rs`](../../cms/crates/opendash-server/src/routes/commerce/public_checkout.rs), [`storefront_labels.rs`](../../cms/crates/opendash-server/src/routes/commerce/storefront_labels.rs), [`customer_auth.rs`](../../cms/crates/opendash-server/src/routes/customer_auth.rs), [`account.html`](../../cms/crates/opendash-server/src/builtin_themes/commerce/account.html), [`opendash-commerce.js`](../../cms/crates/opendash-server/src/builtin_themes/opendash-commerce.js), [`opendash-commerce.css`](../../cms/crates/opendash-server/src/builtin_themes/opendash-commerce.css), [`opendash-tailwind.css`](../../cms/crates/opendash-server/src/builtin_themes/opendash-tailwind.css), [`router.ts`](../../cms/admin/src/shell/router.ts), [`AdminShellMenu.tsx`](../../cms/admin/src/shell/AdminShellMenu.tsx), [`CommerceOutlet.tsx`](../../cms/admin/src/shell/CommerceOutlet.tsx), [`blockCatalogGroups.ts`](../../cms/admin/src/studio/blockCatalogGroups.ts), [`budget_tests.rs`](../../cms/crates/opendash-engine/src/storage/restore/budget_tests.rs), [`migration_and_restore.rs`](../../cms/crates/opendash-engine/src/storage/search/tests/migration_and_restore.rs), [`capture_tests.rs`](../../cms/crates/opendash-engine/src/storage/revisions/capture_tests.rs), [`suite_02.rs`](../../cms/crates/opendash-engine/src/storage/theme_tests/suite_02.rs), [`s02_block_registry_tests.rs`](../../cms/crates/opendash-engine/src/storage/page/tests/s02_block_registry_tests.rs), [`commerce.rs`](../../cms/crates/opendash-server/tests/commerce.rs), [`phase3_storefront_and_upgrade.rs`](../../cms/crates/opendash-server/tests/commerce/phase3_storefront_and_upgrade.rs), [`provider_taxonomy_and_routes.rs`](../../cms/crates/opendash-server/tests/content/provider_taxonomy_and_routes.rs), [`site_coordinator.rs`](../../cms/crates/opendash-server/tests/ops/site_coordinator.rs), [`interactive_blocks_test.rs`](../../cms/crates/opendash-server/tests/builder/interactive_blocks_test.rs), [`studio_template_blocks.rs`](../../cms/crates/opendash-server/tests/builder/studio_template_blocks.rs), [`test-studio-components.mjs`](../../cms/admin/scripts/test-studio-components.mjs), [`test-admin-navigation.mjs`](../../cms/admin/scripts/test-admin-navigation.mjs), [`test-public-commerce-js.mjs`](../../cms/admin/scripts/test-public-commerce-js.mjs).

---

### Verification Plan

| Tier & Command (Sequential Cargo Only) | Coverage | When Run |
| --- | --- | --- |
| `python cms/scripts/check-plans.py` ; `git diff --check` | Markdown links, SITEMAP registration, exact `## Detailed Implementation Plan` & slice contract rules | Before Draft approval & before PR |
| `python cms/scripts/run-tests.py --check` ; `npm --prefix cms/admin run typecheck` | Fast compile check across intermediate slices `S01`–`S05` | After intermediate slices (`S01`–`S05`) |
| `python cms/scripts/check-v1-migration-profiles.py` ; `python cms/scripts/check-standards.py` | V1 migration profile compatibility, `600`-LOC limits, Style A lint, `PUBLIC_COMMERCE_MUTATIONS` & SQL boundaries | After `S01`, `S02`, `S04`, and `S06` |
| `cargo run --locked --manifest-path cms/Cargo.toml -p opendash-core --example theme_catalog -- --check` ; `python cms/scripts/check-studio-blocks.py` ; `node --test cms/admin/scripts/test-studio-components.mjs` ; `node cms/scripts/check-i18n.mjs --strict` | `100` core blocks, `core-catalog.json` & `studio-block-consumers.json` parity, EN/VI `.po` & `error_codes.json` completeness | After `S05` & `S06` |
| `npm --prefix cms/admin run build:public-tailwind` ; `npm --prefix cms/admin run build` ; `node --test cms/admin/scripts/test-admin-navigation.mjs` | Public Tailwind CSS `< 120 KiB`, Admin dist bundle, `#/commerce/flash-sales` nav & RBAC | After `S02`, `S05`, `S06` |
| `node --test cms/admin/scripts/test-public-commerce-js.mjs` ; `cargo test --locked --manifest-path cms/Cargo.toml -p opendash-server --test commerce wave3_wishlist_flash_sales` | Client Wishlist/Compare/Quick View/Countdown JS + concurrent Flash Sale/Wishlist/sold_count/cascade tests | After `S06` |
| `python cms/scripts/run-tests.py --changed` ; `python cms/scripts/check-tier1-fast.py` ; `cargo fmt --manifest-path cms/Cargo.toml --all --check` ; `node cms/scripts/codegraph-index-docs.mjs` | Full Tier 1 checks, changed workspace tests, formatting, and doc index before PR | Final verification gate before PR |

---

## 4. Risks & Mitigations

| Risk | Likelihood | Mitigation |
| --- | --- | --- |
| Flash Sale expires or sells out while shopper is on `/checkout` | High | Require `expected_total_minor` from `opendash-commerce.js` quote (`CheckoutInput.expected_total_minor`), return JSON `409 price_changed` with refreshed cart totals, and re-fetch quote + regenerate `idempotency_key` cleanly in JS. |
| Parallel checkouts oversell `quota_total`, self-lock on `/reserve`, or bypass `per_customer_limit` | Medium | Clear holds by both `cart_token_hash` and `checkout_token`, cap Flash Sale hold TTL at `<= 120s`, verify `quota_sold` atomically in `BEGIN IMMEDIATE`, normalize `canonical_phone_key`, match `(customer_id OR phone OR email)`, and scrub PII on customer deletion. |
| `0002` migration or FK constraints break `v1_migration`, product purge, or variant edits | High | Use `ON DELETE SET NULL` on `commerce_flash_sale_allocations`, guard active-campaign variant edits in `products.rs`, update `v1_migration` single-file assumptions (`mod.rs`/`target.rs`/`rehearse-v1-migration.py`) + existing version-1 assertions in `S01`, and verify with `check-v1-migration-profiles.py` & `migration_and_restore.rs`. |
| `600`-LOC breach in `router.ts`, `api/commerce.ts`, `checkout.rs`, `storefront.rs`, or `storefront_labels.rs` | High | Extract `commerceRoutes.ts`, `commerceFlashSales.ts`, `flash_sale_checkout.rs`, `flash_sale_hydrate.rs`, `order_accounting.rs`, and keep `#od-commerce-config.labels` in `labels.rs`; gate each slice with `check-standards.py`. |
| Anonymous `401` console noise, Compare tray mobile overlap, or countdown price drift | Medium | Gate Wishlist API probes on `od_customer_logged_in` cookie hint, stack `.od-compare-tray` vertically on `< 640px` above floating/sticky bars, and re-fetch product/batch pricing when `[data-od-countdown-end]` hits `<= 0`. |

---

## 5. Reference Links

- [Theme Authoring Ergonomics, Storefront Polish & Commerce Capabilities Master Plan](theme-feedback-master-plan.md)
- [Wave 1 Detailed Design Specification (`theme-feedback-wave1`)](theme-feedback-wave1.md)
- [Wave 2 Detailed Design Specification (`theme-feedback-wave2`)](theme-feedback-wave2.md)
- [EGM Design Document Sitemap](SITEMAP.md)
- [M8 Writer & Recovery Inventory](../contracts/M8_WRITER_INVENTORY.md)
