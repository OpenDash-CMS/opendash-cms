# Wave 3 Ultra-Lean Data Import: Shopify Product CSV (`data-import-wave3-shopify`)

- **Document ID:** data-import-wave3-shopify
- **Date:** 2026-12-25
- **Author:** Orion
- **Status:** Implemented
- **Approved By:** Owner
- **Approval Evidence:** Owner approval in session chat ("duyệt", 2026-12-25)
- **Reserved Migration:** None (reuses [`cms/migrations/0003_data_import_pipeline.sql`](../../cms/migrations/0003_data_import_pipeline.sql))
- **Scope:** Core, Engine, Server, Admin, Contracts, L10n
- **Goldfish Review:** Round 1 (`egm-codebase-details`, `egm-implementation-readiness`, `egm-structural`) · 2026-12-25 · baseline `bd7b44e8` · Resolved cleanly (0 Blockers, 0 Majors remaining: switched `excerpt` to `String::new()`, specified exact `is_image_only_row`/`primary_row`/`variants.is_empty()`/`active_axes` compaction & SKU-disambiguated `"Variant"` synthesis, split core unit tests into `shopify_tests.rs` `<= 450` LOC, registered HTTP `415` in `cms/l10n/error_codes.json`, added `timeout_msg` arm & `product.weight_grams` derivation, and added explicit `data_import::` verification).

---

## Overview

[Wave 1 (`data-import-wave1-wp`)](data-import-wave1-wp.md) and [Wave 2 (`data-import-wave2-commerce`)](data-import-wave2-commerce.md) built OpenDash CMS's background Data Import Pipeline (`0003_data_import_pipeline.sql`), DNS-pinned SSRF media sideloader, Commerce chunked writer (`SAVEPOINT`s, SKU swap protection, `update_inventory = false`, Builder preservation), order/flash-sale-safe rollback, and the `#/tools/import` Style A UI for **WordPress WXR**, **WooCommerce CSV**, and **Shopee `.xlsx`/`.csv`**. Both [`ImportSourceKind::ShopifyCsv`](../../cms/crates/opendash-core/src/import/types.rs#L22-L50) (`"shopify_csv"`) and the TypeScript enum variant in [`cms/admin/src/api/dataImport.ts`](../../cms/admin/src/api/dataImport.ts#L6-L11) were already reserved in Wave 1/Wave 2.

Following Owner scoping on **2026-12-25** (choosing **Option 2 — Ultra-Lean Shopify Product CSV** to avoid ETL bloat), Wave 3 delivers **Shopify Product CSV (`shopify_csv`)** as the third and final Commerce platform source alongside WooCommerce and Shopee—while intentionally cutting the originally discussed Universal CSV/JSON Interactive Column Mapper (`universal_csv`). Wave 3 requires **zero SQLite migrations**, **zero new Cargo/npm crates**, and **zero modifications** to [`commerce_worker.rs`](../../cms/crates/opendash-engine/src/data_import/commerce_worker.rs), [`commerce_write.rs`](../../cms/crates/opendash-engine/src/storage/data_import/commerce_write.rs), [`commerce_preflight.rs`](../../cms/crates/opendash-engine/src/storage/data_import/commerce_preflight.rs), or [`rollback_commerce.rs`](../../cms/crates/opendash-engine/src/storage/data_import/rollback_commerce.rs).

---

## The Problem

Merchants migrating online storefronts from Shopify to OpenDash Commerce currently face three practical obstacles when importing Shopify's standard **Products CSV** export (`Products -> Export`):

1. **Multi-row Handle grouping & Image-only rows:** Shopify exports split one product across multiple rows sharing `Handle`: row 1 carries product-level attributes (`Title`, `Body (HTML)`, `Product Category`, `Type`, `Tags`, `Published`, `Status`, `Gift Card`, `Option1..3 Name`), additional variant rows leave product fields empty, and extra gallery images appear as dedicated **image-only rows** (`Handle`, `Image Src`, `Image Position`) with empty `Title` and empty variant pricing/SKU columns. Existing OpenDash Quick CSV and WooCommerce importers cannot interpret this format.
2. **`"Default Title"` sentinel & localized pricing/weights:** Shopify simple products export with `Option1 Name = "Title"` and `Option1 Value = "Default Title"`, prices formatted as store decimal/localized strings (`Variant Price`, `Variant Compare At Price`, `Cost per item`), and variant weights in `Variant Grams`, which must normalize into OpenDash `ProductKind::Simple` vs `ProductKind::Variable` (`1..=3` options, `1..=100` variants) and active store `CurrencyConfig` minor units.
3. **Zero-bloat integration without breaking Wave 1/Wave 2 invariants:** Shopify CSV needs the same preflight collision report (`SKU`/`slug`), DNS-pinned CDN image sideloading, background chunking, idempotent `source_scope = "default"` upserts, and order/flash-sale-safe rollback already verified in Wave 2—without adding generic ETL UI complexity or exceeding the 600-LOC file cap.

---

## Goals

