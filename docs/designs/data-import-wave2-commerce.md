# Wave 2 Multi-Source Data Import: WooCommerce CSV & Shopee Export (`data-import-wave2-commerce`)

- **Document ID:** data-import-wave2-commerce
- **Date:** 2026-12-25
- **Author:** Orion
- **Status:** Implemented
- **Approved By:** Owner
- **Approval Evidence:** Owner approval in session chat ("duyệt", 2026-12-25)
- **Reserved Migration:** None (reuses `cms/migrations/0003_data_import_pipeline.sql`)
- **Scope:** Core, Engine, Server, Admin, Contracts, L10n
- **Goldfish Review:** Round 1 & Round 2 (`egm-structural`, `egm-design`, `egm-codebase-details`, `egm-implementation-readiness`) + Deep Codebase Audit (2026-12-25, commit `c3627317`) · baseline `c052c0ba` · Approved (0 Blockers, 0 Majors remaining); closed 7 audit loopholes (stable `"default"` `source_scope`, in-place `keep_ids` updates vs omitted protected-variant guards, multi-sheet Shopee `.xlsx` probing + dual-header/hint filtering + Excel CSV `,`/`;`/`\t` delimiter auto-detection, `sideload_images = false` network bypass + configurable `max_fetches`, comma-in-CDN-URL splitting + UTF-8 byte/char pre-normalization, parent-scoped `product_cat` matching + `commerce_digital_files` rollback guard + `Variable -> Simple` demotion, post-preflight `409 import.currency_changed` + shared `IMPORT_UPLOAD_SEMAPHORE` + cumulative `warnings_total`).

---

## Overview

[Wave 1 (`data-import-wave1-wp`)](data-import-wave1-wp.md) established OpenDash CMS's source-agnostic Data Import Pipeline ([`0003_data_import_pipeline.sql`](../../cms/migrations/0003_data_import_pipeline.sql), `storage::data_import`, DNS-pinned SSRF media sideloader, cooperative background worker, Admin API under `/api/admin/operations/imports/*`, and Admin UI at `#/tools/import`). Its `data_import_jobs.source_kind` and `data_import_source_map` tables already reserve `'woocommerce_csv'`, `'shopee_export'`, `'commerce_variant'`, and `target_variant_id`.

Wave 2 builds onto that infrastructure—with **zero new SQLite migrations** and **zero new Cargo or npm dependencies**—to deliver two commerce catalog importers:
1. **WooCommerce Product Export CSV (`woocommerce_csv`):** Official WooCommerce CSV exports (`simple`, `variable`, and `variation` products, hierarchical `Categories`, `Tags`, comma-separated image URLs, 1–3 attributes/options, SKUs, regular/sale prices, inventory status/stock, weights, descriptions, and EN/VI localized column headers).
2. **Shopee Seller Center Export (`shopee_export`):** Shopee Mass Update `.xlsx` spreadsheets and `.csv` product exports parsed in pure Rust (reusing workspace `zip = "=9.3.0"` for bounded OOXML unpacking + pure-Rust streaming XML worksheet scanner), handling multi-row headers/instructions across rows `1..=10`, variation grouping, cover/gallery/variant images, SKU/parent SKU mapping, stock, weight, and storefront currency conversion.

---

## The Problem

Shop owners migrating catalogs from WooCommerce or Shopee into OpenDash Commerce currently hit three gaps:
1. The built-in Quick CSV endpoint (`POST /api/admin/commerce/products/import`) enforces a strict 25-column internal OpenDash header (`slug`, `price_minor`, pipe-delimited slugs), holds one synchronous write transaction (`<= 4 MiB` / `2,000` rows), cannot parse `.xlsx`, cannot sideload remote CDN product images into Calendar Media (`/uploads/YYYY/MM/...`), and has no background progress tracking or rollback ledger.
2. WooCommerce exports use `"Parent > Child, Second"` hierarchies, floating-point or localized strings (`19.99`, `250.000`), separate `variable` and `variation` rows joined by `Parent` SKU or `id:<post_id>`, and external WordPress image URLs.
3. Shopee Mass Update `.xlsx` templates put technical keys (`et_title_product_id`, `ps_product_name`, `ps_sku_short`), localized EN/VI headers, and instruction rows across rows `1..=10`, store prices in storefront display units (`VND`/`USD`) rather than minor units, and split variation rows by `Product ID` / `Parent SKU`.

---

## Goals

