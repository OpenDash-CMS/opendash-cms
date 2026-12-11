# Core-First Storefront UI, `core/product-list` (Grid/Row/Slider), `core/product-categories`, `core/product-search` & Unified Shopping Experience

- **Status:** Approved
- **Approved By:** Owner (chat)
- **Approval Evidence:** Owner confirmed "duyệt" on 2026-12-10 following Step 3 natural-language summary and Goldfish Rounds 1–2
- **Goldfish Review:** 4-agent Goldfish swarm (`egm-design`, `egm-codebase-details`, `egm-implementation-readiness`, `egm-structural`) · Round 1 completed & Round 2 targeted re-verification completed (`egm-codebase-details` & `egm-design`: `0` Blocker / `0` Major + `2` Nits; `egm-implementation-readiness`: `0` Blocker / `2` Major / `4` Minor surfaced & resolved in this revision; see [goldfish_review_report.md](reviews/commerce-core-storefront-ui/goldfish_review_report.md))
- **Date:** 2026-12-09
- **Author:** Orion / Elephant
- **Parent Specs:** [opendash-commerce-core.md](opendash-commerce-core.md) (Phase 1), [opendash-commerce-phase2.md](opendash-commerce-phase2.md) (Phase 2), [opendash-commerce-phase3.md](opendash-commerce-phase3.md) (Phase 3)
- **Reserved Migrations:** None (`0` SQL migrations; schema remains at `0084_commerce_phase3.sql`, `468 / 1,024` `sqlite_schema` objects = `45.7%`)
- **New Dependencies:** `0` (zero new Cargo crates or npm packages)
- **Feature Branch:** `feat/commerce-core-storefront-ui`
- **Related Contracts:** [PRODUCT_REQUIREMENTS.md](../product/PRODUCT_REQUIREMENTS.md), [CORE_FOUNDATION.md](../contracts/CORE_FOUNDATION.md), [UNIFIED_FIELD_SCHEMA.md](../contracts/UNIFIED_FIELD_SCHEMA.md), [ADR-0020](../decisions/ADR-0020-open-by-default-trusted-extensions.md)

---

## Overview

Phase 1–3 đã hoàn thiện đầy đủ lõi giao dịch E-Commerce của OpenDash (biến thể, tồn kho chống oversell, giỏ hàng, thanh toán COD/VietQR, plugin gateway, tài khoản `/account`, tải số riêng tư, đánh giá 1–5 sao, REST v1/MCP/Blueprint) và đặt 9 route storefront vào Core ([builtin_themes.rs](../../cms/crates/opendash-embedded-assets/src/builtin_themes.rs)). Tuy nhiên, trải nghiệm frontend thực tế cho người mua vẫn còn ở mức khung HTML thô (wireframe), thiếu ngăn kéo giỏ hàng, thiếu trạng thái CSS tương tác, giỏ hàng bị reload toàn trang khi đổi số lượng, và theme mẫu `opendash-storefront-theme` *(lịch sử; đã hợp nhất vào built-in `cms/crates/opendash-server/src/builtin_themes/opendash-storefront/`)* phải copy trùng lặp 9 file `templates/commerce/*.html` của Core.

Đặc tả này triển khai kiến trúc **Core-First Storefront UI** qua **6 Slice (`S01`–`S06`)**:
1. **Đưa toàn bộ tính năng & giao diện Storefront hoàn chỉnh vào Core (chạy trên mọi chế độ theme `core` / `runtime` / `none`):** Tự động thừa hưởng bảng màu, typography và border radius (`--od-token-*`) của **bất kỳ theme nào** đang kích hoạt thông qua `/assets/opendash-commerce.css` + `/assets/opendash-commerce.js` + `#od-commerce-config` (chỉ tiêm khi `commerce_enabled == true`) — gồm **Slide-over Cart Drawer** toàn cục (`<dialog>`), **Smart Floating Cart Pill** không tạo request thừa cho khách chưa có giỏ, AJAX cart/coupon không reload trang, Gallery Lightbox, Buy Box có nút *Mua ngay* & Sticky Mobile Buy Bar, thanh tiến trình Checkout 3 bước, và nâng cấp 9 trang Core Commerce ([builtin_themes/commerce/](../../cms/crates/opendash-server/src/builtin_themes/commerce/shop.html)) + fallback trang sản phẩm mặc định.
2. **Đổi `core/product-grid` → `core/product-list` (Grid / Row / Slider) & mở rộng lên `68` Core Blocks:** Thay thế `core/product-grid` bằng `core/product-list` hỗ trợ chọn bố cục `grid` / `row` / `slider` (kèm canonical lookup/render alias `"core/product-grid" -> "core/product-list"` trên `BuilderDocument` validation, `node_renderer`, hydration & Studio Inspector để trang/pattern cũ không bao giờ gãy), nâng cấp 6 block Commerce còn lại, và bổ sung 2 block mới: **`core/product-categories`** (Block `#67`) và **`core/product-search`** (Block `#68`, gợi ý sản phẩm trực tiếp qua `GET /api/public/commerce/products`).
3. **Tinh gọn `opendash-storefront-theme` & làm giàu `storefront-demo`:** Xóa bỏ 9 template `templates/commerce/*.html` copy trùng lặp trong `opendash-storefront-theme` để chứng minh Core UI chạy trọn vẹn out-of-the-box trên nền `"tailwind": "runtime"`, cập nhật Header/Home/Patterns dùng `core/product-list` (`slider` & `grid`), `core/product-categories`, `core/product-search`, `core/cart-badge` (mở drawer), và nâng cấp ảnh/giá gốc mẫu trong [blueprint.json](../../cms/fixtures/storefront-demo/blueprint.json).

---

## The Problem

Qua kiểm tra trực tiếp mã nguồn và trải nghiệm thực tế trên bản debug `1fef4163`:

