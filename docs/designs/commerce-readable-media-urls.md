# URL Ảnh Dễ Đọc Cho Commerce, Blueprint & Admin (`commerce-readable-media-urls`)

- **Document ID:** `commerce-readable-media-urls`
- **Status:** Implemented
- **Approved By:** Owner
- **Approval Evidence:** Owner approval in session chat (2026-12-18: "duyệt")
- **Goldfish Review:** Round 1 (`egm-structural` + `egm-codebase-details` · 2026-12-18 · baseline `b044a6cc`) — `1` Blocker, `5` Majors, `2` Minors, `4` Nits resolved in spec.
- **Author:** Orion
- **Date:** 2026-12-18
- **Baseline:** `origin/main` @ `b044a6cc`
- **Migration:** None (`0` SQL migrations · `0` new dependencies; reuses `media_assets.original_relative_path` and `thumbnail_relative_path` from Format-2 Calendar Media Storage)
- **Feature branch:** `feat/commerce-readable-media-urls`
- **Predecessors:** [Direct Theme/Plugin Folders & Calendar Media Storage](direct-package-and-calendar-media-storage.md), [Readable public URLs for theme, plugin and media assets](readable-public-asset-urls.md)

---

## Overview

OpenDash CMS already assigns human-readable calendar paths (`uploads/YYYY/MM/<stem>-<8hex>.<ext>`) and serves them via `/uploads/{year}/{month}/{filename}` for posts, pages, custom fields, RichText HTML, Builder post lists, Entry/Home SEO metadata, and Image Sitemaps. However, four remaining surfaces still expose raw 64-hex SHA-256 URLs (`/media/<id>/file`) or opaque logical filenames:

1. **All Commerce Storefront & Order Hydration (`S01`):** `media_url_for_id` in [`cart_cookies.rs`](../../cms/crates/opendash-engine/src/storage/commerce/cart_cookies.rs#L136-L139) hardcodes `format!("/media/{s}/file")` without reading `media_assets.original_relative_path`. Product cards, product detail galleries, variants, `core/product-categories`, Flash Sales, Quick View / Compare batches, Wishlist, Cart (`load_cart_snapshot_in_conn` / `build_cart_view_in_conn`), Public Order Receipt, and Schema.org `Product` JSON-LD all emit `/media/<64-hex>/file`.
2. **Commerce Preview Rewriting & Order/Locale Privacy Guards (`S01`):**
   - In Studio / Entry Preview (`is_preview == true`), [`BuilderPreviewFrame.tsx`](../../cms/admin/src/builder/BuilderPreviewFrame.tsx#L65-L99) only fetches and inlines paths matching `PRIVATE_MEDIA_PATH` (`/api/admin/media/...`). Currently, `hydrate_commerce_blocks_in_conn` omits `is_preview` when hydrating `category_blocks`, `grids`, `main_catalog_pages`, and `load_card_products`, while [`rewrite_media_urls_in_value`](../../cms/crates/opendash-engine/src/content_render/term_view.rs#L24-L54) skips `"image_url"` and `"gallery_urls"` inside `view.product`. Emitting `/media/{id}/file` in `BuilderCommerceHydration` preview would bypass authenticated inlining and hit unauthenticated public routes (`404` on draft products).
   - Conversely, historical orders in [`order_queries.rs`](../../cms/crates/opendash-engine/src/storage/commerce/order_queries.rs#L18-L57) and any disabled-locale / disabled-commerce Commerce query must keep `/media/{id}/file` rather than leaking stored disk filenames under `/uploads/...`.
3. **Blueprint & Demo Media Filename Stems (`S02`):** [`commit_prepared_items`](../../cms/crates/opendash-engine/src/storage/blueprint/media.rs#L230-L237) and [`demo_media.rs`](../../cms/crates/opendash-engine/src/storage/blueprint/demo_media.rs#L182) hardcode `item.key` (e.g. `m1`, `hero_img`) instead of deriving the readable stem from `item.file` or `item.title`.
4. **Admin "Copy URL", Technical Details & Studio `srcDoc` Preview Rewrite (`S03`):** [`MediaDetailsPanel.tsx`](../../cms/admin/src/features/media/MediaDetailsPanel.tsx#L227-L233) and [`MediaPicker.tsx`](../../cms/admin/src/features/media/MediaPicker.tsx#L241-L245) copy `/media/{id}/file`, Technical Details omits `Public URL` for published-pinned media, and [`previewMediaRewrite.ts`](../../cms/admin/src/builder/previewMediaRewrite.ts#L27-L39) rewrites `/media/...` and `/themes/...` inside `srcDoc` preview iframes without rewriting `/uploads/...`.

This specification aligns all four surfaces with [Readable public URLs for theme, plugin and media assets](readable-public-asset-urls.md) with zero database migrations and 100% backward compatibility on `/media/{id}/file`.

---

## The Problem

Inspecting `origin/main` (`b044a6cc`):

1. **Commerce URL Hydration & 600-LOC Ratchet Pressure (`cms/crates/opendash-engine/src/storage/commerce/`):**
   - `product_media::filter_active_media_ids_in_conn` ([`product_media.rs#L51-L79`](../../cms/crates/opendash-engine/src/storage/commerce/product_media.rs#L51-L79)) only selects `SELECT id FROM media_assets WHERE lifecycle_state = 'active' ...`, returning `HashSet<String>` and discarding `original_relative_path`, `thumbnail_relative_path`, `extension`, and `version`.
   - Callers across Commerce then format URLs using `media_url_for_id` ([`cart_cookies.rs#L136-L139`](../../cms/crates/opendash-engine/src/storage/commerce/cart_cookies.rs#L136-L139)):
     - Product summary cards: `product_media::resolve_summary_thumbnail_url` ([`product_media.rs#L123-L131`](../../cms/crates/opendash-engine/src/storage/commerce/product_media.rs#L123-L131)), [`storefront_enrich.rs#L83-L88`](../../cms/crates/opendash-engine/src/storage/commerce/storefront_enrich.rs#L83-L88), used by [`storefront.rs#L242-L253`](../../cms/crates/opendash-engine/src/storage/commerce/storefront.rs#L242-L253), [`public_batch_hydrate.rs#L245-L260`](../../cms/crates/opendash-engine/src/storage/commerce/public_batch_hydrate.rs#L245-L260), [`related.rs#L64-L75`](../../cms/crates/opendash-engine/src/storage/commerce/related.rs#L64-L75), and [`wishlist.rs#L67-L78`](../../cms/crates/opendash-engine/src/storage/commerce/wishlist.rs#L67-L78).
     - Full product & variant views: `storefront::get_product_view_for_entry_in_conn` ([`storefront.rs#L361-L384`](../../cms/crates/opendash-engine/src/storage/commerce/storefront.rs#L361-L384)), `flash_sale_hydrate::build_variant_view` ([`flash_sale_hydrate.rs#L342`](../../cms/crates/opendash-engine/src/storage/commerce/flash_sale_hydrate.rs#L342)), `flash_sale_hydrate::load_card_products_in_conn` ([`flash_sale_hydrate.rs#L399-L437`](../../cms/crates/opendash-engine/src/storage/commerce/flash_sale_hydrate.rs#L399-L437)), and Schema.org JSON-LD `Product.image` ([`storefront_hydration.rs#L104-L106`](../../cms/crates/opendash-engine/src/storage/commerce/storefront_hydration.rs#L104-L106)).
     - `product_cat` cards: `query_public_product_categories_filtered_in_conn` ([`storefront_hydration.rs#L214-L340`](../../cms/crates/opendash-engine/src/storage/commerce/storefront_hydration.rs#L214-L340)) selects `m.id AS active_media_id` without checking `_commerce_enabled`, `taxonomy_definitions`, or `site_locales`, and omits `m.original_relative_path`.
     - Cart & orders: `build_cart_view_in_conn` ([`cart.rs#L294`](../../cms/crates/opendash-engine/src/storage/commerce/cart.rs#L294)) and `order_queries::load_order_items_in_conn` ([`order_queries.rs#L36-L38`](../../cms/crates/opendash-engine/src/storage/commerce/order_queries.rs#L36-L38)).
     - Three Commerce files sit near the `600`-LOC file cap enforced by [`check-standards.py#L776`](../../cms/scripts/check-standards.py#L776): `main_catalog_hydration.rs` (`584` LOC), `storefront_hydration.rs` (`568` LOC), and `cart.rs` (`567` LOC). New media lookup and visibility helpers must therefore live in `product_media.rs` (`184` LOC) so none of these files approach `600` LOC.
2. **Preview Inlining & Locale/Reference Privacy Guards (`BuilderPreviewFrame.tsx`, `term_view.rs`, `media_is_referenced.rs`, `locales/queries.rs`):**
   - [`hydration_and_related.rs#L344-L361`](../../cms/crates/opendash-engine/src/storage/public_content/hydration_and_related.rs#L344-L361) passes `is_preview` to `get_product_view_for_entry_in_conn` and runs `rewrite_preview_media_urls` ([`page_render.rs#L229-L261`](../../cms/crates/opendash-engine/src/content_render/page_render.rs#L229-L261)), whose [`term_view::rewrite_media_urls_in_value`](../../cms/crates/opendash-engine/src/content_render/term_view.rs#L24-L54) skips `"image_url"` and `"gallery_urls"`. Meanwhile `hydrate_commerce_blocks_in_conn` ([`storefront_hydration.rs#L432-L516`](../../cms/crates/opendash-engine/src/storage/commerce/storefront_hydration.rs#L432-L516)) and [`main_catalog_hydration.rs#L364-L373`](../../cms/crates/opendash-engine/src/storage/commerce/main_catalog_hydration.rs#L364-L373) do not propagate `is_preview` to category/grid/main-catalog/card-product queries, and `BuilderPreviewFrame.tsx` only inlines `/api/admin/media/...` (`PRIVATE_MEDIA_PATH`).
   - `resolve_requested_locale_in_conn` ([`locales/queries.rs#L216-L234`](../../cms/crates/opendash-engine/src/storage/settings/locales/queries.rs#L216-L234)) only checks `deleted_at IS NULL` without enforcing `enabled = 1 AND (is_default = 1 OR multilingual_enabled = 1)`. Likewise, `storefront.rs`, `public_batch_hydrate.rs`, `related.rs`, `wishlist.rs`, `cart.rs`, and `storefront_hydration.rs` do not all check public locale activity (`site_locales` + `multilingual_enabled`) and `content_types.provider_status = 'active'` required by [`media_is_referenced.rs#L162-L196`](../../cms/crates/opendash-engine/src/storage/public_content/taxonomy_queries/media_is_referenced.rs#L162-L196).
   - Extracting a `SqliteConnection` helper from `media_is_referenced` requires converting both its direct `&SqlitePool` queries (`L16, L234, L267, L349, L419, L451`) and its four inner `db.acquire()` calls (`L270, L352, L422, L454`) to reuse `&mut *conn` without pool re-acquisition deadlock.
3. **Blueprint & Demo Media Filenames (`storage/blueprint/media.rs`, `storage/blueprint/demo_media.rs`):**
   - [`PreparedNewMedia`](../../cms/crates/opendash-engine/src/storage/blueprint/media.rs#L25-L30) drops `item.file` after decoding, while [`commit_prepared_items`](../../cms/crates/opendash-engine/src/storage/blueprint/media.rs#L230-L237) and [`demo_media.rs#L182`](../../cms/crates/opendash-engine/src/storage/blueprint/demo_media.rs#L182) both synthesize `format!("{}.{}", item.key, decoded.extension)`. Logical keys (`m1`, `p01`) thus generate `/uploads/YYYY/MM/m1-a7f3c921.jpg` instead of stems from `item.file` or `item.title`. Also `readable_stem` ([`package_storage/mod.rs#L17-L55`](../../cms/crates/opendash-core/src/package_storage/mod.rs#L17-L55)) splits at `rsplit_once('.')` and treats `fallback = ""` inconsistently when given punctuation-only text, so callers must append `.{ext}` cleanly or validate non-empty normalized stems before falling back to `item.key`.
4. **Admin Copy URL, Technical Details & Studio `srcDoc` Preview (`cms/admin/src/`):**
   - [`MediaDetailsPanel.tsx#L227-L233`](../../cms/admin/src/features/media/MediaDetailsPanel.tsx#L227-L233) and [`MediaPicker.tsx#L241-L245`](../../cms/admin/src/features/media/MediaPicker.tsx#L241-L245) hardcode `${location.origin}/media/${active.id}/file`. Showing an unconditional `Public URL` row in Technical Details for unpinned media would also conflict with the existing footer note at [`MediaDetailsPanel.tsx#L354`](../../cms/admin/src/features/media/MediaDetailsPanel.tsx#L354) (*"The original file requires a signed-in session. Draft media has no public URL."*), whereas showing `Public URL` when `details && details.pins.length > 0` (`msgid "Public URL"` already exists in [`opendash.pot#L30459`](../../cms/l10n/opendash.pot#L30459) and [`vi.po#L30502`](../../cms/l10n/vi.po#L30502)) keeps the panel consistent without modifying `.pot`/`.po`.
   - [`previewMediaRewrite.ts#L27-L39`](../../cms/admin/src/builder/previewMediaRewrite.ts#L27-L39) (`rewriteRootRelativeUrl`) and CSS `url(...)` replacement in `applyPreviewMediaRewrites` ([`previewMediaRewrite.ts#L156-L169`](../../cms/admin/src/builder/previewMediaRewrite.ts#L156-L169)) rewrite `/media/` and `/themes/` relative URLs to `${origin}...`, omitting `/uploads/YYYY/MM/...`.

---

## Goals

- **G1 (`S01` — Complete Commerce Readable Media URLs):** All public Commerce projections (`ProductSummaryView`, `ProductView`, `ProductVariantView`, `ProductCategoryCardView`, `CartItemView`, `OrderItemDto` when publicly referenced, `WishlistItemView`, `ProductBatchItemDto`, and `Product` JSON-LD) emit `/uploads/YYYY/MM/<stem>-<8hex>.<ext>` via `current_media_location` + `readable_media_url` whenever a valid Format-2 active original path exists and public visibility holds, falling back to `/media/{id}/file` otherwise.
- **G2 (`S01` — Safe Preview & Locale/Reference Privacy):** Preview (`is_preview == true` / `include_drafts == true`) emits `/api/admin/media/{id}/file?v={version}` directly across Commerce products, variants, categories, catalogs, and cards (plus `rewrite_media_urls_in_value` covering `"image_url"` and `"gallery_urls"`), while public endpoints verify `_commerce_enabled`, active `content_types`/`taxonomy_definitions`, enabled public `site_locales` (with `multilingual_enabled`), and `media_is_referenced` (for historical orders) before emitting `/uploads/...`.
- **G3 (`S02` — Descriptive Blueprint & Demo Media Stems):** Both `storage/blueprint/media.rs` and `storage/blueprint/demo_media.rs` share a helper deriving stored filename stems from `item.file` leaf filename first, `item.title` second, and `item.key` third, preserving SHA-256 deduplication and `$media:<key>` logical resolution.
- **G4 (`S03` — Admin UX & Studio `srcDoc` Preview Parity):** Admin `isValidCalendarMediaPath` & `mediaPublicUrl` match Rust `validate_calendar_path` + `valid_readable_media_path` parity, **Copy URL** copies `${origin}${mediaPublicUrl(...)}`, `MediaDetailsPanel` displays `Public URL` in Technical Details when `details.pins.length > 0`, and `previewMediaRewrite.ts` rewrites validated `/uploads/YYYY/MM/...` URLs across attributes, `srcset`, and `<style>` `url(...)`.
- **G5 (Contracts & Code Hygiene):** `0` SQL migrations, `0` new dependencies, `100%` SQL in `storage/`, every touched source file `<= 600` LOC, and full backward compatibility on `/media/{id}/file`.

## Non-Goals

- **No SQLite migration or DB path rewrite:** Existing `media_assets.original_relative_path` values remain untouched; legacy rows without `original_relative_path` keep `/media/{id}/file`.
- **No removal of `/media/{id}/file`, `/thumbnail`, `/variant/{spec_ext}` or RichText `media_id` storage:** Content-addressed IDs remain the canonical internal reference and permanent alias.
- **No removal of the 8-hex suffix (`-<8hex>`) in `allocate_media_location`:** Retaining the short collision suffix ensures duplicate uploads in the same month do not collide and derivative filenames (`-thumbnail.png`, `-medium.webp`, `-large.webp`, `-full.webp`) never conflict with uploaded stems (e.g. a user uploading `product-medium.jpg`).
- **No filename exposure for unreferenced/draft/disabled-locale media:** Private Admin previews and unreferenced historical order snapshots always keep ID-based URLs (`/api/admin/media/...` or `/media/{id}/file`).

---

## Critical User Journeys (CUJs)

### CUJ-1: Storefront Shop, Product & Category Browsing (`S01`)
- **Given** Commerce is enabled on an active public locale with Format-2 Calendar Media images attached to a product (`featured_image`, `gallery_json`, `commerce_variants.image_media_id`) and its `product_cat` term (`featured_image_media_id`).
- **When** a visitor loads `/shop`, product detail, category cards, Quick View/Compare (`/api/public/commerce/products/batch`), Cart, or JSON-LD metadata.
- **Then** every image URL resolves as `/uploads/YYYY/MM/<readable-stem>-<8hex>.<ext>` and returns `HTTP 200`, while `/media/<64-hex>/file` continues returning identical bytes.

### CUJ-2: Draft Product Preview & Unpublished Order Snapshot (`S01`)
- **Given** a product or category preview runs in Studio/Admin Preview (`is_preview == true`), OR an old order references a snapshot `image_media_id_snapshot` whose product was later trashed or unpublished (or sits in a disabled locale).
- **When** an admin previews the draft page or inspects the order receipt (`lookup_public_order` / `get_admin_order_detail`).
- **Then** preview outputs `/api/admin/media/{id}/file?v={version}` (which `BuilderPreviewFrame.tsx` inlines cleanly with session credentials) and unreferenced/disabled order snapshots fall back to `/media/{id}/file` without exposing `/uploads/...` filenames.

### CUJ-3: Blueprint Theme Seed & Admin Copy URL (`S02`, `S03`)
- **Given** a theme blueprint declares `{ "key": "p1", "file": "assets/demo/ceramic-vase.jpg", "title": "Ceramic Vase" }` (or `data_base64` with `title`) and an admin opens Media Library or Media Picker.
- **When** the blueprint is applied and the admin clicks **Copy URL** or views Technical Details of a published-pinned asset.
- **Then** the stored file path is `/uploads/YYYY/MM/ceramic-vase-<8hex>.jpg`, **Copy URL** copies `${origin}/uploads/YYYY/MM/ceramic-vase-<8hex>.jpg`, Technical Details displays `Public URL` when pinned, and Studio `srcDoc` resolves `/uploads/...` against the live site origin.

---

## Technical Architecture & Changes

### 1. Shared Commerce Media Map, Preview Plumbing & Privacy Guards (`S01`)

Keep new SQL/visibility/hydration helpers centralized in [`product_media.rs`](../../cms/crates/opendash-engine/src/storage/commerce/product_media.rs) (`184` LOC) so `main_catalog_hydration.rs` (`584` LOC), `storefront_hydration.rs` (`568` LOC), and `cart.rs` (`567` LOC) stay well below `600` LOC:

- **Active Commerce Media Metadata & Public Visibility Gate (`product_media.rs`):**
  - Keep `filter_active_media_ids_in_conn` intact for callers that only need active ID sets (`product_ops.rs` admin list `thumbnail_media_id`).
  - Add `pub(super) struct ActiveCommerceMedia` holding `id`, `extension`, `version`, and `readable_path: Option<String>` (pre-validated via `crate::storage::media::current_media_location(original, thumb, &extension)` + `crate::storage::media::readable_media_url(&location.original_relative_path)`).
  - Add `pub(super) struct CommercePublicPolicy` loaded in 1 compact query helper `load_commerce_public_policy_in_conn(conn)` capturing: `commerce_enabled: bool`, `product_type_active: bool` (`content_types WHERE key = 'product' AND provider_status = 'active'`), `product_cat_public: bool` (`taxonomy_definitions WHERE key = 'product_cat' AND public = 1 AND provider_status = 'active' AND declaration_state = 'declared'`), and `public_locales: HashSet<String>` (`site_locales WHERE deleted_at IS NULL AND enabled = 1 AND (is_default = 1 OR (SELECT multilingual_enabled FROM site_locales_state WHERE id = 1) = 1)`).
  - Add `load_active_media_map_in_conn(conn, candidate_ids) -> ApiResult<HashMap<String, ActiveCommerceMedia>>` selecting `id, extension, original_relative_path, thumbnail_relative_path, version FROM media_assets WHERE lifecycle_state = 'active' AND id IN (SELECT value FROM json_each(?))`.
  - Add `resolve_commerce_media_url(media: &ActiveCommerceMedia, allow_readable: bool, is_preview: bool) -> String` (plus `media_url_from_map` and `resolve_summary_thumbnail_url_with_mode` in `product_media.rs`):
    - When `is_preview == true`: return `format!("/api/admin/media/{}/file?v={}", media.id, media.version.max(1))` directly (so `BuilderPreviewFrame.tsx`'s `PRIVATE_MEDIA_PATH` collector inlines it cleanly for both draft and published media).
    - When `is_preview == false && allow_readable`: return `media.readable_path.clone().unwrap_or_else(|| format!("/media/{}/file", media.id))`.
    - Otherwise (`!allow_readable`, e.g. disabled locale or commerce/taxonomy disabled): return `format!("/media/{}/file", media.id)`.
- **Callers Updated Across `storage/commerce/`:**
  - `storefront.rs`, `storefront_enrich.rs`, `main_catalog_hydration.rs`, `flash_sale_hydrate.rs`, `public_batch_hydrate.rs`, `related.rs`, `wishlist.rs`, `cart.rs` (`build_cart_view_in_conn` / `load_cart_view_by_token_hash`): load `active_media` + `CommercePublicPolicy`, compute `allow_readable = policy.can_expose_product_locale(&locale)` per row, and pass `(is_preview, allow_readable)` into `product_media` URL builders. (Extract `map_product_summary_row_with_media` or wrap existing helpers without bloating `cart.rs` or `main_catalog_hydration.rs`.)
  - Add `pub async fn query_public_products_with_preview_in_conn(conn, q, is_preview)` and keep `query_public_products_in_conn` delegating with `is_preview = false`; update `hydrate_main_catalog_and_facets_in_conn` (`main_catalog_hydration.rs#L364,L373`) to forward `is_preview`.
  - Add `pub async fn query_public_product_categories_filtered_with_preview_in_conn` (moving the category card query/mapping helper into `product_media.rs` if needed to avoid growing `storefront_hydration.rs`), keeping `query_public_product_categories_filtered_in_conn` delegating with `is_preview = false`. Inside it, join/check `m.extension`, `m.original_relative_path`, `m.thumbnail_relative_path`, `m.version`, enforce `policy.can_expose_product_cat_locale(locale)`, and resolve via `resolve_commerce_media_url`. Call `*_with_preview_in_conn(..., is_preview)` from `hydrate_commerce_blocks_in_conn` (`storefront_hydration.rs#L432`) and forward `is_preview` into `load_card_products_in_conn` (`storefront_hydration.rs#L516`, `storefront.rs#L456`, `flash_sale_hydrate.rs#L367`).
  - `order_queries.rs` (`load_order_items_in_conn`): batch-load unique `image_media_id_snapshot` entries through `product_media::resolve_publicly_referenced_media_urls_in_conn(conn, &img_ids)`, which checks both `load_active_media_map_in_conn` and `public_content::media_is_referenced_in_conn(conn, id)` so unpublished/trashed/disabled-locale order item snapshots preserve `/media/{id}/file`.
- **Single-Connection Extraction of `media_is_referenced_in_conn` & `term_view.rs` Preview Keys:**
  - In [`media_is_referenced.rs`](../../cms/crates/opendash-engine/src/storage/public_content/taxonomy_queries/media_is_referenced.rs), convert `media_is_referenced` and its internal helper queries (all `&SqlitePool` queries including the 4 inner `db.acquire().await?` blocks at `L270, L352, L422, L454`) to `pub(crate) async fn media_is_referenced_in_conn(conn: &mut SqliteConnection, id: &str) -> ApiResult<bool>`, with `pub async fn media_is_referenced(db: &SqlitePool, id: &str)` acquiring one connection and delegating.
  - In [`term_view.rs#L24-L54`](../../cms/crates/opendash-engine/src/content_render/term_view.rs#L24-L54) (`rewrite_media_urls_in_value`), extend object key rewriting from `["url", "thumbnail_url", "cover_url"]` to include `"image_url"`, and rewrite strings inside `"gallery_urls"` arrays starting with `"/media/"`.

### 2. Shared Blueprint & Demo Media Filename Stems (`S02`)

- Add `pub(super) fn preferred_blueprint_media_filename(file: Option<&str>, title: Option<&str>, key: &str, extension: &str) -> String` in [`storage/blueprint/media.rs`](../../cms/crates/opendash-engine/src/storage/blueprint/media.rs) and call it from both `commit_prepared_items` (`L230`) and [`storage/blueprint/demo_media.rs#L182`](../../cms/crates/opendash-engine/src/storage/blueprint/demo_media.rs#L182):
  1. Store `pub source_file: Option<String>` on `PreparedNewMedia` (`item.file.clone()`).
  2. Candidate selection order: (a) `file` leaf filename via `Path::file_name` when present; (b) `title.trim()` when it contains at least one alphanumeric Unicode character (`c.is_alphanumeric()`), formatted as `format!("{trimmed}.{extension}")` so titles like `"Vase 2.0"` do not lose `.0` in `rsplit_once('.')`; (c) `format!("{key}.{extension}")`.
  3. Normalize candidate stem with `opendash_core::package_storage::readable_stem(candidate, key)` (with `key` as non-empty fallback when `readable_stem` falls back, keeping punctuation-only inputs safe) and return `format!("{stem}.{extension}")`. `template.title`, `template.alt_text`, `$media:<key>` replacement, and content-SHA deduplication stay unchanged.

### 3. Admin Readable URL Parity, Technical Details & Studio Preview (`S03`)

- In [`cms/admin/src/api/media.ts`](../../cms/admin/src/api/media.ts):
  - Export `isValidCalendarMediaPath(path: string | null | undefined): path is string` and `mediaPublicUrl(asset: Pick<MediaAsset, 'id' | 'original_relative_path'>): string`, enforcing `(?!0000)[0-9]{4}/(?:0[1-9]|1[0-2])/[a-z0-9](?:[a-z0-9-]*[a-z0-9])?\.(?:jpg|png|webp|mp4)` and excluding Windows reserved device stems (`con`, `prn`, `aux`, `nul`, `com1`–`9`, `lpt1`–`9`) to match Rust `validate_calendar_path` + `valid_readable_media_path` + `validate_safe_relative_key`.
- In [`MediaDetailsPanel.tsx`](../../cms/admin/src/features/media/MediaDetailsPanel.tsx) & [`MediaPicker.tsx`](../../cms/admin/src/features/media/MediaPicker.tsx):
  - Update **Copy URL** to copy `${location.origin}${mediaPublicUrl(active)}` (`inspected` in `MediaPicker`).
  - Inside `MediaDetailsPanel` Technical Details `<dl>`, render `<dt>{__('Public URL')}</dt><dd className="od-media-break"><code className="od-media-code">{publicHref}</code></dd>` when `details && details.pins.length > 0` (using existing `msgid "Public URL"` and Style A classes; unpinned assets keep the existing footer notice at `L354` without contradiction).
- In [`cms/admin/src/builder/previewMediaRewrite.ts`](../../cms/admin/src/builder/previewMediaRewrite.ts):
  - Export `READABLE_MEDIA_PATH = /^\/uploads\/(?!0000)[0-9]{4}\/(?:0[1-9]|1[0-2])\/([a-z0-9](?:[a-z0-9-]*[a-z0-9])?)\.(?:jpg|png|webp|mp4)$/` (plus reserved Windows stem check matching `api/media.ts`).
  - Update `rewriteRootRelativeUrl` (`L27-L39`) to rewrite validated `READABLE_MEDIA_PATH` strings to `${origin}${raw}`, and update `scopedStyles` CSS `url(...)` replacement in `applyPreviewMediaRewrites` ([`L156-L169`](../../cms/admin/src/builder/previewMediaRewrite.ts#L156-L169)) to rewrite `/uploads/...` URLs exclusively through `rewriteRootRelativeUrl` (supporting unquoted, single-quoted, and double-quoted `url(...)` while leaving `/uploads/0000/...` or traversal paths untouched).

---

## Detailed Implementation Plan

### Slice S01: Commerce Readable Media Hydration, Preview Plumbing & Privacy Guards

- **Dependencies:** None.
- **File Ownership:**
  - `cms/crates/opendash-engine/src/storage/commerce/product_media.rs`
  - `cms/crates/opendash-engine/src/storage/commerce/storefront_enrich.rs`
  - `cms/crates/opendash-engine/src/storage/commerce/storefront.rs`
  - `cms/crates/opendash-engine/src/storage/commerce/storefront_hydration.rs`
  - `cms/crates/opendash-engine/src/storage/commerce/main_catalog_hydration.rs`
  - `cms/crates/opendash-engine/src/storage/commerce/flash_sale_hydrate.rs`
  - `cms/crates/opendash-engine/src/storage/commerce/public_batch_hydrate.rs`
  - `cms/crates/opendash-engine/src/storage/commerce/related.rs`
  - `cms/crates/opendash-engine/src/storage/commerce/wishlist.rs`
  - `cms/crates/opendash-engine/src/storage/commerce/cart.rs`
  - `cms/crates/opendash-engine/src/storage/commerce/order_queries.rs`
  - `cms/crates/opendash-engine/src/storage/commerce/cart_cookies.rs`
  - `cms/crates/opendash-engine/src/storage/public_content/taxonomy_queries/media_is_referenced.rs`
  - `cms/crates/opendash-engine/src/content_render/term_view.rs`
- **Acceptance Criteria:**
  1. All public Commerce product, variant, gallery, category card, flash sale, related, wishlist, batch, cart, and JSON-LD `image` payloads emit `/uploads/YYYY/MM/...` for active Format-2 assets when Commerce, CPT/taxonomy, and public locale are active, falling back to `/media/{id}/file` when `original_relative_path` is `None` or public visibility does not hold.
  2. Preview mode (`is_preview == true`) is propagated through `hydrate_commerce_blocks_in_conn`, `main_catalog_hydration`, `query_public_products_with_preview_in_conn`, `query_public_product_categories_filtered_with_preview_in_conn`, and `load_card_products_in_conn`, emitting `/api/admin/media/{id}/file?v={version}` directly, while `rewrite_media_urls_in_value` also rewrites `"image_url"` and `"gallery_urls"`.
  3. `order_queries::load_order_items_in_conn` checks `media_is_referenced_in_conn` (with all `&SqlitePool` / `db.acquire()` calls converted to `&mut *conn`) so historical/unreferenced order snapshots keep `/media/{id}/file`.
  4. All modified Rust files remain `<= 600` LOC (verified via `check-standards.py`) and pass `python3 cms/scripts/run-tests.py --check`.
- **Rollback:** Revert the `S01` commit on `feat/commerce-readable-media-urls`.

### Slice S02: Descriptive Blueprint & Demo Media Filename Stems

- **Dependencies:** `S01`.
- **File Ownership:**
  - `cms/crates/opendash-engine/src/storage/blueprint/media.rs`
  - `cms/crates/opendash-engine/src/storage/blueprint/demo_media.rs`
- **Acceptance Criteria:**
  1. `PreparedNewMedia` retains `source_file: Option<String>` and both `media.rs` and `demo_media.rs` call `preferred_blueprint_media_filename` (`item.file` leaf -> alphanumeric `item.title` -> `item.key`).
  2. Titles containing dots (such as `"Vase 2.0"`) retain full readable stems (`vase-2-0-<8hex>.<ext>`), punctuation-only titles fall back cleanly to `item.key`, and `$media:<key>`, `title`/`alt_text`, and SHA-256 deduplication stay unchanged.
  3. Files stay `<= 600` LOC and pass `python3 cms/scripts/run-tests.py --check`.
- **Rollback:** Revert the `S02` commit on `feat/commerce-readable-media-urls`.

### Slice S03: Admin Readable Copy URL, Studio Preview Rewrite & Automated Tests

- **Dependencies:** `S01`, `S02`.
- **File Ownership:**
  - `cms/admin/src/api/media.ts`
  - `cms/admin/src/features/media/MediaDetailsPanel.tsx`
  - `cms/admin/src/features/media/MediaPicker.tsx`
  - `cms/admin/src/builder/previewMediaRewrite.ts`
  - `cms/admin/scripts/test-responsive-media-preview.mjs`
  - `cms/crates/opendash-server/tests/commerce/storefront_and_blocks.rs`
  - `cms/crates/opendash-server/tests/commerce/storefront_ux_and_media.rs`
  - `cms/crates/opendash-server/tests/ops/blueprint_v1_2.rs`
- **Acceptance Criteria:**
  1. `isValidCalendarMediaPath` and `mediaPublicUrl` enforce Rust parity (`(?!0000)` year, month `01..=12`, valid stems excluding Windows device names, allowed extensions); **Copy URL** in both `MediaDetailsPanel` and `MediaPicker` copies `${location.origin}${mediaPublicUrl(...)}`, and Technical Details renders `Public URL` when `details.pins.length > 0`.
  2. `previewMediaRewrite.ts` rewrites validated `/uploads/YYYY/MM/...` URLs in attributes, `srcset`, and `<style>` `url(...)` while leaving `0000`, reserved device stems, or traversal paths untouched, verified by unit assertions in `test-responsive-media-preview.mjs`.
  3. Update existing strict `/media/{id}/file` assertions (`storefront_ux_and_media.rs#L151-L155`, `storefront_and_blocks.rs#L731,L742,L768` with preview using `/api/admin/media/...`, and `blueprint_v1_2.rs#L875`) and add integration coverage for readable `/uploads/...` URLs + `HTTP 200` bytes on products, variants, categories, cart, JSON-LD, and orders, plus privacy fallback on unreferenced order snapshots / disabled locales and Blueprint `item.file` / `item.title` stems.
  4. All modified TypeScript/Rust files pass Tier 1 checks (`check-tier1-fast.py`, `npm run build`, `run-tests.py --changed`).
- **Rollback:** Revert the `S03` commit on `feat/commerce-readable-media-urls`.

### Verification Plan

1. **Tier 0 between slices (`S01`, `S02`):** Run `python3 cms/scripts/run-tests.py --check` (and `npm --prefix cms/admin run typecheck` on Admin edits); create slice checkpoint commits without building release binaries.
2. **Tier 1 final verification (once after `S03` + single `origin/main` sync):**
   - `python3 cms/scripts/check-tier1-fast.py` (includes `check-standards.py`, `check-plans.py`, `check-agent-artifacts.py`, `rustfmt --check`, `check-i18n.mjs --strict`, and all 27 Admin JS unit scripts including `test-responsive-media-preview.mjs`).
   - `npm --prefix cms/admin run build`
   - `python3 cms/scripts/run-tests.py --changed`
   - `git diff --check`
3. **Drift Check:** Run a scoped `/egm-drift-report` before opening the single Feature PR `feat/commerce-readable-media-urls`.

---

## Design Review

- **Round 1 (`2026-12-18`, baseline `b044a6cc`):** Scoped review completed by `egm-structural` (`0 Blocker`, `0 Major`, `3 Nits`) and `egm-codebase-details` (`1 Blocker`, `5 Major`, `2 Minor`, `1 Nit`). All findings were resolved directly in this draft:
  - Fixed Commerce preview inlining (`resolve_commerce_media_url` emits `/api/admin/media/{id}/file?v={v}` directly in preview + full `is_preview` propagation to categories/catalog/cards/flash-sales + `rewrite_media_urls_in_value` `image_url`/`gallery_urls`).
  - Added explicit `600`-LOC headroom protections for `main_catalog_hydration.rs` (`584` LOC), `storefront_hydration.rs` (`568` LOC), and `cart.rs` (`567` LOC) by hosting helpers in `product_media.rs`.
  - Extended public Commerce visibility checks (`CommercePublicPolicy` with `_commerce_enabled`, `provider_status`, `site_locales`, and `multilingual_enabled`) across all Commerce hydration endpoints and specified full connection conversion for `media_is_referenced_in_conn`.
  - Fixed exact `cart.rs` function names (`load_cart_snapshot_in_conn`, `build_cart_view_in_conn`, `load_cart_view_by_token_hash`), added `blueprint/demo_media.rs` + `readable_stem` normalization safeguards, aligned TS/Rust `(?!0000)` + extension + reserved-name parity, gated Admin Technical Details `Public URL` row on `details.pins.length > 0`, and listed existing Rust test assertions to update in `S03`.