1. Reuse [`0003_data_import_pipeline.sql`](../../cms/migrations/0003_data_import_pipeline.sql) (`data_import_jobs`, `data_import_source_map`) and `spawn_data_import_worker` cleanly without touching `Cargo.toml`, `package.json`, or adding SQL migrations.
2. Extract a shared bounded CSV scanner (`commerce/csv_scanner.rs`) and build pure-Rust Wave 2 parsers (`opendash_core::import::commerce`) for currency/weight conversion (`CurrencyConfig`), bounded `.xlsx` OOXML XML parsing (strict cell, total-bytes, element-scan, and DTD/`<!ENTITY` guards), WooCommerce CSV, and Shopee `.xlsx`/`.csv`.
3. Implement guarded `.xlsx` ZIP unpacking (`opendash_engine::data_import::xlsx_zip`) reusing [`package::open_bounded_zip`](../../cms/crates/opendash-engine/src/package.rs#L39-L55) and [`package::read_bounded_entry`](../../cms/crates/opendash-engine/src/package.rs#L85-L96) with strict ZIP entry-count (`1..=128`), decompressed XML (`<= 64 MiB`), and ratio (`<= 100x`) bounds.
4. Persist products via OpenDash Commerce helpers (`upsert_product_commerce_in_tx`, `ensure_media_active_in_tx`, `product_cat`/`product_tag`, two-step `'draft' -> 'published'`, `values_json["featured_image"]`, `sync_entry_body_refs_in_conn`, `sync_entry_field_media_refs_in_conn`, `sync_entry_search_index_in_conn`, `sync_claims_in_tx`) in `15`-product chunks protected by per-product SQLite `SAVEPOINT`s and `MutationLease` acquisition, while keeping remote image fetching outside locks via `SideloadContext`.
5. Enforce order, active checkout-reservation, and Flash Sale safety on rollback (`rollback_commerce.rs`), supporting both full product rollback and standalone `commerce_variant` cleanup added by `Upsert` re-runs, and preventing cross-product SKU failures via intra-product SKU swap pre-clearing and cross-product SKU-collision sanitization.
6. Extend `#/tools/import` with flat Style A `<AdminTabs wrap ... />` (`WordPress WXR`, `WooCommerce`, `Shopee`), `DataImportCommercePreflightPanel.tsx`, list-item `warnings_count` parity fix, and full EN/VI L10n compliance (`check-i18n.mjs --strict`).

---

## Non-Goals

- Shopify Product CSV or Universal CSV/JSON Interactive Column Mapper (deferred to Wave 3).
- Live WooCommerce REST or Shopee Open Platform OAuth API synchronization, customer/order/coupon history import, or automatic FX conversion between different currencies (prices always parse against the active store `CurrencyConfig`).
- Automatic provisioning of global `commerce_attributes` / `commerce_attribute_axes` rows (imported options map to `commerce_product_options` (`<= 3` options, `<= 30` values/option) and `commerce_variants` (`<= 100` variants/product)).

---

## Open Questions

None.

---

## Critical User Journeys (CUJs)

### CUJ-01: Import WooCommerce Products from CSV
- **Given** Commerce is enabled (`Settings → Commerce`) and Admin opens `Utilities → Data import` (`#/tools/import`), selects the **WooCommerce (.csv)** tab, selects a target locale, and uploads a WooCommerce CSV (`<= 16 MiB`).
- **When** preflight parses EN/VI headers, groups `variable` parents with `variation` rows (`Parent` SKU or `id:<post_id>`), checks global `commerce_variants.sku` and product slug collisions, and Admin confirms **Start import** with `sideload_images` and `update_inventory` toggles.
- **Then** the worker sideloads product cover (`values_json["featured_image"]`), gallery (`<= 24`), variant images, and description inline `<img>` tags via `SideloadContext`, creates `product_cat` hierarchies and `product_tag` terms, commits `15`-product chunks via per-product `SAVEPOINT`s, and displays live progress and final product/variant counts in `DataImportHistoryTable.tsx`.

### CUJ-02: Import Shopee Catalog from `.xlsx` or `.csv` Export
- **Given** a Shopee Seller Center `.xlsx` Mass Update spreadsheet or `.csv` export (`<= 16 MiB`) containing multi-row headers/instructions in rows `1..=10`, cover/item images `1..=8`, optional per-variation images, and prices in store currency (`VND`/`USD`).
- **When** Admin uploads the file on the **Shopee (.xlsx / .csv)** tab and starts the staged job.
- **Then** `.xlsx` ZIP/XML bounds prevent zip-bombs/memory amplification/XXE, Shopee header detection skips hint rows cleanly, IEEE-754 numeric cells vs localized string prices parse accurately against `CurrencyConfig`, and products + up to 2 Shopee option tiers persist idempotently into `data_import_source_map` (`entry` + `commerce_variant`).

### CUJ-03: Idempotent Re-Import, SKU Protection & Order-Safe Rollback
- **Given** previously imported Commerce jobs exist in `#/tools/import`.
- **When** Admin re-imports an updated catalog with `update_inventory = false` (or swapping/reusing SKUs) OR triggers **Rollback** on a job whose products include both unordered items and items referenced by `commerce_order_items`, `commerce_inventory_reservations`, or `commerce_flash_sale_*`.
- **Then** existing variant inventory is preserved when `update_inventory = false`, intra-product SKU swaps succeed without false `UNIQUE` failures, unordered products and newly added variants roll back cleanly (`404`, recomputed `commerce_product_meta`), and order/flash-sale-linked products are retained cleanly with explicit warnings and detached `source_map` ownership.

---

## Technical Plan (Architecture)

### 1. Persistence Schema Reuse (`cms/migrations/0003_data_import_pipeline.sql`)

No new migration is needed. Both Wave 2 sources reuse `0003`:
- `data_import_jobs`: `source_kind IN ('woocommerce_csv', 'shopee_export')`.
- `data_import_source_map`:
  - `term` (`product_cat` keyed by normalized full path `<slug1>/<slug2>` hashed via `path_sha256` if `> 255` bytes; `product_tag` keyed `product_tag:<slug>`) -> `target_term_id`.
  - `entry` (`product:<external_id>`) -> `target_entry_id`.
  - `commerce_variant` (`variant:<external_variant_key>` clamped/hashed `<= 255` bytes) -> `target_variant_id REFERENCES commerce_variants(id) ON DELETE CASCADE`.
  - `media` (`url_sha256:<64-hex>`) -> `target_media_id`.

### 2. Shared Polymorphic Contracts (`opendash-core::import` & `storage::data_import`)

To preserve **100% backward compatibility** for Wave 1 WXR callers while adding strongly typed Wave 2 state:

1. **DTO Shapes (`cms/crates/opendash-core/src/import/types.rs`, `storage/data_import/mod.rs`):**
   - Add `#[serde(default)]` variant/image counters to shared structs so older stored WXR JSON continues deserializing seamlessly:
     - `ImportProgressSnapshot`: existing fields (`phase`, `terms_done`, `terms_total`, `entries_done`, `entries_total`, `media_downloaded`, `media_reused`, `redirects_created`, `warnings_count`), where for Commerce jobs `terms_total = categories + tags` and `entries_total = products`.
     - `ImportExecutionSummary`: add `#[serde(default)] pub variants_upserted: usize` and `#[serde(default)] pub images_failed: usize`.
     - `ImportRollbackSummary`: add `#[serde(default)] pub variants_deleted: usize` and `#[serde(default)] pub variants_skipped_protected: usize`.
     - `RollbackCreatedCounts`: add `#[serde(default)] pub variants: usize`.
   - `can_rollback_state(state, counts)` in [`storage/data_import/mod.rs#L252-L255`](../../cms/crates/opendash-engine/src/storage/data_import/mod.rs#L252-L255): updated to `counts.redirects + counts.entries + counts.terms + counts.variants > 0`.
   - `DataImportListResponseDto`: add `pub commerce_enabled: bool` and `pub currency: CurrencyConfig`.
   - `DataImportJobDetailDto`:
     - `#[serde(skip_serializing_if = "Option::is_none")] pub options: Option<WxrRunOptions>` (`Some` only when `source_kind == "wordpress_wxr"`)
     - `#[serde(skip_serializing_if = "Option::is_none")] pub preflight: Option<WxrPreflightReport>` (`Some` only when `source_kind == "wordpress_wxr"`)
     - `#[serde(skip_serializing_if = "Option::is_none")] pub commerce_options: Option<CommerceRunOptions>` (`Some` only when `source_kind != "wordpress_wxr"`)
     - `#[serde(skip_serializing_if = "Option::is_none")] pub commerce_preflight: Option<CommercePreflightReport>` (`Some` only when `source_kind != "wordpress_wxr"`)
   - Fix list DTO / Admin client field-name parity cleanly: Rust `DataImportJobListItemDto` (`storage/data_import/mod.rs#L76`) already serializes `warnings_count`; update TS `DataImportJobListItemDto` (`cms/admin/src/api/dataImport.ts#L155`) and `DataImportHistoryTable.tsx#L148-L157` to read `job.warnings_count`, and add a pure `toImportListItem(detail)` adapter in `api/dataImport.ts` used by `DataImportPanel.tsx#L131,L179` when calling `setActiveJob(...)` from `DataImportJobDetailDto` (keeping `warnings_total` on `DataImportJobDetailDto` and keeping `tsc --noEmit` green).

2. **Staging / Worker Payloads (`storage/data_import/commerce_jobs.rs` & `jobs.rs`) & `S02` → `S03` Compile Bridge:**
   - Replace hardcoded `WxrPreflightReport` / `WxrRunOptions` inside shared job staging/claim helpers with tagged enums (`StagedPreflightPayload`, `JobRunOptionsPayload`), while **keeping** Wave 1's existing WXR entry points intact in `S02` (`StagedJobCreateInput`, `insert_staged_job`, `start_import_job_cas`, and 2-arg `check_wxr_preflight_eligibility(&db, &target_locale)`) delegating to the polymorphic core (since `routes/operations/data_import.rs#L173,L225,L258` does not read `detail.options`/`detail.preflight` directly, `opendash-server` compiles cleanly at `S02` Tier 0 before `S03` wires Commerce routes and `&state.coordinator` eligibility).
   - `build_detail_dto` switches on `row.source_kind.as_str()`: `"wordpress_wxr"` populates `options`/`preflight`, while `"woocommerce_csv" | "shopee_export"` deserializes `CommerceRunOptions`/`CommercePreflightReport` directly (`Err(ApiError::internal)` or explicit empty fallback only on legacy corrupted JSON) and never synthesizes fake WXR payloads on Commerce jobs. `warnings_total` in `build_detail_dto` takes the maximum across `summary.warnings_count`, `rollback_summary.warnings_count`, `progress.warnings_count`, `preflight.total_warnings` / `commerce_preflight.total_warnings`, and `warnings.len()` (and `rollback.rs` initializes `RollbackCtx.warnings_total` from `execution_summary.as_ref().map_or(0, |s| s.warnings_count).max(existing_warnings.len())` so rollback preserves cumulative warning counts).
   - `StartImportRequest` in [`routes/operations/data_import.rs`](../../cms/crates/opendash-server/src/routes/operations/data_import.rs):
     ```rust
     #[derive(Debug, Default, Deserialize)]
     #[serde(deny_unknown_fields)]
     pub struct StartImportRequest {
         pub expected_version: i64,
         #[serde(default)]
         pub options: Option<WxrRunOptions>,
         #[serde(default)]
         pub commerce_options: Option<CommerceRunOptions>,
     }
     ```
     - Reject both `options.is_some() && commerce_options.is_some()`, `commerce_options.is_some()` on a WXR job, or `options.is_some()` on a Commerce job with `422 Unprocessable Entity` (`ERR_START_OPTIONS_MISMATCH`).
     - If `options.is_none()` on WXR -> `WxrRunOptions::default()`; if `commerce_options.is_none()` on Commerce -> `CommerceRunOptions::default()`.

3. **Concrete Commerce Types (`cms/crates/opendash-core/src/import/commerce/types.rs`):**
   - `CommerceWeightUnit`: `Grams` (`"grams"`, default) | `Kilograms` (`"kilograms"`).
   - `CommerceRunOptions`: `{ conflict_mode: ImportConflictMode (default Upsert), sideload_images: bool (default true), update_inventory: bool (default true), force_draft: bool (default false), strip_shortcodes: bool (default true), default_weight_unit: CommerceWeightUnit (default Grams) }`.
   - `CommercePreflightCounts`: `{ products: usize, simple_products: usize, variable_products: usize, variants: usize, categories: usize, tags: usize, images: usize, existing_mapped_products: usize, slug_collisions: usize, trashed_slug_collisions: usize, sku_collisions: usize }`.
   - `CommercePreflightSampleItem`: `{ external_id: String, title: String, slug: String, product_kind: ProductKind, variants_count: usize, price_min_minor: i64, primary_sku: Option<String>, status: String, action: String }`.
   - `CommercePreflightReport`: `{ resolved_source_scope: String, target_locale: String, currency: CurrencyConfig, counts: CommercePreflightCounts, sample_items: Vec<CommercePreflightSampleItem>, warnings: Vec<ImportWarningItem>, total_warnings: usize }`.

### 3. Pure-Rust Parsers (`cms/crates/opendash-core/src/import/commerce/` — `<= 600` LOC each)

- **Shared RFC-4180 CSV Scanner (`commerce/csv_scanner.rs`):**
  - Moves `parse_csv_bytes` core into `parse_csv_bytes_with_bounds(raw: &[u8], bounds: CsvParseBounds)` (also updating `commerce/csv.rs#L108-L116` stale `"32 cột"` wording inside `push_cell` to report dynamic `bounds.max_cols`).
  - Existing [`commerce/csv.rs#L100`](../../cms/crates/opendash-core/src/commerce/csv.rs#L100) delegates to `4 MiB / 2,000 rows / 128 cols / 64 KiB cell` with fixed `','` delimiter untouched. Wave 2 `parse_commerce_csv_bytes` uses `16 MiB / 5,000 rows / 128 cols / 64 KiB cell`, explicitly rejects UTF-16LE/BE BOMs (`\xFF\xFE`, `\xFE\xFF`) with `CommerceParseError::CsvInvalid`, and auto-detects `','` vs `';'` vs `'\t'` on the first logical header line outside quotes (supporting localized Windows/Vietnamese Excel CSV exports).
- **`price_weight.rs`:**
  - Rejects negative numbers explicitly (`< 0` -> `None`, **never** uses [`money::clamp_i128_non_negative`](../../cms/crates/opendash-core/src/commerce/money.rs#L76-L82) which clamps negatives to `0`).
  - **`parse_xlsx_number_to_minor(raw: &str, currency: &CurrencyConfig) -> Option<i64>`** (used for Excel `t="n"` IEEE-754 numeric cells): always interprets `.` as decimal point with zero thousand separators (so `"250000.0"` in `VND` yields `250000`, never `2500000`!), rounds half-up to `currency.decimal_digits` cleanly, and rejects negatives or overflow (`i64::try_from`).
  - **`parse_localized_price_to_minor(raw: &str, currency: &CurrencyConfig) -> Option<i64>`** (used for CSV & Excel string cells): strips currency symbols (`₫`, `đ`, `$`, `VND`, `USD`, whitespace); when `currency.decimal_digits == 0` (`VND`), `"250.000"` or `"250,000"` parses as `250000` while decimals > `decimal_digits` are rejected as `None`; when `currency.decimal_digits > 0` (`USD` `2`), matches grouped thousands `^\d{1,3}([.,]\d{3})+$` vs `1..=decimal_digits` fractional tail, converting cleanly via `i128` checked arithmetic.
  - **`parse_weight_to_grams(raw: &str, default_unit: CommerceWeightUnit) -> i64`**: honors inline `kg`/`g` suffix or falls back to `default_unit`, clamping `0..=1_000_000`.
- **`xlsx_xml.rs`:**
  - Bounds: `MAX_XLSX_CELL_BYTES = 64 * 1024`, `MAX_XLSX_SHARED_STRINGS = 250_000`, `MAX_XLSX_ROWS = 5_000`, `MAX_XLSX_COLS = 128`, `MAX_XLSX_SCAN_ROWS = 20_000`, `MAX_XLSX_SCAN_CELLS = 650_000`, `MAX_XLSX_VISIBLE_SHEETS_PROBED = 8`, and strict global materialized cell ceiling **`MAX_XLSX_PARSED_CELLS_BYTES = 32 * 1024 * 1024`** across all returned `Vec<(usize, Vec<String>)>` cells (preventing OOM amplification from repeated large shared strings!).
  - Rejects non-UTF-8 or UTF-16/32 BOMs (strips UTF-8 BOM), uses a lexical state scanner rejecting any `<!` outside `<!--` comments and `<![CDATA[` (`CommerceParseError::EntityForbidden`).
  - Handles namespace-prefixed element/attribute names (`x:row`, `r:id` or any `*:id`), skips `state="hidden"` / `state="veryHidden"` sheets in `workbook.xml`, normalizes package-root-relative `/xl/...` and `..` paths in `workbook.xml.rels` strictly under `xl/`, decodes `t="s"`, `t="inlineStr"`, `t="str"`, `t="b"`, and numeric `<v>` (`is_numeric = true` flag passed through for Shopee price/ID decoding), and supports omitted cell `r` sequential columns.
  - Instead of blindly reading only visible Sheet 1 (which fails when Shopee exports put a `Hướng dẫn` / `Instructions` cover tab before `Bản mẫu` / `Template`), `xlsx_zip` + `shopee` probe visible worksheets in workbook order (up to `MAX_XLSX_VISIBLE_SHEETS_PROBED = 8`, sharing the global `64 MiB` decoded XML and `32 MiB` materialized cell budget) and select the first visible sheet whose rows `1..=10` match required Shopee headers (`Product Name` + `Price`).
- **`woocommerce.rs`:**
  - Aliased EN/VI headers including `ID`, `Type`/`Loại`, `SKU`, `Name`/`Tên`, `Published`/`Đã xuất bản`, `Short description`/`Mô tả ngắn`, `Description`/`Mô tả`, `Regular price`/`Giá thường`, `Sale price`/`Giá khuyến mãi`, `In stock?`/`Còn hàng?`, `Stock`/`Kho hàng`, `Weight (kg)`, `Weight (g)`, `Categories`/`Danh mục`, `Tags`/`Thẻ`, `Images`/`Hình ảnh`, `Parent`/`Sản phẩm cha`, `Position`/`Vị trí`, `Attribute 1..3 name`, `Attribute 1..3 value(s)`. Requires at least `Name` + pricing (`Regular price` or `Sale price`) headers (`CommerceParseError::CsvInvalid`). Honors `\,` escaped commas inside `Categories`, `Tags`, and `Attribute value(s)`.
  - Type handling: `grouped` / `external` / unknown skipped with `ignored_product_type` warning; `virtual` / `downloadable` suffixes clear `requires_shipping = false`.
  - Two-pass parent linking for `variation` rows via `Parent` matched against parent `SKU` or `id:<ID>` (supports variations appearing before or after parent rows); orphan `variation` rows without a matching parent in the file are skipped with `orphan_variation_skipped` warning. If a `variable` parent has `0` variations, coerces cleanly to `Simple` (or constructs from single attribute values if needed) with warning rather than failing validation. If an attribute list exceeds `MAX_PRODUCT_OPTIONS` (`3`), `MAX_OPTION_VALUES` (`30`), or `MAX_PRODUCT_VARIANTS` (`100`), truncates cleanly to bounds with explicit warning.
  - Pre-normalization before [`normalize_product_commerce_input`](../../cms/crates/opendash-core/src/commerce/validation.rs#L285-L456): clamps option names to `<= 64` chars (deduplicating case-insensitively), clamps option values to `<= 56` chars (with collision-safe suffix if truncated values collide, guaranteeing `"o1 / o2 / o3"` variant titles stay `<= 174 <= 180` chars), truncates SKUs on UTF-8 char boundaries to `<= 64` **bytes** (matching `validation.rs` byte check, emitting `sku_clamped`), fills fallback `"Default"` / `"Any"` for wildcard variation attributes, and skips duplicate tuples cleanly so valid products never fail `ProductCommerceInput` validation.
  - `Published`: `"1"`/`"true"` -> `"published"`, `"0"`/`"false"` -> `"draft"`, `"-1"` -> `"draft"` (hidden/draft warning).
  - `In stock?` + empty `Stock` -> `track_inventory = false, stock_qty = 0`. Numeric `Stock` -> `track_inventory = true, stock_qty = n.max(0)`. Negative prices rejected (`None` + row warning); `sale_price` only without `regular_price` sets `price_minor = sale_price, compare_at_minor = None`; `sale < regular` sets `price_minor = sale, compare_at_minor = Some(regular)`; when `sale >= regular`, sets `price_minor = regular, compare_at_minor = None`.
  - `Images`: splits URL tokens on commas/newlines/pipes **only** when the remaining trimmed segment begins with `http://` or `https://` (preserving commas inside Cloudinary/Imgix transformation URLs such as `.../w_800,c_scale/shirt.jpg`); image `[0]` becomes cover (`featured_image`), `[1..=24]` become gallery. `Description`: sanitized via [`clean_wp_html`](../../cms/crates/opendash-core/src/import/wxr_html.rs#L31-L37) when `strip_shortcodes` is enabled (preserving `<img src>` URLs for worker sideloading & rewriting).
  - External keys: `product:<id_or_slug_hash>`, `variant:<parent_ext>:<var_id_or_sku_or_opt_tuple>`.
- **`shopee.rs`:**
  - Scans rows `1..=10` to locate the real header row matching Shopee technical keys (`et_title_product_id`, `ps_product_name`, `et_title_parent_sku`, `et_title_variation_id`, `et_title_variation_name`, `ps_price`, `ps_stock`, `ps_sku_short`, `ps_item_cover_image`, `ps_item_image_1..8`, `ps_weight`, `ps_category`) OR EN/VI localized labels (`Product ID`/`Mã sản phẩm`, `Product Name`/`Tên sản phẩm`, `Product Description`/`Mô tả sản phẩm`, `Parent SKU`/`SKU sản phẩm`, `Variation Integration No.`/`Mã phân loại`, `Variation Name`/`Tên phân loại hàng`, `Variation`/`Phân loại`, `Variation1`/`Nhóm phân loại 1`, `Variation2`/`Nhóm phân loại 2`, `SKU`/`SKU phân loại`, `Price`/`Giá`, `Stock`/`Kho hàng`, `Cover image`/`Ảnh bìa`, `Item image`/`Hình ảnh sản phẩm`, `Weight`/`Cân nặng`, `Category`/`Danh mục`). When row `h` contains technical keys (`et_title_*` / `ps_*`) and row `h + 1` contains localized labels, merges unmapped columns from `h + 1` and begins data scanning after `h + 1`. Requires `Product Name` + `Price` headers (`CsvInvalid` / `XlsxInvalid`).
  - Skips only contiguous leading Shopee Mass Update instruction/template hint rows right after the header (`rows h+1..=h+5` containing template markers such as `Bắt buộc`/`Không chỉnh sửa`/`Mandatory`/`Optional`/`Ví dụ` or non-numeric hint text in `Price`); for real product rows afterwards with missing, non-numeric, or negative prices, skips the row and emits an explicit `invalid_product_price` warning rather than failing silently. Strips `.0` from numeric XML `<v>` IDs cleanly (rejecting scientific notation loss if unrepresentable).
  - Groups multi-row variations by normalized `Product ID` (fallback `Parent SKU`); splits single combined `Variation Name` on `,` / ` - ` / `/` only when separate Tier 1/2 columns are absent, applies the same pre-normalization (`<= 64`-byte SKU truncation, `<= 56`-char option value clamp, `<= 3` options, `<= 30` values/option, `<= 100` variants with warning) and deduplicates `(option1, option2, option3)` tuples cleanly. Preserves per-variant image (`Variation image` / `Ảnh phân loại`), cover (`featured_image`), and `Item image 1..8` (`gallery`).
- **Deterministic `source_scope`:** Explicit `source_scope` if supplied (`<= 255` normalized via `compact_bounded_scope`), otherwise **`"default"`** (stable across successive exports of the same store so `data_import_source_map` key `(source_kind, source_scope, target_locale, source_entity_kind, source_external_id)` preserves idempotent re-imports when product prices or stock change, and never leaks or collides across CDN hostnames like `cf.shopee.vn`; owners managing two separate shops enter an explicit custom scope such as `"shop-a"` / `"shop-b"`).

### 4. Engine Runtime, Sideloader & Storage Execution (`opendash-engine`)

- **`data_import/xlsx_zip.rs`:**
  - Limits: `MAX_XLSX_BYTES = 16 * 1024 * 1024`, `MAX_XLSX_ENTRIES = 128`, `MAX_XLSX_DECODED_BYTES = 64 * 1024 * 1024`, `MAX_XLSX_EXPANSION_RATIO = 100`.
  - Uses [`open_bounded_zip`](../../cms/crates/opendash-engine/src/package.rs#L39-L55), immediately checks `1 <= archive.len() <= MAX_XLSX_ENTRIES` + case-insensitive duplicate name rejection BEFORE iterating entries, rejects symlinks/dirs/`..`/`\`/out-of-package paths while safely permitting forward slashes inside OOXML zip paths (`xl/...`, `_rels/...`, `[Content_Types].xml`), and bounds total decompressed bytes via [`read_bounded_entry`](../../cms/crates/opendash-engine/src/package.rs#L85-L96).
- **`data_import/sideload.rs` & `storage/data_import/mod.rs`:**
  - Add `pub source_kind: String` and `pub max_fetches: usize` (defaulting to `MAX_FETCHES_PER_JOB = 2_000` for WXR and set to `MAX_COMMERCE_IMAGE_FETCHES_PER_JOB = 10_000` for Commerce instead of hitting WXR's hardcoded 2,000 limit!) to `SideloadContext`. At **both** `record_media_source_map_entry` call sites in `SideloadContext::resolve_or_sideload` (`sideload.rs#L196-L205` reuse & `#L261-L269` new upload), acquire a short `self.coordinator.admit_mutation()` lease (`503` yield + `shutdown_rx` abort) and pass `(&_lease, &self.source_kind, ...)` into [`record_media_source_map_entry`](../../cms/crates/opendash-engine/src/storage/data_import/mod.rs#L417-L440), keeping `storage/data_import/mod.rs` decoupled from `SiteCoordinator`.
  - When `allow_external_hosts == true`: allow only HTTP/HTTPS ports `80`/`443` when `!allow_loopback` (`422`/skip arbitrary ports like `:22`/`:6379`!) and add cancel-requested checks before each image download using a cancel check callback/db probe. When `options.sideload_images == false` on Commerce jobs, `commerce_worker` checks `source_map.media` for active pre-mapped media IDs locally and **skips calling network sideloading** altogether (never fetching `wp.com`/`*.wp.com`, never counting `images_failed`, and never emitting false `media_external_host_skipped` warnings).
- **`data_import/commerce_worker.rs` + `worker.rs`:**
  - [`worker.rs#L65-L184`](../../cms/crates/opendash-engine/src/data_import/worker.rs#L65-L184): Keep `resolve_staged_import_path` SHA-256 + reparse guard; route `"woocommerce_csv" | "shopee_export"` to `commerce_worker::execute_commerce_job(...)`.
  - `execute_commerce_job`: verifies live Commerce is still enabled & `'product'` CPT is active (`import.commerce_disabled`) and verifies live `CurrencyConfig` (`code`, `decimal_digits`) still matches `commerce_preflight.currency` (`import.currency_changed`, failing closed if settings changed between preflight and execution), parses CSV or `.xlsx` (probing up to `8` visible sheets via `xlsx_zip`), conditionally resolves or skips remote media via `SideloadContext` (`allow_external_hosts = true`, `max_fetches = 10_000` when `options.sideload_images == true`), maintains in-memory `sku_owner_map: HashMap<String, i64>` across chunks (`15` products/chunk), acquires short `MutationLease` (`admit_mutation`) per chunk and around `sync_permalink_claims_and_bump_cache`, yields cleanly on Maintenance (`503`) / Safe Mode between chunks, keeps terminal `finish_import_job` (`succeeded`/`failed`/`cancelled`/`interrupted`) non-blocking on maintenance so jobs never hang in `'running'`, and removes staged file on terminal transition.
- **`storage/data_import/commerce_preflight.rs` & `wxr_preflight.rs`:**
  - Shared `check_import_preflight_eligibility(db, coordinator_opt: Option<&SiteCoordinator>, target_locale, require_commerce)`: checks enabled locale + (when `require_commerce`) `is_commerce_enabled_in_conn` & `'product'` active declared in `content_types` (`409 ERR_COMMERCE_DISABLED`) **before** performing any stale-prune write transaction; acquires short `MutationLease` (when `coordinator_opt` is `Some`) around stale `> 24h` `staged` deletion and `MAX_STAGED_IMPORT_JOBS = 5` check (`check_wxr_preflight_eligibility(&db, target_locale)` delegates cleanly to it with `require_commerce = false`).
  - `analyze_commerce_preflight`: loads `ScopeSourceMap`, active/trashed `'product'` slugs, global `commerce_variants(sku -> entry_id)`, counts intra-file + DB SKU collisions cleanly, builds `CommercePreflightReport`.
- **`storage/data_import/commerce_write.rs`:**
  - Re-checks `is_commerce_enabled_in_conn` + active `'product'` CPT per chunk; resolves `actor_label` (`users.username`) for inventory ledger attribution.
  - Two-pass hierarchical `product_cat` (keyed by full path `product_cat:<path>` in `source_map`) + flat `product_tag` writer in `taxonomy_terms`: when a `product_cat` path node is not yet in `source_map.terms`, reuses an existing `taxonomy_terms` row (`kind = 'product_cat'`, `target_locale`) **only** when `parent_id == expected_parent_id` AND (`slug == base_slug || lower(name) == lower(node.name)`), and otherwise allocates a parent-isolated unique slug (`allocate_unique_term_slug`) under `expected_parent_id` so identical leaf names across branches (e.g. `"Nam > Áo"` vs `"Nữ > Áo"`) never merge or re-parent incorrectly.
  - Per-chunk transaction (`15` products) wraps **each product** in SQLite `SAVEPOINT sp_prod_{i}` (`RELEASE` on success; `ROLLBACK TO sp_prod_{i}; RELEASE` + structured warning on per-product failure). Updates in-memory `source_map`, `sku_owner_map`, and `summary` strictly **after** `RELEASE SAVEPOINT sp_prod_{i}` succeeds so a rolled-back product never poisons later products or chunks.
  - Inside each product `SAVEPOINT`:
    - On `content_mode = 'builder'` products during `Upsert`: preserve `values_json.body`, `values_json.excerpt`, `values_json.featured_image`, and `entry_builder_documents` untouched while updating `commerce_variants`/prices/stock and taxonomies; on `content_mode = 'editor'` products, set `values_json["featured_image"]` (verified active media), cleaned/media-rewritten `values_json["body"]`, `values_json["excerpt"]`, and `primary_category_term_id` (and call `sync_entry_field_media_refs_in_conn`, which only syncs `source_kind = 'field'` without touching Builder pins).
    - Before modifying existing entries, calls `capture_baseline_if_missing_in_tx` and `clear_all_entry_autosaves_in_tx`.
    - Resolves variant IDs cleanly: `source_map.variants` -> same-entry `sku` match -> single variant ID on existing `Simple` -> `(option1, option2, option3)` match on existing `Variable`.
    - **`update_inventory = false` & Omitted Protected Variants (Evaluated BEFORE SKU Pre-Clear):** Checks `commerce_attribute_axes` conflict (`product_has_attribute_axes` -> skip product commerce update) and checks only **omitted** existing variants on `entry_id` (`!keep_ids.contains(&old_id)`, i.e., variants that `upsert_product_commerce_in_tx` would delete) for protection (orders/flash sales/allocations/active reservations/digital files -> `product_variant_protected_skipped`, skipping variant update without touching SKUs). Matched variants (`keep_ids.contains(&old_id)`) update **in place** cleanly (preserving `variant_id`, orders, and Flash Sale links!) and preserve `(track_inventory, stock_qty)` when `update_inventory = false`.
    - **Intra-product SKU swaps & Cross-product collisions:** Only after passing the protection guards above, if existing kept variants' SKUs are permuted on the same `entry_id`, pre-clears `UPDATE commerce_variants SET sku = NULL WHERE entry_id = ?` inside the `SAVEPOINT` before calling [`upsert_product_commerce_in_tx`](../../cms/crates/opendash-engine/src/storage/commerce/products.rs#L172-L475); clears `sku = None` on cross-product colliding variants (emitting `sku_collision_cleared`).
    - Syncs `commerce_variant` + `entry` in `data_import_source_map`, `sync_entry_body_refs_in_conn`, `sync_entry_field_media_refs_in_conn`, `sync_entry_search_index_in_conn`, `capture_import_revisions_in_conn`, and `sync_claims_in_tx`.
- **`storage/data_import/rollback_commerce.rs`, `rollback.rs` & `source_map.rs`:**
  - Extend `ScopeSourceMap` & [`count_created_entities_for_jobs_in_conn`](../../cms/crates/opendash-engine/src/storage/data_import/source_map.rs#L199-L234) for `"commerce_variant"` (`target_variant_id`).
  - Inside `rollback.rs::record_rollback_skip`, ALWAYS detach `commerce_variant` rows (`UPDATE data_import_source_map SET created_by_job_id = NULL WHERE created_by_job_id = ? AND target_variant_id IN (SELECT id FROM commerce_variants WHERE entry_id = ?)`) whenever any `"entry"` is skipped (both WXR and Commerce skips!).
  - Product entry rollback checks (`rollback_commerce.rs`):
    - Skip & warn `rollback_product_has_orders` if `EXISTS(SELECT 1 FROM commerce_order_items WHERE entry_id = ?1 OR variant_id IN (SELECT id FROM commerce_variants WHERE entry_id = ?1))`.
    - Skip & warn `rollback_product_in_flash_sale` if `EXISTS(SELECT 1 FROM commerce_flash_sale_items fsi LEFT JOIN commerce_flash_sales fs ON fs.id = fsi.flash_sale_id WHERE (fsi.entry_id = ?1 OR fsi.variant_id IN (SELECT id FROM commerce_variants WHERE entry_id = ?1)) AND (fs.status IN ('draft', 'active') OR EXISTS(SELECT 1 FROM commerce_flash_sale_allocations a WHERE a.flash_sale_item_id = fsi.id) OR EXISTS(SELECT 1 FROM commerce_flash_sale_reservations r WHERE r.flash_sale_item_id = fsi.id AND r.expires_at > unixepoch())))`.
    - Skip & warn `rollback_product_has_active_reservations` if `EXISTS(SELECT 1 FROM commerce_inventory_reservations cir JOIN commerce_variants cv ON cv.id = cir.variant_id WHERE cv.entry_id = ?1 AND cir.expires_at > unixepoch())`.
    - Skip & warn `rollback_product_has_digital_files` if `EXISTS(SELECT 1 FROM commerce_digital_files WHERE entry_id = ?1)` (preventing `ON DELETE CASCADE` from deleting admin-uploaded `commerce_digital_blobs`).
  - **Standalone `commerce_variant` Rollback:** Runs strictly **after** the entry rollback loop finishes, querying remaining `created_by_job_id = job_id AND source_entity_kind = 'commerce_variant'` rows whose parent `entry_id` was preserved. For each candidate variant: skip & detach if `last_job_id != job_id`, parent `entry_id` has `commerce_attribute_axes`, variant is protected (orders/flash sales/allocations/reservations/digital files), or deleting leaves `0` variants on `entry_id`. After deleting safe standalone variants on an `entry_id`: if `is_default = 1` was deleted, promote the lowest `(position, id)` surviving variant to `is_default = 1`; if surviving variants all have `option1 IS NULL`, delete `commerce_product_options` rows for `entry_id`, normalize the surviving default variant (`is_default = 1`), and update `commerce_product_meta.product_kind = 'simple'`; otherwise prune `commerce_product_options.values_json` to keep only option values still referenced by surviving variants; recompute `commerce_product_meta` (`price_min_minor`, `price_max_minor`, `compare_at_min_minor`, `in_stock`, `total_stock`); increment `variants_deleted` / `variants_skipped_protected`.

### 5. HTTP API, Security & Error Catalog (`opendash-server` + `cms/l10n/`)

All `.route(...)` registrations stay inside [`routes/operations/data_import.rs`](../../cms/crates/opendash-server/src/routes/operations/data_import.rs) (keeping `check-standards.py` CSRF inventory 100% synced automatically!), sharing a single `IMPORT_UPLOAD_SEMAPHORE` (`2` permits) across WXR, WooCommerce, and Shopee preflight routes and delegating Commerce preflight handlers to `crate::routes::operations::data_import_commerce` (declared in [`routes/operations/mod.rs`](../../cms/crates/opendash-server/src/routes/operations/mod.rs)). Each handler in `data_import_commerce.rs` calls `require_admin_with_csrf(&headers, &state.db).await?` directly at top before streaming, and `sanitize_upload_filename` accepts a `default_name` per source kind (`"woocommerce-export.csv"`, `"shopee-export.xlsx"`).

| Endpoint | Method & Pre-Stream Guards | Behavior & Response |
| --- | --- | --- |
| `/api/admin/operations/imports` | `GET` (`require_admin`, `forbid_bearer_token`) | `200 OK` `{ active_job, recent_jobs, default_locale, enabled_locales, commerce_enabled, currency }` (`warnings_count` parity on items) |
| `/api/admin/operations/imports/woocommerce/preflight` | `POST` (`require_admin_with_csrf`, `forbid_bearer_token`, Safe Mode + Commerce enabled check `409`, `DefaultBodyLimit::disable()`, `16 MiB` / `413 ERR_COMMERCE_QUOTA_EXCEEDED`, `60s`, shared semaphore `2`) | Query: `target_locale`, optional `source_scope` (defaults to `"default"`). Stages `<job_id>.wc.csv`, runs preflight using server `CurrencyConfig`, returns `201 Created` `DataImportJobDetailDto` (`commerce_preflight`, `commerce_options`) |
| `/api/admin/operations/imports/shopee/preflight` | `POST` (same guards, accepts `.xlsx` & `.csv` MIME types + `application/octet-stream`, sniffs `PK\x03\x04` magic vs CSV) | Query: `target_locale`, optional `source_scope` (defaults to `"default"`). Stages `<job_id>.shopee.bin`, returns `201 Created` `DataImportJobDetailDto` (`commerce_preflight`, `commerce_options`) |
| `/api/admin/operations/imports/{id}/start` | `POST` (`require_admin_with_csrf`, `forbid_bearer_token`, `16 KiB` JSON) | Starts staged WXR or Commerce job (`options` vs `commerce_options`, rejects mismatch/both with `422 ERR_START_OPTIONS_MISMATCH`, verifies `commerce_enabled` and `CurrencyConfig` match `commerce_preflight.currency` before queueing or `409 import.currency_changed`) -> `202 Accepted` |

**Exact Error Catalog Additions (`cms/l10n/error_codes.json` `"exact"` + `opendash.pot` / `vi.po`):**

| Code ID | HTTP | VI Raw `ApiError` String | EN Translated String |
| --- | --- | --- | --- |
| `import.commerce_disabled` | `409` | `"Tính năng Thương mại điện tử đang tắt; hãy bật Commerce trước khi import sản phẩm."` | `"Commerce is currently disabled; enable Commerce before importing products."` |
| `import.currency_changed` | `409` | `"Đơn vị tiền tệ của cửa hàng đã thay đổi sau bước phân tích tệp; hãy tải lên lại tệp import."` | `"The store currency changed after preflight analysis; please re-upload the import file."` |
| `import.csv_invalid` | `422` | `"Tệp CSV sản phẩm không hợp lệ hoặc thiếu cột bắt buộc."` | `"The product CSV file is invalid or missing required columns."` |
| `import.xlsx_invalid` | `422` | `"Tệp bảng tính XLSX không hợp lệ hoặc bị hỏng."` | `"The XLSX spreadsheet file is invalid or corrupted."` |
| `import.xlsx_entity_forbidden` | `422` | `"Tệp XLSX chứa khai báo XML DTD hoặc ENTITY không được phép."` | `"The XLSX file contains forbidden XML DTD or ENTITY declarations."` |
| `import.commerce_quota_exceeded` | `413` / `422` | `"Tệp import sản phẩm vượt quá giới hạn dòng hoặc dung lượng cho phép."` | `"The product import file exceeds the maximum allowed rows or file size."` |
| `import.start_options_mismatch` | `422` | `"Tùy chọn khởi chạy không khớp với loại nguồn dữ liệu của tiến trình import."` | `"The start options do not match the source kind of this import job."` |

*(Client `api/dataImport.ts` maps `413` via `oversizeErrorMessage` for `16 MiB` upload cap, while row/item overflows > `5,000` rows / `2,500` products return `422` with the exact registered message above.)*

### 6. Admin UI Extension (`cms/admin/src/` — Strict Flat Style A v1.1)

- **`cms/admin/src/api/dataImport.ts`:** Extends types (`commerce_enabled`, `currency`, `commerce_options?`, `commerce_preflight?`, `variants_upserted`, `variants_deleted`, `variants_skipped_protected`, `warnings_count` on `DataImportJobListItemDto` + `toImportListItem(detail)` adapter), adds `MAX_COMMERCE_UPLOAD_BYTES = 16 * 1024 * 1024`, `DEFAULT_COMMERCE_RUN_OPTIONS`, `preflightWooCommerceImport`, `preflightShopeeImport`, and `startCommerceImportJob`.
- **`DataImportSourceUploader.tsx` & `DataImportPanel.tsx`:**
  - `<AdminTabs wrap idPrefix="data-import-source-tabs" testId="data-import-source-tabs" ariaLabel={__("Import source")} ... />` switching `wordpress_wxr` | `woocommerce_csv` | `shopee_export`, auto-restoring the active tab & `options`/`commerceOptions` when loading a `staged` job on mount. Leaving `Source scope` blank defaults to `"default"` for idempotent re-imports of the same store, while entering a custom scope key separates multiple distinct shops of the same platform.
  - When `woocommerce_csv` or `shopee_export` tab is active and `!commerceEnabled`, renders `AdminAlert tone="warning"` explaining Commerce is disabled with an action/link to `#/settings/commerce` and disables upload cleanly.
  - All inputs follow Style A v1.1 (`UploadFileButton`, `ADMIN_CONTROL_CLASS`, `ADMIN_CHECKBOX_CLASS`, `AdminButton`, zero nested `rounded-xl`/`bg-white shadow-*`, all UI strings wrapped in `__()`, zero raw `metadata-sink` JSX property expressions).
  - Enforces translated `16 MiB` pre-upload check on Commerce tabs; shows source-appropriate completion notice (`WooCommerce import finished successfully.` / `Shopee import finished successfully.`).
- **`DataImportCommercePreflightPanel.tsx`:** Flat `AdminSubPanel` displaying product/variant/category/tag/image counts, SKU/slug collision alerts, sample products preview table (price formatted cleanly in `currency` human units—never raw minor-unit numbers!), and `CommerceRunOptions` checkboxes + `default_weight_unit` `<select>`.
- **`DataImportHistoryTable.tsx`:** Renders source badge (`WordPress WXR` | `WooCommerce` | `Shopee`), fixes `job.warnings_count` check so the warnings inspector button works reliably across all list rows, translates Commerce warning/rollback codes cleanly, and displays `entries_skipped_protected` / variant summary counts.

---

## Alternatives Considered

| Alternative | Reason Rejected |
| --- | --- |
| Add `calamine` + `quick-xml` crates for `.xlsx` | [`cms/Cargo.toml`](../../cms/Cargo.toml) freezes crates & license manifests. Reusing `zip = "=9.3.0"` + a bounded ~300-LOC pure-Rust OOXML parser handles Shopee `.xlsx` with zero dependency churn. |
| Synchronous `POST /api/admin/commerce/products/import` | Holds a single DB write lock across all rows, lacks `.xlsx`, CDN sideloading, background progress, and rollback ledger. |
| Expose a raw XML/CSV `options` union without `source_kind` checks | Risks `unwrap_or_default()` hiding client/server contract mismatches; explicit polymorphic fields + `422` guard ensure Wave 1 WXR JSON stays untouched. |

---

## Non-Functional Requirements

1. **Security & Bounds:** Pre-stream Auth + CSRF + Bearer forbid + Safe Mode + `409 commerce_disabled`; `.xlsx` ZIP limits (`16 MiB`, `1..=128` entries, `64 MiB` decoded, `100x` ratio, traversal/symlink rejection) + XML limits (`<= 32 MiB` materialized cells, `<= 250,000` shared strings, `<= 20,000` `<row>` / `<= 650,000` `<c>`, DTD/`<!ENTITY` `422`); image sideloading restricted to `80`/`443` when external (`!allow_loopback`) with `PinnedDnsResolver`, `.no_proxy()`, cancel probes, and `MutationLease` wrapping every SQLite write.
2. **Data Integrity & Concurrency:** Chunked `15`-product commits with per-product `SAVEPOINT`s, intra-product SKU swap handling, cross-product SKU clearance, `update_inventory = false` preservation, and order/flash-sale/reservation rollback guards.
3. **Code Standards & Module Caps:** Zero SQL outside `storage/`, `require_admin_with_csrf` directly in routed handlers, every `.rs`/`.ts`/`.tsx` `<= 600` LOC (`check-standards.py`), strict Style A v1.1 responsive `390×844` UI, and `check-i18n.mjs --strict`.

---

## Detailed Implementation Plan

### Target Files to Create/Modify (`1 File per Row · Strict 1:1 Slice Symmetry`)

| File | Action | Slice | Purpose & Main Symbols |
| --- | --- | --- | --- |
| `cms/crates/opendash-core/src/commerce/csv_scanner.rs` | Create | `S01` | Shared `CsvParseBounds`, `parse_csv_bytes_with_bounds` (handles 4–16 MiB cleanly). |
| [`cms/crates/opendash-core/src/commerce/csv.rs`](../../cms/crates/opendash-core/src/commerce/csv.rs) | Modify | `S01` | Delegate `parse_csv_bytes` to `csv_scanner` (`<= 480` LOC). |
| [`cms/crates/opendash-core/src/commerce/mod.rs`](../../cms/crates/opendash-core/src/commerce/mod.rs) | Modify | `S01` | Export `pub mod csv_scanner;`. |
| [`cms/crates/opendash-core/src/import/types.rs`](../../cms/crates/opendash-core/src/import/types.rs) | Modify | `S01` | Add `#[serde(default)]` variant counters to shared summary/rollback structs. |
| [`cms/crates/opendash-core/src/import/mod.rs`](../../cms/crates/opendash-core/src/import/mod.rs) | Modify | `S01` | Export `pub mod commerce;` and `MAX_COMMERCE_*` constants. |
| `cms/crates/opendash-core/src/import/commerce/mod.rs` | Create | `S01` | Re-export Wave 2 commerce import domain modules. |
| `cms/crates/opendash-core/src/import/commerce/types.rs` | Create | `S01` | `CommerceRunOptions`, `CommercePreflightReport`, `ImportedProductRecord`, `CommerceParseError`. |
| `cms/crates/opendash-core/src/import/commerce/price_weight.rs` | Create | `S01` | `parse_xlsx_number_to_minor`, `parse_localized_price_to_minor`, `parse_weight_to_grams`. |
| `cms/crates/opendash-core/src/import/commerce/xlsx_xml.rs` | Create | `S01` | Pure-Rust OOXML parser (`32 MiB` cell cap, DTD/`<!ENTITY` guard, `.rels` path resolver). |
| `cms/crates/opendash-core/src/import/commerce/woocommerce.rs` | Create | `S01` | `parse_woocommerce_csv_bytes` (EN/VI headers, two-pass parent join, variation normalization). |
| `cms/crates/opendash-core/src/import/commerce/shopee.rs` | Create | `S01` | `parse_shopee_export_rows` (rows `1..=10` header scan, Shopee variations, hint filtering). |
| `cms/crates/opendash-core/src/import/commerce/tests.rs` | Create | `S01` | Unit tests for WooCommerce CSV & Shopee XLSX/CSV parsers. |
| `cms/crates/opendash-engine/src/data_import/xlsx_zip.rs` | Create | `S02` | Guarded ZIP/OOXML extractor reusing `package::open_bounded_zip` & `read_bounded_entry`. |
| `cms/crates/opendash-engine/src/data_import/commerce_worker.rs` | Create | `S02` | `execute_commerce_job`, image sideload collection, chunk loop + `sku_owner_map`. |
| [`cms/crates/opendash-engine/src/data_import/mod.rs`](../../cms/crates/opendash-engine/src/data_import/mod.rs) | Modify | `S02` | Export `xlsx_zip` and `commerce_worker`. |
| [`cms/crates/opendash-engine/src/data_import/sideload.rs`](../../cms/crates/opendash-engine/src/data_import/sideload.rs) | Modify | `S02` | Add `source_kind`, port `80/443` guard, cancel checks, and `MutationLease`-safe source map writes. |
| [`cms/crates/opendash-engine/src/data_import/worker.rs`](../../cms/crates/opendash-engine/src/data_import/worker.rs) | Modify | `S02` | Dispatch `wordpress_wxr` vs `woocommerce_csv` / `shopee_export` and guard final claim sync (`<= 580` LOC). |
| [`cms/crates/opendash-engine/src/data_import/tests.rs`](../../cms/crates/opendash-engine/src/data_import/tests.rs) | Modify | `S02` | Update `SideloadContext` & `StagedJobCreateInput` initializers cleanly (`<= 565` LOC). |
| `cms/crates/opendash-engine/src/data_import/commerce_tests.rs` | Create | `S02` | Engine integration tests (`.xlsx` bombs/XXE, `update_inventory = false`, SKU swaps/collisions, order/flash-sale rollback). |
| `cms/crates/opendash-engine/src/storage/data_import/commerce_jobs.rs` | Create | `S02` | Polymorphic `insert_staged_commerce_job`, `start_commerce_import_job_cas`, Commerce DTO deserialization. |
| `cms/crates/opendash-engine/src/storage/data_import/commerce_preflight.rs` | Create | `S02` | `check_import_preflight_eligibility`, `analyze_commerce_preflight`. |
| `cms/crates/opendash-engine/src/storage/data_import/commerce_write.rs` | Create | `S02` | `insert_commerce_terms_chunk_in_tx`, `upsert_commerce_product_chunk_in_tx` (`SAVEPOINT`s, SKU swap/clear, builder preservation). |
| `cms/crates/opendash-engine/src/storage/data_import/rollback_commerce.rs` | Create | `S02` | Order/Flash Sale/Reservation product rollback guards & standalone `commerce_variant` rollback + meta recompute. |
| [`cms/crates/opendash-engine/src/storage/data_import/mod.rs`](../../cms/crates/opendash-engine/src/storage/data_import/mod.rs) | Modify | `S02` | Export Commerce modules, extend DTOs (`commerce_enabled`, `currency`, `commerce_preflight`), `MutationLease` on `record_media_source_map_entry`, add `ERR_COMMERCE_*`. |
| [`cms/crates/opendash-engine/src/storage/data_import/jobs.rs`](../../cms/crates/opendash-engine/src/storage/data_import/jobs.rs) | Modify | `S02` | Polymorphic staging/claim dispatch cleanly delegating Commerce cases (`<= 580` LOC). |
| [`cms/crates/opendash-engine/src/storage/data_import/source_map.rs`](../../cms/crates/opendash-engine/src/storage/data_import/source_map.rs) | Modify | `S02` | Support `commerce_variant` (`target_variant_id`) in `ScopeSourceMap`, upsert, and counts. |
| [`cms/crates/opendash-engine/src/storage/data_import/wxr_preflight.rs`](../../cms/crates/opendash-engine/src/storage/data_import/wxr_preflight.rs) | Modify | `S02` | Delegate preflight eligibility to shared helper (`<= 195` LOC). |
| [`cms/crates/opendash-engine/src/storage/data_import/rollback.rs`](../../cms/crates/opendash-engine/src/storage/data_import/rollback.rs) | Modify | `S02` | Detach `commerce_variant` rows in `record_rollback_skip`, integrate `rollback_commerce` (`<= 565` LOC). |
| `cms/crates/opendash-server/src/routes/operations/data_import_commerce.rs` | Create | `S03` | Handlers for `preflight_woocommerce`, `preflight_shopee` (direct `require_admin_with_csrf`), Commerce upload/error helpers. |
| [`cms/crates/opendash-server/src/routes/operations/mod.rs`](../../cms/crates/opendash-server/src/routes/operations/mod.rs) | Modify | `S03` | Declare `pub(crate) mod data_import_commerce;`. |
| [`cms/crates/opendash-server/src/routes/operations/data_import.rs`](../../cms/crates/opendash-server/src/routes/operations/data_import.rs) | Modify | `S03` | Mount WooCommerce/Shopee preflight routes, polymorphic `start_import`, `list_imports` (`<= 540` LOC). |
| `cms/crates/opendash-server/tests/ops/data_import_commerce.rs` | Create | `S03` | HTTP & live binary integration tests (`409` disabled, `.xlsx` XXE, Woo/Shopee -> `/shop` -> rollback). |
| [`cms/crates/opendash-server/tests/ops.rs`](../../cms/crates/opendash-server/tests/ops.rs) | Modify | `S03` | Register `#[path = "ops/data_import_commerce.rs"] mod data_import_commerce;`. |
| [`cms/l10n/error_codes.json`](../../cms/l10n/error_codes.json) | Modify | `S03` | Add 7 `import.*` exact error tuples. |
| [`cms/crates/opendash-core/README.md`](../../cms/crates/opendash-core/README.md) | Modify | `S03` | Document `import::commerce` and `commerce::csv_scanner`. |
| [`cms/crates/opendash-engine/src/storage/README.md`](../../cms/crates/opendash-engine/src/storage/README.md) | Modify | `S03` | Document Wave 2 `storage::data_import::commerce_*` & `rollback_commerce`. |
| [`docs/contracts/CORE_FOUNDATION.md`](../contracts/CORE_FOUNDATION.md) | Modify | `S03` | Note Wave 2 Commerce Data Import support under Data Import boundary. |
| [`docs/contracts/M8_WRITER_INVENTORY.md`](../contracts/M8_WRITER_INVENTORY.md) | Modify | `S03` | Register `preflight_woocommerce`, `preflight_shopee`, and `commerce_write` writer paths. |
| [`cms/admin/src/api/dataImport.ts`](../../cms/admin/src/api/dataImport.ts) | Modify | `S04` | Commerce DTOs, `warnings_count` parity fix, `DEFAULT_COMMERCE_RUN_OPTIONS`, API calls (`<= 430` LOC). |
| `cms/admin/src/features/operations/DataImportSourceUploader.tsx` | Create | `S04` | Style A `<AdminTabs wrap idPrefix="data-import-source-tabs" testId="data-import-source-tabs" ariaLabel=... />` + locale/scope/upload controls + Commerce-disabled alert. |
| `cms/admin/src/features/operations/DataImportCommercePreflightPanel.tsx` | Create | `S04` | Flat `AdminSubPanel` Commerce preflight counts, SKU/slug collision alerts, currency-formatted sample table, options. |
| [`cms/admin/src/features/operations/DataImportPanel.tsx`](../../cms/admin/src/features/operations/DataImportPanel.tsx) | Modify | `S04` | Mount `DataImportSourceUploader`, staged-job source tab restore, polymorphic preflight/start dispatch (`<= 460` LOC). |
| [`cms/admin/src/features/operations/DataImportHistoryTable.tsx`](../../cms/admin/src/features/operations/DataImportHistoryTable.tsx) | Modify | `S04` | Source badge, `warnings_count` fix, Commerce summary & warning/rollback translations (`<= 280` LOC). |
| [`cms/admin/scripts/test-data-import-ui.mjs`](../../cms/admin/scripts/test-data-import-ui.mjs) | Modify | `S04` | Unit tests for WooCommerce/Shopee preflight/start payloads, badges, warnings, `warnings_count`. |
| [`cms/l10n/opendash.pot`](../../cms/l10n/opendash.pot) | Modify | `S04` | Add all Wave 2 Admin UI `msgid` keys. |
| [`cms/l10n/vi.po`](../../cms/l10n/vi.po) | Modify | `S04` | Add accurate Vietnamese `msgstr` translations. |
| `cms/scripts/e2e/admin/data_import_commerce_e2e.py` | Create | `S04` | Playwright Chrome E2E on live server (Commerce enabled + mock image CDN -> WooCommerce CSV + Shopee XLSX import -> `/shop` variant/gallery check -> rollback). |
| [`cms/admin/src/api/README.md`](../../cms/admin/src/api/README.md) | Modify | `S04` | Add Wave 2 `dataImport.ts` endpoints (`preflightWooCommerceImport`, `preflightShopeeImport`, `startCommerceImportJob`). |
| [`cms/scripts/e2e/README.md`](../../cms/scripts/e2e/README.md) | Modify | `S04` | Update `admin/` E2E file count (`22` -> `23`). |

---

### Slice S01 — Pure-Rust Commerce Parsers (`opendash-core::import::commerce`)

- **Goal:** Extract bounded shared CSV scanner, add currency/weight parsing, bounded `.xlsx` XML parser, WooCommerce CSV parser, and Shopee `.xlsx`/`.csv` parser cleanly in pure Rust.
- **Dependencies:** None (baseline `main@c052c0ba`).
- **File Ownership:**
  - `cms/crates/opendash-core/src/commerce/csv_scanner.rs`
  - `cms/crates/opendash-core/src/commerce/csv.rs`
  - `cms/crates/opendash-core/src/commerce/mod.rs`
  - `cms/crates/opendash-core/src/import/types.rs`
  - `cms/crates/opendash-core/src/import/mod.rs`
  - `cms/crates/opendash-core/src/import/commerce/mod.rs`
  - `cms/crates/opendash-core/src/import/commerce/types.rs`
  - `cms/crates/opendash-core/src/import/commerce/price_weight.rs`
  - `cms/crates/opendash-core/src/import/commerce/xlsx_xml.rs`
  - `cms/crates/opendash-core/src/import/commerce/woocommerce.rs`
  - `cms/crates/opendash-core/src/import/commerce/shopee.rs`
  - `cms/crates/opendash-core/src/import/commerce/tests.rs`
- **Acceptance Criteria:**
  - Existing `commerce::csv::parse_csv_bytes` unit tests stay 100% green (`<= 4 MiB / 2,000` rows, `','` only, accurate dynamic column limit message); `parse_commerce_csv_bytes` handles `,`/`;`/`\t` auto-detection and rejects UTF-16 BOMs.
  - Unit tests cover negative price rejection, `VND` `"250.000"` vs Excel `t="n"` `"250000.0"`, `USD` `"19.99"`/`"19,99"`, `.xlsx` sharedString + inlineStr + multi-sheet workbook probing + DTD rejection + `32 MiB` cell cap, WooCommerce EN/VI `Categories` + comma-in-URL preservation + `<= 64`-byte SKU truncation + two-pass `variable`/`variation` + orphan variation skip, and Shopee rows `1..=10` header scan + dual EN/VI header merge + leading hint skip vs late invalid price warning + numeric ID handling.
  - All modified/new files `<= 600` LOC; Tier 0 (`python3 cms/scripts/run-tests.py --check`) passes.
- **Rollback:** Revert `S01` commit cleanly.

### Slice S02 — Engine ZIP Reader, Storage Preflight/Writes & Rollback (`opendash-engine`)

- **Goal:** Build safe `.xlsx` ZIP extraction (`xlsx_zip.rs`), `commerce_worker.rs`, `storage::data_import::{commerce_jobs, commerce_preflight, commerce_write, rollback_commerce}`, `MutationLease`-safe sideload/eligibility writes, and `data_import/commerce_tests.rs`.
- **Dependencies:** `Slice S01`.
- **File Ownership:**
  - `cms/crates/opendash-engine/src/data_import/xlsx_zip.rs`
  - `cms/crates/opendash-engine/src/data_import/commerce_worker.rs`
  - `cms/crates/opendash-engine/src/data_import/mod.rs`
  - `cms/crates/opendash-engine/src/data_import/sideload.rs`
  - `cms/crates/opendash-engine/src/data_import/worker.rs`
  - `cms/crates/opendash-engine/src/data_import/tests.rs`
  - `cms/crates/opendash-engine/src/data_import/commerce_tests.rs`
  - `cms/crates/opendash-engine/src/storage/data_import/commerce_jobs.rs`
  - `cms/crates/opendash-engine/src/storage/data_import/commerce_preflight.rs`
  - `cms/crates/opendash-engine/src/storage/data_import/commerce_write.rs`
  - `cms/crates/opendash-engine/src/storage/data_import/rollback_commerce.rs`
  - `cms/crates/opendash-engine/src/storage/data_import/mod.rs`
  - `cms/crates/opendash-engine/src/storage/data_import/jobs.rs`
  - `cms/crates/opendash-engine/src/storage/data_import/source_map.rs`
  - `cms/crates/opendash-engine/src/storage/data_import/wxr_preflight.rs`
  - `cms/crates/opendash-engine/src/storage/data_import/rollback.rs`
- **Acceptance Criteria:**
  - `commerce_tests.rs` (inline `#[cfg(test)]` / storage test helpers compliant with `check-standards.py`) verifies: `.xlsx` zip bomb/entry cap/traversal rejection, `409 commerce_disabled`, `409 currency_changed`, `SAVEPOINT` per-product failure isolation, intra-product SKU swap, cross-product SKU clearance, `update_inventory = false` preservation, builder product metadata preservation, same-leaf multi-branch `product_cat` isolation (`"Nam > Áo"` vs `"Nữ > Áo"`), order/flash-sale/reservation/digital-files protected rollback, and standalone `commerce_variant` rollback (`Variable -> Simple` demotion & `commerce_product_meta` recomputation).
  - Existing Wave 1 `data_import::tests` stay 100% green.
  - All files `<= 600` LOC; Tier 0 (`python3 cms/scripts/run-tests.py --check`) passes.
- **Rollback:** Revert `S02` commit.

### Slice S03 — HTTP API Routes, L10n, Contracts & Server Integration Tests (`opendash-server`)

- **Goal:** Expose `/woocommerce/preflight`, `/shopee/preflight` (direct `require_admin_with_csrf`), polymorphic `start_import`, `commerce_enabled` + `currency` in `list_imports`, register all `7` new `import.*` exact error tuples in `cms/l10n/error_codes.json`, sync docs/contracts, and add live binary integration tests.
- **Dependencies:** `Slice S02`.
- **File Ownership:**
  - `cms/crates/opendash-server/src/routes/operations/data_import_commerce.rs`
  - `cms/crates/opendash-server/src/routes/operations/mod.rs`
  - `cms/crates/opendash-server/src/routes/operations/data_import.rs`
  - `cms/crates/opendash-server/tests/ops/data_import_commerce.rs`
  - `cms/crates/opendash-server/tests/ops.rs`
  - `cms/l10n/error_codes.json`
  - `cms/crates/opendash-core/README.md`
  - `cms/crates/opendash-engine/src/storage/README.md`
  - `docs/contracts/CORE_FOUNDATION.md`
  - `docs/contracts/M8_WRITER_INVENTORY.md`
- **Acceptance Criteria:**
  - All `8` routes in `data_import.rs` (`6` CSRF-protected `POST` + `2` `GET`) verified via `check-standards.py` CSRF/SQL/LOC checks; Wave 1 `ops::data_import_wxr` tests pass unchanged alongside `ops::data_import_commerce`.
  - Tier 0 (`python3 cms/scripts/run-tests.py --check`) passes cleanly.
- **Rollback:** Revert `S03` commit.

### Slice S04 — Multi-Source Admin UI (`#/tools/import`), Tests & Live Chrome E2E

- **Goal:** Extend `api/dataImport.ts` (including `warnings_count` parity fix), extract `DataImportSourceUploader.tsx`, add `DataImportCommercePreflightPanel.tsx`, update `DataImportPanel.tsx` and `DataImportHistoryTable.tsx` (`<= 600` LOC each), add unit tests + live Playwright Chrome E2E, sync READMEs, and execute Tier-1 + `/egm-drift-report`.
- **Dependencies:** `Slice S03`.
- **File Ownership:**
  - `cms/admin/src/api/dataImport.ts`
  - `cms/admin/src/features/operations/DataImportSourceUploader.tsx`
  - `cms/admin/src/features/operations/DataImportCommercePreflightPanel.tsx`
  - `cms/admin/src/features/operations/DataImportPanel.tsx`
  - `cms/admin/src/features/operations/DataImportHistoryTable.tsx`
  - `cms/admin/scripts/test-data-import-ui.mjs`
  - `cms/l10n/opendash.pot`
  - `cms/l10n/vi.po`
  - `cms/scripts/e2e/admin/data_import_commerce_e2e.py`
  - `cms/admin/src/api/README.md`
  - `cms/scripts/e2e/README.md`
- **Acceptance Criteria:**
  - Passes Style A lint (`check_admin_style_a.py`), `npm --prefix cms/admin run typecheck`, `npm --prefix cms/admin run test`, `npm --prefix cms/admin run build`, `<= 600` LOC per file, `check-i18n.mjs --strict`, and `run-e2e.py --check-imports`.
  - After one `git fetch origin main && git merge origin/main`, final Tier-1 verification passes completely (`check-tier1-fast.py`, `run-tests.py --changed`, `data_import_wxr`, `data_import_commerce`, `/egm-drift-report`).
- **Rollback:** Revert `S04` commit and rebuild `cms/admin/dist/`.

---

### Verification Plan

- **Tier 0 between intermediate Slices (`S01..S03`):** `python3 cms/scripts/run-tests.py --check` (+ `npm --prefix cms/admin run typecheck` when touching `cms/admin/`).
- **Single Tier 1 Verification Batch at End of Step 5 (after syncing `origin/main` once):**
  1. `npm --prefix cms/admin run typecheck && npm --prefix cms/admin run build`
  2. `python3 cms/scripts/check-tier1-fast.py` (all 19 gates: `check-standards.py`, Style A lint, `check-plans.py`, `.agents/scripts/check-agent-artifacts.py`, Admin unit suites including `test-data-import-ui.mjs`, `cargo fmt --all --check`, `check-i18n.mjs --strict`, `git diff --check`)
  3. `python3 cms/scripts/run-tests.py --changed` (covers `opendash-core::import`, `opendash-core::commerce::csv`, `opendash-engine::data_import`, `ops::data_import_wxr`, `ops::data_import_commerce`)
  4. `cargo build --manifest-path cms/Cargo.toml --locked -p opendash-server && python3 cms/scripts/run-e2e.py --suite data_import_commerce --binary cms/target/debug/opendash && python3 cms/scripts/run-e2e.py --suite data_import_wxr --binary cms/target/debug/opendash`
  5. `python3 cms/scripts/run-e2e.py --check-imports`
  6. `/egm-drift-report` confirming exact file/contract alignment before opening 1 Feature PR.
