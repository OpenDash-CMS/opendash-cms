# Đặc tả Thiết kế: Tùy biến Đường dẫn Ecommerce (`Settings → Permalinks → Ecommerce`), Dựng Trang `/shop` Kéo-Thả Builder & Chọn Nhanh Link Cửa Hàng Trong Menu Studio

- **Slug:** `storefront-shop-builder-and-permalinks`
- **Status:** Verified (Tier-2 `--release` [2026-12-16](../verification/2026-12-16-v0-5-0-release-verified.md))
- **Date:** 2026-12-14
- **Author:** Orion / Elephant (Antigravity)
- **Baseline:** `main` @ `30af952a` (PR #783)
- **Worktree & Branch:** ``../../worktrees/orion-shop-builder-permalinks`` (`feat/shop-builder-permalinks`)
- **Migrations:** `0` SQL migrations · **Dependencies:** `0` new Cargo crates or npm packages
- **Approved By:** Owner
- **Approval Evidence:** Owner approved the finalized EGM spec (after 2-round Goldfish review) in chat ("duyệt") on 2026-12-14.
- **Goldfish Review:** Verified against live codebase contracts via `egm-implementation-readiness` (2 rounds on 2026-12-14: Round 1 identified 4 Blocker / 4 Major / 3 Minor -> all resolved; Round 2 identified 1 Blocker / 2 Major / 1 Minor -> resolved in current spec: full-document `{{ od_content() }}` envelope for `commerce_shop_shell_html`, `(locale, unprefixed source_path)` on `entry_redirects` + redirect error ownership in `opendash-core/engine/server`, `<AdminTabs>` hoisted outside `<form>` & `{saved && draft}`, and `GET | HEAD` scope on `seo.rs` bypass).

---

## 1. Bối cảnh & Vấn đề Cần Giải quyết

1. **Trang `/shop` chưa hỗ trợ dựng/sửa kéo-thả trong Studio:**
   - Trong [provisioning.rs](../../cms/crates/opendash-engine/src/storage/commerce/provisioning.rs), CPT `product` giữ cố định `has_archive = false` để không sinh archive dư thừa tại `/products`, vì cửa hàng dùng route chuyên biệt `/shop` ([storefront_context.rs](../../cms/crates/opendash-server/src/routes/commerce/storefront_context.rs#L46)).
   - Hiện tại `list_studio_targets` ([list_studio_targets.rs](../../cms/crates/opendash-engine/src/storage/overrides/candidates/list_studio_targets.rs#L95)) chỉ sinh `archive:type:<key>` khi `has_archive == true`. Vì vậy dù [studioTemplateGroups.ts](../../cms/admin/src/studio/studioTemplateGroups.ts#L104-L205) đã chuẩn bị sẵn khe `ECOMMERCE → Product & catalog → Shop` và mục `Shop` trên thanh `Previewing`, server không phát sinh target `archive:type:product`, và `/shop` ngoài public mới render template MiniJinja cứng ([shop.html](../../cms/crates/opendash-server/src/builtin_themes/commerce/shop.html)).
   - Ngoài ra, block `core/product-list` ([product-list/block.json](../../cms/crates/opendash-server/src/builtin_blocks/product-list/block.json), [core_query_sets.rs](../../cms/crates/opendash-core/src/block_schema/field_sets/core_query_sets.rs#L166-L270)) mới chỉ có `query_mode = dynamic | manual`, chưa đọc bộ lọc URL động (`?q=`, `?category=`, `?tag=`, `?sort=`, `?min_price=`, `?max_price=`, `?in_stock=`, `?on_sale=`, `?stars=`, `?attr.<code >=`, `?page=`) và chưa có phân trang (`show_pagination`).
2. **Đường dẫn 7+1 tuyến Storefront bị hardcode:**
   - Các tuyến `/shop`, `/cart`, `/checkout`, `/order-received`, `/orders/lookup`, `/account`, `/account/orders`, `/downloads/claim` hiện bị hardcode ở `StorefrontRoute`, `CommerceShellConfig`, `public_storefront.rs`, `public_cart.rs`, `public_catalog.rs`, `checkout.rs`, `orders.rs`, `orders_gateway.rs`, `blocks_commerce/*`, `cart-badge/block.json` và `opendash-commerce.js`.
   - Hệ thống kiểm soát đụng độ route ([live_claims.rs](../../cms/crates/opendash-engine/src/storage/permalinks/live_claims.rs), [sync_claims_with_options_and_swap_and_limit.rs](../../cms/crates/opendash-engine/src/storage/permalinks/types/sync_claims_with_options_and_swap_and_limit.rs), [rules.rs](../../cms/crates/opendash-engine/src/storage/redirects/rules.rs), [seo.rs](../../cms/crates/opendash-server/src/routes/seo.rs), [is_reserved_route_root.rs](../../cms/crates/opendash-engine/src/storage/seo/route_validation/is_reserved_route_root.rs), [translationlinksummary.rs](../../cms/crates/opendash-engine/src/storage/entries/slug_resolution/translationlinksummary.rs)) chưa xem đường dẫn storefront là tuyến đang chiếm chỗ sống và còn để lọt `manual_redirects` / `permalink_route_redirects` đè lên URL cửa hàng.
3. **Chèn link Cửa hàng vào Menu Studio còn thủ công:**
   - Hộp thoại `+ Add item` trong [StudioMenuManager.tsx](../../cms/admin/src/studio/StudioMenuManager.tsx#L548-L553) chỉ có 3 tab (`Page / post`, `Taxonomy term`, `URL`).

### Phạm vi Không làm (Explicit Non-Goals)

- **Không thêm 7 CPT Page ảo trong bảng `content_entries`:** Giữ mô hình Route Storefront cốt lõi và 7 trang giao dịch HTML/CSS chuẩn theo [commerce-simplification.md](commerce-simplification.md).
- **Không bật `product.settings.has_archive = true`:** Không sinh archive `/products` trùng với `/shop`.
- **Không tự tạo `manual_redirects` cho URL cửa hàng cũ khi đổi slug:** Hiển thị banner cảnh báo SEO dẫn tới `#/redirects` giống các tab Permalink khác và cập nhật nguyên tử `site_menu_items`.
- **Không thêm SQL migration hay dependency mới:** Slug lưu ngay trong `_commerce_settings` (`site_global_option_values`, 0 migration).

---

## 2. Kiến trúc & Hợp đồng Chi tiết

### 2.1. Nguồn Sự thật Đơn cho Slug Storefront (`StorefrontSlugsV1`)

Tạo module mới `cms/crates/opendash-core/src/commerce/storefront_slugs.rs` (re-export qua `opendash_core::commerce`, giữ [validation.rs](../../cms/crates/opendash-core/src/commerce/validation.rs) dưới ngưỡng `600` LOC):

```rust
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StorefrontSlugsV1 {
    #[serde(default = "default_shop_slug")]
    pub shop: String,            // mặc định "shop" -> "/shop"
    #[serde(default = "default_cart_slug")]
    pub cart: String,            // mặc định "cart" -> "/cart"
    #[serde(default = "default_checkout_slug")]
    pub checkout: String,        // mặc định "checkout" -> "/checkout"
    #[serde(default = "default_order_received_slug")]
    pub order_received: String,  // mặc định "order-received" -> "/order-received"
    #[serde(default = "default_orders_lookup_slug")]
    pub orders_lookup: String,   // mặc định "orders/lookup" -> "/orders/lookup"
    #[serde(default = "default_account_slug")]
    pub account: String,         // mặc định "account" -> "/account"
    #[serde(default = "default_downloads_claim_slug")]
    pub downloads_claim: String, // mặc định "downloads/claim" -> "/downloads/claim"
}
```

- **Tuyến dẫn xuất `AccountOrders`:** Tự sinh `"{account}/orders"` (mặc định `"/account/orders"`), không tách ô nhập riêng.
- **Đường dẫn mặc định sản phẩm đơn (`product` CPT):** Không còn seed ghi đè `"product" -> "products"` trong [provisioning.rs](../../cms/crates/opendash-engine/src/storage/commerce/provisioning.rs), nên URL mặc định của từng sản phẩm kế thừa chuẩn CPT `/product/<slug>` (`Products: /product/sample-entry`), trong khi mọi custom base do Admin chủ động lưu ở `Settings → Permalinks → CPTs` vẫn được giữ nguyên.
- **Nhúng vào `CommerceSettingsV1`:** Thêm `#[serde(default)] pub slugs: StorefrontSlugsV1` vào `CommerceSettingsV1`. `CommerceSettingsV1::validate` gọi `self.slugs.normalize_and_validate()`.
- **Quy tắc chuẩn hóa & kiểm tra (`normalize_and_validate`):**
  1. Trim whitespace và cắt `/` đầu/cuối trên mọi field; cấm rỗng (`/` trang chủ).
  2. Chỉ nhận `1..=2` segment phân tách bởi `/`; mỗi segment phải khớp kebab-case ASCII `^[a-z0-9]+(-[a-z0-9]+)*$` dài `1..=64` ký tự; tổng chiều dài subpath `<= 96` bytes.
  3. Segment đầu (`seg0`) không được thỏa `opendash_core::id::is_reserved_system_root(seg0)`.
  4. Cả **8** subpath dẫn xuất (`shop`, `cart`, `checkout`, `order_received`, `orders_lookup`, `account`, `{account}/orders`, `downloads_claim`) phải **đôi một khác nhau** (cho phép `account = "orders"` song song `orders_lookup = "orders/lookup"` vì subpath đầy đủ khác nhau, cấm 2 tuyến bất kỳ cùng một subpath).

### 2.2. Bảo vệ Writer, Endpoints `commerce-permalinks`, Va chạm Hai chiều & Cập nhật Menu

1. **Chống ghi đè ngầm ở Store Settings (`PUT /api/admin/commerce/settings`):**
   - Trong `save_commerce_settings_in_tx` ([commerce_settings.rs](../../cms/crates/opendash-engine/src/storage/settings/commerce_settings.rs)), bên trong transaction `BEGIN IMMEDIATE`, luôn đọc `current = get_commerce_settings_in_conn(conn).await?` và **gán `settings.slugs = current.slugs`** trước khi validate/ghi. Mọi lưu cài đặt cửa hàng thường sẽ không làm mất slug đã tùy biến hoặc lách kiểm tra va chạm route.
2. **Endpoints chuyên biệt (`cms/crates/opendash-server/src/routes/commerce/admin_permalinks.rs`, mount qua [routes/commerce/mod.rs](../../cms/crates/opendash-server/src/routes/commerce/mod.rs)):**
   *(Lưu ý: Settings chung nằm ở file phẳng `routes/settings.rs` dài `587/600` LOC — không tạo thư mục `routes/settings/` tránh lỗi Rust `E0761`, và không dồn thêm vào `settings.rs`.)*
   - **`GET /api/admin/settings/commerce-permalinks`:**
     - Auth & Headers: `require_admin(&headers, &state.db)` (chỉ Admin được xem, đồng bộ `permalinks_get` tại `routes/settings.rs:407`), trả kèm `no_store_headers(Some(version))` (`Cache-Control: no-store`, `ETag: "vN"`). Cho phép Admin đọc cả khi `commerce_enabled == false` để xem/chỉnh trước lúc bật Commerce.
     - Payload: `{ slugs, resolved_urls, version, updated_at, commerce_enabled }`.
   - **`PUT /api/admin/settings/commerce-permalinks`:**
     - Auth & Guards: `AdmittedMutation`, `require_admin_with_csrf`, `forbid_bearer_token(&actor)`, kiểm tra `safe_mode` (giống [admin_settings.rs](../../cms/crates/opendash-server/src/routes/commerce/admin_settings.rs#L90-L95)), `parse_if_match(&headers)` bắt buộc `If-Match` (`428` khi thiếu, `412` khi lệch `_commerce_settings_version`), phản hồi dùng `no_store_headers(Some(saved.version))`.
     - Validation cú pháp/trùng nội bộ `StorefrontSlugsV1::normalize_and_validate()` trả **`422 Unprocessable Entity`** (`ApiError::unprocessable`, nhất quán với `save_commerce_settings_in_tx` tại `commerce_settings.rs:101`).
     - Trong `save_commerce_permalinks_in_tx` (`storage/settings/commerce_permalinks.rs`) dưới `begin_admin_write(db, actor, false)` (`BEGIN IMMEDIATE`):
       1. Kiểm tra CAS `_commerce_settings_version`.
       2. Nạp `default_locale`, các locale đang bật (`sl.enabled = 1 AND sl.deleted_at IS NULL AND (sl.is_default = 1 OR multilingual_enabled = 1)`), `secondary_roots`, và `site_reading_settings`.
       3. Đối soát xung đột trên mọi locale đang bật cho cả 8 subpath (hàm dùng chung `check_commerce_slugs_collisions_in_conn(&mut conn, &slugs) -> Result<(), PermalinkPutError>`):
          - Với `default_locale`: cấm `is_secondary_locale_root(seg0, &secondary_roots)` (`existing_target = "locale:<seg0>"`).
          - Kiểm tra claim công khai sống trong `permalink_route_claims` (`home`, `entry`, `archive`, `term`, không tính bản thân `commerce`).
          - Kiểm tra `/posts` mặc định tại locale có `posts_page_id IS NULL` (`existing_target = "archive:post"`).
          - Kiểm tra `manual_redirects WHERE enabled = 1` (`existing_target = "redirect"`).
          - Bất kỳ va chạm nào trả HTTP **`409 Conflict`** cùng JSON chuẩn `PermalinkConflictError` (`{ error, total_conflicts, truncated, conflicts }`).
       4. Dọn nguyên tử các auto-redirect lịch sử bị tuyến mới giành lại bên trong `BEGIN IMMEDIATE`:
          - Xóa khỏi `permalink_route_redirects` theo `source_path` đã gắn tiền tố locale (`WHERE source_path IN (...new_prefixed_paths)`).
          - Xóa khỏi `entry_redirects` theo cặp `(locale, source_path)` **không gắn tiền tố locale** (`WHERE locale = ?loc AND source_path = ?unprefixed_subpath` cho mọi locale đang bật & subpath mới), đồng bộ chuẩn lưu trữ `storage/seo/entry_routes.rs:289` và hành vi claim route mới ghi đè auto-redirect cũ của `sync_claims`.
       5. **Cập nhật nguyên tử `site_menu_items` chống đụng độ hoán đổi (`shop <-> cart`):**
          - Thu thập bản đồ `rename_map: BTreeMap<String, String>` gồm mọi cặp `(old_path, new_path)` thực sự đổi across tất cả `site_locales WHERE deleted_at IS NULL` (`prefix_for_locale`), bao gồm cả dạng chuẩn `/old` và có dấu `/` cuối `/old/` (đưa về `/new`).
          - Thực thi **1 câu lệnh `UPDATE site_menu_items` duy nhất bằng `CASE external_url ... END`** (đọc danh sách `(id, menu_id, external_url)` cần đổi hoặc bind biểu thức `CASE` trong 1 lượt SQL `WHERE target_kind = 'external' AND external_url IN (...)`) để tránh vòng lặp cặp đổi đè chéo khi admin tráo hai slug (`shop` ↔ `cart`).
          - Tăng `site_menus.version = version + 1, updated_at = datetime('now')` cho các `menu_id` bị tác động.
       6. Ghi `_commerce_settings` (`slugs` mới), tăng `_commerce_settings_version`, commit transaction và gọi `SiteCacheEpoch::global().bump()`.
   - Cập nhật [M8_WRITER_INVENTORY.md](../contracts/M8_WRITER_INVENTORY.md) cho `PUT /api/admin/settings/commerce-permalinks`.

3. **Bảo vệ Hai Chiều Đầy Đủ (Permalinks chuẩn, Entries, Redirects, `toggle_commerce`, Locales):**
   - Tạo helper dùng chung `load_active_commerce_storefront_path_kinds_in_conn(conn) -> ApiResult<BTreeMap<String, &'static str>>` (trong `storage/permalinks/types/commerce_claims.rs`, re-export qua `storage::permalinks`): trả rỗng khi `!is_commerce_enabled_in_conn(conn)`; trả đủ `8 × active_locales` paths với nhãn `"commerce"` khi Commerce đang bật.
   - Áp dụng đồng bộ vào **7** điểm kiểm tra:
     1. **`find_live_claim_kinds_for_paths_in_conn` ([live_claims.rs](../../cms/crates/opendash-engine/src/storage/permalinks/live_claims.rs)):** Hợp nhất thêm `"commerce"` vào bản đồ claim sống.
     2. **`manual_redirects` ([redirects/mod.rs](../../cms/crates/opendash-engine/src/storage/redirects/mod.rs), [rules.rs](../../cms/crates/opendash-engine/src/storage/redirects/rules.rs), [graph_and_import.rs](../../cms/crates/opendash-engine/src/storage/redirects/graph_and_import.rs)):** `create_manual_redirect`, `update_manual_redirect_cas`, và `import_manual_redirects_csv` **từ chối (`409 Conflict` / `RedirectStorageError::ConflictWithLiveRoute` -> HTTP `409` tại `routes/redirects/mod.rs` / `CsvRowError::ConflictsWithLiveCommerce` tại `opendash-core/src/redirects/mod.rs`)** nếu `find_live_claim_kinds_for_paths_in_conn` trả về `"commerce"` cho `source_path` (kể cả khi import `Overwrite` hoặc cập nhật bật lại).
     3. **`seo.rs` ([routes/seo.rs](../../cms/crates/opendash-server/src/routes/seo.rs#L193-L286)):** Trên request `Method::GET | Method::HEAD`, chuẩn hóa 301 dấu `/` cuối (bảo toàn query string), rồi kiểm tra xem `lookup_path` có khớp tuyến storefront sống khi `services.commerce_enabled == true` không (`is_active_commerce_storefront_path`): **ưu tiên tuyến Commerce sống vượt trên `find_active_manual_redirect` và auto-redirect lịch sử (`resolved.redirect == true`)**, chỉ giữ auto-redirect/manual-redirect cho các path không phải tuyến Commerce đang hoạt động.
     4. **`storage/permalinks/types/commerce_claims.rs` (gọi từ [sync_claims_with_options_and_swap_and_limit.rs](../../cms/crates/opendash-engine/src/storage/permalinks/types/sync_claims_with_options_and_swap_and_limit.rs) để không vượt ngưỡng `1021/1021` LOC):**
        - Mọi claim đề xuất (`entry` kể cả `draft` chưa xóa, `archive`, `term`) và mỗi `pattern` (kể cả `post_structure` bắt đầu bằng `%category%`) không được trùng bất kỳ path Commerce đang bật nào -> `collector.record(..., "commerce:storefront", ...)`.
        - Mở rộng `forbidden_cat_first_segs` (khi `post_structure` bắt đầu bằng `%category%`) để chặn slug category trùng `seg0` của tuyến Commerce đang bật.
        - Bắt xung đột khi `secondary_roots` trùng với `seg0` của các tuyến Commerce ở `default_locale` (khi bật đa ngôn ngữ hoặc thêm ngôn ngữ mới tại [locales/mutations.rs](../../cms/crates/opendash-engine/src/storage/settings/locales/mutations.rs)).
     5. **`validate_route_claim_in_tx` ([is_reserved_route_root.rs](../../cms/crates/opendash-engine/src/storage/seo/route_validation/is_reserved_route_root.rs)):** Chặn custom entry path (`409 Conflict`) nếu trùng 1 trong 8 tuyến Commerce đang bật tại các locale đang kích hoạt (của `entry_locale`).
     6. **`resolve_auto_unique_slug_for_locale_in_tx` ([translationlinksummary.rs](../../cms/crates/opendash-engine/src/storage/entries/slug_resolution/translationlinksummary.rs#L482)):** Kiểm tra `commerce_paths.contains_key(&effective_path)` khi tạo tự động slug entry mới (tạo Page `"Shop"` tự sinh `shop-2`, trong khi nhập tay slug `"shop"` cho draft/published bị `sync_claims` chặn `409`).
     7. **`toggle_commerce(true)` ([provisioning.rs](../../cms/crates/opendash-engine/src/storage/commerce/provisioning.rs#L73-L258)):** Trước khi bật `_commerce_enabled = true`, gọi `check_commerce_slugs_collisions_in_conn` kiểm tra `StorefrontSlugsV1` đang lưu với `permalink_route_claims`, `manual_redirects WHERE enabled = 1`, `secondary_roots` và `/posts`. Nếu xung đột trả `409 Conflict` kèm chi tiết tuyến đụng để Admin vào `#/settings/permalinks?tab=ecommerce` chỉnh slug trước khi bật.

### 2.3. Lan tỏa Slug Tới Toàn Bộ Runtime, Email Checkout & JS

- `PublicRenderServices` ([types.rs](../../cms/crates/opendash-server/src/routes/public_content/types.rs), [services.rs](../../cms/crates/opendash-server/src/routes/public_content/services.rs)): nạp `storefront_slugs: Option<StorefrontSlugsV1>` ngay khi `commerce_enabled == true`.
- `CommerceShellConfig` ([document_compose.rs](../../cms/crates/opendash-engine/src/content_render/document_compose.rs#L98-L148)): truyền đầy đủ `shop_url`, `cart_url`, `checkout_url`, `orders_lookup_url`, `account_url`, `account_orders_url`, `order_received_url` vào JSON `#od-commerce-config`.
- `opendash-commerce.js` ([opendash-commerce.js](../../cms/crates/opendash-server/src/builtin_themes/opendash-commerce.js#L26-L34, #L1172)): đọc `shellCfg.order_received_url` làm fallback an toàn thay cho `"/order-received?order=..."`.
- `StorefrontRoute` & `StorefrontUrlSet` ([storefront_context.rs](../../cms/crates/opendash-server/src/routes/commerce/storefront_context.rs)): bỏ toàn bộ chuỗi cố định `"/shop"`, `"/cart"`… thay bằng phương thức nhận `&StorefrontSlugsV1`; `resolve_storefront_route(db, lookup_path)` đọc `StorefrontSlugsV1` từ DB.
- `public_storefront.rs`, `storefront_taxonomy.rs`, `public_catalog.rs`, `public_cart.rs`, `storefront_document.rs`, `public_checkout.rs`: sử dụng `StorefrontUrlSet` (bao gồm `public_cart.rs:154` redirect về `cart_url`, `public_catalog.rs:106` trả `shop_url`, `public_checkout.rs` dùng `urls.order_received_url`).
- `checkout.rs` (`execute_checkout` cả 2 nhánh `Replayed` tại L193 & `Created` tại L511/L525 — nạp `order.locale`, `default_locale`, `origin_base`, `StorefrontSlugsV1`), `orders.rs` (`transition_order_payment` L346), và `orders_gateway.rs` (L245): tạo `redirect_url = "{prefix}/{order_received}?order={order_number}"` và link tải sản phẩm số `"{origin_base}{prefix}/{downloads_claim}?grant={gid}&token={tok}"`.
- `core/cart-badge` ([cart-badge/block.json](../../cms/crates/opendash-server/src/builtin_blocks/cart-badge/block.json#L17-L22)) & `blocks_commerce/{mod, cart_widgets, categories_search, facets}.rs`: đổi default `href` ở `cart-badge/block.json` thành `""`; tại `cart_widgets.rs:26-34` khi `raw_href.is_empty() || raw_href == "/cart"` tự động trỏ về `slugs.cart` qua helper `storefront_url(state, role)` (và `render_default_single_product_section` cũng dùng `storefront_url` thay `"/shop"`). `BuilderCommerceHydration` mang theo `slugs: StorefrontSlugsV1`.

### 2.4. Dựng Trang `/shop` Kéo-Thả Builder (`archive:type:product`)

1. **Tên Block Hợp Lệ Trong Codebase (`opendash-server/src/builtin_blocks/`):**
   - Toàn bộ thiết kế sử dụng đúng 5 block commerce danh mục đã đăng ký trong hệ thống: `core/product-search`, **`core/product-filters`**, **`core/product-sort`**, **`core/product-active-filters`**, và `core/product-list` (chứa `core/product-card`). *(Không dùng ID giả định `core/product-facets`.)*
2. **Cô lập Target Studio & Chặn Rơi Nhầm Về Blog `archive.html`:**
   - [list_studio_targets.rs](../../cms/crates/opendash-engine/src/storage/overrides/candidates/list_studio_targets.rs):
     - Cả **3 vòng lặp** (`content_types`, `theme.manifest.templates`, và `overrides_list`) phải kiểm tra `commerce_enabled`: chỉ phát `archive:type:product` (`label = "Shop"`) khi `commerce_enabled == true`, và **lọc bỏ** ở cả 3 vòng (kể cả override cũ trong DB hoặc file theme) khi `commerce_enabled == false`.
   - [publictemplatecontext.rs](../../cms/crates/opendash-engine/src/storage/overrides/candidates/publictemplatecontext.rs#L101-L107, #L208-L211): cả `build_candidates(PublicTemplateContext::Archive { content_type })` lẫn `build_reset_candidate_chain_for_locale_in_conn` khi `content_type == "product"` **chỉ trả `[archive:type:product]`**, tuyệt đối không thêm `archive` hay `index` của blog.
3. **Hỗ trợ Mọi Theme Khi Thiếu `archive-product.html` (`source.is_none()`) qua 6 Lớp Nhất Quán:**
   - Tạo `cms/crates/opendash-engine/src/storage/overrides/commerce_shop_template.rs` cung cấp:
     - `default_commerce_shop_document()`: `BuilderDocument` v2 chuẩn gồm `core/section` chứa bố cục Shop (`core/product-search`, `core/product-active-filters`, `core/product-filters`, `core/product-sort`, `core/product-list` với `query_mode: "main_catalog"`, `limit: 12`, `columns: {desktop: 3, tablet: 2, mobile: 1}`, `show_pagination: true`, `show_quick_add: true`, `show_badges: true`, `show_rating: true`, `show_category: true`), không gắn khóa `edit_policy` để `Studio → Themes → Reset` ([theme_override_ops.rs](../../cms/crates/opendash-engine/src/storage/overrides/theme_override_ops.rs#L89-L93)) luôn sạch.
     - `commerce_shop_shell_html(active: Option<&ActiveTheme>) -> String`: Khung **HTML5 full-document đầy đủ** vượt qua `prepare_full_document_source_for_template` và khớp chuẩn thay thế `{{ od_content() }}` của `preview_document.rs:211-216`:
       `<!doctype html><html lang="{{ locale.language_tag }}" dir="{{ locale.direction }}"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">{{ od_head() }}</head><body class="bg-od-surface text-od-text">{{ od_part("header") }}<main id="main-content" class="py-8">{{ od_content() }}</main>{{ od_part("footer") }}{{ od_footer() }}</body></html>` (hoặc sinh từ virtual template `archive-product.html` qua `parse_optional_layout_region` lấy `compiled_source` đã chứa `{{ od_content() }}`).
   - Nối ảo hóa `is_commerce_shop_target(target)` (khi `commerce_enabled && active.is_some() && source.is_none()`) đồng bộ trên tất cả 6 điểm:
     1. [template_document.rs](../../cms/crates/opendash-engine/src/storage/overrides/template_document.rs): `base_theme_document_in_conn`, `template_document_in_tx`, `save_typed_override_outcome_fenced` (`resolved_root_key = Some("archive:type:product")`, `editable = true`), và `template_overrides_reset`.
     2. [preview_context.rs](../../cms/crates/opendash-engine/src/storage/overrides/preview_context.rs#L133-L165) (`preview_typed_override_with_cache_and_locale`) & [preview_studio_with_cache_and_locale.rs](../../cms/crates/opendash-engine/src/storage/overrides/candidates/preview_studio_with_cache_and_locale.rs).
     3. [preview_document.rs](../../cms/crates/opendash-engine/src/storage/overrides/preview_document.rs#L49-L89, #L209-L216): gán `shell = Some(commerce_shop_shell_html(inputs.active))` (đủ full-document + `{{ od_content() }}`) và `default = Some(default_commerce_shop_document())` để không bao giờ vướng lỗi `400 Template layout requires a declared full root.` hay `Invalid full HTML document envelope.`
     4. `cms/crates/opendash-server/src/routes/commerce/shop_builder_render.rs`: không gọi `root_render::root_target` (vốn lỗi 400 nếu thiếu `archive-product.html` tại `root_render.rs:45`); render trực tiếp từ `archive-product.html` (nếu theme khai báo) hoặc `commerce_shop_shell_html(active)` với `TemplateOverride::document`, bảo toàn `GET/HEAD`-only, 301 trailing-slash, `no-store` khi có phiên/giỏ hàng, `header`/`footer`, design tokens, SEO/JSON-LD và `finalize_document_commerce_shell`. Nếu `active.is_none()` fallback sạch về `render_commerce_fallback`.
     5. [source_media_graph.rs](../../cms/crates/opendash-engine/src/storage/theme/source_media_graph.rs#L212-L240): trong `replay`, nếu `commerce_enabled` và `"archive:type:product"` chưa có trong `sources`, nạp source ảo với `document: Some(default_commerce_shop_document())` để media trong DB override `/shop` được ghi nhận đầy đủ vào `theme_media_links`.
     6. [template_preview_data.rs](../../cms/crates/opendash-engine/src/storage/overrides/template_preview_data.rs) & `studio_preview.rs`: khi target là `archive:type:product`, nạp dữ liệu catalog thật vào `state.commerce`; nếu store chưa có sản phẩm nào, tạo bộ **stub xem trước xác định gồm 3 sản phẩm mẫu + 2 danh mục + bộ facet minh họa** (chỉ cho chế độ Studio preview), cùng `breadcrumbs = [Home, Shop (urls.shop)]`.
4. **Phân luồng `/shop` Ngoài Public ([public_storefront.rs](../../cms/crates/opendash-server/src/routes/commerce/public_storefront.rs)):**
   - Khi khớp `StorefrontRoute::Shop`, kiểm tra xem có DB override hợp lệ cho `archive:type:product` **HOẶC** theme đang bật có khai báo template `archive:type:product` (`archive-product.html`) hay không:
     - **Có**: đi qua `shop_builder_render.rs`.
     - **Không** (theme cũ như `opendash-starter` chưa từng tùy biến `Shop`): giữ nguyên fallback `commerce/shop.html` với `StorefrontUrlSet` động. Khi Admin nhấn Reset trên theme không có `archive-product.html`, DB override bị xóa và `/shop` quay lại `commerce/shop.html`.
5. **Nâng cấp `core/product-list` `main_catalog` Mode, Phân trang & Đồng bộ Facet/JS:**
   - [core_query_sets.rs](../../cms/crates/opendash-core/src/block_schema/field_sets/core_query_sets.rs#L166-L270):
     - Thêm `opt("main_catalog", mark_msgid("Main Shop Catalog (URL Filters)"))` vào `query_mode` của `core/product_query`.
     - `category_ids`, `tag_ids`, `exclude_ids`, `on_sale_only`, `in_stock_only`, `offset` chỉ hiện khi `query_mode == "dynamic"`; `include_ids` chỉ hiện khi `query_mode == "manual"`; `sort` (thứ tự mặc định khi URL thiếu `?sort=`) và `limit` (nâng `limit.max` lên `48.0`) hiện cho cả `dynamic` và `main_catalog`.
   - [product-list/block.json](../../cms/crates/opendash-server/src/builtin_blocks/product-list/block.json):
     - Thêm `show_pagination` (`boolean`, mặc định `false`, chỉ hiện khi `query_mode == "main_catalog"`).
     - Ẩn `taxonomy_filter` (`core/taxonomy_filter_bar`, line 21) bằng `conditions: [[{"field":"query_mode","op":"neq","value":"main_catalog"}]]` để tránh đè/trùng với `core/product-filters`.
   - `main_catalog_hydration.rs` + [storefront_block_collectors.rs](../../cms/crates/opendash-engine/src/storage/commerce/storefront_block_collectors.rs#L96-L130) + [storefront_hydration.rs](../../cms/crates/opendash-engine/src/storage/commerce/storefront_hydration.rs#L362-L365):
     - Ép kiểu số `limit`/`offset` bằng `v.as_i64().or_else(|| v.as_f64().map(|f| f.round() as i64))` với `.clamp(1, 48)` (xử lý số thực `12.0` từ Studio JSON).
     - Khi gặp bất kỳ block `core/product-filters`, `core/product-sort`, hoặc `core/product-active-filters` (cũng như `core/product-list` `main_catalog`), đặt `needs_facets = true` và `needs_categories/tags` tương ứng.
     - Parse query URL (`q`, `category`, `tag`, `sort`, `min_price`, `max_price`, `in_stock`, `on_sale`, `stars`, **`attr.<code>`** theo đúng cú pháp dấu chấm `^attr\.[a-z0-9-]{1,64}$`, `page`) thành `MainCatalogRuntimeContext`; truyền `&catalog_query` đang hoạt động (thay `&ProductCatalogQuery::default()` tại `storefront_hydration.rs:362`) vào `attribute_filters::facets(...)` để đếm lại số lượng option theo bộ lọc thực tế; clamp `?page=` (`>= 1` và `<= total_pages.max(1)` sau khi đếm tổng `total`).
     - Chế độ `main_catalog` lưu `(items, total, page, total_pages)` cho `node.id`, bảo toàn mọi block `core/product-list` `dynamic`/`manual` khác trên cùng trang hoàn toàn độc lập.
   - [product_list.rs](../../cms/crates/opendash-engine/src/page/blocks_commerce/product_list.rs): khi `query_mode == "main_catalog"` và `show_pagination == true && total_pages > 1`, render `<nav class="od-commerce-pagination" ...>` sử dụng gốc `urls.shop` (`StorefrontSlugsV1`, không rò rỉ đường dẫn `/_preview` khi dùng ngoài public; trong Studio dùng `#` hoặc `urls.shop`) và bảo toàn nguyên vẹn toàn bộ query filter hiện hành (`q`, `category`, `tag`, `sort`, `min_price`, `max_price`, `in_stock`, `on_sale`, `stars`, `attr.*`).
   - [opendash-commerce.js](../../cms/crates/opendash-server/src/builtin_themes/opendash-commerce.js#L1920-L1922): bổ sung `on_sale` vào regex `catalogKey` (cùng `attr\.[a-z0-9-]{1,64}|brand|collection|stars|sort|category|tag|q|in_stock|on_sale|min_price|max_price`) để không làm rớt `on_sale` khi lọc facet hay gỡ chip `data-od-active-filters`.
6. **Template Mặc định Cho `opendash-storefront`:**
   - Thêm `cms/crates/opendash-server/src/builtin_themes/opendash-storefront/archive-product.html` (`<!-- od:layout {"key":"main"} -->` dùng 100% Core blocks: tiêu đề `Shop`, hàng 2 cột gồm `core/product-search` + `core/product-filters` bên trái, `core/product-active-filters` + `core/product-sort` + `core/product-list` `query_mode = "main_catalog"`, `limit = 12`, `show_pagination = true` bên phải).
   - Đăng ký `{ "kind": "archive", "content_type": "product", "file": "archive-product.html" }` trong [opendash-storefront/theme.json](../../cms/crates/opendash-server/src/builtin_themes/opendash-storefront/theme.json#L120-L125).

### 2.5. Giao diện Admin `Settings → Permalinks → Ecommerce` & `Studio → Menus`

1. **`Settings → Permalinks → Ecommerce` (`router.ts`, `PermalinkSettingsPage.tsx`, `EcommercePermalinksPanel.tsx`):**
   - [router.ts](../../cms/admin/src/shell/router.ts#L490-L501): mở rộng parse `?tab=` cho `sub === 'permalinks'` (`posts | cpts | taxonomies | ecommerce`), bảo toàn deep-link `#/settings/permalinks?tab=ecommerce`.
   - [AdminSettingsOutlet.tsx](../../cms/admin/src/shell/AdminSettingsOutlet.tsx#L82-L92): truyền `commerceEnabled`, `initialTab` và `onNavigateHash` (và đồng bộ dirty flag riêng `onPermalinkDirty`) xuống `PermalinkSettingsPage`.
   - [PermalinkSettingsPage.tsx](../../cms/admin/src/features/settings/PermalinkSettingsPage.tsx) (đang `558/600` LOC — giữ chỉnh sửa cực gọn `<= 600` LOC): **đưa `<AdminTabs>` ra ngoài khối `{saved && draft}` và ra ngoài `<form>` Permalink chuẩn** (gói các cảnh báo & `<form>` chuẩn vào điều kiện `activeTab !== 'ecommerce'`, đồng thời khóa `useAdminSaveShortcut` chuẩn khi `activeTab === 'ecommerce'`), để chuyển tab & deep-link `?tab=ecommerce` hoạt động ngay cả khi dữ liệu Permalink chuẩn đang tải/lỗi. Bổ sung tab `'ecommerce'` (`"Ecommerce"`, hiển thị khi `commerceEnabled == true` **hoặc** đang mở deep-link `?tab=ecommerce` để Admin xử lý xung đột trước `toggle_commerce(true)`). Khi `activeTab === 'ecommerce'`, render `<EcommercePermalinksPanel />` và hợp nhất `onDirtyChange(standardDirty || ecommerceDirty)`.
   - `cms/admin/src/features/settings/EcommercePermalinksPanel.tsx`: tự quản lý `<form>`, trạng thái tải/lỗi, nút `Save store permalinks` / `Discard`, `useAdminSaveShortcut` chỉ kích hoạt khi tab đang mở, khôi phục CAS `412` (`stale`), hiển thị danh sách xung đột `409`, cảnh báo `#/redirects`, và preview đủ 8 URL kết quả (kèm `account/orders`). Tuân thủ **Style A v1.1** ([ADMIN_UI_STYLE_A.md](../contracts/ADMIN_UI_STYLE_A.md) & `check_admin_style_a.py`: dùng `AdminButton`, `ADMIN_CONTROL_CLASS`, gạch ngăn `border-t border-zinc-200`, tuyệt đối không tạo khung hộp xám/trắng hay `bg-white shadow-*` lồng trong `.od-admin-card`).
2. **`Studio → Menus` ([StudioCustomizerNav.tsx](../../cms/admin/src/studio/StudioCustomizerNav.tsx), `StudioMenuManager.tsx`, `StudioMenuAddDrawer.tsx`):**
   - Truyền `commerceEnabled={commerceEnabled}` và `previewLocale={previewLocale}` từ `StudioCustomizerNav.tsx` xuống `<StudioMenuManager />`.
   - Trích khối `+ Add item` từ [StudioMenuManager.tsx](../../cms/admin/src/studio/StudioMenuManager.tsx) (`950/950` LOC baseline ratchet) sang `cms/admin/src/studio/StudioMenuAddDrawer.tsx` để kéo `StudioMenuManager.tsx` xuống dưới baseline CI.
   - Sử dụng `type MenuAddTab = MenuTargetKind | 'store'` (tự quay về `'entry'` nếu `commerceEnabled` chuyển thành `false`, không bao giờ gửi `'store'` làm `target_kind`).
   - Khi `commerceEnabled == true`, thanh tab mở `4` mục (`Page / post`, `Taxonomy term`, `Store`, `URL`), gọi `getCommercePermalinks()` một lần cùng `loadRefsIfNeeded()`, có trạng thái Loading / Error Retry rõ ràng trong tab `Store`. Hiển thị 5 nút chèn 1 chạm (`Shop`, `Cart`, `Checkout`, `My Account`, `Order Lookup`) kèm đường dẫn thực tế theo `previewLocale` (hoặc default locale), nhấn vào là chèn ngay `DraftItem` (`target_kind: 'external'`, `external_url: resolvedPath`) vào `itemsDraft` và giữ drawer mở để tiện thêm nhiều mục liên tiếp. Không sử dụng class màu ngoài bảng (`indigo`/`violet`/`purple`/`bg-blue-*`) theo `check_admin_style_a.py`.

---

## Detailed Implementation Plan

### Slice S01: Core `StorefrontSlugsV1`, API `commerce-permalinks`, Bảo vệ Redirects/Permalinks Hai chiều, Cập nhật Menu Atomic & Tab `Settings → Permalinks → Ecommerce`

- **Dependencies:** Owner approval (`Status: Approved`).
- **File Ownership:**
  - `cms/crates/opendash-core/src/{commerce/{mod.rs, storefront_slugs.rs, validation.rs}, redirects/mod.rs}`
  - `cms/crates/opendash-engine/src/storage/settings/{mod.rs, commerce_settings.rs, commerce_permalinks.rs, locales/mutations.rs}`
  - `cms/crates/opendash-engine/src/storage/commerce/{provisioning.rs, storefront_hydration.rs, checkout.rs, orders.rs, orders_gateway.rs}`
  - `cms/crates/opendash-engine/src/storage/permalinks/{mod.rs, live_claims.rs, types/mod.rs, types/commerce_claims.rs, types/sync_claims_with_options_and_swap_and_limit.rs}`
  - `cms/crates/opendash-engine/src/storage/redirects/{mod.rs, rules.rs, graph_and_import.rs}`
  - `cms/crates/opendash-engine/src/storage/seo/route_validation/is_reserved_route_root.rs`
  - `cms/crates/opendash-engine/src/storage/entries/slug_resolution/translationlinksummary.rs`
  - `cms/crates/opendash-engine/src/page/blocks_commerce/{mod.rs, cart_widgets.rs, categories_search.rs, facets.rs}`
  - `cms/crates/opendash-engine/src/content_render/document_compose.rs`
  - `cms/crates/opendash-server/src/routes/commerce/{mod.rs, admin_permalinks.rs, storefront_context.rs, public_storefront.rs, storefront_taxonomy.rs, storefront_document.rs, public_catalog.rs, public_cart.rs, public_checkout.rs}`
  - `cms/crates/opendash-server/src/routes/public_content/{types.rs, services.rs, assets_and_sitemap/enqueued_for_route.rs}`
  - `cms/crates/opendash-server/src/routes/{seo.rs, redirects/mod.rs}`
  - `cms/crates/opendash-server/src/builtin_blocks/cart-badge/block.json`
  - `cms/crates/opendash-server/src/builtin_themes/opendash-commerce.js`
  - `cms/admin/src/api/settings.ts`, `cms/admin/src/shell/{router.ts, AdminSettingsOutlet.tsx}`, `cms/admin/src/features/settings/{PermalinkSettingsPage.tsx, EcommercePermalinksPanel.tsx}`
  - `docs/contracts/M8_WRITER_INVENTORY.md`
- **Acceptance Criteria:**
  1. `GET/PUT /api/admin/settings/commerce-permalinks` dùng `AdmittedMutation`, `require_admin_with_csrf`, `forbid_bearer_token`, `safe_mode`, `no_store_headers`, `If-Match` CAS (`428`/`412`), `422` khi validation lỗi; `PUT /api/admin/commerce/settings` giữ nguyên `current.slugs`.
  2. Validation hai chiều chặn mọi xung đột qua `secondary_roots`, `permalink_route_claims`, `/posts`, `manual_redirects` (`create_manual_redirect`, `update_manual_redirect_cas`, CSV import trả `409`), `%category%`, `locales/mutations`, `validate_route_claim_in_tx`, và `toggle_commerce(true)`; dọn nguyên tử auto-redirect lịch sử trùng tuyến mới; `seo.rs` ưu tiên tuyến Commerce sống hơn redirect bị che.
  3. Tạo Page `"Shop"` tự thành `shop-2`; tráo đổi đồng thời `shop <-> cart` cập nhật an toàn `site_menu_items` trong 1 lệnh `CASE` và tăng `site_menus.version`.
  4. Toàn bộ 7+1 tuyến public, `#od-commerce-config`, Checkout (`Created` & `Replayed`) `redirect_url`, email `/downloads/claim`, `core/cart-badge`, `core/mini-cart`, `core/product-search` & taxonomy đều dùng slug tùy biến across default & secondary locales.
  5. Tab `Settings → Permalinks → Ecommerce` (`#/settings/permalinks?tab=ecommerce`) độc lập CAS/Form, đạt `check_admin_style_a.py` và mọi file trong phạm vi chuẩn LOC ratchet.
- **Rollback:** Revert commit Slice S01.

### Slice S02: Target `archive:type:product`, `core/product-list` `main_catalog` & Phân trang, Builder `/shop` 6 Lớp + `opendash-storefront/archive-product.html`

- **Dependencies:** Slice S01.
- **File Ownership:**
  - `cms/crates/opendash-core/src/block_schema/field_sets/core_query_sets.rs`
  - `cms/crates/opendash-server/src/builtin_blocks/product-list/block.json`
  - `cms/crates/opendash-engine/src/storage/overrides/{commerce_shop_template.rs, mod.rs, template_document.rs, preview_context.rs, preview_document.rs, studio_preview.rs, template_preview_data.rs, candidates/list_studio_targets.rs, candidates/publictemplatecontext.rs, candidates/preview_studio_with_cache_and_locale.rs}`
  - `cms/crates/opendash-engine/src/storage/theme/source_media_graph.rs`
  - `cms/crates/opendash-engine/src/storage/commerce/{main_catalog_hydration.rs, storefront_hydration.rs, storefront_block_collectors.rs, storefront.rs}`
  - `cms/crates/opendash-engine/src/page/blocks_commerce/{product_list.rs, facets.rs, categories_search.rs}`
  - `cms/crates/opendash-server/src/routes/commerce/{public_storefront.rs, shop_builder_render.rs}`
  - `cms/crates/opendash-server/src/builtin_themes/opendash-storefront/{theme.json, archive-product.html}`
- **Acceptance Criteria:**
  1. `product.settings.has_archive` giữ `false`; `list_studio_targets` phát `archive:type:product` (`Shop`) khi `commerce_enabled` và ẩn sạch ở cả 3 vòng lặp khi `commerce_enabled == false`.
  2. `build_candidates` và `build_reset_candidate_chain_for_locale_in_conn` cho `archive:type:product` không bao giờ fallback sang `archive` hay `index` của blog; trên theme thiếu `archive-product.html`, Studio mở/preview/lưu/reset + index `source_media_graph` hoạt động trọn vẹn.
  3. Public `/shop` (kể cả khi đổi slug `/cua-hang`) dựng qua `shop_builder_render.rs` khi có DB override hoặc `archive-product.html` (trên `opendash-storefront`) và fallback sạch về `commerce/shop.html` khi thiếu cả hai.
  4. `core/product-list` `main_catalog` (ẩn `taxonomy_filter`, parse số float `limit` `1..=48`, clamp `?page=`), `core/product-filters` / `core/product-sort` / `core/product-active-filters` (`attr.*` dot + `on_sale` JS), và phân trang giữ nguyên filter hoạt động chính xác bên cạnh các grid `dynamic`/`manual` độc lập.
- **Rollback:** Revert commit Slice S02.

### Slice S03: Chọn Nhanh Link Storefront (`Store` Tab) Trong `Studio → Menus`, Cân Bằng L10n & Kiểm Chứng Tầng 1 + E2E

- **Dependencies:** Slice S01, Slice S02.
- **File Ownership:**
  - `cms/admin/src/studio/{StudioCustomizerNav.tsx, StudioMenuManager.tsx, StudioMenuAddDrawer.tsx}`
  - `cms/admin/src/i18n/*`, `cms/l10n/{opendash.pot, vi.po}`, `cms/crates/opendash-server/src/builtin_themes/opendash-storefront/languages/*`
  - Bộ test Rust integration, Admin Node UI tests và Playwright E2E tương ứng (`cms/crates/opendash-server/tests/commerce/`, `cms/admin/tests/`, `cms/scripts/`).
- **Acceptance Criteria:**
  1. `Studio → Menus → + Add item` dùng `StudioMenuAddDrawer` (kéo `StudioMenuManager.tsx` xuống dưới baseline LOC), hiển thị tab `Store` (5 nút chèn 1 chạm theo `previewLocale` + Loading/Error Retry) khi Commerce bật và ẩn sạch + reset tab khi Commerce tắt.
  2. `check-i18n.mjs --strict`, `check-standards.py`, `check-plans.py`, `npm --prefix cms/admin run build`, toàn bộ unit/integration tests và E2E PASS.
- **Rollback:** Revert commit Slice S03.

### Verification Plan

- **Giữa các Slice trung gian (`S01`, `S02` — Tầng 0):**
  - `python3 cms/scripts/run-tests.py --check`
  - `npm --prefix cms/admin run typecheck`
- **Đợt kiểm chứng duy nhất cuối `S03` (Tầng 1 sau khi sync `origin/main`):**
  1. `python3 cms/scripts/check-tier1-fast.py`
  2. `python3 cms/scripts/check-plans.py` (+ `--self-test`) và `python3 cms/scripts/check-standards.py` (+ `--self-test`, gồm `check_admin_style_a.py` & `loc-baseline.json`)
  3. `node cms/scripts/check-i18n.mjs --strict`
  4. `npm --prefix cms/admin run typecheck && npm --prefix cms/admin run build` + Admin Node test suite
  5. `cargo test --manifest-path cms/Cargo.toml -p opendash-core commerce::` & `python3 cms/scripts/run-tests.py --changed` (kiểm CAS `412`/`422`, xung đột `409` hai chiều, `manual_redirects`, `toggle_commerce`, tráo `shop <-> cart` trên `site_menu_items`, `source.is_none()` `/shop` Studio + `source_media_graph`, `main_catalog` filter `attr.*`/`on_sale`/pagination, checkout `Created`+`Replayed` & email download URL)
  6. Chrome / Playwright E2E trên instance preview cô lập:
     - Đổi slug `/shop` -> `/cua-hang`, `/cart` -> `/gio-hang`, xác nhận Menu đổi đồng bộ, tạo Page `"Cửa hàng"` thành `cua-hang-2`, chặn redirect trùng `/cua-hang`.
     - Sửa `/cua-hang` trong `Studio → ECOMMERCE → Product & catalog → Shop` (cả trên `opendash-storefront` và theme không có `archive-product.html`), thêm link qua `Studio → Menus → Store`, và kiểm tra lọc/phân trang/checkout trên trình duyệt thực tế.
- **Hồ sơ cập nhật sau Bước 7:** Cập nhật [SITEMAP.md](SITEMAP.md) và đồng bộ CodeGraph.