1. Add a pure-Rust, bounded Shopify Product CSV parser (`parse_shopify_csv_bytes` in `cms/crates/opendash-core/src/import/commerce/shopify.rs`, `<= 550` LOC) reusing `commerce::csv_scanner` (`<= 16 MiB`, `5,000` rows, `128` cols, `64 KiB`/cell, `,`/`;`/`\t` auto-detection, UTF-16 BOM rejection) and shared `import::commerce::{types, price_weight}` helpers.
2. Map Shopify `Handle`-grouped products cleanly into `CommerceParsedCatalog`: `ProductKind::Simple` (`"Default Title"` sentinel) vs `ProductKind::Variable` (`<= 3` options, `<= 30` values/option, `<= 100` variants), ordered `Image Src` by `Image Position` (`cover` + `<= 24` gallery + variant image cover fallback), `Product Category`/`Type` into `product_cat`, `Tags` into `product_tag`, `Status` + `Published` precedence, `Gift Card` skip warning, `Variant Inventory Tracker`/`Qty`, and `Variant Grams`.
3. Reuse 100% of Wave 2 execution, preflight, DB write (`SAVEPOINT`s, SKU swap/clearance, `update_inventory = false`), SSRF media sideloader, and protected rollback by adding only minimal `"shopify_csv"` dispatch arms in [`commerce_jobs.rs`](../../cms/crates/opendash-engine/src/storage/data_import/commerce_jobs.rs#L249) and [`xlsx_zip.rs`](../../cms/crates/opendash-engine/src/data_import/xlsx_zip.rs#L225-L248).
4. Expose `POST /api/admin/operations/imports/shopify/preflight` in [`data_import_commerce.rs`](../../cms/crates/opendash-server/src/routes/operations/data_import_commerce.rs) and mount it in [`data_import.rs`](../../cms/crates/opendash-server/src/routes/operations/data_import.rs) with direct `require_admin_with_csrf`, `forbid_bearer_token`, Safe Mode, `409 commerce_disabled`, `DefaultBodyLimit::disable()`, shared `IMPORT_UPLOAD_SEMAPHORE`, and registered EN/VI HTTP `415` error catalog entry.
5. Extend `#/tools/import` (`DataImportSourceUploader.tsx`, `DataImportCommercePreflightPanel.tsx`, `DataImportPanel.tsx`, `DataImportHistoryTable.tsx`, `api/dataImport.ts`) cleanly under Flat Style A v1.1 + full EN/VI L10n (`check-i18n.mjs --strict`), and verify with Rust core/engine/server tests, JS UI unit tests, and Playwright Chrome E2E.

---

## Non-Goals

- **Universal CSV/JSON Interactive Column Mapper (`universal_csv`)**: Explicitly cut from Wave 3 scope per Owner decision to prevent ETL UI and maintenance bloat (`ImportSourceKind::UniversalCsv` remains an unmounted enum variant with no new UI or endpoint).
- **Shopify API / OAuth Live Sync, Orders, Customers, Discounts, Collections, or Metafields**: Out of scope for single-binary catalog migration.
- **Regional Markets Columns (`Price / <Region>`, `Compare At Price / <Region>`), Gift Cards, Vendor Taxonomy, SEO Title/Description (`entry_seo`), `Published Scope`, `Variant Weight Unit`, Google Shopping columns, or Image Alt Text**: Ignored/skipped cleanly in V1 so `ImportedProductRecord`, `commerce_write.rs`, `commerce_worker.rs`, and `rollback_commerce.rs` stay 100% unmodified.
- **Automatic FX Currency Conversion**: Prices parse strictly against the active store `CurrencyConfig`; mixed currencies require updating store settings before preflight.

---

## Open Questions

None.

---

## Critical User Journeys (CUJs)

### CUJ-01: Preflight & Import Shopify Products CSV
- **Given** Commerce is enabled and Admin opens `Utilities → Data import` (`#/tools/import`), selects the **Shopify (.csv)** tab inside `<AdminTabs wrap ... />`, picks target locale (`vi`/`en`), and uploads a Shopify Products CSV export (`<= 16 MiB`).
- **When** `POST /api/admin/operations/imports/shopify/preflight` runs `parse_shopify_csv_bytes`, groups rows by normalized `Handle`, detects `"Default Title"` simple products vs multi-option variable products, orders gallery images by `Image Position`, checks DB `SKU`/slug collisions, and returns `201 Created`.
- **Then** `#/tools/import` displays counts, currency-formatted sample prices, and Commerce options (omitting the WooCommerce/Shopee `Default weight unit` selector because Shopify exports grams explicitly); confirming **Start Shopify import** sideloads CDN images into Calendar Media, persists `product` entries + `product_cat`/`product_tag` + `commerce_variants`, and surfaces results on `/shop` and `/product/<slug>`.

### CUJ-02: Image-Only Rows, Archived/Draft Products, & Variant Image Fallback
- **Given** a Shopify CSV containing: (a) a variable product whose row 1 defines `Option1..2 Name`, row 2–3 define variants, and row 4 is an image-only gallery row (`Handle` + `Image Src` + `Image Position = 2`, empty `Title` and empty variant columns), (b) a Gift Card (`Gift Card = TRUE`), and (c) an `archived` or unpublished product (`Status = archived` or `Status = active, Published = FALSE`).
- **When** preflight and execution run.
- **Then** row 4 enriches gallery ordering (`cover` = pos 1, `gallery` = pos 2+) without creating a bogus variant or `invalid_product_price` warning; the Gift Card skips cleanly with `shopify_gift_card_skipped`; `archived` / `Published = FALSE` products save as `'draft'` with explicit info notices; and if `cover_image_url` is absent (no valid `Image Src`), `cover_image_url` falls back to the first valid `Variant Image`.

### CUJ-03: Idempotent Re-Import & Order/Flash-Sale-Safe Rollback
- **Given** an existing Shopify import run stored in `data_import_jobs` (`source_kind = 'shopify_csv'`, `source_scope = 'default'`).
- **When** Admin re-imports an updated Shopify CSV with `update_inventory = false` OR requests **Rollback** on a job containing both clean products and order-linked/Flash Sale products.
- **Then** live inventory on matched variants stays intact during upsert re-imports, intra-product SKU swaps succeed, unordered Shopify products/variants roll back cleanly to `404`, and protected items remain safely detached with warnings in `DataImportHistoryTable.tsx`.

---

## Technical Plan (Architecture)

### 1. Zero-Migration Persistence & Core Type Reuse

- **SQLite Schema:** No new migration; `0003_data_import_pipeline.sql` constrains `source_kind GLOB '[a-z][a-z0-9_]*'` and `ImportSourceKind::ShopifyCsv` already serializes/deserializes as `"shopify_csv"` in [`cms/crates/opendash-core/src/import/types.rs#L22-L50`](../../cms/crates/opendash-core/src/import/types.rs#L22-L50).
- **Existing Pipeline Contracts Retained Unchanged:**
  - `CommerceRunOptions`, `CommercePreflightReport`, `CommerceParsedCatalog`, `ImportedProductRecord`, `ImportedProductVariant` in [`import/commerce/types.rs`](../../cms/crates/opendash-core/src/import/commerce/types.rs) require zero structural edits.
  - `commerce_preflight.rs`, `commerce_write.rs`, `commerce_worker.rs`, and `rollback_commerce.rs` work generically across any Commerce source kind yielding `CommerceParsedCatalog`, requiring zero changes.

### 2. Shopify Product CSV Parser (`cms/crates/opendash-core/src/import/commerce/shopify.rs`)

Public entry point exported from `opendash_core::import::commerce` and re-exported through `opendash_core::import`:

```rust
pub fn parse_shopify_csv_bytes(
    raw: &[u8],
    currency: &CurrencyConfig,
    strip_shortcodes: bool,
) -> Result<CommerceParsedCatalog, CommerceParseError>
```

1. **Bounded CSV Scanning:** Reject UTF-16LE/BE BOMs (`\xFF\xFE`, `\xFE\xFF`) with `CommerceParseError::CsvInvalid`. Auto-detect `,`/`;`/`\t` via [`detect_csv_delimiter`](../../cms/crates/opendash-core/src/commerce/csv_scanner.rs) and scan with [`parse_csv_bytes_with_bounds`](../../cms/crates/opendash-core/src/commerce/csv_scanner.rs) (`16 MiB`, `5,000` rows, `128` cols, `64 KiB` cell cap). Map scanner quota failures to `CommerceParseError::QuotaExceeded` and malformed CSV / empty file (`rows.is_empty()`) to `CommerceParseError::CsvInvalid`. A header-only file (`rows.len() == 1`) with valid required headers returns `Ok(CommerceParsedCatalog::default())`.
2. **Header Binding (`sanitize_header_token`):**
   - **Required:** `handle`, `title`, `variant price` (missing any returns `CommerceParseError::CsvInvalid`).
   - **Optional:** `body (html)`, `product category` (alias `standardized product type`), `type` (alias `custom product type`), `tags`, `published`, `status`, `gift card`, `option1 name`/`option 1 name`..`option3 name`/`option 3 name`, `option1 value`/`option 1 value`..`option3 value`/`option 3 value`, `variant sku`, `variant grams`, `variant inventory tracker`, `variant inventory qty`, `variant compare at price`, `variant requires shipping`, `variant taxable`, `variant image`, `cost per item`, `image src`, `image position`. Unknown/out-of-scope Shopify headers (`Vendor`, `Variant Barcode`, `Published Scope`, `Variant Weight Unit`, `SEO Title`, `Price / ...`, `Metafield: ...`) are safely ignored (`O(cols)` header pass once).
3. **Row Grouping by Normalized Handle:**
   - Skip completely blank CSV rows where `r.iter().all(|c| c.trim().is_empty())`. If a non-blank row has empty `Handle`, emit `shopify_missing_handle` warning and skip.
   - Normalize `handle_norm = raw_handle.trim().to_ascii_lowercase()`. Group `(row_num, row_cells)` by `handle_norm` preserving first-seen insertion order (works whether rows for a handle are contiguous or interleaved). Enforce `groups.len() <= MAX_COMMERCE_PRODUCTS` (`2,500`) -> `CommerceParseError::QuotaExceeded`.
   - `prod_ext_id = clamp_external_key("product:", &format!("product:{handle_norm}"))`.
   - `raw_slug` preserves `raw_handle.trim()` (which `commerce_write.rs` normalizes through `normalize_kebab_slug(..., "p-", 64)` cleanly).
4. **Primary Row, Title Normalization, Gift Cards & Status Precedence:**
   - Classify each row's image-only status first (per Step 6 below). Define `primary_row` deterministically as: **first row in the group with non-empty trimmed `Title`**, else **first non-image-only row**, else `&group[0]`.
   - Resolve title from `primary_row`'s trimmed `Title`; if empty and the group produces `>= 1` valid variants, fall back to `raw_handle.trim()` with info warning `shopify_missing_title_fallback`. Normalize with `normalize_entry_title(&title_src, &prod_ext_id)` so preflight `sample_items` match DB `200`-char limits cleanly.
   - Normalize boolean/enum text consistently via `.trim().to_ascii_lowercase()`:
     - If `primary_row`'s `Gift Card` is `"true"`/`"1"`/`"yes"`, skip the entire handle group with info warning `shopify_gift_card_skipped`.
     - `Status` + `Published` mapping: when `Status` is non-empty -> `"active"` with `Published` not explicitly `"false"`/`"0"`/`"no"` -> `"published"`; `"active"` with `Published` explicitly `"false"`/`"0"`/`"no"` -> `"draft"` (info warning `shopify_unpublished_product_drafted`); `"archived"` -> `"draft"` (info warning `shopify_archived_product_drafted`); `"draft"` or unknown -> `"draft"`. When `Status` is empty/absent -> `Published` in `"" | "true" | "1" | "yes"` -> `"published"`, else `"draft"`.
   - `Body (HTML)`: sanitize via [`clean_wp_html(raw_body, strip_shortcodes)`](../../cms/crates/opendash-core/src/import/wxr_html.rs#L30-L37). Set `excerpt: String::new()` (Shopify CSV has no Short Description column, matching `shopee.rs#L482`).
5. **Categories & Tags:**
   - `Product Category`: split on `>` and register hierarchy via [`register_category_path`](../../cms/crates/opendash-core/src/import/commerce/types.rs#L228-L267).
   - `Type`: when non-empty after trimming, register as a **single-segment** category `[raw_type.trim().to_owned()]` via `register_category_path` (do not split custom merchant `Type` strings on `>`), deduplicating `cat_ext_ids` cleanly if it matches an already registered leaf term.
   - `Tags`: split via [`split_escaped_comma_list`](../../cms/crates/opendash-core/src/import/commerce/types.rs#L197-L227) and register via [`register_tag_name`](../../cms/crates/opendash-core/src/import/commerce/types.rs#L269-L293).
6. **Image-Only Row Detection & Gallery Sorting:**
   - Define `is_image_only_row(row)` deterministically as:
     `raw_title.trim().is_empty() && !raw_image_src.trim().is_empty() && raw_variant_price.trim().is_empty() && raw_variant_compare_at.trim().is_empty() && raw_variant_sku.trim().is_empty() && raw_variant_image.trim().is_empty() && (raw_opt1_val.trim().is_empty() || raw_opt1_val.trim().eq_ignore_ascii_case("default title")) && raw_opt2_val.trim().is_empty() && raw_opt3_val.trim().is_empty()`
     *(ignoring `Variant Inventory Qty` / `Variant Grams` if third-party exporters pre-fill `"0"` on gallery rows)*.
   - Across **all** rows in the handle group, extract valid URLs from `Image Src` (`sanitize_http_url`) paired with `(parse_positive_image_pos(raw_pos), row_idx, url)` where `parse_positive_image_pos` strips trailing `.0+`, accepts integers `>= 1`, and maps `<= 0` or invalid text to `i64::MAX` (preserving file row order). Sort stably ascending and pass through `assign_cover_and_gallery` (`cover` + up to `24` gallery URLs).
   - If `cover_image_url.is_none()` (missing or invalid `Image Src`), fall back `cover_image_url` to the first valid `Variant Image` URL so variant-image-only exports retain a product cover.
7. **Variant Parsing, Pricing, Inventory, Weight & Flags:**
   - Skip all `is_image_only_row` entries without creating variants or emitting price warnings.
   - For each remaining variant candidate row:
     - `Variant Price`: `parse_localized_price_to_minor(raw, currency)`. Invalid/missing/negative skips the variant row and records an `invalid_product_price` warning (`total_group_price_warns += 1`).
     - `Variant Compare At Price`: if non-empty, `parse_localized_price_to_minor`; assign `Some(cmp)` only when `cmp > price_minor`; silently clear to `None` when `cmp <= price_minor`; emit `shopify_invalid_compare_at_price` warning (`None`) only on malformed or negative non-empty strings.
     - `Cost per item`: optional `parse_localized_price_to_minor` -> `cost_minor` (`None` if blank/invalid).
     - `Variant Inventory Tracker` & `Qty`: parse integer qty stripping trailing `.0+` (matching `shopee.rs#L440-L445`) clamped with `.max(0)`. If tracker column exists in CSV headers: non-empty tracker -> `(true, qty)`, empty tracker -> `(false, 0)`. If tracker column is absent: valid numeric `Qty` -> `(true, qty)`, else `(false, 0)`.
     - `Variant Grams`: `parse_weight_to_grams(raw, CommerceWeightUnit::Grams)`.
     - `Variant Requires Shipping` / `Variant Taxable`: `.trim().to_ascii_lowercase()` defaulting `true` (`"false"`/`"0"`/`"no"` -> `false`).
   - **Empty-Variant Group Guard:** If `variants.is_empty()` after scanning the group -> **skip the entire handle group!** If no `invalid_product_price` warning was emitted for this group (`total_group_price_warns == 0`), emit `shopify_orphan_rows_skipped`. Never emit a product with `0` variants.
   - **Product-Level Weight & Flags:** `weight_grams = variants.first().map_or(0, |v| v.weight_grams)`; `requires_shipping = variants.iter().any(|v| v.requires_shipping)` (or derived from per-variant booleans tracked during row parse); `taxable = variants.iter().any(...)`.
8. **Options, `"Default Title"` Sentinel, Axis Compaction & `"Variant"` Synthesis:**
   - Determine active axes `k in 0..3`: axis `k` is active iff at least one valid variant has a non-empty trimmed `Option{k+1} Value`.
   - Inherit `Option{k+1} Name` from `primary_row` (fallback first non-empty trimmed `Option{k+1} Name` in group, fallback `clamp_option_name("", k)` -> `"Option {k+1}"`).
   - **Simple Sentinel:** Emit `ProductKind::Simple` with `options = []`, `option1..3 = None`, `title = Some("Default")`, `external_id = clamp_external_key("variant:", &format!("variant:{prod_ext_id}:default"))` iff `variants.len() == 1` AND (`active_axes.is_empty()` OR (`active_axes == [0]` AND (`Option1 Name` trimmed is empty or `eq_ignore_ascii_case("title"))` AND (`Option1 Value` trimmed is empty or `eq_ignore_ascii_case("default title"))`)).
   - **Variable Compaction / Synthesis:** Otherwise emit `ProductKind::Variable`:
     - If `!active_axes.is_empty()`: build `raw_opt_names` strictly from `active_axes` and remap **every variant's** `option1..3` values contiguously into `0..active_axes.len()` (preserving empty string -> `None` so [`finalize_product_options_and_variants`](../../cms/crates/opendash-core/src/import/commerce/types.rs#L407-L517) normalizes sparse values consistently to `"Default"` without positional mismatch in `validation.rs`).
     - Else (`variants.len() > 1 && active_axes.is_empty()` — multi-variant export with zero option values across all 3 axes): synthesize `raw_opt_names = vec!["Variant".to_owned()]`, assigning each variant index `i` its trimmed non-empty SKU if present (or `format!("Variant {}", i + 1)`), disambiguating with `-{i + 1}` whenever that label already appeared in a `HashSet` within the product so tuples never collide.
     - Assign deterministic `variant.external_id = clamp_external_key("variant:", &format!("variant:{prod_ext_id}:{}", compacted_vals.join("|")))`, pass into `finalize_product_options_and_variants`, and skip the product if `variants.is_empty() || options.is_empty()`.

### 3. Engine, Server & Error Catalog Wiring (`opendash-engine`, `opendash-server`, `cms/l10n/`)

- **`cms/crates/opendash-engine/src/storage/data_import/commerce_jobs.rs#L249`:** Expand to `matches!(source_kind.as_str(), "woocommerce_csv" | "shopee_export" | "shopify_csv")`.
- **`cms/crates/opendash-engine/src/data_import/xlsx_zip.rs#L225-L248`:** Dispatch `"shopify_csv"` to `parse_shopify_csv_bytes(&raw, &currency, options.strip_shortcodes).map_err(map_commerce_parse_err)`.
- **`cms/crates/opendash-server/src/routes/operations/data_import_commerce.rs`:**
  - Extend `CommerceUploadSource` with `ShopifyCsv`: `source_kind() = "shopify_csv"`, `staged_ext() = "shopify.csv"`, `default_filename() = "shopify-products.csv"`, CSV MIME allowlist (matching `WooCommerceCsv`), HTTP `415` message `"Chỉ chấp nhận tệp CSV sản phẩm Shopify."`, and `timeout_msg` match arm `CommerceUploadSource::ShopifyCsv => ERR_COMMERCE_CSV_INVALID` inside `stream_and_parse_commerce`.
  - Add `pub async fn preflight_shopify(...)` calling `require_admin_with_csrf(&headers, &state.db).await?` directly at entry, followed by `forbid_bearer_token(&admin)?` and `ensure_not_safe_mode(&state)?`.
  - Update `stream_and_parse_commerce` to call `parse_shopify_csv_bytes(&raw, &currency, true)`.
- **`cms/crates/opendash-server/src/routes/operations/data_import.rs#L73-L90`:** Mount `/api/admin/operations/imports/shopify/preflight` with `DefaultBodyLimit::disable()`.
- **`cms/l10n/error_codes.json`:** Register `["import.shopify_csv_type_invalid", "Chỉ chấp nhận tệp CSV sản phẩm Shopify.", "Only Shopify product CSV files are accepted."]` in `"exact"` (paired with `"Only Shopify product CSV files are accepted."` in `opendash.pot` / `vi.po` in `S03` so English Admins see translated 415 messages and `check-i18n.mjs --strict` exits 0).
- **HTTP Test Isolation:** Place HTTP & live binary end-to-end tests in a dedicated module `cms/crates/opendash-server/tests/ops/data_import_shopify.rs` (`<= 350` LOC), keeping `tests/ops/data_import_commerce.rs` (`772` LOC) untouched.

### 4. Admin UI & Localization (`cms/admin/src/` & `cms/l10n/`)

- **`cms/admin/src/api/dataImport.ts`:** Update `SupportedImportSourceKind` and `isCommerceSourceKind` to include `'shopify_csv'`, and add `preflightShopifyImport(csrfToken, file, opts)` (`POST /api/admin/operations/imports/shopify/preflight`).
- **`cms/admin/src/features/operations/DataImportSourceUploader.tsx`:** Add 4th tab `{ id: 'shopify_csv', label: __('Shopify (.csv)'), disabled: tabDisabled }` inside existing `<AdminTabs wrap ... />`, with file label, upload button label, and `.csv` accept attribute.
- **`cms/admin/src/features/operations/DataImportCommercePreflightPanel.tsx`:** Map `'shopify_csv'` to `__('Start Shopify import')`, and conditionally omit the `Default weight unit` `<select>` when `job.source_kind === 'shopify_csv'` (also switching the select container from `sm:grid-cols-2` to `grid-cols-1` when hidden so the remaining conflict-policy select renders full-width cleanly).
- **`cms/admin/src/features/operations/DataImportPanel.tsx` & `DataImportHistoryTable.tsx`:** Support `'shopify_csv'` in `asSupportedSourceKind`, file upload handler, completion alert, source badge (`Shopify`), and warning line translations (`shopify_gift_card_skipped`, `shopify_archived_product_drafted`, `shopify_unpublished_product_drafted`, `shopify_missing_handle`, `shopify_missing_title_fallback`, `shopify_orphan_rows_skipped`, `shopify_invalid_compare_at_price`).
- **`cms/l10n/opendash.pot` & `cms/l10n/vi.po`:** Add every new EN `msgid` (including `"Only Shopify product CSV files are accepted."`) and VI `msgstr` pair verified by `node cms/scripts/check-i18n.mjs --strict`.

---

## Alternatives Considered

| Alternative | Reason Rejected |
| --- | --- |
| Universal CSV/JSON Interactive Column Mapper (`universal_csv`) | Requires sample-row inspector, dynamic field/taxonomy type mapping, preset persistence, and JSON flattening—high UI and maintenance bloat for low marginal utility once WordPress, WooCommerce, Shopee, Quick CSV, Blueprint, REST v1, and MCP v2 already exist. Rejected by Owner in favor of Option 2. |
| Extending `commerce_write.rs` / `ImportedProductRecord` to write SEO/Vendor fields from Shopify CSV | Would break zero-touch isolation on Wave 2 core/engine storage contracts and complicate `entry_seo` rollback ownership. Deferred to keep Wave 3 strictly ultra-lean. |

---

## Non-Functional Requirements

1. **Security & Resource Bounds:** Pre-stream `require_admin_with_csrf` + `forbid_bearer_token` + Safe Mode + `409 commerce_disabled`; `16 MiB` upload cap (`413`), `5,000` CSV rows / `2,500` handles / `128` cols / `64 KiB` cell cap, UTF-16 rejection, shared `IMPORT_UPLOAD_SEMAPHORE`, DNS-pinned SSRF image sideloader (`80`/`443` when external), and short `MutationLease` wraps.
2. **Data Integrity & Concurrency:** Reuses Wave 2's per-product SQLite `SAVEPOINT` chunking, intra-product SKU swap handling, `update_inventory = false`, Builder preservation, and order/flash-sale/reservation/digital-file rollback protection untouched.
3. **Code Standards & Module Caps:** Zero SQL outside `storage/`, every touched `.rs`/`.ts`/`.tsx` `<= 600` LOC (`check-standards.py`), Flat Style A v1.1 responsive `390×844` UI, and `check-i18n.mjs --strict`.

---

## Detailed Implementation Plan

### Target Files to Create/Modify (`1 File per Row · Strict 1:1 Slice Symmetry`)

| File | Action | Slice | Purpose & Main Symbols |
| --- | --- | --- | --- |
| `cms/crates/opendash-core/src/import/commerce/shopify.rs` | Create | `S01` | Pure-Rust `parse_shopify_csv_bytes` (Handle grouping, `"Default Title"` Simple sentinel, `is_image_only_row`, `Image Position` sorting, Compare-At/Cost/Tracker/Grams, axis compaction & `"Variant"` synthesis, `<= 550` LOC). |
| `cms/crates/opendash-core/src/import/commerce/shopify_tests.rs` | Create | `S01` | Isolated Shopify CSV unit tests (`Simple`, multi-option `Variable`, image-only rows, `Image Position`, `Gift Card`, `Status`/`Published`, sparse axis compaction, duplicate SKU synthesis, semicolon/UTF-16, quota, `<= 450` LOC). |
| [`cms/crates/opendash-core/src/import/commerce/mod.rs`](../../cms/crates/opendash-core/src/import/commerce/mod.rs) | Modify | `S01` | Export `pub mod shopify;`, `pub use shopify::*;`, and `#[cfg(test)] mod shopify_tests;`. |
| [`cms/crates/opendash-core/README.md`](../../cms/crates/opendash-core/README.md) | Modify | `S01` | Document `[import/commerce/shopify.rs:parse_shopify_csv_bytes]`. |
| [`cms/crates/opendash-engine/src/data_import/xlsx_zip.rs`](../../cms/crates/opendash-engine/src/data_import/xlsx_zip.rs) | Modify | `S02` | Dispatch `"shopify_csv"` in `parse_staged_commerce_verified` (`<= 295` LOC). |
| [`cms/crates/opendash-engine/src/storage/data_import/commerce_jobs.rs`](../../cms/crates/opendash-engine/src/storage/data_import/commerce_jobs.rs) | Modify | `S02` | Accept `"shopify_csv"` in `start_import_job_generic_cas` (`<= 395` LOC). |
| [`cms/crates/opendash-engine/src/data_import/commerce_tests.rs`](../../cms/crates/opendash-engine/src/data_import/commerce_tests.rs) | Modify | `S02` | Add end-to-end engine worker + re-import inventory preservation + rollback test for `"shopify_csv"` (`<= 520` LOC). |
| [`cms/crates/opendash-server/src/routes/operations/data_import_commerce.rs`](../../cms/crates/opendash-server/src/routes/operations/data_import_commerce.rs) | Modify | `S02` | Add `CommerceUploadSource::ShopifyCsv` (incl. `timeout_msg` arm) and public `preflight_shopify` handler with direct CSRF guard (`<= 400` LOC). |
| [`cms/crates/opendash-server/src/routes/operations/data_import.rs`](../../cms/crates/opendash-server/src/routes/operations/data_import.rs) | Modify | `S02` | Mount `POST /api/admin/operations/imports/shopify/preflight` with `DefaultBodyLimit::disable()` (`<= 520` LOC). |
| `cms/crates/opendash-server/tests/ops/data_import_shopify.rs` | Create | `S02` | HTTP preflight/409/415/422 + full Shopify -> `/shop` -> `/product/<slug>` -> rollback binary integration tests (`<= 350` LOC). |
| [`cms/crates/opendash-server/tests/ops.rs`](../../cms/crates/opendash-server/tests/ops.rs) | Modify | `S02` | Register `#[path = "ops/data_import_shopify.rs"] mod data_import_shopify;`. |
| [`cms/l10n/error_codes.json`](../../cms/l10n/error_codes.json) | Modify | `S02` | Add `import.shopify_csv_type_invalid` tuple for HTTP `415` `"Chỉ chấp nhận tệp CSV sản phẩm Shopify."`. |
| [`docs/contracts/CORE_FOUNDATION.md`](../contracts/CORE_FOUNDATION.md) | Modify | `S02` | Note Wave 3 Shopify CSV Data Import support under Data Import boundary. |
| [`docs/contracts/M8_WRITER_INVENTORY.md`](../contracts/M8_WRITER_INVENTORY.md) | Modify | `S02` | Add `preflight_shopify` to the Data Import Pipeline writer entry. |
| [`cms/admin/src/api/dataImport.ts`](../../cms/admin/src/api/dataImport.ts) | Modify | `S03` | Include `'shopify_csv'` in `SupportedImportSourceKind` + `isCommerceSourceKind`; add `preflightShopifyImport` (`<= 535` LOC). |
| [`cms/admin/src/features/operations/DataImportSourceUploader.tsx`](../../cms/admin/src/features/operations/DataImportSourceUploader.tsx) | Modify | `S03` | Add 4th `<AdminTabs>` tab `'shopify_csv'` (`Shopify (.csv)`), upload label, button label, and accept attribute (`<= 195` LOC). |
| [`cms/admin/src/features/operations/DataImportCommercePreflightPanel.tsx`](../../cms/admin/src/features/operations/DataImportCommercePreflightPanel.tsx) | Modify | `S03` | Add `'shopify_csv'` start label (`Start Shopify import`), hide `default_weight_unit` select on Shopify preflight, and adapt option select grid (`<= 305` LOC). |
| [`cms/admin/src/features/operations/DataImportPanel.tsx`](../../cms/admin/src/features/operations/DataImportPanel.tsx) | Modify | `S03` | Support `'shopify_csv'` tab restore, upload preflight dispatch, completion alert, and intro copy (`<= 515` LOC). |
| [`cms/admin/src/features/operations/DataImportHistoryTable.tsx`](../../cms/admin/src/features/operations/DataImportHistoryTable.tsx) | Modify | `S03` | Add `'shopify_csv'` badge (`Shopify`) and Shopify warning translations (`<= 325` LOC). |
| [`cms/admin/scripts/test-data-import-ui.mjs`](../../cms/admin/scripts/test-data-import-ui.mjs) | Modify | `S03` | Add unit assertions for `preflightShopifyImport`, `isCommerceSourceKind('shopify_csv')`, badge, and warning formatting (`<= 330` LOC). |
| [`cms/l10n/opendash.pot`](../../cms/l10n/opendash.pot) | Modify | `S03` | Add all new Wave 3 Shopify UI + HTTP `415` EN `msgid` keys. |
| [`cms/l10n/vi.po`](../../cms/l10n/vi.po) | Modify | `S03` | Add accurate Vietnamese `msgstr` translations. |
| [`cms/scripts/e2e/admin/data_import_commerce_e2e.py`](../../cms/scripts/e2e/admin/data_import_commerce_e2e.py) | Modify | `S03` | Add Shopify CSV preflight -> import -> `/product/shopify-e2e-hoodie` -> rollback Playwright verification step. |
| [`cms/admin/src/api/README.md`](../../cms/admin/src/api/README.md) | Modify | `S03` | Document `[dataImport.ts:preflightShopifyImport]`. |

---

### Slice S01 — Pure-Rust Shopify Product CSV Parser (`opendash-core`)

- **Goal:** Implement and unit-test `parse_shopify_csv_bytes` in pure Rust reusing shared bounded CSV scanner and Commerce normalizers (`0` new crates), keeping tests isolated in `shopify_tests.rs` under the 600-LOC cap.
- **Dependencies:** None (baseline `main@bd7b44e8`).
- **File Ownership:**
  - `cms/crates/opendash-core/src/import/commerce/shopify.rs`
  - `cms/crates/opendash-core/src/import/commerce/shopify_tests.rs`
  - `cms/crates/opendash-core/src/import/commerce/mod.rs`
  - `cms/crates/opendash-core/README.md`
- **Acceptance Criteria:**
  - `parse_shopify_csv_bytes` parses Simple `"Default Title"` sentinel, multi-option Variable products (`<= 3` options, `<= 30` values, `<= 100` variants), sparse option-axis compaction & SKU-disambiguated `"Variant"` fallback, `is_image_only_row` without bogus warnings, `Image Position` sorting + `Variant Image` fallback when `cover_image_url.is_none()`, `Gift Card = TRUE` skip, `Status` + `Published` precedence, `Variant Compare At Price > Variant Price` (`<=` cleared silently, invalid warned), `Cost per item`, `Variant Inventory Tracker` vs `.0`-stripped `Qty`, `Variant Grams` (`product.weight_grams = variants[0].weight_grams`), `variants.is_empty()` skip guard, header-only / blank-row handling, UTF-8 `<= 64`-byte SKU truncation, semicolon/UTF-16 handling, and `2,500`-handle quota enforcement.
  - Existing Wave 2 WooCommerce/Shopee unit tests stay 100% green; all touched files `<= 600` LOC; Tier 0 (`python3 cms/scripts/run-tests.py --check`) passes.
- **Rollback:** Revert `S01` commit cleanly.

### Slice S02 — Engine Wiring, Server Preflight Route & Integration Tests (`opendash-engine`, `opendash-server`)

- **Goal:** Wire `"shopify_csv"` into Engine parser/job transitions, register HTTP `415` error catalog entry, and expose/test `POST /api/admin/operations/imports/shopify/preflight` cleanly while leaving `commerce_write.rs`, `commerce_worker.rs`, and `rollback_commerce.rs` untouched.
- **Dependencies:** `Slice S01`.
- **File Ownership:**
  - `cms/crates/opendash-engine/src/data_import/xlsx_zip.rs`
  - `cms/crates/opendash-engine/src/storage/data_import/commerce_jobs.rs`
  - `cms/crates/opendash-engine/src/data_import/commerce_tests.rs`
  - `cms/crates/opendash-server/src/routes/operations/data_import_commerce.rs`
  - `cms/crates/opendash-server/src/routes/operations/data_import.rs`
  - `cms/crates/opendash-server/tests/ops/data_import_shopify.rs`
  - `cms/crates/opendash-server/tests/ops.rs`
  - `cms/l10n/error_codes.json`
  - `docs/contracts/CORE_FOUNDATION.md`
  - `docs/contracts/M8_WRITER_INVENTORY.md`
- **Acceptance Criteria:**
  - `commerce_tests.rs` verifies full Shopify CSV staging -> worker execution -> `update_inventory = false` preservation on re-import -> rollback (`<= 520` LOC).
  - `ops::data_import_shopify` verifies CSRF/Bearer enforcement, `409 commerce_disabled`, `415 import.shopify_csv_type_invalid`, `422 import.csv_invalid` / `import.start_options_mismatch`, multi-variant + image-only gallery CDN sideloading, live `/shop` & `/product/<slug>`, and rollback -> `404`.
  - All files obey SQL/CSRF/LOC (`<= 600` LOC) rules (`check-standards.py`); Tier 0 (`python3 cms/scripts/run-tests.py --check`) passes.
- **Rollback:** Revert `S02` commit cleanly.

### Slice S03 — Admin UI (`#/tools/import`), L10n & Live Chrome E2E (`cms/admin`, `cms/l10n`, `cms/scripts/e2e`)

- **Goal:** Add the **Shopify (.csv)** tab and UI controls cleanly in Style A v1.1, sync EN/VI L10n catalogs, extend JS unit tests + Playwright E2E, and complete the single Tier-1 verification batch + `/egm-drift-report`.
- **Dependencies:** `Slice S02`.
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
- **Acceptance Criteria:**
  - `Shopify (.csv)` tab renders via `<AdminTabs wrap ... />`; `default_weight_unit` select is hidden for Shopify preflight with full-width conflict select layout; all touched `.ts`/`.tsx` files `<= 600` LOC and Style A lint clean; `check-i18n.mjs --strict` exits 0 (including EN/VI coverage for `error_codes.json`).
  - Final Tier-1 gate batch + targeted Cargo `import::` / `data_import::` suites + Playwright `data_import_commerce_e2e.py` (including Shopify flow) + `data_import_wxr_e2e.py` + `/egm-drift-report` all pass after syncing `origin/main` once.
- **Rollback:** Revert `S03` commit and rebuild `cms/admin/dist/`.

---

### Verification Plan

- **Tier 0 between intermediate Slices (`S01..S02`):** `python3 cms/scripts/run-tests.py --check`.
- **Single Tier 1 Verification Batch at End of Step 5 (after syncing `origin/main` once):**
  1. `npm --prefix cms/admin run typecheck && npm --prefix cms/admin run build`
  2. `python3 cms/scripts/check-tier1-fast.py` (all 19 CI gates: `check-standards.py`, Style A lint, `check-plans.py`, `check-agent-artifacts.py`, Admin unit suites including `test-data-import-ui.mjs`, `cargo fmt --all --check`, `check-i18n.mjs --strict`, `git diff --check`)
  3. `python3 cms/scripts/run-tests.py --changed` (covers `ops::data_import_shopify`, `ops::data_import_commerce`, `ops::data_import_wxr`, and core/server suites) + explicit engine/core unit filters: `cargo test --manifest-path cms/Cargo.toml --locked -p opendash-core --lib import:: && cargo test --manifest-path cms/Cargo.toml --locked -p opendash-engine --lib data_import::`
  4. `cargo build --manifest-path cms/Cargo.toml --locked -p opendash-server && python3 cms/scripts/run-e2e.py --suite data_import_commerce --binary cms/target/debug/opendash && python3 cms/scripts/run-e2e.py --suite data_import_wxr --binary cms/target/debug/opendash`
  5. `python3 cms/scripts/run-e2e.py --check-imports`
  6. `/egm-drift-report` confirming exact file/contract alignment before opening 1 Feature PR.