1. **`core/mini-cart` & `core/cart-badge` chưa phục vụ được thanh điều hướng thực tế:** `cms/crates/opendash-engine/src/page/blocks_commerce.rs` (`L448-L559`) render `core/mini-cart` thành một khối `<div>` lớn cố định ngay trong Header (`opendash-storefront-theme/template-part/header.html`) làm phình chiều cao Header trên mọi trang, trong khi `core/cart-badge` mới chỉ là thẻ `<a>` điều hướng thẳng sang `/cart`, chưa có **Slide-over Cart Drawer** hay thao tác `+/-`/xóa món tại chỗ.
2. **`core/product-grid` cứng 1 kiểu lưới & thiếu block danh mục/tìm kiếm sản phẩm:** `cms/crates/opendash-server/src/builtin_blocks/product-grid/block.json` chỉ có kiểu lưới tĩnh, thiếu tùy chọn `row` / `slider`, chưa có badge giảm giá `-XX%`, badge hết hàng, điểm sao trung bình từ `commerce_product_reviews`, hay nút *Thêm nhanh* (*Quick Add*). Hệ thống cũng thiếu `core/product-categories` (hiển thị danh mục `product_cat` kèm số sản phẩm) và `core/product-search` (ô tìm kiếm sản phẩm chuyên biệt).
3. **Thiếu CSS trạng thái, rò rỉ tiêm JS & lệch chế độ Tailwind giữa các theme:**
   - [opendash-commerce.js](../../cms/crates/opendash-server/src/builtin_themes/opendash-commerce.js#L104) bật class `.od-opt-active` khi chọn biến thể nhưng [tailwind-public.css](../../cms/admin/src/tailwind-public.css) chưa định nghĩa style; khi tổ hợp biến thể không khớp, [opendash-commerce.js#L109-L114](../../cms/crates/opendash-server/src/builtin_themes/opendash-commerce.js#L109-L114) giữ nguyên `selectedVariant` cũ gây lệch SKU.
   - Tại `/cart` ([opendash-commerce.js#L213,L231,L245](../../cms/crates/opendash-server/src/builtin_themes/opendash-commerce.js#L213)), mọi thao tác `inc`/`dec`/`remove`/coupon đều gọi `window.location.reload()` gây chớp trang.
   - [finalize_document_blocks_js](../../cms/crates/opendash-engine/src/content_render/document_compose.rs#L91-L112) tự tiêm `opendash-commerce.js` chỉ dựa trên chuỗi `data-od-*` bất kể `commerce_enabled`, trong khi theme `"tailwind": "runtime"` (như `opendash-storefront-theme`) và `"tailwind": "none"` không nạp `/assets/opendash-tailwind.css` ([enqueue.rs#L468-L473](../../cms/crates/opendash-core/src/theme/enqueue.rs#L468-L473)) và `vite.config.ts` thiếu proxy cho `opendash-commerce.js`; thêm nữa `/shop` và `/product-category/*` đọc `services.cart_token_hash` nhưng chưa luôn đánh dấu `services.cart_used` ([storefront_context.rs#L201-L207](../../cms/crates/opendash-server/src/routes/commerce/storefront_context.rs#L201-L207)).
4. **Dữ liệu `ProductSummaryView` & `opendash-storefront-theme` chưa đồng bộ:**
   - [storefront.rs](../../cms/crates/opendash-engine/src/storage/commerce/storefront.rs#L73-L93) (`572 / 600` LOC — sát trần ratchet) chưa trả `discount_percent`, `rating_avg`, `review_count`, `primary_category`; [related.rs](../../cms/crates/opendash-engine/src/storage/commerce/related.rs#L81-L101) khởi tạo trực tiếp `ProductSummaryView`; và `cms/crates/opendash-engine/src/page/blocks_commerce.rs` (`591 / 600` LOC) cần tách thành các module theo tính năng trước khi mở rộng.
   - `cms/examples/themes/opendash-storefront-theme/templates/commerce/shop.html` (`L76`) copy lại template từ Core nhưng đọc nhầm `item.image_url` thay vì `item.thumbnail_url`, và [blueprint.json](../../cms/fixtures/storefront-demo/blueprint.json#L13-L32) dùng ảnh màu `16×16` khiến trang cửa hàng trông sơ sài.

---

## Goals & Non-Goals

### Goals

- **Core-First Storefront UI thừa hưởng Design Tokens trên mọi loại Theme (`core` / `runtime` / `none`):** Bất kỳ theme nào khi bật Commerce đều tự nạp `/assets/opendash-commerce.css` + `/assets/opendash-commerce.js` + `#od-commerce-config` từ Core (thừa hưởng `--od-token-*` và giữ tương phản chuẩn qua `text-od-primary-text`), có Slide-over Cart Drawer, Floating Cart Pill (trên theme chưa có `core/cart-badge`/`core/mini-cart`), và `0` byte rò rỉ JS/CSS Commerce khi `_commerce_enabled == false`.
- **Nâng cấp trọn bộ `68` Core Blocks (`+2` block, đổi `core/product-grid` → `core/product-list`):**
  - `core/product-list` hỗ trợ `layout: "grid" | "row" | "slider"` cùng các prop `show_quick_add`, `show_badges`, `show_rating`, `show_category`, `aspect_ratio`, kèm cơ chế canonical alias `canonical_legacy_block_id` (`"core/product-grid" -> "core/product-list"`) cho AST validation, Studio Inspector và render.
  - Nâng cấp `core/related-products`, `core/product-gallery` (Lightbox + active thumbnail), `core/product-buy-box` (ma trận tồn kho biến thể rõ ràng, `+/-` stepper, *Mua ngay*, sticky mobile bar `[data-od-sticky-add]`/`[data-od-sticky-buy-now]`), `core/product-reviews` (biểu đồ % sao + star-picker đồng bộ 2 chiều với `.sr-only` `<select name="rating">`), `core/cart-badge` (trigger mở Cart Drawer), `core/mini-cart` (mặc định `"dropdown"` gọn trong Header).
  - Thêm mới `core/product-categories` (Block `#67`) và `core/product-search` (Block `#68`) kèm API công khai chỉ đọc `GET /api/public/commerce/products`.
- **AJAX Cart, Checkout 3 bước & 9 trang Core hoàn chỉnh:** Loại bỏ `window.location.reload()` trên `/cart` qua DOM sync theo hợp đồng `data-od-cart-*`, vá lỗi `Vary: Cookie` trên `/shop` & `/product-category/*`, bổ sung thanh tiến trình 3 bước, thẻ chọn vận chuyển/thanh toán, phiếu VietQR dễ sao chép, bộ lọc `/shop` gọn trên mobile và tab tài khoản `/account*` gọn ở `320px`/`390px`, bảo toàn 100% các hook/selector E2E hiện có.
- **Giữ giới hạn kiến trúc & ngân sách tài sản:** `0` SQL migration, `0` thư viện ngoài mới, `100%` SQL trong `opendash-engine/src/storage/`, mọi file `.rs`/`.ts`/`.tsx` mới/tách `<= 480` LOC (`< 600` LOC ratchet), giữ `opendash-tailwind.css < 120 KiB` (`122,880` bytes) và `opendash-tailwind-runtime.js < 350 KiB` gzip, đồng bộ đủ 5 test Rust kiểm số lượng block & Skills V3.

### Non-Goals

- **Không đổi tên crate lịch sử `opendash-template-sec` hay ký hiệu nội bộ `csec_*` trong PR này:** Tách riêng sang 1 PR refactor kỹ thuật độc lập để không trộn hàng trăm dòng đổi tên import vào PR giao diện Storefront (toàn bộ template Commerce vẫn chạy trên Trusted MiniJinja theo [ADR-0020](../decisions/ADR-0020-open-by-default-trusted-extensions.md)).
- **Không đổi schema SQLite (`0001`–`0084`):** Mọi dữ liệu bổ sung (`discount_percent`, `rating_avg`, `review_count`, `primary_category`, `ProductCategoryCardView`) đọc trực tiếp từ các bảng sẵn có của `0082`–`0084`.
- **Không thay đổi giao diện Admin `/admin/` (trừ ánh xạ alias Studio Inspector cho `core/product-grid`):** Admin UI Commerce đã hoàn thiện Style A ở Phase 1–3; đợt này tập trung vào Frontend Storefront & khối Studio Core Blocks.
- **Không xóa cơ chế override `templates/commerce/*.html` của Core:** Theme bên thứ ba vẫn giữ nguyên quyền ghi đè từng trang trong `templates/commerce/*.html`; chỉ xóa 9 file override copy thừa trong `opendash-storefront-theme` *(lịch sử; đã hợp nhất vào built-in `cms/crates/opendash-server/src/builtin_themes/opendash-storefront/`)* để mặc định dùng trực tiếp 9 template chuẩn của Core.

---

## Critical User Journeys (CUJs)

1. **CUJ 1 — Mua hàng mượt mà với Quick Add, Slide-over Cart Drawer & AJAX Cart (trên mọi Theme):**
   - *Given* một site bật Commerce dùng `opendash-starter` (`"tailwind": "core"`) hoặc `opendash-storefront` (`"tailwind": "runtime"`) với `core/product-list` (`grid` / `row` / `slider`) và `core/cart-badge` trên Header (hoặc một theme blog không có `core/cart-badge` nên hiện Floating Cart Pill khi giỏ có món).
   - *When* khách lướt carousel `slider`, bấm *Thêm nhanh* (`[data-od-quick-add]`) trên sản phẩm đơn, rồi tăng số lượng hoặc xóa món ngay trong Slide-over Cart Drawer, sau đó mở `/cart` để áp mã `WELCOME10`.
   - *Then* *Thêm nhanh* mở ngay Slide-over Cart Drawer không reload trang; badge Header (và Floating Cart Pill khi không có `core/cart-badge`) đồng bộ tức thì; tại `/cart`, thao tác `+/-`, xóa món và áp/gỡ mã giảm giá cập nhật bảng tổng tiền & dòng `[data-od-coupon-box]` ngay trên DOM (`0` `window.location.reload()`), và chuyển mượt về trạng thái giỏ trống khi xóa hết món.
2. **CUJ 2 — Chọn biến thể, xem Lightbox & Mua ngay trên Chi tiết sản phẩm (Desktop & Mobile `390×844` / `320px`):**
   - *Given* sản phẩm biến thể `Áo Thun OpenDash` có size `S`/`M`, màu `Black`/`White` (trong đó 1 tổ hợp hết hàng hoặc không tồn tại) và nhiều ảnh gallery.
   - *When* khách mở `/products/ao-thun-opendash`, bấm thumbnail để đổi ảnh & mở Lightbox phóng to, bấm chọn các pill biến thể, tăng số lượng bằng `+`, hoặc cuộn xuống trên mobile và bấm *Mua ngay* trên Sticky Buy Bar (`[data-od-sticky-buy-now]`).
   - *Then* pill đang chọn có viền nổi bật, tổ hợp không tồn tại/hết hàng hiển thị rõ `.od-opt-unavailable` (không giữ nhầm SKU cũ, disable Buy buttons nếu không hợp lệ), Lightbox hỗ trợ `ArrowLeft`/`ArrowRight`/`Esc`; bấm *Mua ngay* thêm đúng biến thể đã chọn vào giỏ và điều hướng tới `checkout_url` với `0px` tràn ngang ở `390px` và `320px`.
3. **CUJ 3 — Tìm kiếm gợi ý nhanh, duyệt Danh mục & Lọc `/shop` → Checkout VietQR → Đánh giá sao:**
   - *Given* Header đặt `core/product-search` và Trang chủ đặt `core/product-categories` + `core/product-list`.
   - *When* khách gõ `"Áo"` vào ô `core/product-search` (chọn gợi ý dropdown hoặc Enter sang `/shop?q=Áo`), lọc thêm trên `/shop`, tiến hành `/checkout` chọn thẻ *Chuyển khoản ngân hàng (VietQR)*, đặt hàng xong xem `/order-received` bấm *Sao chép* số TK/nội dung CK, rồi quay lại gửi đánh giá 5 sao qua bộ chọn ngôi sao.
   - *Then* dropdown tìm kiếm gọi `GET /api/public/commerce/products?q=...&locale=...&limit=6` hiển thị kết quả tức thì qua DOM an toàn (`createElement`/`textContent`); `/shop` hiển thị chip bộ lọc đang bật với nút xóa nhanh; `/order-received` giữ nguyên `data-testid="commerce-vietqr"` và nút sao chép phản hồi `"Đã chép!"`; form đánh giá giữ `.sr-only` `<select name="rating">` đồng bộ 2 chiều với star-picker và gửi `POST /reviews` thành công; khi tắt Commerce (`commerce_enabled = false`), mọi trang công khai có `0` byte JS/CSS Commerce và `/shop` + `/api/public/commerce/products` trả `404`.
4. **CUJ 4 — Tương thích ngược `core/product-grid` & Showcase `opendash-storefront-theme`:**
   - *Given* một page, `ThemePattern`, hoặc `SiteBlueprintV1` cũ còn node `"block_id": "core/product-grid"`, đồng thời `opendash-storefront-theme` đã gỡ bỏ `templates/commerce/*.html` để dùng 100% Core templates.
   - *When* tải trang công khai cũ, mở/lưu sửa props block đó trong Studio, kiểm tra theme qua `validate_theme_files_detailed`, hoặc nạp mới `cms/fixtures/storefront-demo/blueprint.json` kèm `opendash-storefront-theme`.
   - *Then* `"core/product-grid"` tự ánh xạ sang `"core/product-list"` (`layout = "grid"`) ở render, hydration, validation & Studio Inspector (`0` lỗi `"Cannot mutate props of inactive block"`), trong khi Studio inserter & schema chính thức công bố đúng `68` Core Blocks; site demo mới hiển thị đầy đủ ảnh sản phẩm sắc nét, danh mục, slider và `/shop` chuẩn trên nền `"tailwind": "runtime"`.

---

## Technical Plan (Architecture)

### 1. Kiến trúc Core-First Shell, Asset Separation & Bảo toàn Cache Công khai (`opendash-core`, `opendash-engine`, `opendash-server`)

#### 1.1. Tiêm Commerce Shell toàn cục an toàn (`finalize_document_commerce_shell`)

- **Tách ranh giới crate (`opendash-core` → `opendash-engine` → `opendash-server`):**
  - Định nghĩa `pub fn commerce_shell_labels_json(locale: &str) -> serde_json::Value` ngay trong `cms/crates/opendash-core/src/commerce/` (thuần Rust, dùng chung `is_vi_locale`) để cung cấp đầy đủ nhãn UI client cho `opendash-commerce.js` (`drawer_title`, `drawer_empty`, `drawer_view_cart`, `drawer_checkout`, `floating_cart`, `quick_add`, `select_options`, `sold_out`, `unavailable`, `added_to_cart`, `buy_now`, `processing`, `remove`, `subtotal`, `discount`, `tax`, `total`, `coupon_active`, `empty_cart`, `continue_shopping`, `search_empty`, `search_view_all`, `copied`, `copy`, `close`, `prev`, `next`, `reviews_rate_label`). Nhờ đặt ở `opendash-core`, `opendash-engine` gọi trực tiếp mà **không phụ thuộc ngược** lên `opendash-server`.
  - Trong `cms/crates/opendash-engine/src/content_render/document_compose.rs`:
    1. **Gỡ bỏ heuristic `needs_commerce_js` khỏi `finalize_document_blocks_js` ([document_compose.rs#L91-L112](../../cms/crates/opendash-engine/src/content_render/document_compose.rs#L91-L112)):** Để `finalize_document_blocks_js` chỉ xử lý `/assets/opendash-blocks.js` và dev live-reload script (giữ nguyên chữ ký hàm và unit test `interactive_blocks_unit.rs`), tránh tiêm nhầm `opendash-commerce.js` khi `_commerce_enabled == false`.
    2. Bổ sung `pub struct CommerceShellConfig { pub locale: String, pub prefix: String }` và hàm `pub fn finalize_document_commerce_shell(mut html: String, cfg: Option<&CommerceShellConfig>) -> ApiResult<String>`:
       - Khi `cfg` là `None` (`commerce_enabled == false`): trả về `Ok(html)` nguyên bản (`0` byte CSS/JS/config Commerce).
       - Khi `cfg` là `Some(c)`:
         - Chèn `<link rel="stylesheet" href="/assets/opendash-commerce.css?v={hash}">` ngay trước `</head>` (nếu chưa có `/assets/opendash-commerce.css` trong tài liệu; bỏ qua an toàn nếu thiếu `</head>`).
         - Chèn `<script type="application/json" id="od-commerce-config">{escaped_json}</script>` (escape `<` → `\u003c`, chứa `{ locale, prefix, shop_url, cart_url, checkout_url, orders_lookup_url, account_url, labels }`) và `<script src="/assets/opendash-commerce.js?v={hash}" defer></script>` ngay trước `</body>` qua `crate::template_sec::find_top_level_body_close(&html)` (chống chèn trùng nếu đã có).
         - **Tương thích Strict CSP:** `<script type="application/json">` không thực thi JS, còn `<link>` và `<script src="/assets/...">` khớp hoàn toàn `style-src 'self'` và `script-src 'self'` trong [public_csp.rs#L107-L120](../../cms/crates/opendash-server/src/routes/public_csp.rs#L107-L120).
- **Truyền ngữ cảnh qua `PublicRenderServices` & đầy đủ mọi Public HTML Route:**
  - Thêm `pub commerce_enabled: bool` và `pub default_locale: String` vào `PublicRenderServices` ([types.rs#L42-L51](../../cms/crates/opendash-server/src/routes/public_content/types.rs#L42-L51)) cùng helper method `pub(crate) fn commerce_shell_config(&self, resolved_locale: &str) -> Option<CommerceShellConfig>` (trả `None` khi `!self.commerce_enabled`, ngược lại `prefix = if resolved_locale == self.default_locale { "" } else { format!("/{resolved_locale}") }`).
  - Cập nhật đủ 3 điểm khởi tạo `PublicRenderServices`: [services.rs#L43-L52](../../cms/crates/opendash-server/src/routes/public_content/services.rs#L43-L52), [themes_preview.rs#L69-L81](../../cms/crates/opendash-server/src/routes/api_v1/themes_preview.rs#L69-L81), và [tools_theme_lifecycle.rs#L194-L206](../../cms/crates/opendash-server/src/routes/mcp_http/tools_theme_lifecycle.rs#L194-L206).
  - Gắn `finalize_document_commerce_shell(html, shell_cfg.as_ref())?` tại mọi route HTML công khai thực:
    - `public_storefront.rs` (`#L356` và `#L523`, bao gồm cả `storefront_taxonomy.rs` ủy quyền qua `wrap_commerce_fragment_to_response`)
    - `render_entry_response_with_cache.rs` (`#L409`)
    - `index_home_render.rs` (`#L292`)
    - `taxonomy_render.rs` (`#L398`)
    - `search_render.rs` (`#L288`)
    - `enqueued_for_route.rs` (`#L168` và `#L557` — dùng helper 1 dòng giữ dưới trần `600` LOC từ `575`)
    - `html_sitemap_chrome.rs` (`#L130`)
    - `extensions/handlers.rs` (`#L203-L236`) + `extensions/theme_layout.rs` (`#L10-L51`): bổ sung tham số `allow_commerce_shell: bool` (truyền `opts.admin_frame.is_none()`) vào `render_extension_html_document`; khi `allow_commerce_shell == true`, đọc `settings::is_commerce_enabled(db)` và `settings::get_default_locale_code(db)` một lần trước nhánh `!use_theme_layout` để gọi `finalize_document_commerce_shell` cho cả extension standalone lẫn extension dùng theme layout, đồng thời tuyệt đối không tiêm vào Admin plugin iframe `/api/p/*` hoặc Studio preview `about:srcdoc`.
  - **Proxy Dev Vite:** Bổ sung `assets/opendash-commerce\\.js(?:\\?[^#]*)?` và `assets/opendash-commerce\\.css(?:\\?[^#]*)?` vào `proxy` regex tại [vite.config.ts#L27](../../cms/admin/vite.config.ts#L27).
- **Bảo toàn Cache Công khai & Self-Healing Client Hint:**
  - **Sửa rò rỉ cache trên `/shop` & `/product-category/*`:** Tại [storefront_context.rs#L201-L207](../../cms/crates/opendash-server/src/routes/commerce/storefront_context.rs#L201-L207) và [storefront_taxonomy.rs#L73-L79](../../cms/crates/opendash-server/src/routes/commerce/storefront_taxonomy.rs#L73-L79), khi `services.cart_token_hash.is_some()` phải gọi `services.cart_used.store(true, Ordering::Relaxed)` để phát `private, no-store` + `Vary: Cookie` (khi không có `od_cart`, vẫn giữ `public, no-cache`).
  - **Client Hint `localStorage("od_cart_active")` với `HttpOnly` `od_cart`:** Vì [cart_cookies.rs#L102-L107](../../cms/crates/opendash-engine/src/storage/commerce/cart_cookies.rs#L102-L107) gắn `HttpOnly`, JS không đọc `document.cookie`, mà dùng `localStorage.setItem("od_cart_active", "1")` (bọc `try/catch`) khi `od:cart-updated` báo `item_count > 0` hoặc SSR thấy badge `> 0`. JS tự xóa `od_cart_active` ngay khi `GET /api/public/commerce/cart` trả `item_count === 0`, khi checkout trả `201`, hoặc khi mở `.od-commerce-order-received` có biên nhận đơn, và lắng nghe `window.addEventListener("storage", ...)` để đồng bộ đa tab. Khách vãng lai chưa từng thêm giỏ chịu **`0` request thừa** và mọi trang nội dung công khai giữ nguyên `Cache-Control: public, no-cache`.

#### 1.2. Tách `/assets/opendash-commerce.css` + Tương thích Mọi Theme (`core` / `runtime` / `none`) & Ngân sách CSS

- **Lý do tách riêng `opendash-commerce.css`:** [opendash-tailwind.css](../../cms/crates/opendash-server/src/builtin_themes/opendash-tailwind.css) hiện đạt `102,746` bytes dưới trần cứng `122,880` bytes (`120 KiB`), [tailwind-public.css](../../cms/admin/src/tailwind-public.css) đã chạm `600` LOC, và các theme `"tailwind": "runtime"` (như `opendash-storefront-theme`) hoặc `"tailwind": "none"` không nạp `opendash-tailwind.css`.
- **Kiến trúc CSS 2 lớp gọn nhẹ:**
  1. **`cms/crates/opendash-server/src/builtin_themes/opendash-commerce.css` (nhúng `PUBLIC_COMMERCE_CSS` + `public_commerce_css()` re-export tại `opendash-embedded-assets/src/lib.rs#L11-L16`, re-export + helper `public_commerce_css_version_hash()` bằng `prefix12_sha256` tại `opendash-engine/src/builtin_themes.rs#L5-L30`, phục vụ qua `builder_assets.rs#L77-L96`):**
     - `builder_assets.rs` trả `clean_path == "opendash-commerce.css"` với `Content-Type: text/css; charset=utf-8`, `X-Content-Type-Options: nosniff`, và `Cache-Control: public, max-age=31536000, immutable` khi `?v=` khớp `public_commerce_css_version_hash()` (ngược lại `public, max-age=3600, must-revalidate`).
     - Chỉ được tiêm khi `commerce_enabled == true`; dùng `:where(:root)` đặt fallback token (`--od-token-color-*`, `--od-token-font-*`, `--od-token-radius-*`) cho theme `"tailwind": "none"`.
     - Định nghĩa gọn toàn bộ component Commerce ăn theo `--od-token-*`: `.od-cart-drawer` (kết hợp với style `<dialog>` phải full-height `max-width: min(100vw, 26rem)`, không gắn `data-od-popup-dialog` để tránh đụng listener của `opendash-blocks.js`), `.od-gallery-lightbox`, `.od-opt-pill` / `.od-opt-active` / `.od-opt-unavailable`, `.od-product-slider` (`min-width: 0; max-width: 100%; display: flex; overflow-x: auto; scroll-snap-type: x mandatory; scrollbar-width: none` + `--od-slider-cols` responsive `1`/`2`/`2..4`), `.od-product-row` (`min-width: 0; max-width: 100%`), `.od-commerce-steps`, `.od-choice-card` (`:has(input:checked)`), `.od-sticky-buy-bar` (chỉ hiện `< 768px`, `padding-bottom: env(safe-area-inset-bottom)`), `.od-floating-cart`, `.od-star-picker`, `.od-search-results`, `.od-status-badge`, và các helper layout cơ bản (`.od-sf-grid-2/3/4`) bảo đảm `scrollWidth <= innerWidth` tại `320px` & `390px`.
  2. **`cms/admin/src/tailwind-public.css` (`opendash-tailwind.css` & `opendash-tailwind-runtime.js`):**
     - Sửa 3 biến fallback token tại `#L14-L18`: `--od-token-font-heading: var(--od-font-heading, var(--od-font-display, ...))`, `--od-token-font-body: var(--od-font-body, var(--od-font-sans, ...))`, `--od-token-radius-button: var(--od-radius-button, var(--od-radius-md, ...))` để `fonts.display`/`fonts.sans`/`radii.md` của `opendash-storefront-theme` khớp chuẩn.
     - Trong `builtin_blocks/*`, `builtin_themes/commerce/*` và `opendash-commerce.js`, chỉ dùng class Tailwind tĩnh (tuyệt đối không ghép chuỗi `'grid-cols-' + cols`) và thay `text-white` trên nền `bg-od-primary` bằng `text-od-primary-text` để đạt chuẩn tương phản trên cả theme sáng/tối.
     - Chạy cả `npm --prefix cms/admin run build:public-tailwind` (mục tiêu `< 118,000` bytes, trần cứng test `122,880` bytes) lẫn `npm --prefix cms/admin run build:public-tailwind-runtime` (trần cứng `< 350 KiB` gzip trong [build-public-tailwind-runtime.mjs#L19](../../cms/admin/scripts/build-public-tailwind-runtime.mjs#L19)).

---

### 2. Storage Enrichment & API Tìm kiếm Công khai (`opendash-engine/src/storage/commerce/`)

- **Chia tách `storefront.rs` & mở rộng `related.rs` (`< 480` LOC/file):**
  - Tách logic làm giàu dữ liệu khỏi [storefront.rs](../../cms/crates/opendash-engine/src/storage/commerce/storefront.rs) sang module mới `cms/crates/opendash-engine/src/storage/commerce/storefront_enrich.rs` (`mod storefront_enrich;` trong `storage/commerce/mod.rs`).
  - Thêm với `#[serde(default)]` vào `ProductSummaryView` (`storefront.rs#L73-L93`) và `ProductView` (`#L48-L70`):
    - `discount_percent: Option<i64>`: tính an toàn trên `i128`: khi `compare_at_min_minor` là `Some(cmp)` với `cmp > price_min_minor && price_min_minor > 0`, trả `Some((((cmp as i128 - price_min_minor as i128) * 100) / cmp as i128).clamp(1, 99) as i64)`. Bổ sung thêm `#[serde(default)] pub discount_percent: Option<i64>` cho `ProductVariantView` (`#L20-L37`) để Buy Box cập nhật badge `-XX%` đúng theo biến thể đang chọn.
    - `rating_avg: Option<f64>` (làm tròn 1 chữ số thập phân từ `AVG(rating)` của `commerce_product_reviews WHERE status = 'approved'`) và `review_count: i64`.
    - `primary_category: Option<ProductTermChip>` (trên `ProductSummaryView`, lọc `tt.kind = 'product_cat' AND tt.locale = ?`, sắp xếp xác định `ORDER BY tt.name ASC, tt.id ASC` lấy phần tử đầu tiên, URL lấy theo lô qua `crate::storage::permalinks::batch_canonical_term_paths_for_locale_in_tx` tại [path_builders.rs#L143-L175](../../cms/crates/opendash-engine/src/storage/permalinks/path_builders.rs#L143-L175) với `0` N+1).
  - Gọi `enrich_product_summaries_in_conn(&mut conn, &locale, &mut items)` từ cả `query_public_products_in_conn` (`storefront.rs`) lẫn `query_related_products_in_conn` (`related.rs#L81-L101`) để thẻ `core/related-products` có đầy đủ badge giảm giá, sao đánh giá và danh mục phụ giống `core/product-list`.
- **Hydration cho `core/product-categories` (`storefront_hydration.rs`):**
  - Thêm `pub struct ProductCategoryCardView { pub id: i64, pub name: String, pub slug: String, pub description: String, pub product_count: i64, pub url: String }` và `pub category_blocks: BTreeMap<String, Vec<ProductCategoryCardView>>` vào `BuilderCommerceHydration`.
  - Hàm `query_public_product_categories_in_conn(conn, locale, limit, hide_empty)`: lọc `tt.kind = 'product_cat' AND tt.locale = ?`, đếm `content_entries` `content_type_key = 'product' AND publication_status = 'published' AND trashed_at IS NULL AND e.locale = tt.locale`, sắp xếp `ORDER BY product_count DESC, tt.name ASC, tt.id ASC`, và tra URL canonical theo lô qua `batch_canonical_term_paths_for_locale_in_tx` (fallback `/{locale}/product-category/{slug}` nếu non-default hoặc `/product-category/{slug}`).
- **Endpoint Tìm kiếm Sản phẩm Công khai (`GET /api/public/commerce/products`):**
  - Tạo `cms/crates/opendash-server/src/routes/commerce/public_catalog.rs` (`<= 120` LOC) và đăng ký tại `routes/commerce/mod.rs`.
  - **Rate limiter tách riêng tránh đẩy bucket thanh toán:** Đăng ký thêm extension riêng `PublicCatalogRateLimiter(pub CommerceRateLimiter)` tại `app_setup.rs` để burst tìm kiếm công khai không đẩy `checkout` / `lookup` / `reviews` ra khỏi `MAX_BUCKETS = 4096`. Sử dụng đúng hàm `rate_limit::peer_ip_key(connect_info.as_ref())` + `.check_and_record(&format!("commerce:public_catalog:{ip}"), 120, Duration::from_secs(60))` ([rate_limit.rs#L31-L69](../../cms/crates/opendash-server/src/routes/commerce/rate_limit.rs#L31-L69)), trả mã lỗi đã đăng ký trong [error_codes.json](../../cms/l10n/error_codes.json):
    - Commerce đang tắt → `404` `ApiError::not_found("commerce_disabled: Tính năng thương mại chưa được bật.")`
    - Vượt ngưỡng → `429` `ApiError::too_many_requests("rate_limited: Thao tác quá nhanh, vui lòng thử lại sau.")`
  - Query struct `PublicCatalogQueryParams` (`#[serde(default)]`, **không** bật `deny_unknown_fields` để tránh gãy khi liên kết ngoài kèm UTM params; gồm `q: Option<String>`, `category: Option<String>`, `tag: Option<String>`, `sort: Option<String>`, `in_stock: Option<String>` parse `"1"|"true"`, `locale: Option<String>`, `limit: Option<i64>` clamp `1..=12`); khi `q.chars().count() > 120` hoặc `sort` khác rỗng nằm ngoài `["newest","price_asc","price_desc","best_selling"]` thì trả `400` `ApiError::bad_request("Giá trị query không hợp lệ.")` (đã đăng ký sẵn tại `error_codes.json#L10069-L10072`); trả `Cache-Control: no-store` JSON `{ items, total, shop_url }` với `shop_url` theo `locale` (`/{locale}/shop` hoặc `/shop`).

---

### 3. Nâng cấp & Mở rộng `66 → 68` Core Blocks (`opendash-engine/src/page/blocks_commerce/`)

Tách `cms/crates/opendash-engine/src/page/blocks_commerce.rs` (`591` LOC) thành thư mục module theo tính năng: `cms/crates/opendash-engine/src/page/blocks_commerce/{mod.rs, product_card.rs, product_list.rs, gallery.rs, buy_box.rs, cart_widgets.rs, categories_search.rs}` (mỗi file `<= 350` LOC). Thêm `pub locale_prefix: String` (`#[derive(Default)]` `""`) vào `BuilderRenderContext` ([builderrendercontext.rs#L4-L46](../../cms/crates/opendash-engine/src/storage/builder/context_and_lists/builderrendercontext.rs#L4-L46)) và tính giá trị này trong `read_render_context_for_locale_tx` (`#L343-L392` via `settings::get_default_locale_code_in_conn`: `""` nếu `locale == default_locale`, ngược lại `format!("/{locale}")`) để mọi block Commerce tạo link `/shop`, `/cart`, `/checkout`, `/product-category/*` chuẩn đa ngôn ngữ.

- **Cơ chế Tương thích ngược `core/product-grid` → `core/product-list`:**
  1. Định nghĩa `pub fn canonical_legacy_block_id(block_id: &str) -> &str` trong `opendash-core::builder` (`"core/product-grid" => "core/product-list"`, `other => other`).
  2. Áp dụng đồng bộ trên mọi đường tra cứu catalog / render / lưu của Core, Engine & Studio:
     - `opendash-core`: `ValidationWalk` ([checks.rs#L252-L272](../../cms/crates/opendash-core/src/builder/validation/checks.rs#L252-L272)) khi tra `self.catalog` & so `prev.node.block_id`, và `ensure_all_nodes_registered` ([strict.rs#L76-L89](../../cms/crates/opendash-core/src/builder_blocks/strict.rs#L76-L89)) cho installed theme templates/parts (`parse_blocks_strict_preserving_inactive_with_schemas`).
     - `opendash-engine`: `node_renderer.rs#L250` (`env.state.declared_blocks.get(canonical_legacy_block_id(&node.block_id))`) **và `#L261`** (`is_commerce_block_id(canonical_legacy_block_id(&node.block_id))`), `active_child_nodes` ([blocks_interactive.rs#L23-L36](../../cms/crates/opendash-engine/src/page/blocks_interactive.rs#L23-L36)) để legacy `core/product-grid` nằm trong `core/section`/`core/column`/`core/card` không bị rơi mất, `strip_node_defaults` ([mutations_and_save.rs#L142-L155](../../cms/crates/opendash-engine/src/storage/builder/mutations_and_save.rs#L142-L155)), `storage/page/read.rs#L198-L210` (chuyển danh sách disable sang `"core/product-list"` + đủ 9 Commerce blocks để trang chứa `core/product-grid` cũng ẩn sạch khi tắt Commerce), và `storefront_hydration.rs`.
     - Studio Admin (`cms/admin/src/builder/document/types_and_tree.ts#L184-L198`): chuẩn hóa `'core/product-grid' => 'core/product-list'` ngay bên trong `findCatalogItem` và `findActiveCatalogItem` (giúp [BuilderInspector.tsx#L88-L89](../../cms/admin/src/builder/BuilderInspector.tsx#L88-L89), `isLockedNode` tại [validation.ts#L121](../../cms/admin/src/builder/document/validation.ts#L121), `mutations.ts`, `BuilderEditorCore.tsx`, `clipboard_and_insert.ts`, và `loop_validation.ts` tự động mở khóa, hiển thị schema, sửa props & lưu legacy nodes mà không cần vá rải rác).
  3. Hệ quả: các trang/Pattern/Blueprint/theme template cũ mang `"core/product-grid"` (kể cả lồng trong container) vừa hiển thị, vừa ẩn sạch khi tắt Commerce, vừa sửa props & lưu lại trong Studio bình thường (`0` lỗi `"Block descriptor is unavailable or inactive"` / `"Cannot mutate props of inactive block"`), còn `EMBEDDED_CORE_BLOCK_SOURCES` (`68` blocks) & Studio block picker chỉ hiển thị `core/product-list`.

- **Chi tiết 9 Core Commerce Blocks (mọi `icon` kiểm khớp `CORE_ICONS` tại [icons.rs#L4-L172](../../cms/crates/opendash-core/src/icons.rs#L4-L172); dùng `"boolean"`, không dùng `"toggle"`):**

| # | Block ID (`core/*`) | `category` / `icon` / `allowed_contexts` | `fields` (`schema_version: 1`) | Hành vi Render & Tương tác Frontend |
|---|---|---|---|---|
| 1 | **`core/product-list`** *(thay `core/product-grid`)* | `marketing` / `list` / unrestricted (`None`) | `title` (`text`, max 120, `""`), `layout` (`select`: `"grid"`\|`"row"`\|`"slider"`, default `"grid"`), `columns` (`select`: `"2"`\|`"3"`\|`"4"`, default `"3"`), `category` (`text`, max 64), `tag` (`text`, max 64), `sort` (`select`: `newest`/`price_asc`/`price_desc`/`best_selling`, default `"newest"`), `limit` (`number`, `1..24`, default `8`), `aspect_ratio` (`select`: `"square"`\|`"portrait"`\|`"landscape"`, default `"square"`), `show_quick_add` (`boolean`, `true`), `show_badges` (`boolean`, `true`), `show_rating` (`boolean`, `true`), `show_category` (`boolean`, `false`) | `grid`: lưới nhiều hàng `2/3/4` cột; `row`: 1 hàng trên desktop (cắt tối đa theo `columns` trên desktop hoặc hiển thị cuộn ngang gọn trên mobile kèm nút *"Xem tất cả"* tới `{prefix}/shop` hoặc danh mục); `slider`: scroll-snap track `[data-od-product-slider]` có nút `[data-od-slider-prev]`/`[data-od-slider-next]`, `0px` tràn ngang trang. Thẻ `product_card.rs` render nút `[data-od-quick-add="{default_variant_id}"]` chỉ khi `product_kind == Simple && in_stock && default_variant_id.is_some()` (sản phẩm biến thể dùng link *Chọn phân loại*, hết hàng dùng nút disabled). |
| 2 | **`core/related-products`** | `marketing` / `tag` / `["single:product","single_custom","singular","entry_body","page","part_entry"]` | Giữ `title`, `limit` (`1..12`, `4`), `columns` (`"2"`/`"3"`/`"4"`, `"4"`), `product_id`; thêm `aspect_ratio` (`"square"`), `show_quick_add` (`true`), `show_badges` (`true`), `show_rating` (`true`) | Dùng chung `product_card.rs` (được `related.rs` làm giàu `discount_percent`, `rating_avg`, `review_count`, `primary_category`) |
| 3 | **`core/product-gallery`** | `media` / `eye` / unrestricted (`None`) | Giữ `product_id`, `show_thumbnails` (`true`); thêm `enable_lightbox` (`boolean`, `true`), `aspect_ratio` (`select`, `"square"`) | Thumbnail đầu có `aria-current="true"`; bấm ảnh chính hoặc nút zoom mở `<dialog class="od-gallery-lightbox" data-od-gallery-lightbox>` (nút Prev/Next/Close + phím `ArrowLeft`/`ArrowRight`/`Escape`) |
| 4 | **`core/product-buy-box`** | `interactive` / `plus` / unrestricted (`None`) | Giữ `product_id`, `button_label`, `show_sku` (`true`), `show_stock` (`true`); thêm `show_buy_now` (`boolean`, `true`), `buy_now_label` (`text`, max 64, `""`), `sticky_mobile` (`boolean`, `true`) | Rating summary scroll xuống `#od-reviews-section`, badge `-XX%` (`[data-od-discount]` cập nhật khi đổi biến thể), nút biến thể `.od-opt-pill` giữ clickable (tổ hợp không có hàng gắn `.od-opt-unavailable` + `aria-disabled="true"`; nếu tổ hợp đang chọn không tồn tại biến thể, xóa `selectedVariant` thay vì giữ SKU cũ và khóa cả `[data-od-add-to-cart]` lẫn `[data-od-buy-now]`), stepper `[data-od-qty-step]`, nút *Mua ngay* (`[data-od-buy-now]` thêm hàng & chuyển `checkout_url`), và thanh sticky mobile (`[data-od-sticky-buy-bar]` dùng **`[data-od-sticky-add]`** & **`[data-od-sticky-buy-now]`**, tuyệt đối không lặp `[data-od-add-to-cart]` để không gãy Playwright strict mode). |
| 5 | **`core/product-reviews`** | `marketing` / `star` / giữ nguyên 6 context | Giữ nguyên `title`, `limit` (`1..20`, `10`), `show_form` (`true`), `product_id` | Tổng điểm + thanh % 5→1 sao; avatar chữ cái đầu + badge *Đã mua hàng* + phản hồi shop; star-picker `[data-od-star-picker]` đồng bộ 2 chiều (`change` + `form.reset()`) với `<select name="rating" class="sr-only">` (tuyệt đối không dùng `display: none` hay `hidden`). |
| 6 | **`core/cart-badge`** | `interactive` / `bookmark` / unrestricted (`None`) | Giữ `label` (max 64, `"Cart"`), `href` (max 160, `"/cart"`); thêm `show_icon` (`boolean`, `true`), `open_drawer` (`boolean`, `true`), `show_subtotal` (`boolean`, `false`) | Icon SVG túi hàng nội tuyến + `[data-od-cart-badge-count]` + tùy chọn `[data-od-cart-badge-subtotal]` (format qua `format_money` SSR / `formatMinor` JS); dùng `{prefix}/cart`; gắn `data-od-cart-trigger="drawer"` khi `open_drawer == true`. |
| 7 | **`core/mini-cart`** | `interactive` / `sparkles` / unrestricted (`None`) | Giữ `heading`, `checkout_label`; thêm `display_mode` (`select`: `"dropdown"`\|`"inline"`, default `"dropdown"`) | `"dropdown"` render nút toggle `[data-od-mini-cart-toggle]` gọn cho Header + bảng `[data-od-mini-cart-panel]` mở xổ xuống có nút `[data-od-cart-action]` (`inc`/`dec`/`remove`); `"inline"` giữ dạng thẻ Sidebar. |
| 8 | **`core/product-categories`** *(MỚI #67)* | `marketing` / `tag` / unrestricted (`None`) | `title` (`text`, max 120, `""`), `layout` (`select`: `"cards"`\|`"pills"`, default `"cards"`), `columns` (`select`: `"2"`\|`"3"`\|`"4"`\|`"6"`, default `"3"`), `limit` (`number`, `1..24`, default `6`), `hide_empty` (`boolean`, `true`), `show_count` (`boolean`, `true`) | Render lưới thẻ hoặc dải pill `product_cat` từ `BuilderCommerceHydration::category_blocks`, hỗ trợ click sang URL danh mục |
| 9 | **`core/product-search`** *(MỚI #68)* | `interactive` / `search` / unrestricted (`None`) | `placeholder` (`text`, max 120, `""`), `show_live_suggestions` (`boolean`, `true`), `show_button` (`boolean`, `true`), `button_label` (`text`, max 64, `""`) | Form `GET {prefix}/shop` với `<input name="q">`, nút xóa nhanh, và dropdown `[data-od-product-search-results]` debounce `250ms` + `AbortController` gọi `GET /api/public/commerce/products?q=...&locale={locale}&limit=6` |

---

### 4. Client Runtime (`opendash-commerce.js`) & 9 Core Commerce Pages (`builtin_themes/commerce/*.html`)

- **Hành vi `opendash-commerce.js` an toàn XSS & Strict CSP:**
  - Mọi node DOM động (Cart Drawer items, Floating Pill, AJAX Cart rows, Live Search dropdown, Lookup result & VietQR) **chỉ dùng `document.createElement` + `.textContent`**, mọi `href`/`src` đi qua `isSafeUrl(u)` (`^\/(?!\/)` hoặc `^https?:\/\/`), còn `res.vietqr_svg` render qua `DOMParser` (`"image/svg+xml"`) + `document.importNode` (không bao giờ dùng `innerHTML`).
  - **Quick Add vs Buy Box:** Bấm `[data-od-quick-add]` trên card thêm `qty: 1` rồi tự mở Slide-over Cart Drawer; bấm `[data-od-add-to-cart]` trên Buy Box cập nhật badge/drawer ngầm và hiện `[data-od-buy-msg]` (giữ trọn luồng E2E hiện có); bấm `[data-od-cart-trigger="drawer"]` mở Cart Drawer; bấm `[data-od-buy-now]` thêm món vào giỏ rồi chuyển `window.location.assign(cfg.checkout_url)`.
  - **Smart Floating Cart Pill (`[data-od-floating-cart]`):** Chỉ mount khi trên trang **không có** `[data-od-cart-badge], [data-od-mini-cart], [data-od-cart-page], [data-od-checkout-form], .od-commerce-order-received, [data-od-account-page]` VÀ `cart.item_count > 0` (tự ẩn khi `[data-od-sticky-buy-bar]` đang hiển thị).
  - **Hợp đồng AJAX DOM trên `cart.html` (`[data-od-cart-page]`):**
    - `cart.html` đặt các marker cố định: `[data-od-cart-body]`, `[data-od-cart-empty]`, `[data-od-cart-items]`, `[data-od-cart-row="{variant_id}"]`, `[data-od-cart-subtotal]`, `[data-od-cart-discount-row]`, `[data-od-cart-discount]`, `[data-od-cart-tax-row]`, `[data-od-cart-tax]`, `[data-od-cart-total]`, `[data-od-coupon-box]` (luôn có trong DOM, gắn `hidden` khi chưa có coupon), `[data-od-coupon-code]`.
    - Mọi thao tác từ `cart.html` hoặc từ Slide-over Cart Drawer đang mở trên `/cart` đều đồng bộ `data-qty`, disable nút trong lúc request, cập nhật dòng & tổng tiền, bật/tắt `[data-od-coupon-box]` (hiển thị `cart.coupon_code`), và chuyển sang `[data-od-cart-empty]` khi giỏ trống (`0` `window.location.reload()`).
- **9 Core Pages (`builtin_themes/commerce/*.html`) & Default Single Product:**
  - `shop.html` & `taxonomy-product.html`: Breadcrumbs, dải pill danh mục, thanh tìm kiếm + sort + bộ lọc phụ thu gọn `<details>` trên mobile, chip bộ lọc đang bật + nút xóa, thẻ sản phẩm có Quick Add/badges/ratings, phân trang đánh số, giữ `[data-od-shop-page]`.
  - `render_default_single_product_section`: Breadcrumb (`Cửa hàng / Danh mục / Sản phẩm`), 2 cột Gallery (Lightbox) + Buy Box (rating scroll, `-XX%`, biến thể, `+/-`, *Thêm vào giỏ*, *Mua ngay*), đánh giá sao, sản phẩm liên quan và Sticky Mobile Bar.
  - `cart.html`, `checkout.html`, `order-received.html`: Thanh tiến trình 3 bước, `.od-choice-card` radio cards (giữ nguyên `<input type="radio">` không `display: none` để E2E `.check()` được), cột tóm tắt dính trên desktop, khối VietQR có nút **Sao chép** và `<svg>` co giãn `max-w-full h-auto`, giữ nguyên `.od-commerce-checkout`, `[data-od-checkout-form]`, `.od-commerce-order-received`, `data-testid="commerce-vietqr"`, `data-testid="receipt-digital-downloads"`.
  - `order-lookup.html`: Card tra cứu định dạng `OD-YYYY-NNNNNN`; bổ sung `#[serde(default)] pub locale: Option<String>` vào `OrderLookupInput` (`public_checkout.rs#L42-L50`, đang bật `#[serde(deny_unknown_fields)]`), chuẩn hóa locale hợp lệ (hoặc fallback site default locale) trước khi gọi `storefront_labels::enrich_order_json_labels` trong `lookup_public_order_handler` (và gửi `locale: cfg.locale` từ `opendash-commerce.js`) để trạng thái trả về được dịch đúng `vi`/`en`; kết quả chỉ hiển thị khối VietQR nếu `res.bank_transfer && res.vietqr_svg` có mặt (tức người dùng đã nhập `lookup_token` hợp lệ, giữ nguyên che `***` PII địa chỉ khi chỉ tra cứu bằng SĐT); giữ `[data-od-lookup-form]`, `[data-od-lookup-result]`.
  - `account.html`, `account-orders.html`, `download-claim.html`: Thẻ Đăng nhập/Đăng ký có toggle hiện/ẩn mật khẩu; thanh tab tài khoản đồng nhất khi đã đăng nhập; bảng đơn hàng chuyển thẻ gọn dưới `640px` + badge trạng thái màu; thẻ tải file số; giữ nguyên toàn bộ `data-testid="account-*"` & `data-testid="claim-download-submit"`.

---

### 5. Tinh gọn `opendash-storefront-theme`, Nâng cấp `storefront-demo` & Đồng bộ Toàn bộ Hệ sinh thái

- **`cms/examples/themes/opendash-storefront-theme/`:**
  - **Xóa toàn bộ 9 file trong `templates/commerce/`** để theme chạy 100% Core Commerce templates (`opendash-commerce.css` + Core HTML + `opendash-tailwind-runtime.js`).
  - Cập nhật `template-part/header.html` (`core/product-search` + `core/cart-badge` `open_drawer: true` với bố cục `min-w-0` gọn trên mobile), `index.html` (`core/product-categories` + `core/product-list` `layout: "slider"` & `"grid"`), `single-product.html` (props mới), `patterns/product_showcase.json` & `patterns/featured_categories.json`, `README.md` và `languages/opendash-storefront*.{pot,po,mo}`.
- **`cms/fixtures/storefront-demo/`:**
  - Cập nhật `blueprint.json` & `README.md`: thay `core/product-grid` → `core/product-list`, thêm `core/product-categories` + dải `core/product-list` `slider`, nâng cấp 3 ảnh sản phẩm `256×256` PNG gọn nhẹ (`< 4 KiB`/ảnh), thêm `compare_at_minor` trên sản phẩm mẫu để trình diễn badge `-XX%`, giữ đủ sản phẩm biến thể + đơn giản + số.
- **Đồng bộ Contracts, Skills, Theme Kit, L10n & Tests (`66 → 68`):**
  - Rust & Tests: `opendash-core/src/schemas.rs`, `opendash-embedded-assets/src/{builtin_blocks.rs, builtin_themes.rs}`, `opendash-engine/src/storage/page/{read.rs, types.rs, tests/s02_block_registry_tests.rs}`, `opendash-engine/src/l10n/metadata_benchmark_tests.rs`, `opendash-server/src/routes/mcp_http/block_digest.rs`, `opendash-server/tests/builder/{interactive_blocks_test.rs, studio_template_blocks.rs}`, `cms/scripts/run-tests.py` (`("page/blocks_commerce/", {"commerce", "builder", "theme"})`), `cms/l10n/{opendash.pot, vi.po, error_codes.json}`.
  - Skills & Docs: `.agents/skills/opendash-theme-authoring/{SKILL.md, references/studio-blocks-catalog.md, references/theme-contract.md, references/remote-site-assembly.md, scripts/check_theme_quality.py}`, `.agents/skills/opendash-stitch-to-theme/SKILL.md`, `cms/packages/opendash-theme-kit/{README.md, rules/AGENTS.md}`, và `docs/product/PRODUCT_REQUIREMENTS.md`. *(Lưu ý: `studio-blocks-catalog.md` cũng sửa lỗi mô tả `toggle` → `boolean` theo `FieldSpec` thực tế và cập nhật `68` blocks).*

---

## Alternatives Considered

| Quyết định | Phương án đã cân nhắc | Lựa chọn & Lý do |
|---|---|---|
| **Cung cấp CSS Storefront cho các loại theme** | (A) Nhồi toàn bộ CSS vào `tailwind-public.css` (`opendash-tailwind.css`).<br>(B) **Phát hành `/assets/opendash-commerce.css` riêng tiêm qua `finalize_document_commerce_shell` (kèm sửa 3 token alias trong `tailwind-public.css`).** | **Chọn (B).** `opendash-storefront-theme` (`"tailwind": "runtime"`) và theme `"tailwind": "none"` không nạp `opendash-tailwind.css`, đồng thời `opendash-tailwind.css` chỉ còn `~20 KiB` trước trần `120 KiB`. Tách `/assets/opendash-commerce.css` vừa nhẹ, không tăng dung lượng site không dùng Commerce, vừa bảo đảm chạy đẹp trên cả 3 mode `core`/`runtime`/`none`. |
| **Xử lý tương thích `core/product-grid` → `core/product-list`** | (A) Xóa thẳng chỉ alias ở `blocks_commerce` render.<br>(B) Giữ 2 block song song trong Studio inserter.<br>(C) **Đổi chuẩn thành `core/product-list` + `canonical_legacy_block_id` tại validation, `node_renderer`, hydration & Studio Inspector.** | **Chọn (C).** Phương án (A) gãy `ValidationWalk`, `ThemePattern` & `node_renderer.rs#L250` (`plugin_block_unavailable`). Phương án (C) giữ Studio picker sạch gọn `68` blocks trong khi trang/pattern/blueprint cũ vẫn render và chỉnh sửa lưu được 100%. |
| **Rate limiter cho `GET /api/public/commerce/products`** | (A) Dùng chung `CommerceRateLimiter` `4096` buckets với `checkout`/`lookup`.<br>(B) **Bọc `PublicCatalogRateLimiter(CommerceRateLimiter)` riêng ở `app_setup.rs`, dùng `peer_ip_key` + `check_and_record`.** | **Chọn (B).** Ngăn burst tìm kiếm vô danh làm tràn/đẩy bucket chống brute-force của `checkout` và `order_lookup`. |
| **Star Picker tương tác trên `core/product-reviews`** | (A) Dùng `<select>` ẩn `display: none`.<br>(B) **Dùng 5 nút sao đồng bộ 2 chiều với `.sr-only` `<select name="rating">` (lắng nghe `change` & `reset`).** | **Chọn (B).** Trình duyệt người thật click ngôi sao trực quan, còn trình đọc màn hình & `select_option("5")` trong E2E vẫn tương tác bình thường. |

---

## Non-Functional Requirements

- **Hiệu năng & Dung lượng Asset:** `opendash-tailwind.css` sau `build-public-tailwind.mjs` bắt buộc **`< 120 KiB` (`< 122,880` bytes; mục tiêu mềm `< 118,000` bytes)** và `opendash-tailwind-runtime.js` sau `build-public-tailwind-runtime.mjs` **`< 350 KiB` gzip**; `opendash-commerce.css` giữ nhỏ gọn (`< 16 KiB`); truy vấn làm giàu sản phẩm & danh mục tối đa 2 câu SQL gom nhóm + 1 batch permalink (`0` N+1); search live dùng debounce `250ms` + `AbortController`.
- **Bảo mật, Cache & CSP:** Tắt Commerce (`commerce_enabled = false`) trả `0` byte HTML/CSS/JS Commerce và `404` cho `/shop` & `/api/public/commerce/products`; Admin plugin iframe (`opts.admin_frame.is_some()`) và Studio `about:srcdoc` tuyệt đối không tiêm shell; mọi tạo DOM JS dùng `createElement`/`textContent` + `isSafeUrl` + `DOMParser` (`image/svg+xml`); `/shop` & `/product-category/*` đánh dấu `cart_used = true` khi có `cart_token_hash` để không rò rỉ cache cá nhân; `/order-received`, `/cart`, `/checkout`, `/account*` giữ `no-store` và masked PII.
- **Responsive & Truy cập (`a11y`):** `0px` tràn ngang (`scrollWidth <= innerWidth`) trên `1440×900`, `390×844` và `320px`; `<dialog>` hỗ trợ `Esc` & focus management; tương phản màu nút chính qua `text-od-primary-text`.
- **Ranh giới Code & LOC:** `0` SQL migration, `0` dependency ngoài, `100%` SQL trong `opendash-engine/src/storage/`, mọi file `.rs`/`.ts`/`.tsx` mới/tách `<= 480` LOC (`<= 600` LOC ratchet ở `check-standards.py`), mọi `ApiError::*` dùng thông báo đã đăng ký trong `cms/l10n/error_codes.json`.

---

## Detailed Implementation Plan

### Target Files to Create/Modify

| File Path | Action | Slice | LOC Strategy (`<= 600`) & Purpose |
|---|---|---|---|
| `cms/crates/opendash-core/src/{commerce/{mod.rs, labels.rs}, builder/{mod.rs, validation/checks.rs}, builder_blocks/strict.rs, schemas.rs}` | Create/Modify | S01, S02, S03 | Thêm `canonical_legacy_block_id` (`checks.rs`, `strict.rs`), `commerce_shell_labels_json` (`commerce/labels.rs` tách gọn), cập nhật `68` core blocks (`schemas.rs`). |
| `cms/crates/opendash-engine/src/storage/commerce/{mod.rs, storefront.rs, storefront_enrich.rs, storefront_hydration.rs, related.rs}` | Create/Modify | S01 | Tách `storefront_enrich.rs` (`<= 260` LOC) giữ `storefront.rs <= 480` LOC; thêm `discount_percent`, `rating_avg`, `review_count`, `primary_category` (với `#[serde(default)]`); nối enrichment vào `related.rs`; thêm `ProductCategoryCardView` & `category_blocks` qua `batch_canonical_term_paths_for_locale_in_tx`. |
| `cms/crates/opendash-server/src/{app_setup.rs, routes/commerce/{mod.rs, public_catalog.rs}}` | Create/Modify | S01 | Đăng ký `PublicCatalogRateLimiter` tại `app_setup.rs`; thêm `public_catalog.rs` (`<= 120` LOC) phục vụ `GET /api/public/commerce/products` (`peer_ip_key` + `check_and_record`). |
| `cms/crates/opendash-embedded-assets/src/{lib.rs, builtin_blocks.rs, builtin_themes.rs}`, `cms/crates/opendash-server/src/builtin_blocks/*` | Create/Modify/Delete | S02, S03 | Xóa `builtin_blocks/product-grid/`; tạo `product-list`, `product-categories`, `product-search`; cập nhật 5 block Commerce (`68` blocks); nhúng & re-export `PUBLIC_COMMERCE_CSS` trong `builtin_themes.rs` + `lib.rs`. |
| `cms/crates/opendash-engine/src/{builtin_themes.rs, page/{mod.rs, node_renderer.rs, blocks_interactive.rs, blocks_commerce/{mod.rs, product_card.rs, product_list.rs, gallery.rs, buy_box.rs, cart_widgets.rs, categories_search.rs}, blocks_commerce_reviews.rs}, storage/{builder/{mutations_and_save.rs, context_and_lists/builderrendercontext.rs}, page/{read.rs, types.rs, tests/s02_block_registry_tests.rs}}, l10n/metadata_benchmark_tests.rs}` | Create/Modify/Delete | S02, S03, S04, S06 | Re-export `PUBLIC_COMMERCE_CSS` + `public_commerce_css_version_hash()` (`builtin_themes.rs`); tách `blocks_commerce.rs` thành 7 module theo tính năng (`<= 350` LOC; cập nhật `render_default_single_product_section` ở `S04`); áp `canonical_legacy_block_id` tại `node_renderer.rs`, `blocks_interactive.rs`, `mutations_and_save.rs`; tính `locale_prefix` trong `builderrendercontext.rs`; khóa đủ 9 block ở `read.rs`; cập nhật `types.rs` & test `66 -> 68`. |
| `cms/crates/opendash-engine/src/content_render/document_compose.rs`, `cms/crates/opendash-server/src/routes/{builder_assets.rs, public_content/{services.rs, types.rs, html_sitemap_chrome.rs, assets_and_sitemap/{render_entry_response_with_cache.rs, enqueued_for_route.rs}, index_home_render.rs, taxonomy_render.rs, search_render.rs}, commerce/{public_storefront.rs, public_checkout.rs, storefront_context.rs, storefront_taxonomy.rs, storefront_labels.rs}, extensions/{handlers.rs, theme_layout.rs}, api_v1/themes_preview.rs, mcp_http/{tools_theme_lifecycle.rs, block_digest.rs}}` | Modify | S03, S04, S06 | Gỡ heuristic `needs_commerce_js` ở `finalize_document_blocks_js`; thêm `finalize_document_commerce_shell`; thêm `commerce_enabled` & `default_locale` trên `PublicRenderServices` (đủ 3 nơi khởi tạo); nối đủ mọi route public (trừ `opts.admin_frame.is_some()` & Studio preview); phục vụ `/assets/opendash-commerce.css` ở `builder_assets.rs`; vá `cart_used` ở `storefront_context.rs` & `storefront_taxonomy.rs`; gắn `enrich_order_json_labels` ở `public_checkout.rs`; cập nhật `block_digest.rs` `66 -> 68`. |
| `cms/admin/{vite.config.ts, src/tailwind-public.css, src/builder/document/types_and_tree.ts}`, `cms/crates/opendash-server/src/builtin_themes/{opendash-tailwind.css, opendash-tailwind-runtime.js, opendash-commerce.css, opendash-commerce.js, commerce/*.html}` | Create/Modify | S02, S03, S04 | Proxy dev Vite; sửa 3 token alias ở `tailwind-public.css` + rebuild cả CSS & runtime JS; viết `opendash-commerce.css` & nâng cấp `opendash-commerce.js` + 9 Core HTML templates (`text-od-primary-text`, AJAX DOM, Drawer, Lightbox, Slider); tập trung alias `core/product-grid -> core/product-list` tại `types_and_tree.ts` cho toàn bộ Studio (`BuilderInspector`, `isLockedNode`, `mutations`). |
| `cms/examples/themes/opendash-storefront-theme/*`, `cms/fixtures/storefront-demo/{blueprint.json, README.md}`, `.agents/skills/{opendash-theme-authoring/*, opendash-stitch-to-theme/SKILL.md}`, `cms/packages/opendash-theme-kit/{README.md, rules/AGENTS.md}`, `cms/l10n/{opendash.pot, vi.po}`, `docs/product/PRODUCT_REQUIREMENTS.md` | Modify/Delete | S05, S06 | Xóa 9 file `templates/commerce/*.html` của theme showcase; nâng cấp Header/Home/Patterns/Blueprint/README; đồng bộ l10n, Skills (`68` blocks, `boolean`, `check_theme_quality.py` `#L1181`), Theme Kit và PRD. |
| `cms/crates/opendash-server/tests/{builder/{interactive_blocks_test.rs, studio_template_blocks.rs}, commerce/{storefront_and_blocks.rs, phase3_storefront_and_upgrade.rs}}`, `cms/scripts/{run-tests.py, commerce_core_e2e.py, commerce_phase3_e2e_steps.py}` | Modify | S02, S06 | Cập nhật `run-tests.py` (`page/blocks_commerce/`), cập nhật `66 -> 68`, bổ sung Rust & Playwright E2E test cho mọi tính năng mới (`1440×900`, `390×844`, `320px`). |

---

### Slice S01 — Storage Enrichment, Category Cards Hydration & Public Product Search Endpoint
- **Dependencies:** Owner duyệt spec (Bước 4).
- **File Ownership:**
  - `cms/crates/opendash-engine/src/storage/commerce/{mod.rs, storefront.rs, storefront_enrich.rs, storefront_hydration.rs, related.rs}`
  - `cms/crates/opendash-server/src/{app_setup.rs, routes/commerce/{mod.rs, public_catalog.rs}}`
- **Acceptance Criteria:**
  1. `storefront.rs` được tách sạch sang `storefront_enrich.rs` (`<= 480` LOC mỗi file); `ProductSummaryView`, `ProductView` và `ProductVariantView` bổ sung các trường `discount_percent` (`i128` safe), `rating_avg`, `review_count`, `primary_category` với `#[serde(default)]`, truy vấn gom nhóm + `batch_canonical_term_paths_for_locale_in_tx` (`0` N+1) và nối đầy đủ vào cả `related.rs`.
  2. `storefront_hydration.rs` đọc `category_blocks` (đếm sản phẩm `published`, `trashed_at IS NULL`, lọc `tt.locale = ?`, `ORDER BY` xác định, URL qua `batch_canonical_term_paths_for_locale_in_tx`) và collect cả `"core/product-list"` lẫn `"core/product-grid"`.
  3. `GET /api/public/commerce/products` (`public_catalog.rs` `<= 120` LOC) dùng `PublicCatalogRateLimiter` tách riêng (`peer_ip_key` + `check_and_record`), trả `404` (`commerce_disabled:`) khi tắt, `429` (`rate_limited:`) khi vượt ngưỡng, cho phép extra tracking query params (`#[serde(default)]`), trả `400` `ApiError::bad_request("Giá trị query không hợp lệ.")` (`error_codes.json#L10070`) khi `q > 120` ký tự hoặc `sort` ngoài allowlist, clamp `limit` `1..=12`, và trả `no-store` JSON `{ items, total, shop_url }` đúng theo `locale`.
- **Rollback:** Revert commit `S01`.

### Slice S02 — 9 Core Commerce Blocks (`core/product-list` Grid/Row/Slider, `core/product-categories`, `core/product-search` & Legacy Compatibility)
- **Dependencies:** `S01`.
- **File Ownership:**
  - `cms/crates/opendash-core/src/{schemas.rs, builder/{mod.rs, validation/checks.rs}, builder_blocks/strict.rs}`
  - `cms/crates/opendash-embedded-assets/src/builtin_blocks.rs`
  - `cms/crates/opendash-server/src/builtin_blocks/*` *(xóa `product-grid`; thêm `product-list`, `product-categories`, `product-search`; sửa 5 block Commerce khác)*
  - `cms/crates/opendash-engine/src/{page/{mod.rs, node_renderer.rs, blocks_interactive.rs, blocks_commerce/{mod.rs, product_card.rs, product_list.rs, gallery.rs, buy_box.rs, cart_widgets.rs, categories_search.rs}, blocks_commerce_reviews.rs}, storage/{builder/{mutations_and_save.rs, context_and_lists/builderrendercontext.rs}, page/{read.rs, types.rs}}}`
  - `cms/admin/src/builder/document/types_and_tree.ts`, `cms/scripts/run-tests.py`
- **Acceptance Criteria:**
  1. `EMBEDDED_CORE_BLOCK_SOURCES` và `src/builtin_blocks/` có đúng `68` blocks (`BlockSchema::validate("core")` pass 100%, mọi icon tồn tại trong `CORE_ICONS`, dùng `"boolean"`), `core/product-list` hỗ trợ `grid` / `row` / `slider`, và `canonical_legacy_block_id` trên `checks.rs`, `strict.rs`, `node_renderer.rs#L250,L261`, `blocks_interactive.rs`, `mutations_and_save.rs` cùng `types_and_tree.ts` giúp trang/pattern/blueprint/theme template cũ mang `"core/product-grid"` (kể cả nằm trong container hoặc khi tắt Commerce) render, validate, sửa & lưu trong Studio (`BuilderInspector` + `isLockedNode` + `mutations`) bình thường.
  2. `blocks_commerce` tách sạch 7 module theo tính năng (mỗi file `<= 350` LOC); `read_render_context_for_locale_tx` gán chuẩn `BuilderRenderContext.locale_prefix`; 9 block render sạch song ngữ `vi`/`en` (`[data-od-sticky-add]`/`[data-od-sticky-buy-now]` tách khỏi `[data-od-add-to-cart]`; `<select name="rating">` dùng `.sr-only`); `storage/page/read.rs` khóa đủ 9 block khi Commerce tắt; `run-tests.py` ánh xạ `page/blocks_commerce/` sang `{"commerce", "builder", "theme"}`.
- **Rollback:** Revert commit `S02`.

### Slice S03 — Global Commerce Shell (`opendash-commerce.css` / `opendash-commerce.js`), Token Fallbacks & Cache Fix
- **Dependencies:** `S01`, `S02`.
- **File Ownership:**
  - `cms/crates/opendash-core/src/commerce/{mod.rs, labels.rs}`
  - `cms/crates/opendash-embedded-assets/src/{lib.rs, builtin_themes.rs}`
  - `cms/crates/opendash-engine/src/{builtin_themes.rs, content_render/document_compose.rs}`
  - `cms/crates/opendash-server/src/routes/{builder_assets.rs, public_content/{services.rs, types.rs, html_sitemap_chrome.rs, assets_and_sitemap/{render_entry_response_with_cache.rs, enqueued_for_route.rs}, index_home_render.rs, taxonomy_render.rs, search_render.rs}, commerce/{public_storefront.rs, public_checkout.rs, storefront_context.rs, storefront_taxonomy.rs, storefront_labels.rs}, extensions/{handlers.rs, theme_layout.rs}, api_v1/themes_preview.rs, mcp_http/tools_theme_lifecycle.rs}`
  - `cms/admin/{vite.config.ts, src/tailwind-public.css}`, `cms/crates/opendash-server/src/builtin_themes/{opendash-tailwind.css, opendash-tailwind-runtime.js, opendash-commerce.css, opendash-commerce.js}`
- **Acceptance Criteria:**
  1. `PUBLIC_COMMERCE_CSS` được export qua `opendash-embedded-assets/src/lib.rs` & `opendash-engine/src/builtin_themes.rs` (`public_commerce_css_version_hash()`), phục vụ đúng MIME/cache headers tại `builder_assets.rs`, và `finalize_document_commerce_shell` tiêm `/assets/opendash-commerce.css`, `#od-commerce-config`, và `/assets/opendash-commerce.js` trên mọi route công khai thực (kể cả `html_sitemap_chrome.rs` & cả 2 nhánh `!use_theme_layout` / `use_theme_layout` trong `extensions/theme_layout.rs` khi `allow_commerce_shell == true`) khi `commerce_enabled == true`, trả nguyên văn `0` byte khi tắt (sau khi gỡ heuristic `needs_commerce_js` khỏi `finalize_document_blocks_js`), không tiêm vào Admin iframe hay Studio `about:srcdoc`, và được proxy đúng trong `vite.config.ts`.
  2. `storefront_context.rs` & `storefront_taxonomy.rs` đánh dấu `cart_used` khi có `cart_token_hash`; `OrderLookupInput` hỗ trợ `locale: Option<String>` + `lookup_public_order_handler` gọi `enrich_order_json_labels`; `build:public-tailwind` `< 122,880` bytes và `build:public-tailwind-runtime` `< 350 KiB` gzip pass cả hai.
  3. `opendash-commerce.js` hoàn thiện Cart Drawer, Floating Pill (chỉ mount khi trang không có `core/cart-badge`/`mini-cart` & giỏ có hàng; tự xóa `od_cart_active` khi trống/checkout/receipt; đồng bộ đa tab), AJAX Cart DOM sync không reload, Gallery Lightbox, Slider Prev/Next, Variant Stock Matrix (không giữ SKU cũ nếu tổ hợp không khớp), Buy Now, Star Picker sync và Live Search (`createElement`/`textContent` + `isSafeUrl` + `DOMParser`).
- **Rollback:** Revert commit `S03`.

### Slice S04 — 9 Upgraded Core Commerce Pages (`builtin_themes/commerce/*.html`) & Default Single-Product Fallback
- **Dependencies:** `S02`, `S03`.
- **File Ownership:**
  - `cms/crates/opendash-server/src/builtin_themes/commerce/{shop.html, taxonomy-product.html, cart.html, checkout.html, order-received.html, order-lookup.html, account.html, account-orders.html, download-claim.html}`
  - `cms/crates/opendash-engine/src/page/blocks_commerce/mod.rs` *(cập nhật phần `render_default_single_product_section` trên file đã tách ở `S02`)*
- **Acceptance Criteria:**
  1. Cả 9 template Core Commerce (`text-od-primary-text` trên `bg-od-primary`, giữ nguyên `<input type="radio">` interactable cho `.od-choice-card` và mọi `data-od-*`/`data-testid` hiện hữu) và `render_default_single_product_section` hiển thị trọn vẹn bố cục mới; `order-lookup.html` chỉ hiển thị VietQR khi có `res.bank_transfer && res.vietqr_svg`.
  2. Toàn bộ các trang `/shop` đến `/account/orders` & `/downloads/claim` có `0px` tràn ngang tại `1440×900`, `390×844` và `320px`.
- **Rollback:** Revert commit `S04`.

### Slice S05 — Slimmed `opendash-storefront-theme`, Rich `storefront-demo` Blueprint, L10n & Skills V3 Sync
- **Dependencies:** `S02`, `S03`, `S04`.
- **File Ownership:**
  - `cms/examples/themes/opendash-storefront-theme/*` *(xóa toàn bộ `templates/commerce/*.html`; cập nhật `template-part/header.html`, `index.html`, `single-product.html`, `patterns/*.json`, `README.md`, `languages/*`)*
  - `cms/fixtures/storefront-demo/{blueprint.json, README.md}`
  - `.agents/skills/{opendash-theme-authoring/{SKILL.md, references/{studio-blocks-catalog.md, theme-contract.md, remote-site-assembly.md}, scripts/check_theme_quality.py}, opendash-stitch-to-theme/SKILL.md}`
  - `cms/packages/opendash-theme-kit/{README.md, rules/AGENTS.md}`, `cms/l10n/{opendash.pot, vi.po}`
- **Acceptance Criteria:**
  1. `opendash-storefront-theme` không còn `templates/commerce/*.html`, dùng 100% Core Commerce templates + `opendash-commerce.css`; pass `opendash check theme` và `check_theme_quality.py` (gỡ `"core/product-grid"` khỏi `BUILTIN_CORE_BLOCKS` sang `LEGACY_CORE_BLOCK_ALIASES` để phát **warning** khuyến nghị đổi thay vì lỗi cứng hoặc bỏ qua im lặng tại `#L570`/`#L648`, cập nhật `#L1181` sang `core/product-list`).
  2. `storefront-demo/{blueprint.json, README.md}` nạp sạch qua `opendash seed` với ảnh `>= 256px`, `compare_at_minor`, `core/product-categories` và `core/product-list`.
  3. `sync_contract_check.py --report-core-drift` (`68` blocks, `boolean` thay `toggle`), `check-i18n.mjs --strict`, `check-plans.py` và `pack-plugin.py --verify` đều pass `0` lỗi.
- **Rollback:** Revert commit `S05`.

### Slice S06 — Rust Integration Tests, Chrome Playwright E2E, Tier 1 Gate & Drift Check
- **Dependencies:** `S01`–`S05`.
- **File Ownership:**
  - `cms/crates/opendash-engine/src/storage/page/tests/s02_block_registry_tests.rs`, `cms/crates/opendash-engine/src/l10n/metadata_benchmark_tests.rs`, `cms/crates/opendash-server/src/routes/mcp_http/block_digest.rs`
  - `cms/crates/opendash-server/tests/{builder/{interactive_blocks_test.rs, studio_template_blocks.rs}, commerce/{storefront_and_blocks.rs, phase3_storefront_and_upgrade.rs}}`
  - `cms/scripts/{commerce_core_e2e.py, commerce_phase3_e2e_steps.py}`
  - `docs/product/PRODUCT_REQUIREMENTS.md`
- **Acceptance Criteria:**
  1. Toàn bộ 5 bài test kiểm đếm `68` Core Blocks và test kiểm kích thước `opendash-tailwind.css < 122,880` bytes pass; Rust integration tests kiểm đủ `core/product-list` (`grid`/`row`/`slider`), tương thích đọc/sửa/lưu `core/product-grid`, `core/product-categories`, `core/product-search`, `GET /api/public/commerce/products` (`200` ON / `404` OFF), tiêm & tắt global shell (`opendash-commerce.css`/`.js`) trên site thường giữ nguyên `Cache-Control: public, no-cache`, và sửa `Vary: Cookie` khi đọc cart trên `/shop`.
  2. Chrome Playwright (`commerce_core_e2e.py`) pass trọn vẹn luồng mới (Quick Add → Slide-over Cart Drawer → AJAX Cart `+/-` & coupon không reload → Lightbox & variant selection → Buy Now / Checkout VietQR → Search autocomplete → Reviews star picker) với `0` console/page error và `0px` horizontal overflow ở `1440×900`, `390×844` và `320px`.
  3. Toàn bộ Tầng 1 (`check-tier1-fast.py`, `run-tests.py --changed`, `commerce_core_e2e.py`) và `/egm-drift-report` đạt chuẩn trước khi mở Feature PR và cập nhật bản chạy thử trên cổng `18767`.
- **Rollback:** Revert commit `S06`.

---

### Verification Plan

Tuân thủ quy trình kiểm chứng 3 Tầng trong [AGENTS.md](../../AGENTS.md):

- **Tầng 0 (sau mỗi Slice trung gian `S01`..`S05` — chỉ kiểm biên dịch nhanh, không chạy full test suite):**
  ```bash
  python3 cms/scripts/run-tests.py --check
  npm --prefix cms/admin run typecheck   # sau S02/S03 sửa cms/admin/
  ```
- **Tầng 1 (gom 1 đợt sau khi code xong toàn bộ `S06` và đồng bộ `origin/main` 1 lần, trước Bước 6 báo cáo Owner):**
  ```bash
  npm --prefix cms/admin run build:public-tailwind
  npm --prefix cms/admin run build:public-tailwind-runtime
  npm --prefix cms/admin run typecheck && npm --prefix cms/admin run build
  python3 cms/scripts/check-tier1-fast.py
  python3 .agents/skills/opendash-theme-authoring/scripts/sync_contract_check.py --report-core-drift
  python3 .agents/skills/opendash-theme-authoring/scripts/check_theme_quality.py --self-test
  python3 cms/packages/opendash-theme-kit/pack-plugin.py --verify
  python3 cms/scripts/run-tests.py --changed --runner nextest
  python3 cms/scripts/commerce_core_e2e.py
  git diff --check
  ```
- **Tầng 2 (theo đợt release theo chỉ đạo Owner, không chạy mặc định ở mỗi Feature PR):**
  ```bash
  python3 cms/scripts/run-tests.py --group all --release
  ```
