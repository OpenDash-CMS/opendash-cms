# OpenDash Commerce Core — Toggleable E-Commerce Engine (Phase 1)

- **Status:** Implemented
- **Approved By:** Owner
- **Approval Evidence:** Owner confirmed approval in chat on 2026-12-05 ("duyệt").
- **Goldfish Review:** 2 rounds completed & resolved + post-Package-4 rebase verification (`egm-design`, `egm-codebase-details`, `egm-implementation-readiness`, `egm-structural` · 2026-12-05 · `0` remaining Blocker/Major; see [goldfish_review_report.md](reviews/opendash-commerce-core/goldfish_review_report.md)).
- **Author:** Orion / Elephant
- **Created:** 2026-12-05
- **Baseline:** `origin/main@5e72a5238` *(hậu Gói 1–4 `#690`/`#691`/`#694`/`#696`, Admin UI Batch 1 `#692`, và CodeGraph CLI `#695`)*
- **Reserved Migration:** `0078_commerce_core.sql` (`+38` net `sqlite_schema` objects: 14 tables + 17 explicit indexes + 7 `UNIQUE` autoindexes; tiếp nối trực tiếp sau `0076_customer_accounts.sql` và `0077_plugin_jobs.sql`; tổng schema count hậu `0078` là **`447 / 1,024`**, thấp hơn nhiều ngưỡng cảnh báo `768`)
- **New Dependencies:** `0` (zero new Cargo crates or npm packages)
- **Feature Branch:** `feat/opendash-commerce-core`
- **Related ADRs & Specs:** [PRODUCT_REQUIREMENTS.md](../product/PRODUCT_REQUIREMENTS.md) *(Step 4 Owner approval amends §7 to move Toggleable Commerce Core into scope)*, [CORE_FOUNDATION.md](../contracts/CORE_FOUNDATION.md), [M8_WRITER_INVENTORY.md](../contracts/M8_WRITER_INVENTORY.md), [UNIFIED_FIELD_SCHEMA.md](../contracts/UNIFIED_FIELD_SCHEMA.md), [PLUGIN_ABI.md](../contracts/PLUGIN_ABI.md), [ADR-0020](../decisions/ADR-0020-open-by-default-trusted-extensions.md), [ADR-0023](../decisions/ADR-0023-open-extensibility-hooks-media-and-jobs.md), [Package 1 Spec](open-theme-content-and-query-freedom.md), [Package 2 Spec](open-plugin-engine-sql-http-mail-crypto.md), [Package 3 Spec](open-plugin-ui-metabox-customer-templates.md), [Package 4 Spec](open-extensibility-hooks-media-jobs.md), [Large-Site Sitemap Index](large-site-sitemap-index.md)

---

## Overview

OpenDash Commerce Core (Phase 1) bổ sung khả năng thương mại điện tử trọn gói vào single binary Rust + SQLite của OpenDash dưới dạng **mô-đun Core có nút Bật/Tắt (`commerce_enabled`, mặc định `false`)**:

1. **Bật/Tắt không xâm lấn & Bảo toàn 100% dữ liệu:** Site blog/giới thiệu giữ mặc định `OFF` (ẩn hoàn toàn menu **Commerce**, đánh dấu 5 block Commerce là `provider_inactive` trong Studio, tuyến `/shop`/`/cart`/`/checkout`/`/order-received`/`/orders/lookup` giữ nguyên cho CMS pages hoặc trả `404`). Khi `Admin` bật `ON`, hệ thống thực hiện **Lazy Provisioning** cho System CPT `product` và taxonomies `product_cat`/`product_tag` (không chèn cứng vào migration SQL để tránh đụng độ `UNIQUE` khi site cũ đã đặt tên riêng). Khi tắt `OFF` lại, chỉ ẩn giao diện và đường dẫn công khai, bảo toàn toàn bộ sản phẩm, biến thể, đơn hàng và tham chiếu ảnh (`media_refs`).
2. **Mô hình Lai Tối ưu ("Cách 2 nâng cấp"):**
   - **Sản phẩm (`Product`):** Dùng System CPT `product` trên `content_entries` + `product_cat` (phân cấp) + `product_tag` (phẳng) để thừa kế nguyên vẹn TinyMCE, **OpenDash Studio Mode 2 ("Edit with Builder")**, SEO Workspace & AI Proposals (`0071`), Sitemap (`0072`), FTS5 Search (`0060`), Đa ngôn ngữ (`0047`), ACF Field Groups có điều kiện, Revisions và Draft Quarantine (`401`/`412`). Lưu bài sản phẩm cùng biến thể/giá đi qua **một transaction nguyên tử** (`CompositeEntrySaveInput.commerce`).
   - **Bảng Sidecar Thương mại & Giao dịch (`0078_commerce_core.sql`):** Giá, SKU, tồn kho, biến thể (Options × Variants matrix), giữ chỗ tồn kho có hạn (`commerce_inventory_reservations` TTL 15 phút), sổ cái tồn kho (`commerce_inventory_ledger`), giỏ hàng server-side, mã giảm giá, phí vận chuyển, thanh toán, liên kết khóa ngoại tùy chọn `customers(id)` từ Gói 3 (`0076`), và đơn hàng (**snapshot bất biến** + **2 trục `payment_status × fulfillment_status`**) nằm hoàn toàn trong các bảng SQLite có index riêng, tính tiền 100% bằng số nguyên `i64` minor units (`VND` `0` chữ số thập phân, `USD` `2` chữ số thập phân).
3. **Thanh toán Tích hợp sẵn & Storefront Mặc định:** Hỗ trợ sẵn **COD** và **Chuyển khoản Ngân hàng kèm mã VietQR chuẩn EMVCo / Napas** sinh 100% offline bằng Rust thuần (`opendash-core::commerce::{vietqr, qr_matrix, qr_svg}`, không rò rỉ dữ liệu ra API thứ ba), gửi email xác nhận đơn bất đồng bộ qua `SmtpService` đa nhà cung cấp (tái sử dụng `send_plugin_email` từ Gói 2), kèm 5 storefront fallback templates (+ `single-product.html` / `archive-product.html`), `schema.org/Product` JSON-LD, helpers MiniJinja (`od_products`, `od_product`, `od_cart`, `od_money`), external JS `/assets/opendash-commerce.js` tương thích Strict CSP, và 5 Studio Blocks gốc (`NativeRust`), kết nối mở rộng trực tiếp qua Bus Custom Hooks & Filters động của Gói 4.

---

## The Problem

Qua kiểm tra trực tiếp mã nguồn tại `origin/main@5e72a5238`:

1. **Giới hạn của mô hình thuần Plugin (JS trên `boa_engine`) cho Lõi Bán hàng:** Gói 2–4 đã hoàn thiện hạ tầng mở rộng (`od.db.*`, `od.http.request` wildcard `https://*`, `od.mail.send`, `od.customer.*`, Dynamic Custom Hooks & `plugin_jobs`) — rất lý tưởng cho *plugin addon* (cổng thanh toán, vận chuyển, ERP) — nhưng nếu đặt *toàn bộ Lõi Bán hàng* trên Boa JS (`=0.22.0`, không JIT) qua IPC `--plugin-worker`, JS dùng `Number` (IEEE-754 float dễ sai số làm tròn tiền tệ) và thiếu UI quản trị gốc (ma trận biến thể, quản lý đơn hàng 2 trục, lưu nguyên tử cùng `SingleEditWorkspace` / Studio Mode 2 / `media_refs`).
2. **Nguy cơ hiệu năng của mô hình WooCommerce cũ nếu ghi tồn kho vào `content_entries`:** Trong OpenDash, mỗi lần ghi `content_entries` sẽ kích hoạt ~9 B-Tree index, `0072` Sitemap triggers (`sitemap_content_entries_update` / `sitemap_content_entries_membership_update`, xem [0072_large_site_sitemap_index.sql#L248-L274,L626](../../cms/migrations/0072_large_site_sitemap_index.sql#L248-L274)), và `SiteCacheEpoch::global().bump()` ([commit_composite_entry_save.rs](../../cms/crates/opendash-engine/src/storage/entries/body_and_refs/commit_composite_entry_save.rs)). Nếu đặt đơn hàng làm `UPDATE content_entries` để trừ kho hoặc lưu `order` làm CPT, website sẽ bị xóa cache toàn site và nghẽn hàng đợi Sitemap.
3. **Rủi ro xung đột Migration, Theme Package, Standards & Xóa nhầm Media:**
   - Nếu `0078` `INSERT` cứng `'product'` vào `content_types` sẽ lỗi khi nâng cấp site đã từng tạo CPT tên `'product'`; ngoài ra `provider_rewrite_defaults` (`0041`) cấm `owner_kind = 'core'`, nên cấu hình rewrite mặc định cho `product` phải đi qua `site_permalink_settings` an toàn.
   - `collect_pins_in_tx` ([media_refs.rs#L90-L390](../../cms/crates/opendash-engine/src/storage/media_refs.rs#L90-L390)) và `media_is_referenced` ([media_is_referenced.rs#L15-L430](../../cms/crates/opendash-engine/src/storage/public_content/taxonomy_queries/media_is_referenced.rs#L15-L430)) hiện chưa quét gallery/variant/order-snapshot của Commerce (`media_is_referenced` chỉ quét `entry_builder_media_refs` và `seo_public_media_refs`), làm ảnh biến thể có nguy cơ `404` ngoài public hoặc bị xóa nhầm.
   - [theme/package.rs#L71-L81](../../cms/crates/opendash-engine/src/theme/package.rs#L71-L81) và [theme/auto_discover.rs#L136-L157](../../cms/crates/opendash-engine/src/theme/auto_discover.rs#L136-L157) mới mở `templates/plugins/<slug>/*.html` ở Gói 3 và vẫn từ chối thư mục `commerce/` của theme; [app_origin.rs#L76-L113](../../cms/crates/opendash-server/src/app_origin.rs#L76-L113) đã miễn trừ `/api/public/contact/`, `/api/public/p/`, `/api/customer/{register,login}` nhưng chưa miễn trừ `/api/public/commerce/*` để đối chiếu DB `site_public_settings.public_origin`; [routes/extensions/response_fmt.rs#L30-L39](../../cms/crates/opendash-server/src/routes/extensions/response_fmt.rs#L30-L39) chưa khóa `"od_cart"` / `"od_receipt"` trong `is_reserved_auth_cookie`; và [check-standards.py#L609-L637,L744-L748](../../cms/scripts/check-standards.py#L744-L748) mới quét `app.rs`.
4. **Giới hạn Ratchet & `600` LOC (cập nhật hậu Gói 4):** [loc-baseline.json](../../cms/scripts/loc-baseline.json) khóa trần `app.rs` (`870/883`), `App.tsx` (`866/879`), `SingleEditWorkspace.tsx` (`1342/1354`, Gói 3 đã tách sẵn `entrySavePayload.ts` `105` LOC), `PanelRegionRenderer.tsx` (`591/781`), trong khi `contenttypeapiitem.rs` (`600`), `definitions.rs` (`599`), `seo.rs` (`593`), `restore.rs` (`591`), `AdminShell.tsx` (`587`, `AdminShellMenu.tsx` `424`), `node_renderer.rs` (`571`) đều sát trần `600` LOC ([check-standards.py#L646-L678](../../cms/scripts/check-standards.py#L646-L678)) nên bắt buộc tách helper gọn khi chạm vào.

---

## Goals & Non-Goals

### Goals
- Bật/tắt toàn bộ hệ thống bán hàng từ Admin Settings (`POST /api/admin/commerce/toggle`) với Lazy Provisioning an toàn (`product`, `product_cat`, `product_tag`), kiểm xung đột route/key trước khi bật và bảo toàn 100% dữ liệu khi tắt.
- Quản lý Sản phẩm đơn giản & Sản phẩm có biến thể (tối đa 3 trục Option, tối đa 100 biến thể/SP) với giao diện Shopify-grade tích hợp vào `SingleEditWorkspace`, lưu nguyên tử chung một request `CompositeEntrySave` (bảo toàn 100% bản nháp `401`/`412`) cùng trang quản trị Commerce chuyên dụng (`#/commerce/*`).
- Cô lập tuyệt đối đường nóng giao dịch: đặt hàng, giữ kho (`checkout/reserve`) và hết hạn giữ kho **chỉ `UPDATE commerce_variants` / `commerce_product_meta` / `commerce_inventory_*`**, không bao giờ ghi `content_entries` hay gọi `SiteCacheEpoch::global().bump()`; khôi phục Revision của sản phẩm **không ghi đè tồn kho `stock_qty`**.
- Chống bán âm (oversell) bằng `BEGIN IMMEDIATE` thực sự + `commerce_inventory_reservations` (TTL `900` giây, trừ sạch hold khi chuyển thành đơn) + `(cart_token_hash, idempotency_key)` duy nhất + signed `od_receipt` cookie chống rò token qua URL.
- Tích hợp sẵn 5 storefront fallback templates, 5 Studio NativeRust blocks, helpers `od_products`/`od_product`/`od_cart`/`od_money`, `/assets/opendash-commerce.js`, `schema.org/Product` JSON-LD, **COD + Bank Transfer (VietQR offline SVG)**, mã giảm giá, vùng vận chuyển, thuế VAT và email xác nhận qua `SmtpService`.
- Chuẩn hóa đường ranh giới mở rộng qua **Dynamic Custom Hooks & Filters Bus của Gói 4** (`commerce/order_created`, `commerce/order_paid`, `commerce/order_fulfilled`, `commerce/order_cancelled`, `filter:commerce/payment_methods`, `filter:commerce/shipping_rates` + `gateway_id` + `plugin_jobs`) để plugin Gói 2–4 nối thẳng vào lõi bán hàng ở Pha 2 mà không phải sửa enum lõi `HookEvent`.

### Non-Goals (Chuyển sang Pha 2 & Pha 3)
- **Không làm trong Pha 1:** Cổng thanh toán trực tuyến bên ngoài (Stripe, VNPay, MoMo, SePay, PayPal) và hãng vận chuyển API (GHN, GHTK, Viettel Post) — sẽ gắn qua plugin Gói 2–4 ở Pha 2; Sản phẩm số (tải file ký hạn) & Hoàn tiền tự động qua gateway; Giao diện tài khoản khách mua `/account` (lịch sử đơn, sổ địa chỉ) — **Pha 1 đã đặt sẵn khóa ngoại `customer_id REFERENCES customers(id) ON DELETE SET NULL` từ `0076` và tự gắn nếu `od_customer_session` đang đăng nhập, còn giao diện `/account` giữ nguyên cho Pha 2**; Backorder âm kho (`stock_qty` luôn `>= 0` ở Pha 1); Đánh giá sản phẩm (plugin mẫu ở Pha 2), email giỏ hàng bỏ quên, xuất/nhập CSV, REST v1/MCP Commerce tools và `SiteBlueprintV1` commerce seeding.
- **Không chia mỗi CPT ra 1 file SQLite riêng:** Giữ `content_entries` trong `opendash.sqlite` để bảo toàn FK, FTS5, SEO, Revisions, Đa ngôn ngữ và Backup/Restore nguyên tử.
- **Không hạ chuẩn bảo mật:** Giữ nguyên CSRF + `forbid_bearer_token` trên thao tác hệ thống nhạy cảm, Strict Origin + RateLimit + `AdmittedMutation` + Safe Mode fence trên public cart/checkout/lookup, và `i64` server-side pricing.

---

## Critical User Journeys (CUJs)

### CUJ 1: Bật Commerce 1-click, Tạo Sản phẩm có Biến thể & Kiểm chứng Chống xung đột
- **Given:** Site đang ở trạng thái mặc định `commerce_enabled = false` (menu Commerce ẩn, 5 block Commerce ở trạng thái `provider_inactive`, `/shop` trả `404` nếu chưa có trang CMS).
- **When:** `Admin` vào `#/commerce/settings` (hoặc `#/settings/commerce`), cấu hình tiền tệ (`VND`, 0 decimals), tài khoản ngân hàng VietQR (BIN `970436`, STK, tên chủ TK) và bật **Enable E-Commerce**. Sau đó tạo sản phẩm *"Áo Thun OpenDash"* gồm 2 trục Option (`Size: M, L` × `Color: Black, White` = 4 variants), gán ảnh gallery + ảnh riêng cho từng variant, thiết lập giá `250_000` VND và tồn kho `10` cho `M / Black`, rồi bấm **Publish**.
- **Then:**
  - `product`, `product_cat`, `product_tag` được provision an toàn (`owner_kind = 'core'`); nếu trước đó site có CPT/taxonomy/đường dẫn tự tạo trùng khóa `'product'`, `'product_cat'`, `'product_tag'` hoặc `/products`, API trả `409 Conflict` hướng dẫn rõ ràng thay vì crash.
  - Bài sản phẩm và 4 biến thể được lưu nguyên tử trong một giao dịch; nếu nhập trùng SKU trong lúc tạo mới, API trả `409 duplicate_sku` và **không** tạo bài mồ côi.
  - Ảnh gallery & ảnh biến thể hiển thị công khai `200 OK` tại `/media/{id}/file` và bị `collect_pins_in_tx` chặn xóa nhầm trong Media Library.
  - Trang công khai `/products/ao-thun-opendash` render đầy đủ gallery, chọn biến thể qua `/assets/opendash-commerce.js`, giá định dạng `250.000 ₫`, JSON-LD `Product` + `AggregateOffer`, và có thể mở **Edit with Builder** (Studio Mode 2).

### CUJ 2: Thêm vào Giỏ hàng, Giữ chỗ Thanh toán, Mã giảm giá, Chống Oversell & VietQR Offline
- **Given:** Variant `M / Black` chỉ còn `stock_qty = 1`.
- **When:** Hai khách A và B cùng mở `/checkout` đặt mua `1` chiếc `M / Black` qua phương thức Chuyển khoản VietQR (`bank_vietqr`) kèm mã giảm giá `WELCOME10` (`10%`, `value_minor = 1000` bps); khách A gửi `POST /api/public/commerce/checkout` với `idempotency_key` hợp lệ (hoặc bấm đúp nút Đặt hàng 2 lần cùng `idempotency_key` & payload).
- **Then:**
  - Request bấm đúp của khách A trả lại đúng 1 đơn `OD-2026-000001` (không tạo 2 đơn, không trừ kho 2 lần) và giữ nguyên cookie `HttpOnly` `od_receipt` hợp lệ; nếu gửi cùng `idempotency_key` với payload khác, server trả `409 idempotency_conflict`.
  - Request của khách B bị từ chối sạch ở backend với `409 out_of_stock` trong `BEGIN IMMEDIATE` (tuyệt đối không âm kho).
  - Trong suốt giao dịch đặt hàng, bảng `content_entries` không bị `UPDATE`, hàng đợi `sitemap_dirty` không tăng và `SiteCacheEpoch` không bị xóa.
  - Trang `/order-received?order=OD-2026-000001` xác thực bằng `od_receipt` cookie (không lộ token bí mật trên URL query string), hiển thị mã QR **VietQR SVG sinh hoàn toàn offline** chứa đúng BIN, STK, số tiền `225.000`, nội dung `OD-2026-000001` (cộng phí ship nếu có) và email xác nhận gửi bất đồng bộ qua `SmtpService` (nếu đã bật SMTP).

### CUJ 3: Quản lý Đơn hàng 2 Trục, Khôi phục Revision Sản phẩm & Tắt Commerce An toàn
- **Given:** Đơn `OD-2026-000001` đang ở `(payment_status = pending, fulfillment_status = unfulfilled)` và sản phẩm còn `stock_qty = 0`.
- **When:**
  1. Nhân viên chỉnh mô tả sản phẩm và bấm **Restore Revision** về bản nháp cũ (khi đó tồn kho từng là `50`).
  2. `Admin` mở `#/commerce/orders/:id`, xác nhận đã nhận chuyển khoản (`Mark Paid`) → cập nhật vận đơn (`Shipped`, mã vận đơn) → sau đó thử hủy/hoàn trả đơn kèm `restock = true`.
  3. `Admin` vào Settings tắt **Disable E-Commerce** (`commerce_enabled = false`) và kiểm tra `/shop`, `/cart`, Media Library, rồi bật lại `commerce_enabled = true`.
- **Then:**
  - Khôi phục Revision chỉ khôi phục tiêu đề/mô tả/chuyên mục/SEO trong `content_entries`, **giữ nguyên `stock_qty = 0` trong `commerce_variants`**.
  - Trạng thái `payment_status` và `fulfillment_status` vận hành độc lập theo đúng state machine, ghi đầy đủ dòng thời gian `commerce_order_events`; hoàn kho chỉ thực hiện đúng một lần (tránh bấm đúp cộng kho 2 lần) và ghi bản ghi vào `commerce_inventory_ledger`.
  - Khi tắt Commerce: `/products/*`, `/shop`, `/cart`, `/checkout`, `/order-received`, `/orders/lookup` ẩn khỏi public & Sitemap, menu Commerce biến mất, nhưng dữ liệu sản phẩm/đơn hàng/ảnh được bảo toàn 100% và hiện lại nguyên vẹn khi bật lại.

---

## Technical Plan (Architecture)

### 1. Toggle Lifecycle, Settings & Lazy System CPT Provisioning (`storage/settings/commerce_settings.rs`, `storage/commerce/provisioning.rs`)

- **Lưu trữ cấu hình không cần bảng riêng (`site_global_option_values` từ `0048`):**
  - `_commerce_enabled`: JSON boolean (`false` mặc định).
  - `_commerce_order_seq`: JSON object `{ "year": 2026, "seq": 0 }` tăng nguyên tử trong `BEGIN IMMEDIATE` khi tạo đơn hàng mới (reset `seq` về `1` khi sang năm mới nếu cấu hình năm).
  - `_commerce_settings`: JSON `CommerceSettingsV1`:
    - `currency`: `{ code: "VND", symbol: "₫", symbol_position: "after", decimal_digits: 0, thousand_sep: ".", decimal_sep: "," }` (hỗ trợ cấu hình sẵn preset `VND` và `USD`).
    - `tax`: `{ mode: "none" | "exclusive" | "inclusive", default_rate_bps: 0, label: "VAT" }`.
    - `checkout`: `{ require_email: false, require_phone: true, allow_guest_checkout: true, order_prefix: "OD-", reservation_ttl_secs: 900 }`.
    - `payments`: `{ cod_enabled: true, cod_label: "Cash on delivery", bank_transfer_enabled: true, bank_transfer_label: "Bank transfer (VietQR)", bank_bin: "", bank_name: "", account_number: "", account_name: "", qr_note_prefix: "" }`.
  - Mọi khóa bắt đầu bằng `_` đều bị `strip_private_option_keys` loại khỏi public `site_options` ([bridge.rs#L28-L35](../../cms/crates/opendash-engine/src/storage/template_queries/bridge.rs#L28-L35)).
- **Lazy Provisioning khi `Admin` gọi `POST /api/admin/commerce/toggle` (`{ "enabled": true }`):**
  - Chạy trong `begin_admin_write`:
    1. Kiểm tra `content_types` với `key = 'product'` và `taxonomy_definitions` với `key IN ('product_cat', 'product_tag')`. Nếu tồn tại với `owner_kind != 'core'`, trả lỗi `409 Conflict` (`commerce_key_conflict`) nêu rõ khóa bị chiếm.
    2. **Không** ghi vào `provider_rewrite_defaults` (bảng `0041` có `CHECK (owner_kind IN ('plugin', 'theme'))` và `owner_id TEXT NOT NULL`). Thay vào đó, seed `'product' => Some("products")`, `'product_cat' => Some("product-category")`, `'product_tag' => Some("product-tag")` vào `site_permalink_settings` (`content_type_bases_json` / `taxonomy_bases_json`) **chỉ khi các khóa này chưa có trong JSON** (giữ tùy chỉnh permalink cũ của Admin nếu đã đặt từ trước).
    3. Nếu chưa tồn tại `product` trong `content_types`, serialize `ContentTypeDefinition` với `owner_kind = 'core'`, `owner_id = NULL`, `provider_status = 'active'`, `declaration_state = 'declared'`, và đặt `ContentTypeSettings` vào `definition_json.settings`: `publication: "draft_publish"`, `public: true`, `has_archive: false` *(đặt `/shop` làm trang cửa hàng chuẩn, không xung đột `/products`)*, `exclude_from_sitemap: false`, `show_in_menu: true`, `supports: ["editor", "featured_image", "builder", "excerpt", "custom_template"]`.
    4. Chèn/kích hoạt `taxonomy_definitions` (`product_cat` `hierarchical = 1`, `product_tag` `hierarchical = 0`, `owner_kind = 'core'`, `provider_status = 'active'`) và `content_type_taxonomy_eligibility` (`provider_status = 'active'`).
    5. Gọi `permalinks::sync_claims_in_tx(&mut tx)` — nếu `/products`, `/product-category`, hoặc `/product-tag` va chạm route đã tồn tại, rollback transaction và trả `409 commerce_route_conflict`.
    6. Nếu bảng `commerce_shipping_zones` đang trống (`COUNT(*) == 0`), seed 1 zone mặc định `"All regions"` (`countries_json = '["*"]'`, `active = 1`) với 1 rate `"Flat rate"` (`kind = 'flat'`, `amount_minor = 0`, `active = 0` — tắt sẵn hoặc Admin tùy chỉnh rõ ràng).
    7. Ghi `_commerce_enabled = true`, commit, gọi `SiteCacheEpoch::global().bump()`.
- **Khi tắt (`{ "enabled": false }`):**
  - Cập nhật `provider_status = 'provider_inactive'` trên `content_types` (`'product'`), `taxonomy_definitions` (`'product_cat'`, `'product_tag'`), và `content_type_taxonomy_eligibility` (`content_type_key = 'product'`), gọi `permalinks::sync_claims_in_tx`, ghi `_commerce_enabled = false`, `SiteCacheEpoch::global().bump()`.
  - Bảo toàn quy tắc `owner_kind != "user"` trong `delete_user_content_type` ([contenttypeapiitem.rs#L494](../../cms/crates/opendash-engine/src/storage/content/builtins/contenttypeapiitem.rs#L494)) và `delete_definition` ([definitions.rs#L514](../../cms/crates/opendash-engine/src/storage/taxonomy/definitions.rs#L514)) để không xóa nhầm Core `product*` (đồng thời giữ khả năng xóa nếu một site chưa bật Commerce đã tự tạo user CPT `product`), và cho phép `update_user_content_type` sửa cấu hình permalink/taxonomies cho `product` khi `owner_kind == "core"`.
  - Hỗ trợ `POST /api/admin/commerce/purge` (`require_admin_with_csrf` + `forbid_bearer_token` + chỉ chạy khi `_commerce_enabled == false` + yêu cầu `{ "confirm": "PURGE COMMERCE DATA" }`) dọn sạch mọi bảng `commerce_*`, entries `product`, `product_cat`/`product_tag` terms và claims theo đúng thứ tự FK.

---

### 2. SQLite Schema `0078_commerce_core.sql` (`+38` Objects) & Bảo toàn Ranh giới Trigger

**Thứ tự Merge Migration:** `cms/migrations/` trên `origin/main@5e72a5238` đã có `0076_customer_accounts.sql` (Gói 3) và `0077_plugin_jobs.sql` (Gói 4, tổng `409 / 1,024` objects). Vì `validate_restored_db_read_only` ([restore.rs#L178-L227](../../cms/crates/opendash-engine/src/storage/restore.rs#L178-L227)) kiểm `_sqlx_migrations` tuần tự từng bước, `0078_commerce_core.sql` nối tiếp trực tiếp ngay sau `0077` (đưa tổng schema sau `0078` lên **`447 / 1,024`**).

Chi tiết `14` bảng + `17` explicit indexes + `7` `UNIQUE` autoindexes = **`+38` net `sqlite_schema` objects**:

1. **Product Commerce Sidecar (`content_entries` extension):**
   - `commerce_product_meta` *(1 table + 2 indexes)*:
     - `entry_id INTEGER PRIMARY KEY REFERENCES content_entries(id) ON DELETE CASCADE`
     - `product_kind TEXT NOT NULL CHECK (product_kind IN ('simple', 'variable'))`
     - `price_min_minor INTEGER NOT NULL DEFAULT 0 CHECK (price_min_minor >= 0)`
     - `price_max_minor INTEGER NOT NULL DEFAULT 0 CHECK (price_max_minor >= 0)`
     - `compare_at_min_minor INTEGER CHECK (compare_at_min_minor IS NULL OR compare_at_min_minor >= 0)`
     - `in_stock INTEGER NOT NULL DEFAULT 1 CHECK (in_stock IN (0, 1))`
     - `total_stock INTEGER NOT NULL DEFAULT 0 CHECK (total_stock >= 0)`
     - `sales_count INTEGER NOT NULL DEFAULT 0 CHECK (sales_count >= 0)`
     - `gallery_json TEXT NOT NULL DEFAULT '[]' CHECK (json_valid(gallery_json) AND json_type(gallery_json) = 'array')`
     - `taxable INTEGER NOT NULL DEFAULT 1 CHECK (taxable IN (0, 1))`
     - `requires_shipping INTEGER NOT NULL DEFAULT 1 CHECK (requires_shipping IN (0, 1))`
     - `weight_grams INTEGER NOT NULL DEFAULT 0 CHECK (weight_grams >= 0)`
     - `version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1)`
     - `updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))`
     - Indexes: `idx_commerce_product_meta_price ON commerce_product_meta (in_stock, price_min_minor, entry_id)`, `idx_commerce_product_meta_sales ON commerce_product_meta (sales_count DESC, entry_id DESC)`.
   - `commerce_product_options` *(1 table + 1 `UNIQUE` autoindex)*:
     - `id INTEGER PRIMARY KEY AUTOINCREMENT`, `entry_id INTEGER NOT NULL REFERENCES content_entries(id) ON DELETE CASCADE`, `name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 64)`, `position INTEGER NOT NULL CHECK (position BETWEEN 0 AND 2)`, `values_json TEXT NOT NULL CHECK (json_valid(values_json) AND json_type(values_json) = 'array')`, `UNIQUE (entry_id, position)`.
   - `commerce_variants` *(1 table + 1 `UNIQUE` autoindex + 1 index)*:
     - `id INTEGER PRIMARY KEY AUTOINCREMENT`, `entry_id INTEGER NOT NULL REFERENCES content_entries(id) ON DELETE CASCADE`, `sku TEXT UNIQUE` *(empty string normalized to NULL)*, `title TEXT NOT NULL CHECK (length(title) BETWEEN 1 AND 180)`, `option1 TEXT`, `option2 TEXT`, `option3 TEXT`, `price_minor INTEGER NOT NULL CHECK (price_minor >= 0)`, `compare_at_minor INTEGER CHECK (compare_at_minor IS NULL OR compare_at_minor >= 0)`, `cost_minor INTEGER CHECK (cost_minor IS NULL OR cost_minor >= 0)`, `track_inventory INTEGER NOT NULL DEFAULT 1 CHECK (track_inventory IN (0, 1))`, `stock_qty INTEGER NOT NULL DEFAULT 0 CHECK (stock_qty >= 0)`, `weight_grams INTEGER NOT NULL DEFAULT 0 CHECK (weight_grams >= 0)`, `image_media_id TEXT REFERENCES media_assets(id) ON DELETE SET NULL`, `is_default INTEGER NOT NULL DEFAULT 0 CHECK (is_default IN (0, 1))`, `position INTEGER NOT NULL DEFAULT 0`, `version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1)`.
     - Index: `idx_commerce_variants_entry ON commerce_variants (entry_id, position, id)`.

2. **Orders, Snapshots, Events & Payments:**
   - `commerce_orders` *(1 table + 2 `UNIQUE` autoindexes + 4 indexes)*:
     - `id INTEGER PRIMARY KEY AUTOINCREMENT`, `order_number TEXT NOT NULL UNIQUE`, `public_lookup_token_hash TEXT NOT NULL`, `idempotency_scope_hash TEXT NOT NULL UNIQUE`, `checkout_payload_hash TEXT NOT NULL`, `locale TEXT NOT NULL DEFAULT 'en'`, `customer_id INTEGER REFERENCES customers(id) ON DELETE SET NULL`, `customer_email TEXT`, `customer_phone TEXT NOT NULL`, `customer_name TEXT NOT NULL`, `shipping_address_json TEXT NOT NULL CHECK (json_valid(shipping_address_json) AND json_type(shipping_address_json) = 'object')`, `billing_address_json TEXT CHECK (billing_address_json IS NULL OR (json_valid(billing_address_json) AND json_type(billing_address_json) = 'object'))`, `currency_code TEXT NOT NULL`, `subtotal_minor INTEGER NOT NULL CHECK (subtotal_minor >= 0)`, `discount_minor INTEGER NOT NULL DEFAULT 0 CHECK (discount_minor >= 0)`, `shipping_minor INTEGER NOT NULL DEFAULT 0 CHECK (shipping_minor >= 0)`, `tax_minor INTEGER NOT NULL DEFAULT 0 CHECK (tax_minor >= 0)`, `total_minor INTEGER NOT NULL CHECK (total_minor >= 0)`, `coupon_code TEXT`, `shipping_method_label TEXT NOT NULL`, `payment_method TEXT NOT NULL`, `payment_status TEXT NOT NULL CHECK (payment_status IN ('unpaid', 'pending', 'paid', 'partially_refunded', 'refunded', 'failed'))`, `fulfillment_status TEXT NOT NULL CHECK (fulfillment_status IN ('unfulfilled', 'processing', 'shipped', 'delivered', 'cancelled', 'returned'))`, `tracking_number TEXT`, `tracking_url TEXT`, `customer_note TEXT`, `internal_note TEXT`, `version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1)`, `created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))`, `updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))`.
     - Indexes: `idx_commerce_orders_created ON commerce_orders (created_at DESC, id DESC)`, `idx_commerce_orders_status ON commerce_orders (payment_status, fulfillment_status, id DESC)`, `idx_commerce_orders_phone ON commerce_orders (customer_phone, order_number)`, `idx_commerce_orders_customer ON commerce_orders (customer_id, id DESC)`.
   - `commerce_order_items` *(1 table + 1 index)*:
     - `id INTEGER PRIMARY KEY AUTOINCREMENT`, `order_id INTEGER NOT NULL REFERENCES commerce_orders(id) ON DELETE CASCADE`, `entry_id INTEGER REFERENCES content_entries(id) ON DELETE SET NULL`, `variant_id INTEGER REFERENCES commerce_variants(id) ON DELETE SET NULL`, `product_title_snapshot TEXT NOT NULL`, `variant_title_snapshot TEXT`, `sku_snapshot TEXT`, `image_media_id_snapshot TEXT REFERENCES media_assets(id) ON DELETE SET NULL`, `qty INTEGER NOT NULL CHECK (qty > 0)`, `unit_price_minor INTEGER NOT NULL CHECK (unit_price_minor >= 0)`, `line_discount_minor INTEGER NOT NULL DEFAULT 0 CHECK (line_discount_minor >= 0)`, `line_tax_minor INTEGER NOT NULL DEFAULT 0 CHECK (line_tax_minor >= 0)`, `line_total_minor INTEGER NOT NULL CHECK (line_total_minor >= 0)`.
     - Index: `idx_commerce_order_items_order ON commerce_order_items (order_id, id)`.
   - `commerce_order_events` *(1 table + 1 index)*:
     - `id INTEGER PRIMARY KEY AUTOINCREMENT`, `order_id INTEGER NOT NULL REFERENCES commerce_orders(id) ON DELETE CASCADE`, `actor_kind TEXT NOT NULL CHECK (actor_kind IN ('customer', 'admin', 'plugin', 'system'))`, `actor_label TEXT NOT NULL`, `event_type TEXT NOT NULL`, `message TEXT NOT NULL`, `meta_json TEXT CHECK (meta_json IS NULL OR (json_valid(meta_json) AND json_type(meta_json) = 'object'))`, `created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))`.
     - Index: `idx_commerce_order_events_order ON commerce_order_events (order_id, created_at DESC, id DESC)`.
   - `commerce_payments` *(1 table + 1 `UNIQUE` autoindex + 1 index)*:
     - `id INTEGER PRIMARY KEY AUTOINCREMENT`, `order_id INTEGER NOT NULL REFERENCES commerce_orders(id) ON DELETE CASCADE`, `gateway_id TEXT NOT NULL`, `external_tx_id TEXT`, `amount_minor INTEGER NOT NULL CHECK (amount_minor >= 0)`, `status TEXT NOT NULL CHECK (status IN ('pending', 'succeeded', 'failed', 'refunded'))`, `raw_meta_json TEXT CHECK (raw_meta_json IS NULL OR (json_valid(raw_meta_json) AND json_type(raw_meta_json) = 'object'))`, `created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))`, `UNIQUE (gateway_id, external_tx_id)`.
     - Index: `idx_commerce_payments_order ON commerce_payments (order_id, id)`.

3. **Inventory Reservations, Inventory Ledger, Carts, Discounts & Shipping:**
   - `commerce_inventory_reservations` *(1 table + 2 indexes)*:
     - `id INTEGER PRIMARY KEY AUTOINCREMENT`, `checkout_token TEXT NOT NULL`, `variant_id INTEGER NOT NULL REFERENCES commerce_variants(id) ON DELETE CASCADE`, `qty INTEGER NOT NULL CHECK (qty > 0)`, `expires_at INTEGER NOT NULL`, `order_id INTEGER REFERENCES commerce_orders(id) ON DELETE CASCADE`.
     - Indexes: `idx_commerce_reservations_variant_exp ON commerce_inventory_reservations (variant_id, expires_at)`, `idx_commerce_reservations_exp ON commerce_inventory_reservations (expires_at)`.
   - `commerce_inventory_ledger` *(1 table + 1 index)*:
     - `id INTEGER PRIMARY KEY AUTOINCREMENT`, `variant_id INTEGER NOT NULL REFERENCES commerce_variants(id) ON DELETE CASCADE`, `order_id INTEGER REFERENCES commerce_orders(id) ON DELETE SET NULL`, `delta_qty INTEGER NOT NULL`, `reason TEXT NOT NULL CHECK (reason IN ('checkout', 'cancel_restock', 'return_restock', 'admin_adjustment'))`, `actor_label TEXT NOT NULL`, `created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))`.
     - Index: `idx_commerce_ledger_variant ON commerce_inventory_ledger (variant_id, id DESC)`.
   - `commerce_carts` *(1 table + 1 `UNIQUE` autoindex + 2 indexes)*:
     - `id INTEGER PRIMARY KEY AUTOINCREMENT`, `cart_token_hash TEXT NOT NULL UNIQUE`, `customer_id INTEGER REFERENCES customers(id) ON DELETE SET NULL`, `coupon_code TEXT`, `currency_code TEXT NOT NULL`, `expires_at INTEGER NOT NULL`, `updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))`.
     - Indexes: `idx_commerce_carts_exp ON commerce_carts (expires_at)`, `idx_commerce_carts_customer ON commerce_carts (customer_id) WHERE customer_id IS NOT NULL`.
   - `commerce_cart_items` *(1 `WITHOUT ROWID` table)*:
     - `cart_id INTEGER NOT NULL REFERENCES commerce_carts(id) ON DELETE CASCADE`, `variant_id INTEGER NOT NULL REFERENCES commerce_variants(id) ON DELETE CASCADE`, `qty INTEGER NOT NULL CHECK (qty BETWEEN 1 AND 999)`, `PRIMARY KEY (cart_id, variant_id)` (`WITHOUT ROWID`).
   - `commerce_discounts` *(1 table + 1 `UNIQUE` autoindex)*:
     - `id INTEGER PRIMARY KEY AUTOINCREMENT`, `code TEXT NOT NULL COLLATE NOCASE UNIQUE`, `kind TEXT NOT NULL CHECK (kind IN ('percentage', 'fixed_amount', 'free_shipping'))`, `value_minor INTEGER NOT NULL CHECK (value_minor >= 0)`, `min_subtotal_minor INTEGER NOT NULL DEFAULT 0 CHECK (min_subtotal_minor >= 0)`, `max_uses INTEGER CHECK (max_uses IS NULL OR max_uses > 0)`, `used_count INTEGER NOT NULL DEFAULT 0 CHECK (used_count >= 0)`, `starts_at TEXT`, `ends_at TEXT`, `active INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1))`, `CHECK (kind != 'percentage' OR (value_minor BETWEEN 1 AND 10000))`.
   - `commerce_shipping_zones` *(1 table + 1 index)*:
     - `id INTEGER PRIMARY KEY AUTOINCREMENT`, `name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 120)`, `countries_json TEXT NOT NULL CHECK (json_valid(countries_json) AND json_type(countries_json) = 'array')`, `position INTEGER NOT NULL DEFAULT 0`, `active INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1))`.
     - Index: `idx_commerce_shipping_zones_pos ON commerce_shipping_zones (position, id)`.
   - `commerce_shipping_rates` *(1 table + 1 index)*:
     - `id INTEGER PRIMARY KEY AUTOINCREMENT`, `zone_id INTEGER NOT NULL REFERENCES commerce_shipping_zones(id) ON DELETE CASCADE`, `label TEXT NOT NULL CHECK (length(label) BETWEEN 1 AND 120)`, `kind TEXT NOT NULL CHECK (kind IN ('flat', 'free_over_subtotal', 'local_pickup', 'weight_tier'))`, `amount_minor INTEGER NOT NULL DEFAULT 0 CHECK (amount_minor >= 0)`, `min_subtotal_minor INTEGER NOT NULL DEFAULT 0 CHECK (min_subtotal_minor >= 0)`, `min_weight_grams INTEGER NOT NULL DEFAULT 0 CHECK (min_weight_grams >= 0)`, `max_weight_grams INTEGER CHECK (max_weight_grams IS NULL OR max_weight_grams >= min_weight_grams)`, `position INTEGER NOT NULL DEFAULT 0`, `active INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1))`.
     - Index: `idx_commerce_shipping_rates_zone ON commerce_shipping_rates (zone_id, position, id)`.

**Bất biến Vận hành Quan trọng:**
- **Cô lập đường nóng Tồn kho:** Khi giữ chỗ (`checkout/reserve`), checkout trừ kho (`stock_qty = stock_qty - qty`) hoặc hoàn kho, server chỉ `UPDATE commerce_variants` / `commerce_product_meta` / `commerce_inventory_*`. **Tuyệt đối không `UPDATE content_entries`** nên không kích hoạt `0072` Sitemap triggers, không ghi `entry_revisions`, và không xóa cache toàn trang qua `SiteCacheEpoch`.
- **Chống trừ kép `commerce_inventory_reservations`:** Mọi reservation giữ chỗ khi mở checkout đều mang `order_id IS NULL`. Công thức tính tồn khả dụng trong `BEGIN IMMEDIATE`:
  `available = stock_qty - COALESCE((SELECT SUM(qty) FROM commerce_inventory_reservations WHERE variant_id = ? AND order_id IS NULL AND expires_at > unixepoch() AND checkout_token != ?), 0)`.
  Khi `POST /api/public/commerce/checkout` thành công, hệ thống **xóa bỏ reservation `checkout_token` của phiên đó** đồng thời trừ trực tiếp `stock_qty` và ghi `commerce_inventory_ledger` (`reason = 'checkout'`) — loại trừ tuyệt đối tình trạng trừ kho 2 lần.
- **Bất biến Khôi phục Revision (`storage/revisions/restore.rs`):** `execute_restore_in_writer_tx` ([restore.rs#L172](../../cms/crates/opendash-engine/src/storage/revisions/restore.rs#L172)) chỉ khôi phục `title`, `values_json`, `terms`, `seo` trên `content_entries` (giữ nguyên `slug`, `custom_path`, `publication_status`, `published_at` theo [PRODUCT_REQUIREMENTS.md#L24](../product/PRODUCT_REQUIREMENTS.md#L24)) — **tuyệt đối không chạm `commerce_variants.stock_qty` hoặc `commerce_product_meta.sales_count`**.
- **Media Pinning & Public Media ACL Parity:**
  - Mở rộng `collect_pins_in_tx` ([media_refs.rs#L90-L390](../../cms/crates/opendash-engine/src/storage/media_refs.rs#L90-L390)) quét thêm `commerce_product_meta.gallery_json`, `commerce_variants.image_media_id`, và `commerce_order_items.image_media_id_snapshot`.
  - Mở rộng `media_is_referenced` ([media_is_referenced.rs#L15-L430](../../cms/crates/opendash-engine/src/storage/public_content/taxonomy_queries/media_is_referenced.rs#L15-L430)) bằng `json_each(pm.gallery_json)` và `v.image_media_id` kết hợp kiểm tra `_commerce_enabled == true`, `t.provider_status = 'active'`, `COALESCE(json_extract(t.definition_json, '$.settings.public'), 1) = 1`, `e.publication_status = 'published'`, `e.trashed_at IS NULL`, và locale hợp lệ.
  - Khi lưu sản phẩm trong `storage/commerce/products.rs`, mọi `media_id` trong `gallery_json` và `variants[].image_media_id` phải qua `ensure_media_active_in_tx` ([media_refs.rs#L396](../../cms/crates/opendash-engine/src/storage/media_refs.rs#L396)).
- **Restore & Schema Budget ([storage/restore.rs#L264,L307-L335](../../cms/crates/opendash-engine/src/storage/restore.rs#L264), [budget_tests.rs#L177](../../cms/crates/opendash-engine/src/storage/restore/budget_tests.rs#L177)):**
  - Trong `validate_and_rebase_copy` (`storage/restore.rs`), gọi `crate::storage::commerce::sanitize_restored_commerce_in_conn(&mut conn).await?;` để dọn `commerce_carts` và `commerce_inventory_reservations` (trạng thái phiên tạm thời, giữ nguyên đơn hàng & sản phẩm) và giữ `restore.rs` (`591 -> <= 595 / 600` LOC). Cập nhật danh sách version trong `budget_tests.rs#L177` lên `[33, 69, 72, 73, 74, 75, 76, 77, 78]`.

---

### 3. Pure-Rust Pricing Engine & Offline EMVCo / Napas VietQR (`opendash_core::commerce`)

Module `cms/crates/opendash-core/src/commerce/` chỉ phụ thuộc `serde`, `serde_json`, `url`:
- `money.rs`: Kiểu `CurrencyConfig`, `format_money(minor: i64, cfg: &CurrencyConfig) -> String`, kiểm tra số học `i128` trung gian trước khi kẹp về `i64`.
- `pricing.rs`: `calculate_cart_totals(items, discount, shipping_rate, tax_cfg) -> CartCalculation`:
  - `percentage` tính `((subtotal_i128 * value_bps as i128 + 5_000) / 10_000)` kẹp trong `0..=subtotal`; `fixed_amount` kẹp `0..=subtotal`; `free_shipping` đưa `shipping_minor = 0`.
  - Phân bổ `line_discount_minor` theo tỷ trọng từng dòng sản phẩm (cộng phần dư về dòng đầu) — hỗ trợ chính xác trường hợp giỏ có cả sản phẩm `taxable = 1` lẫn `taxable = 0`.
  - Giao hàng (`shipping.rs` + `pricing.rs`): nếu tất cả sản phẩm trong giỏ có `requires_shipping = 0`, `shipping_minor = 0` và không bắt buộc chọn phương thức ship; ngược lại chọn zone khớp chính xác ISO quốc gia trước rồi mới fallback `"*"`, tính: `flat` (`amount_minor`), `free_over_subtotal` (`0` nếu `subtotal_after_discount >= min_subtotal_minor` else `amount_minor`), `local_pickup` (`0`), `weight_tier` (`min_weight_grams <= total_weight_grams` và `max_weight_grams.is_none_or(|m| total_weight_grams <= m)`).
  - Thuế VAT: chỉ tính trên tổng các dòng có `taxable = 1` sau giảm giá (`exclusive` cộng thêm vào `total_minor`; `inclusive` trích phần thuế ẩn để hiển thị trên hóa đơn mà không cộng đè vào `total_minor`).
- `vietqr.rs` + `qr_matrix.rs` + `qr_svg.rs` *(tách file `<= 450` LOC/file)*:
  - `build_napas_vietqr_payload(currency_code: &str, acq_bin: &str, account_no: &str, amount_minor: Option<i64>, purpose: &str) -> Result<String, &'static str>`: từ chối nếu `currency_code != "VND"` (tránh phát nhầm mã tiền `5303704` cho USD), kiểm `acq_bin` đúng 6 chữ số ASCII và `account_no` `1..=19` ký tự ASCII alphanumeric, đóng gói đúng TLV Tag `38` (`00`=`A000000727`, `01`=`{00: bin, 01: acct}`, `02`=`QRIBFTTA`), Tag `5303704`, Tag `54` (`> 0`), Tag `5802VN`, Tag `62.08` (chuyển sang ASCII sạch <= 50 byte), kết thúc Tag `6304` + CRC-16/CCITT-FALSE (`0xFFFF` / `0x1021`). Nếu shop dùng tiền khác `VND` hoặc `total_minor == 0`, trang xác nhận hiển thị hướng dẫn chuyển khoản văn bản / xác nhận miễn phí mà không phát QR Napas sai chuẩn.
  - `qr_matrix.rs` + `qr_svg.rs`: triển khai đầy đủ ISO-18004 Byte mode Version 1–10 ECC Level M (bảng GF(256) RS, mask scoring 8 mẫu, BCH format + V7–V10 version bits, alignment patterns, `#ffffff` 4-module quiet zone) xuất `<svg>` chuẩn quét được trực tiếp trên mọi app ngân hàng Việt Nam 100% offline.
- `validation.rs`: Chuẩn hóa DTO + validate `ProductCommerceInput`, `VariantInput` (biến thể simple chuẩn hóa thành 1 biến thể mặc định `option1..3 = None`, `is_default = true`; variable `1..=3` options × `1..=100` variants), `ShippingAddressInput` (chỉ bắt buộc Tên + SĐT chuẩn hóa + Địa chỉ/Tỉnh-Thành, Postal Code tùy chọn), `tracking_url` chỉ cho `http://` hoặc `https://`, và **State Machine 2 trục `OrderStatusTransition`**:
  - `payment_status`: `unpaid -> pending | paid | failed`, `pending -> paid | failed`, `failed -> pending | paid`, `paid -> partially_refunded | refunded`, `partially_refunded -> refunded`.
  - `fulfillment_status`: `unfulfilled -> processing | shipped | cancelled`, `processing -> shipped | cancelled`, `shipped -> delivered | returned`, `delivered -> returned`.
  - `restock` chỉ hợp lệ một lần khi chuyển **từ** `unfulfilled | processing` sang `cancelled` hoặc **từ** `shipped | delivered` sang `returned`, bỏ qua biến thể có `track_inventory = 0`.

---

### 4. Backend Storage, Wire Contracts & API Routes (`storage/commerce/*`, `routes/commerce/*`)

- **Cấu trúc module gọn (`<= 500` LOC mỗi file):**
  - `storage/commerce/{mod.rs, provisioning.rs, products.rs, cart.rs, discounts.rs, shipping.rs, checkout.rs, orders.rs, tests.rs}`
  - `routes/commerce/{mod.rs, admin_settings.rs, admin_products.rs, admin_orders.rs, public_cart.rs, public_checkout.rs, public_storefront.rs, rate_limit.rs}`
  - Gắn vào `app.rs` đúng 1 dòng `let router_without_telemetry = crate::routes::commerce::mount_commerce_routes(router_without_telemetry);` ngay trước `.layer(DefaultBodyLimit::max(MAX_ZIP_BYTES))` trên `finalize_app_router` ([app.rs#L854-L855](../../cms/crates/opendash-server/src/app.rs#L854-L855)), giữ `app.rs` (`870 -> <= 872 / 883` LOC) và để `app_setup::finalize_app_router` bọc đủ `smtp_service` / `attach_host_origin_guards`.

#### 4.1. Wire DTOs, Error Codes & Security Contracts

| Endpoint / Action | Auth / Guard | Request / Validation (`#[serde(deny_unknown_fields)]`) | Response / Error Codes (`cms/l10n/error_codes.json`) |
| :--- | :--- | :--- | :--- |
| `GET / PUT /api/admin/commerce/settings` | `require_admin` / `require_admin_with_csrf` + `AdmittedMutation` + `If-Match` | `CommerceSettingsV1` (`currency`, `tax`, `checkout`, `payments`) | `200` (`ETag`, `Cache-Control: no-store`); `412`/`428` CAS |
| `POST /api/admin/commerce/toggle` | `require_admin_with_csrf` + `forbid_bearer_token` + `AdmittedMutation` | `{ "enabled": bool }` | `200 { enabled, active_product_count }`; `409 commerce_key_conflict \| commerce_route_conflict` |
| `POST /api/admin/commerce/purge` | `require_admin_with_csrf` + `forbid_bearer_token` + `AdmittedMutation` | `{ "confirm": "PURGE COMMERCE DATA" }` (chỉ khi `enabled == false`) | `200 { purged: true }`; `409 commerce_must_be_disabled` |
| `GET /api/admin/commerce/products` | `require_session` (`Admin \| Editor`) | Query `q`, `status`, `stock` (`all\|in_stock\|low_stock\|out_of_stock`), `page`, `limit` | `200 { items: CommerceProductSummaryRow[], total, page, limit }` |
| `GET / PUT /api/admin/commerce/products/{entry_id}` | `require_session` / `require_session_with_csrf` + `AdmittedMutation` + `If-Match` (theo `commerce_product_meta.version`) | `ProductCommerceInput { product_kind, gallery_media_ids, taxable, requires_shipping, weight_grams, options, variants[] }` (khớp `variants[].id` giữ cart/reservation khi sửa) | `200 { meta, options, variants }` (`ETag`); `409 duplicate_sku`; `412` |
| `POST / PUT /api/admin/entries/{type_key}` (`CompositeEntrySaveInput`) | `require_session_with_csrf` + `AdmittedMutation` | Thêm trường tùy chọn `commerce?: ProductCommerceInput` để tạo/sửa `product` + sidecar trong **cùng 1 transaction** | `200/201 { entry, ..., commerce }`; lỗi SKU rollback cả entry |
| `GET / POST / PUT / DELETE /api/admin/commerce/discounts*` | `require_admin` / `require_admin_with_csrf` + `AdmittedMutation` | `DiscountInput { code, kind, value_minor (bps 1..=10000 for % or minor), min_subtotal_minor, max_uses, starts_at, ends_at, active }` | `200`/`201`; `409 duplicate_discount_code` |
| `GET / PUT /api/admin/commerce/shipping-zones` | `require_admin` / `require_admin_with_csrf` + `AdmittedMutation` | `{ zones: ShippingZoneInput[] }` | `200 { zones }`; `422 invalid_shipping_zone` |
| `GET /api/admin/commerce/orders*` & `/fulfillment` / `/note` | `require_session` (`Admin \| Editor`) + CSRF + `AdmittedMutation` + `If-Match` | `FulfillmentTransitionInput { status, tracking_number?, tracking_url?, restock?, expected_version }` | `200 { order, items, events, payments }`; `409 invalid_order_transition` |
| `POST /api/admin/commerce/orders/{id}/payment` | `require_admin_with_csrf` + `AdmittedMutation` + `If-Match` | `{ action: "mark_paid" \| "mark_failed" \| "mark_refunded", amount_minor?, note?, expected_version }` | `200 { order, payments }`; `409 invalid_payment_transition` |
| `GET /api/public/commerce/cart` | Public (`404` khi `commerce_enabled == false`; **không** tạo row DB khi thiếu cookie) | Đọc `od_cart` cookie | `200 CartView` (`Cache-Control: no-store`) |
| `POST /api/public/commerce/cart/items`, `PATCH / DELETE .../items/{variant_id}`, `POST .../coupon`, `POST .../shipping-quote` | Public (`404` khi tắt, `503 safe_mode_active`, `app_origin.rs` + `check_strict_contact_origin` + `CommerceRateLimiter` + `AdmittedMutation` + Gắn `customer_id` nếu `resolve_customer_session_from_headers` hợp lệ) | `AddCartItemInput { variant_id, qty }`; tạo `commerce_carts` chỉ ở lần ghi đầu tiên (`MAX_CART_LINES = 50`, `Set-Cookie: od_cart=...; HttpOnly; SameSite=Lax; Path=/; Max-Age=2592000` + `; Secure` khi `trusted_is_https`) | `200 CartView`; `409 out_of_stock \| currency_mismatch`; `422 invalid_coupon`; `429 rate_limited` |
| `POST /api/public/commerce/checkout/reserve` & `POST /api/public/commerce/checkout` | Public (đầy đủ 5 guard như trên + gắn `customer_id` từ `od_customer_session` nếu có; raw `BEGIN IMMEDIATE`) | `/checkout/reserve`: `{ checkout_token? }` -> `200 { checkout_token, expires_at }`. `/checkout`: `CheckoutInput { idempotency_key, checkout_token?, customer_name, customer_phone, customer_email?, shipping_address, shipping_rate_id?, payment_method: "cod" \| "bank_vietqr", customer_note? }`; **kiểm tra `idempotency_scope_hash` trước khi đòi `commerce_carts`** (vì đơn đã tạo xóa cart): trùng payload trả `200 { order_number, redirect_url, vietqr_svg? }` + làm mới `od_receipt` (không phát lại `lookup_token` cũ), lệch payload trả `409 idempotency_conflict` | `201`: `{ order_number, lookup_token, redirect_url, vietqr_svg? }` + `Set-Cookie: od_receipt=<order_number>.<lookup_token>; HttpOnly; SameSite=Lax; Path=/; Max-Age=7200` (+ `; Secure` khi HTTPS) + dọn `od_cart`; `409 out_of_stock \| idempotency_conflict`; `503 safe_mode_active` |
| `POST /api/public/commerce/orders/lookup` | Public (`404` khi tắt, Strict Origin + IP & per-`order_number` backoff rate limit) | `{ order_number, lookup_token?, customer_phone? }` | `200`: có `lookup_token` trả full receipt + VietQR; chỉ có `customer_phone` chuẩn hóa trả thông tin đã che PII (mask địa chỉ & tên); `404` thống nhất chống oracle |

- **An toàn `app_origin.rs`, Cookie Isolation, `check-standards.py`, `SmtpService` & Bus Hook Gói 4:**
  - Cập nhật [app_origin.rs#L76-L87](../../cms/crates/opendash-server/src/app_origin.rs#L76-L87): thêm `is_public_commerce_mutation = is_mutation && request.uri().path().starts_with("/api/public/commerce/");` vào nhóm `is_public_contact_submit` (cùng `is_public_ext_mutation` và `is_customer_bootstrap`) để hỗ trợ `site_public_settings.public_origin` (kể cả khi khách đang có cookie `od_customer_session`), trong khi mọi mutator dưới `routes/commerce/public_*.rs` bắt buộc kiểm tra `trusted_origin_match || check_strict_contact_origin` + `CommerceRateLimiter` + `coordinator.admit_mutation()` + `state.recovery.is_safe_mode()`.
  - Cập nhật `is_reserved_auth_cookie` ([routes/extensions/response_fmt.rs#L30-L39](../../cms/crates/opendash-server/src/routes/extensions/response_fmt.rs#L30-L39)) để thêm `"od_cart"` và `"od_receipt"`, ngăn plugin không tin cậy ghi đè cookie giỏ hàng hoặc biên nhận đơn hàng.
  - Cập nhật `cms/scripts/check-standards.py` ngay từ **S02** để `mutation_handlers` quét thêm `routes/commerce/mod.rs` (`mount_commerce_routes`), xác minh `require_*_with_csrf` cho route Admin và bổ sung `PUBLIC_COMMERCE_MUTATIONS` (cùng mẫu `PUBLIC_EXTENSION_POST` / `CUSTOMER_BOOTSTRAP` và `--self-test` positive/negative fixtures) trong **S03**.
  - Thêm `SmtpService::spawn_commerce_order_email(&self, db, job, lease)` vào [smtp/service.rs](../../cms/crates/opendash-engine/src/smtp/service.rs): kiểm tra `!self.recovery.is_safe_mode()` và `site_smtp_settings.enabled == true`, rồi tái sử dụng trực tiếp hàm gửi đa nhà cung cấp `self.send_plugin_email(...)` ([smtp/service.rs#L393-L459](../../cms/crates/opendash-engine/src/smtp/service.rs#L393-L459), hỗ trợ đủ 6 nhà cung cấp `SMTP`/`Resend`/`Brevo`/`Mailgun`/`SendGrid`/`Postmark`, giữ `smtp/service.rs <= 510 / 600` LOC) và ghi kết quả gửi vào `commerce_order_events` không làm lỗi giao dịch checkout đã commit.
  - **Kết nối thẳng Bus Custom Hooks & Filters Gói 4 ([dispatch_custom.rs#L45-L234](../../cms/crates/opendash-engine/src/hooks/types/dispatch_custom.rs#L45-L234)):** **Không** sửa enum đóng `HookEvent` (`19` events) trong `opendash-core/src/hooks.rs`. Sau khi commit tạo đơn / đổi trạng thái `paid` / `fulfilled` / `cancelled`, phát sự kiện bất đồng bộ qua `HookDispatcher::emit_custom_hook` (`RuntimeOwner` nội bộ `"commerce"`): `commerce/order_created`, `commerce/order_paid`, `commerce/order_fulfilled`, `commerce/order_cancelled`; đồng thời hỗ trợ filter `filter:commerce/payment_methods` & `filter:commerce/shipping_rates` qua `HookDispatcher::apply_custom_filters` để plugin `manifest_schema: 4` nối vào với `priority` và `od.jobs.enqueue`.

---

### 5. Storefront Templates, MiniJinja Helpers, SEO JSON-LD & 5 Core Studio Blocks

- **Storefront Routing trong `routes/seo.rs` (`public_fallback_with_services`):**
  - Trong nhánh `let Some(resolved) = resolved else { ... }` ([seo.rs#L284-L319](../../cms/crates/opendash-server/src/routes/seo.rs#L284-L319)), gọi `try_render_commerce_fallback` **sau** `permalinks` + `manual_redirects` và **TRƯỚC** `crate::routes::extensions::try_serve_static_or_root_get` / `missing_public_page` / `telemetry.record_404` (chỉ nhận `GET`/`HEAD`, chuẩn hóa trailing slash bằng 301 redirect giống CMS, trả `None` ngay nếu `_commerce_enabled == false`, và ngăn plugin `"mount": "root"` chiếm quyền tuyến `/shop`, `/cart`, `/checkout`, `/order-received`, `/orders/lookup`).
  - Xử lý 5 tuyến storefront mặc định: `/shop` (hỗ trợ `?category=&tag=&q=&min_price=&max_price=&sort=&page=` không bị `validate_single_query` chặn), `/cart`, `/checkout`, `/order-received?order=...` (xác thực qua `od_receipt` cookie hoặc fallback form nhập token/SĐT), `/orders/lookup` (gắn header `Cache-Control: no-store`, `Referrer-Policy: no-referrer`, `X-Robots-Tag: noindex`). Nếu Admin tự tạo CMS Page ở `/shop` bằng Studio Builder, `permalinks` trả `resolved = Some(...)` nên trang Builder đó được ưu tiên tự nhiên.
- **Theme Package Allowlist & Overrides (`theme/package.rs`, `theme/types.rs`, `theme/auto_discover.rs`):**
  - Bên cạnh `parse_theme_plugin_template_path` (`templates/plugins/<slug>/*.html`) của Gói 3, mở rộng allowlist thư mục theme ([package.rs#L71-L81](../../cms/crates/opendash-engine/src/theme/package.rs#L71-L81), [auto_discover.rs#L136-L157](../../cms/crates/opendash-engine/src/theme/auto_discover.rs#L136-L157)) cho `commerce/{shop,cart,checkout,order-received,order-lookup}.html` (hỗ trợ thêm `templates/commerce/*.html`) và `single-product.html` / `archive-product.html` ở root theme; nếu active theme không có file đè, dùng 5 fallback template nhúng sẵn trong `builtin_themes/commerce/` (kế thừa `od_part("header")`, `od_part("footer")`, `--od-*` design tokens).
- **Storefront Interactive Micro-JS (`/assets/opendash-commerce.js`):**
  - Đóng gói gọn (`<= 12 KiB`) phục vụ qua `routes/builder.rs::serve_asset` với `ETag` + `304` (tương thích 100% cả `PublicCspPolicy::Strict` lẫn `Off` vì không dùng inline script): xử lý chọn Option biến thể trên `core/product-buy-box` / `single-product.html`, cập nhật giá/tồn/SKU theo biến thể, `Add to Cart`, cập nhật `core/cart-badge` & `core/mini-cart` qua sự kiện DOM, áp coupon, lấy `shipping-quote`, gọi `POST /checkout` kèm `idempotency_key` tạo trên client.
- **MiniJinja Helpers, `EntryView.product` & `Product` JSON-LD:**
  - Tuân thủ **No-Tx-Across-Render**: theo đúng mẫu `TemplateQueryBridge::with_customer` của Gói 3 ([bridge.rs#L83-L106](../../cms/crates/opendash-engine/src/storage/template_queries/bridge.rs#L83-L106)), thêm `with_commerce_cart(cart_token_hash, cart_used)` truyền `cart_token_hash: Option<String>` + `cart_used: Arc<AtomicBool>` vào `TemplateQueryBridge`; `od_products`, `od_product`, `od_cart` (chỉ đọc DB khi `cart_token_hash.is_some()`), `od_money` trả struct typed `ProductSummaryView` / `ProductView` / `CartView` (không bao giờ lưu fragment có `od_cart` vào `ExtensionRenderCache`; khi `cart_used == true`, gắn `Cache-Control: private, no-store` và `Vary: Cookie` như `admin_bar.rs`).
  - Nạp `EntryView.product: Option<ProductView>` và tạo `schema.org/Product` + `Offer` / `AggregateOffer` JSON-LD trong `storage/seo/home_seo.rs` (`<= 4` JSON-LD blocks, `<= 16 KiB` per `validate_json_ld_blocks`) + `routes/public_content/assets_and_sitemap/render_entry_response_with_cache.rs`.
- **5 Studio Blocks (`builtin_blocks/`, `storage/page/{types.rs, read.rs}`, `routes/builder.rs`):**
  - `core/product-grid`, `core/product-gallery`, `core/product-buy-box`, `core/cart-badge`, `core/mini-cart` (`NativeRust`).
  - Trong `routes/builder.rs::block_schemas` (cùng `api_v1/overview.rs` / `mcp_http/dispatch.rs`), khi `_commerce_enabled == false`, trả 5 block này với `status: "provider_inactive"` (ẩn khỏi bảng chèn block mới trong Studio nhưng giữ nguyên khả năng đọc/sửa AST trang cũ), và render rỗng ngoài public.

---

### 6. Admin UI Architecture (`cms/admin/src/features/commerce/`, giữ file baseline dưới trần ratchet)

- **Giữ chặt giới hạn LOC của các file cốt lõi:**
  - `App.tsx` (`866/879` LOC): chỉ gọi `buildCommerceOutletProps(...)` và truyền 1 prop `commerceContent` sang `AdminShell` (`+4` dòng).
  - `AdminShell.tsx` (`587/600` LOC): di chuyển khối tính `activeParentId` / `selectedNavHash` ([AdminShell.tsx#L107-L136,L183-L223](../../cms/admin/src/shell/AdminShell.tsx#L107-L136)) sang helper trong `AdminShellMenu.tsx` (`424/600` LOC) để giảm `AdminShell.tsx` về `<= 540` LOC trước khi nối prop `commerceContent` và cờ `commerceEnabled`.
  - `SingleEditWorkspace.tsx` (`1342/1354` LOC): Gói 3 đã tách sẵn [entrySavePayload.ts](../../cms/admin/src/features/editor/entrySavePayload.ts) (`105` LOC) — gắn thẳng trường `commerce?: ProductCommerceInput` vào `BuildCompositeSaveArgs` / `buildCompositeEntrySavePayload` trong `entrySavePayload.ts`, đồng thời tách `applyMediaSelection` + `mediaScopeKey` (`~45` dòng) sang `features/editor/useEditorMediaPicker.ts` để giữ `SingleEditWorkspace.tsx <= 1345` LOC khi gắn `useProductCommerceDraft.ts` (xử lý `401` quarantine + `412` + `409 duplicate_sku` nguyên tử cùng form bài viết, không tạo entry mồ côi). `PanelRegionRenderer.tsx` (`591/781` LOC) đủ dư địa chèn `ProductCommerceCard`.
- **Điều hướng, RBAC (`router.ts`, `AdminShellMenu.tsx`) & Bộ màn hình Commerce (`<= 400` LOC/file):**
  - Khi `commerceEnabled === true`: `AdminShellMenu.tsx` hiển thị nhóm **Commerce** (`Products` -> `#/commerce/products`, `Categories` -> `#/cpt/product/taxonomy/product_cat`, `Tags` -> `#/cpt/product/taxonomy/product_tag`, `Orders` -> `#/commerce/orders`, `Discounts` [adminOnly] -> `#/commerce/discounts`, `Store Settings` [adminOnly] -> `#/commerce/settings`). Luôn ẩn `'product'` khỏi danh sách CPT chung (kể cả khi `commerceEnabled === false` để không rò rỉ CPT `provider_inactive`).
  - `router.ts`: `Editor` truy cập `#/commerce/products` và `#/commerce/orders*`; `Admin` độc quyền `#/commerce/discounts`, `#/commerce/settings`, `#/settings/commerce`, và thao tác `Mark Paid`/`Refund`.
  - Giao diện màn hình: `CommerceProductsPage.tsx` (bảng chuẩn Shopify: thumbnail `/api/admin/media/...`, giá min–max, tồn kho theo số biến thể), `ProductCommerceCard.tsx` + `VariantMatrixEditor.tsx` (gallery, giá, SKU, kho, ma trận `Options × Variants`), `CommerceOrdersPage.tsx` + `CommerceOrderDetailPage.tsx` (hiển thị ảnh snapshot qua `/api/admin/media/{id}/thumbnail`, thanh toán/vận đơn 2 trục, timeline), `CommerceDiscountsPage.tsx`, `CommerceSettingsPage.tsx` + `CommerceToggleCard.tsx` (gồm nút bật/tắt an toàn & purge có xác nhận).
  - Đồng bộ đầy đủ `cms/l10n/{opendash.pot, vi.po, error_codes.json}`.

---

## Alternatives Considered

| Chủ đề | Phương án đã cân nhắc | Lựa chọn chốt & Lý do |
| :--- | :--- | :--- |
| **Hình thức triển khai** | (A) 100% Plugin trên Boa JS / Wasmi.<br>(B) Core Module cứng luôn bật.<br>(C) **Core Module Bật/Tắt (`commerce_enabled`) + nối Plugin Gateways qua Bus Gói 4.** | **Chọn (C).** Tận dụng tốc độ & an toàn số nguyên `i64` Rust + tích hợp gốc Studio/Media/SEO/Admin UX cho lõi bán hàng, giữ gọn site blog khi tắt `OFF`, và nối plugin cổng thanh toán/vận chuyển Gói 2–4 qua `commerce/order_*` & `filter:commerce/*`. |
| **Lưu trữ Sản phẩm** | (A) Bảng `commerce_products` độc lập 100% (viết lại Editor/SEO/Builder/Đa ngôn ngữ).<br>(B) **Hybrid: CPT `product` + bảng SQL sidecar `commerce_variants` (Cách 2 nâng cấp).**<br>(C) Tách mỗi CPT 1 file `.db`. | **Chọn (B).** Thừa kế 100% Editor/Studio Mode 2/SEO/Sitemap/FTS5/ACF/Đa ngôn ngữ trong khi vẫn có bảng biến thể & tồn kho SQL nhanh; không đập vỡ FK/Cross-CPT như (C). |
| **Cấp phát & Permalink CPT `product`** | (A) `INSERT` trực tiếp trong `0078_commerce_core.sql` + ghi `provider_rewrite_defaults`.<br>(B) **Lazy Provisioning + seed `site_permalink_settings` + check route collision.** | **Chọn (B).** Tuân thủ `0041` (`owner_kind IN ('plugin','theme')`), tránh lỗi crash migration khi nâng cấp site cũ đã đặt tên `'product'` và giữ sạch site không bán hàng. |
| **Hooks Mở rộng Pha 2** | (A) Mở rộng enum đóng `HookEvent` trong `opendash-core/src/hooks.rs`.<br>(B) **Dùng Dynamic Custom Hooks & Filters Bus của Gói 4 (`dispatch_custom.rs`).** | **Chọn (B).** Giữ nguyên 19 core `HookEvent`, tận dụng ngay `priority`, `nested_custom_hook_semaphore` và `plugin_jobs` của Gói 4 cho mọi cổng thanh toán/vận chuyển bên thứ ba. |
| **Lưu Product + Biến thể từ Editor** | (A) Gọi 2 request tuần tự (Entry trước, Commerce sau).<br>(B) **Gộp `commerce?: ProductCommerceInput` vào `CompositeEntrySaveInput` trong 1 transaction.** | **Chọn (B).** Chống tạo entry mồ côi khi lỗi `409 duplicate_sku`/`401`/`412`, giữ `EditorDraftStore` đồng bộ 100%. |
| **Sinh mã VietQR** | (A) Gọi API `img.vietqr.io` bên ngoài.<br>(B) **Sinh payload EMVCo/Napas + SVG thuần Rust offline.** | **Chọn (B).** Giữ bất biến single-binary offline 100%, không rò thông tin đơn hàng ra ngoài, không lỗi mạng hay rate-limit bên thứ ba. |

---

## Non-Functional Requirements

- **An toàn Tài chính & Chống Oversell:** 100% phép tính tiền dùng `i64` minor units + `i128` trung gian chống tràn; mọi giao dịch checkout chạy `BEGIN IMMEDIATE` thực sự, xóa hold phiên checkout đồng thời trừ `stock_qty` (`>= 0`), dùng `idempotency_scope_hash` chống trùng đơn; client chỉ gửi `variant_id`, `qty`, `coupon_code`, `shipping_rate_id`.
- **Cô lập Khóa Ghi & Cache:** Giữ kho/thanh toán/trừ kho không bao giờ sửa `content_entries`, không đẩy `sitemap_dirty`, không gọi `SiteCacheEpoch::global().bump()`. Response có `od_cart()` luôn gắn `Cache-Control: private, no-store` + `Vary: Cookie`.
- **Ngân sách Schema & Quy chuẩn Code:** `0078_commerce_core.sql` thêm `+38` objects (`compiled_schema_budget` sau `0078` là **`447 / 1,024`**, dưới ngưỡng cảnh báo `768`); `0` dependency Cargo/npm mới; 100% SQL trong `storage/`; `opendash-core` thuần Rust; mọi file mới `<= 600` LOC và không vượt ratchet `loc-baseline.json`; mọi `fetch` Admin đi qua `cms/admin/src/api/client.ts`.
- **Bảo toàn dữ liệu & Safe Mode:** Tắt Commerce vẫn giữ nguyên sản phẩm, biến thể, đơn hàng và `media_refs`; `validate_and_rebase_copy` (`storage/restore.rs`) dọn giỏ hàng/reservation tạm thời nhưng giữ nguyên lịch sử đơn; Safe Mode chặn toàn bộ public cart/checkout/lookup mutations và email tự động.

---

## Detailed Implementation Plan

### Target Files to Create/Modify

| File Path | Action | Slice | LOC Strategy (`<= 600`) & Purpose |
| :--- | :--- | :--- | :--- |
| `cms/crates/opendash-core/src/commerce/{mod.rs,money.rs,pricing.rs,vietqr.rs,qr_matrix.rs,qr_svg.rs,validation.rs}` | Create | S01 | Pure-Rust commerce types, `i64`/`i128` pricing calculator, EMVCo Napas VietQR payload, ISO-18004 QR matrix & SVG renderer, state machine (`<= 450` LOC/file). |
| `cms/crates/opendash-core/src/lib.rs` | Modify | S01 | Export `pub mod commerce;`. |
| `cms/migrations/0078_commerce_core.sql` | Create | S01 | Additive schema for 14 `commerce_*` tables + 17 explicit indexes (`+38` objects -> `447 / 1,024`, sequential after `0077_plugin_jobs.sql`, FK `customers(id)`). |
| `cms/crates/opendash-server/src/storage/settings/{mod.rs,commerce_settings.rs}` | Create/Modify | S01 | Read/write `_commerce_enabled`, `_commerce_order_seq`, `_commerce_settings` in `site_global_option_values` (`<= 240` LOC). |
| `cms/crates/opendash-server/src/storage/{media_refs.rs,restore.rs,restore/budget_tests.rs}` | Modify | S01 | Pin product gallery/variant/order snapshot media; 1-line call to `sanitize_restored_commerce_in_conn` inside `validate_and_rebase_copy` (`restore.rs <= 595 / 600`); add `78` to `budget_tests.rs`. |
| `cms/crates/opendash-server/src/storage/commerce/{mod.rs,provisioning.rs,products.rs}` | Create | S02 | Lazy CPT/taxonomy provisioning + `site_permalink_settings` seeding + route collision guard, product meta/options/variants CRUD & restore cleanup (`<= 450` LOC/file). |
| `cms/crates/opendash-server/src/storage/content/builtins/{mod.rs,contenttypeapiitem.rs,delete_content_type.rs}` | Create/Modify | S02 | Extract `delete_user_content_type` (`<= 150` LOC) so `contenttypeapiitem.rs` drops below `490` LOC; permit `product` site settings update when `core`. |
| `cms/crates/opendash-server/src/storage/{mod.rs,taxonomy/definitions.rs,revisions/restore.rs,entries/slug_resolution/translationlinksummary.rs,entries/mutations_and_status/validate_filter_in_tx.rs,entries/body_and_refs/commit_composite_entry_save.rs,public_content/taxonomy_queries/media_is_referenced.rs}` | Modify | S02 | Atomic `CompositeEntrySaveInput.commerce` (`translationlinksummary.rs#L189`) & `CompositeEntrySaveResult` (`validate_filter_in_tx.rs#L182`), keep `stock_qty` invariant on revision restore, public ACL for published product gallery/variants (`definitions.rs <= 600`). |
| `cms/crates/opendash-server/src/routes/{mod.rs,commerce/{mod.rs,admin_settings.rs,admin_products.rs}}`, `cms/crates/opendash-server/src/app.rs`, `cms/scripts/check-standards.py` | Create/Modify | S02 | Admin Commerce settings/toggle/purge & product sidecar endpoints; single `mount_commerce_routes` hook before `finalize_app_router` in `app.rs` (`870 -> <= 872 / 883`); extend `check-standards.py` to scan `routes/commerce/mod.rs`. |
| `cms/crates/opendash-server/src/hooks/types/dispatch_custom.rs` | Modify/Call | S03 | Reuse Package 4 dynamic bus (`emit_custom_hook` for `commerce/order_{created,paid,fulfilled,cancelled}` & `apply_custom_filters` for `filter:commerce/{payment_methods,shipping_rates}`). |
| `cms/crates/opendash-server/src/storage/commerce/{cart.rs,discounts.rs,shipping.rs,checkout.rs,orders.rs}` | Create | S03 | Persistent cart (attaching optional `customers.id` via `storage/customers.rs`), coupons, shipping zones/rates, raw `BEGIN IMMEDIATE` reservation + checkout + ledger, 2-axis order transitions & restock (`<= 480` LOC/file). |
| `cms/crates/opendash-server/src/{app_origin.rs,smtp/service.rs,routes/extensions/response_fmt.rs,routes/commerce/{admin_orders.rs,public_cart.rs,public_checkout.rs,rate_limit.rs}}`, `cms/scripts/check-standards.py` | Create/Modify | S03 | Exempt `/api/public/commerce/` mutations in `app_origin.rs`; protect `od_cart` & `od_receipt` in `is_reserved_auth_cookie`; reuse `SmtpService::send_plugin_email` via `spawn_commerce_order_email` (`<= 510 / 600`); enforce `PUBLIC_COMMERCE_MUTATIONS` checks in `check-standards.py` (`<= 450` LOC/file). |
| `cms/crates/opendash-server/src/{theme/{package.rs,types.rs,auto_discover.rs},builtin_themes/{mod.rs,commerce/*},builtin_blocks/{product-grid,product-gallery,product-buy-box,cart-badge,mini-cart}/block.json,storage/page/{types.rs,read.rs,tests/s02_block_registry_tests.rs},page/{blocks_commerce.rs,node_renderer.rs,render.rs}}` | Create/Modify | S04 | Theme `commerce/*.html` allowlist alongside Package 3 `templates/plugins/`, 5 fallback templates, 5 NativeRust Studio Commerce blocks & `provider_inactive` status gating (`<= 450` LOC/file). |
| `cms/crates/opendash-server/src/{routes/builder.rs,routes/api_v1/overview.rs,routes/mcp_http/dispatch.rs,storage/template_queries/*,storage/seo/home_seo.rs,content_render/{page_render.rs,document_integrations.rs},routes/{seo.rs,public_content/not_found_fallback.rs,public_content/assets_and_sitemap/render_entry_response_with_cache.rs,commerce/public_storefront.rs}}` | Create/Modify | S04 | `/assets/opendash-commerce.js`, `od_products`/`od_product`/`od_cart` (`No-Store` + `Vary: Cookie`)/`od_money`, `EntryView.product`, `Product` JSON-LD, extract `missing_public_page` helper from `seo.rs` (`593 -> <= 565` LOC) for `/shop`..`/orders/lookup` before `extensions::try_serve_static_or_root_get`. |
| `cms/admin/src/api/commerce.ts`, `cms/admin/src/features/commerce/*`, `cms/admin/src/features/editor/{entrySavePayload.ts,useProductCommerceDraft.ts,useEditorMediaPicker.ts,PanelRegionRenderer.tsx,SingleEditWorkspace.tsx}`, `cms/admin/src/shell/{router.ts,AdminShellMenu.tsx,AdminShell.tsx,CommerceOutlet.tsx}`, `cms/admin/src/App.tsx`, `cms/l10n/{opendash.pot,vi.po,error_codes.json}` | Create/Modify | S05 | Admin Commerce views, variant matrix card, toggle UI, i18n & error codes; attach `commerce` in `entrySavePayload.ts`, keep `App.tsx <= 879`, `AdminShell.tsx <= 560 / 600`, `SingleEditWorkspace.tsx <= 1354`. |
| `cms/crates/opendash-server/tests/{commerce.rs,commerce/*}`, `cms/scripts/commerce_core_e2e.py`, `docs/{product/PRODUCT_REQUIREMENTS.md,contracts/M8_WRITER_INVENTORY.md}` | Create/Modify | S06 | Unit + integration (incl. `customer_id` link + Package 4 `commerce/*` hook dispatch) + Chrome Playwright E2E coverage and contract sync after full implementation. |

---

### Slice S01 — Pure-Rust Commerce Domain, Minor-Unit Pricing, Offline VietQR & Migration `0078`
- **Dependencies:** None (tuần tự ngay sau `0077_plugin_jobs.sql` trên `origin/main@5e72a5238`).
- **File Ownership:**
  - `cms/crates/opendash-core/src/{lib.rs, commerce/{mod.rs, money.rs, pricing.rs, vietqr.rs, qr_matrix.rs, qr_svg.rs, validation.rs}}`
  - `cms/migrations/0078_commerce_core.sql`
  - `cms/crates/opendash-server/src/storage/settings/{mod.rs, commerce_settings.rs}`
  - `cms/crates/opendash-server/src/storage/{media_refs.rs, restore.rs, restore/budget_tests.rs}`
- **Acceptance Criteria:**
  1. `opendash-core::commerce` compiles with zero new dependencies (`serde`/`serde_json`/`url` only); `format_money`, `calculate_cart_totals` (inclusive/exclusive tax, mixed taxable lines, bps percentage/fixed/freeship, remainder distribution), `build_napas_vietqr_payload` (exact CRC-16/CCITT-FALSE, rejects non-VND), `qr_matrix` / `render_qr_svg`, and `OrderStatusTransition` pass comprehensive unit tests.
  2. `0078_commerce_core.sql` passes `compiled_schema_budget` cleanly (`447 / 1,024` objects, well below `768` warning threshold); `validate_and_rebase_copy` (`restore.rs`) invokes `sanitize_restored_commerce_in_conn` (keeping `restore.rs <= 600` LOC); `collect_pins_in_tx` pins product gallery, variant images, and order snapshot images.
- **Rollback:** Revert commit `S01` and drop `0078_commerce_core.sql` prior to merge.

### Slice S02 — Lazy Provisioning, System CPT Guard, Atomic Product Sidecar Save & Admin API
- **Dependencies:** `S01`.
- **File Ownership:**
  - `cms/crates/opendash-server/src/storage/commerce/{mod.rs, provisioning.rs, products.rs}`
  - `cms/crates/opendash-server/src/storage/content/builtins/{mod.rs, contenttypeapiitem.rs, delete_content_type.rs}`
  - `cms/crates/opendash-server/src/storage/{mod.rs, taxonomy/definitions.rs, revisions/restore.rs, entries/slug_resolution/translationlinksummary.rs, entries/mutations_and_status/validate_filter_in_tx.rs, entries/body_and_refs/commit_composite_entry_save.rs, public_content/taxonomy_queries/media_is_referenced.rs}`
  - `cms/crates/opendash-server/src/routes/{mod.rs, commerce/{mod.rs, admin_settings.rs, admin_products.rs}}`, `cms/crates/opendash-server/src/app.rs`, `cms/scripts/check-standards.py`
- **Acceptance Criteria:**
  1. `POST /api/admin/commerce/toggle` lazily provisions/activates `product`, `product_cat`, `product_tag` + `site_permalink_settings` (returning `409 commerce_key_conflict` or `409 commerce_route_conflict` on collisions), enforces `forbid_bearer_token`, blocks deleting active Core commerce definitions, and toggling `false` hides public visibility while retaining 100% data.
  2. `CompositeEntrySaveInput.commerce` + `PUT /api/admin/commerce/products/{entry_id}` save simple or variable products atomically (matching existing variant IDs, verifying `ensure_media_active_in_tx`, `If-Match` CAS on `commerce_product_meta.version`, rolling back entry creation on `409 duplicate_sku`); `media_is_referenced` allows public delivery of published product gallery/variant images; revision restore on `product` preserves live `commerce_variants.stock_qty`; `check-standards.py` scans `mount_commerce_routes` and passes.
- **Rollback:** Revert commit `S02` (keeps `S01` intact).

### Slice S03 — Persistent Cart, Atomic Stock Reservation, Coupons, Shipping, Checkout & 2-Axis Orders
- **Dependencies:** `S01`, `S02`.
- **File Ownership:**
  - `cms/crates/opendash-server/src/hooks/types/dispatch_custom.rs` *(gọi `emit_custom_hook` / `apply_custom_filters` của Gói 4)*
  - `cms/crates/opendash-server/src/storage/customers.rs` *(dùng `resolve_customer_session_from_headers` gắn tùy chọn `customer_id`)*
  - `cms/crates/opendash-server/src/storage/commerce/{cart.rs, discounts.rs, shipping.rs, checkout.rs, orders.rs}`
  - `cms/crates/opendash-server/src/{app_origin.rs, smtp/service.rs, routes/extensions/response_fmt.rs, routes/commerce/{admin_orders.rs, public_cart.rs, public_checkout.rs, rate_limit.rs}}`
  - `cms/scripts/check-standards.py`
- **Acceptance Criteria:**
  1. Concurrent `POST /api/public/commerce/checkout` for the last unit in stock admits strictly one order under raw `BEGIN IMMEDIATE` and returns `409 out_of_stock` to the second request without ever decrementing `stock_qty` below zero, double-subtracting converted reservations, triggering `content_entries` Sitemap triggers, or bumping `SiteCacheEpoch`; `(cart_token_hash, idempotency_key)` retries behave idempotently (`200` on exact match, `409` on payload mismatch); active `od_customer_session` attaches `customer_id` while guest checkout leaves it `NULL`.
  2. Public mutations pass `app_origin.rs` + `check_strict_contact_origin` + `CommerceRateLimiter` + `AdmittedMutation` + `SafeMode` (`503`) verified by `check-standards.py` (`--self-test` updated); `GET /cart` creates zero DB rows without cookie; `od_cart` & `od_receipt` use `HttpOnly; SameSite=Lax; Path=/` (+ `Secure` on HTTPS) and are blocked in `is_reserved_auth_cookie`; `POST /orders/lookup` masks PII on phone-only lookup; `SmtpService::spawn_commerce_order_email` reuses multi-provider `send_plugin_email`, records outcomes in `commerce_order_events`; post-commit lifecycle events dispatch via Package 4 `emit_custom_hook` (`commerce/order_*`); order cancellation/return restocks at most once into `commerce_inventory_ledger`.
- **Rollback:** Revert commit `S03`.

### Slice S04 — Storefront Templates, `/assets/opendash-commerce.js`, `od_*` Helpers, JSON-LD & 5 Studio Blocks
- **Dependencies:** `S01`–`S03`.
- **File Ownership:**
  - `cms/crates/opendash-server/src/{theme/{package.rs, types.rs, auto_discover.rs}, builtin_themes/{mod.rs, opendash-commerce.js, commerce/{shop.html, cart.html, checkout.html, order-received.html, order-lookup.html, mod.rs}}}`
  - `cms/crates/opendash-server/src/builtin_blocks/{product-grid, product-gallery, product-buy-box, cart-badge, mini-cart}/block.json`
  - `cms/crates/opendash-server/src/{storage/page/{types.rs, read.rs, tests/s02_block_registry_tests.rs}, page/{blocks_commerce.rs, node_renderer.rs, render.rs}}`
  - `cms/crates/opendash-server/src/{routes/builder.rs, routes/api_v1/overview.rs, routes/mcp_http/dispatch.rs, storage/template_queries/*, storage/seo/home_seo.rs, content_render/{page_render.rs, document_integrations.rs}, routes/{seo.rs, public_content/not_found_fallback.rs, public_content/assets_and_sitemap/render_entry_response_with_cache.rs, commerce/public_storefront.rs}}`
- **Acceptance Criteria:**
  1. Active themes can override `commerce/*.html` (`templates/commerce/*.html`) and `single-product.html`/`archive-product.html`; when `commerce_enabled == true`, `/shop`, `/cart`, `/checkout`, `/order-received`, `/orders/lookup` render cleanly BEFORE root plugin fallback (`with no-store / no-referrer / noindex` on receipt/lookup and offline VietQR `<svg>`), while `false` returns `404` and keeps `seo.rs <= 600` LOC.
  2. `od_products`, `od_product`, `od_cart` (never caching cart-bound responses, setting `Cache-Control: private, no-store` + `Vary: Cookie`), `od_money` obey **No-Tx-Across-Render**; single product pages emit valid `schema.org/Product` JSON-LD (`<= 4` blocks / `16 KiB`); `/assets/opendash-commerce.js` powers buy-box/cart/checkout cleanly under `PublicCspMode::Strict`; all 5 Studio blocks render accurately and show `provider_inactive` when `commerce_enabled == false`.
- **Rollback:** Revert commit `S04`.

### Slice S05 — Admin Commerce Workspace, Shopify-Style Variant Matrix, Toggle UX & i18n
- **Dependencies:** `S02`–`S04`.
- **File Ownership:**
  - `cms/admin/src/api/commerce.ts`
  - `cms/admin/src/features/commerce/{CommerceProductsPage.tsx, ProductCommerceCard.tsx, VariantMatrixEditor.tsx, CommerceOrdersPage.tsx, CommerceOrderDetailPage.tsx, CommerceDiscountsPage.tsx, CommerceSettingsPage.tsx, CommerceToggleCard.tsx}`
  - `cms/admin/src/features/editor/{entrySavePayload.ts, useProductCommerceDraft.ts, useEditorMediaPicker.ts, PanelRegionRenderer.tsx, SingleEditWorkspace.tsx}`
  - `cms/admin/src/shell/{router.ts, AdminShellMenu.tsx, AdminShell.tsx, CommerceOutlet.tsx}`, `cms/admin/src/App.tsx`
  - `cms/l10n/{opendash.pot, vi.po, error_codes.json}`
- **Acceptance Criteria:**
  1. Enabling/disabling Commerce in Settings toggles the **Commerce** sidebar group and product editor card cleanly; creating/editing variants (`Size × Color`) attaches `commerce` via `entrySavePayload.ts` and saves atomically inside `CompositeEntrySaveInput`; managing orders (`Mark Paid` [Admin], `Shipped` + tracking, `Cancel/Return + Restock`), discounts, shipping zones, and Bank/VietQR settings work end-to-end with `401`/`412` draft safety and `/api/admin/media/{id}/thumbnail` rendering.
  2. Every new file is `<= 600` LOC, `AdminShell.tsx <= 600`, `SingleEditWorkspace.tsx <= 1354`, `App.tsx <= 879`, all `fetch` calls go through `api/client.ts`, and `npm run typecheck`, `npm run build`, and `node cms/scripts/check-i18n.mjs --strict` pass with zero errors.
- **Rollback:** Revert commit `S05`.

### Slice S06 — Integration Tests, Chrome Playwright Storefront-to-Order E2E, Contract Sync & Tier 1 Verification
- **Dependencies:** `S01`–`S05`.
- **File Ownership:**
  - `cms/crates/opendash-server/tests/{commerce.rs, commerce/{mod.rs, provisioning_and_products.rs, checkout_concurrency.rs, storefront_and_blocks.rs}}`
  - `cms/scripts/commerce_core_e2e.py`
  - `docs/{product/PRODUCT_REQUIREMENTS.md, contracts/M8_WRITER_INVENTORY.md}`
- **Acceptance Criteria:**
  1. Integration tests verify concurrent oversell prevention, idempotency, reservation conversion, optional `customer_id` session binding, Package 4 custom hook/filter emission (`commerce/*`, `filter:commerce/*`), `is_reserved_auth_cookie` cookie protection, revision stock preservation, toggle off/on data preservation, media pin & ACL parity, and `SmtpService` mock delivery.
  2. Chrome Playwright `commerce_core_e2e.py` completes full Admin toggle + variant product creation → public browse/filter → cart + coupon → checkout (VietQR SVG verification & `od_receipt` receipt) → Admin Mark Paid & Shipped → toggle OFF/ON persistence on dynamic port & temp site root; all Tier 1 checks and `/egm-drift-report` pass.
- **Rollback:** Revert `S06` tests/docs updates.

---

### Verification Plan

Tuân thủ quy trình kiểm chứng 3 Tầng trong [`AGENTS.md`](../../AGENTS.md):

- **Tầng 0 (sau mỗi Slice trung gian `S01`..`S05`):**
  ```bash
  python3 cms/scripts/run-tests.py --check
  npm --prefix cms/admin run typecheck   # từ S05 khi sửa cms/admin/
  ```
- **Tầng 1 (gom một đợt sau khi hoàn tất `S06`, trước Bước 6 báo cáo Owner):**
  ```bash
  python3 cms/scripts/check-standards.py && python3 cms/scripts/check-standards.py --self-test
  python3 cms/scripts/check-plans.py && python3 cms/scripts/check-plans.py --self-test
  python3 .agents/scripts/check-agent-artifacts.py
  cargo fmt --manifest-path cms/Cargo.toml --all --check
  npm --prefix cms/admin run typecheck && npm --prefix cms/admin run build
  node cms/scripts/check-i18n.mjs --strict
  node --test cms/admin/scripts/test-i18n-completeness.mjs
  npm --prefix cms/admin run test:nav
  python3 cms/scripts/run-tests.py --changed
  cargo test --manifest-path cms/Cargo.toml -p opendash-server --bin opendash storage::restore::budget_tests::compiled_schema_budget -- --nocapture
  RUST_TEST_THREADS=1 cargo test --manifest-path cms/Cargo.toml -p opendash-server --test commerce -- --test-threads=1
  git diff --check
  ```
- **Browser E2E thực chạy (`Chrome Playwright`):**
  - Chạy `cms/scripts/commerce_core_e2e.py` trên cổng động và site root tạm (tuyệt đối không chạm demo site ở `main`).
- **Tầng 2 (theo đợt release sau khi gom nhiều tính năng):**
  - `python3 cms/scripts/run-tests.py --group all --release` (không tự chạy trên mỗi Feature PR theo `AGENTS.md`).
