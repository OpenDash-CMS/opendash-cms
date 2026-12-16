# Commerce Storefront UX, Navigation Parity & Product Media Unification

- **Status:** Verified (Tier-2 `--release` [2026-12-16](../verification/2026-12-16-v0-5-0-release-verified.md))
- **Approved By:** Owner
- **Approval Evidence:** 2026-12-13 — Owner approved EGM spec artifact commerce-storefront-ux-and-media.md ("The user has approved this document")
- **Goldfish Review:** Round 1 (egm-codebase-details + egm-design on main 218e9d22, 2026-12-13) — 3 Blockers & 6 Majors resolved in spec
- **Date:** 2026-12-13
- **Author:** Elephant (Antigravity)
- **Baseline:** `main` @ `218e9d22` (post-PR `#765`, `v0.4.0+`)
- **Migrations:** `0` SQL migrations · **New Dependencies:** `0`

---

## Overview

Đặc tả này gom toàn bộ các góp ý thực chiến từ storefront Commerce (tiếng Việt, khách vãng lai, desktop `1440×900` và mobile `390×844` / `320×640`) thành **1 Feature PR duy nhất** không thêm migration SQL và không thêm thư viện ngoài:

1. **Hợp nhất ảnh đại diện + thư viện sản phẩm (Mục 4 — ưu tiên cao):** Ảnh đại diện (`featured_image`) hợp lệ, đang hoạt động luôn đứng đầu, theo sau là thư viện (`gallery_json`) giữ nguyên thứ tự người dùng sắp xếp và bỏ trùng theo `media_id` trên mọi điểm đọc storefront, giỏ hàng, Admin danh sách và khung xem trước Admin — không ghi đè `featured_image` vào `gallery_media_ids`.
2. **Tra cứu đơn hàng `/orders/lookup` (Mục 1 — ưu tiên cao):** Hướng dẫn rõ đầu biểu mẫu, bỏ nhãn `(tùy chọn)` gây hiểu nhầm trên mã tra cứu, kiểm tra nhóm `(SĐT || mã tra cứu)` tại trình duyệt với thông báo `role="alert"` cạnh trường và đưa focus vào trường lỗi, giữ nguyên xác minh và phản hồi chung từ server.
3. **Giỏ hàng, thanh toán, bản địa hóa & CSS giới hạn phạm vi (Mục 2 — ưu tiên vừa):** Gắn URL canonical cho ảnh/tên sản phẩm trong giỏ & mini-cart, nâng vùng chạm nút `-`/`+`/`Xóa` lên `>= 44×44px` kể cả khi tắt CSS theme, bổ sung `aria-label` kèm tên sản phẩm, nhãn riêng cho ô mã giảm giá, phục hồi focus khi xóa dòng/xóa dòng cuối, khử liên kết `Tiếp tục mua sắm` bị lặp khi giỏ trống, cho phép ẩn từng liên kết phụ bằng `data-od-nav-item` / biến CSS, bản địa hóa nhãn vận chuyển mặc định + hiển thị tên quốc gia theo locale (vẫn gửi mã ISO 2 ký tự), và giữ thanh 3 bước gọn một hàng ở `390px` + chống theme phóng lớn tiêu đề mặt hàng.
4. **Đồng nhất danh mục sản phẩm với Shop, điều hướng Tài khoản & công bố hợp đồng `data-od-*` (Mục 3):** Thống nhất bộ lọc, danh sách kết quả, phân trang giữ nguyên bộ lọc và cache header giữa `/product-category/*`, `/product-tag/*` với `/shop` (giữ URL canonical của taxonomy); thống nhất điều hướng `/account` ↔ `/account/orders` với `aria-current="page"` và ưu tiên Đăng nhập trên màn hình hẹp `< 768px` (desktop giữ 2 cột song song và hoạt động không cần JS); công bố hợp đồng `data-od-*`, biến CSS và ranh giới `templates/commerce/{slug}.json` trong tài liệu authoring.

---

## The Problem

Đối chiếu trực tiếp trên `main` (`218e9d22`):

1. **Ảnh đại diện sản phẩm bị bỏ qua khi có thư viện:**
   - `storefront_enrich.rs::first_media_from_gallery_or_values` (L66–84), `storefront.rs::get_product_view_for_entry_in_conn` (L283–292), `storefront.rs::load_card_products` (L422–447, thậm chí chưa `JOIN content_entries` lấy `values_json`), `product_ops.rs::list_admin_commerce_products` (L247–278) và `cart.rs::load_cart_snapshot_in_conn` (L75–96) đều ưu tiên `gallery_json` trước `featured_image`.
   - `media_url_for_id` (`cart_cookies.rs:126`) chỉ kiểm tra định dạng ID, không kiểm `media_assets.lifecycle_state = 'active'`, nên ảnh đại diện/ảnh biến thể đã bị xóa hoặc đang xóa (`deleting`) vẫn tạo URL 404 thay vì lùi sang ảnh còn hiệu lực.
   - `initBuyBox` (`opendash-commerce.js:604`) gọi `applyVariant()` ngay lúc tải trang, ghi đè ảnh chính `[data-od-gallery-main]` bằng ảnh biến thể mặc định trước khi khách chọn phân loại; đồng thời `blocks_commerce/product_context.rs:229` cũng ưu tiên `variant.image_url` trước `p.thumbnail_url`.
   - `media_is_referenced.rs:132–156` cấp ACL công khai trực tiếp cho `gallery_json` và `commerce_variants.image_media_id` nhưng chưa cấp trực tiếp cho `values_json.featured_image` của `product`; `tombstone_media_in_tx` (`media_lifecycle.rs:185–194`) chưa bump `SiteCacheEpoch` ngay lúc commit `deleting`.
2. **Tra cứu đơn `/orders/lookup` gây nhầm lẫn và bị chặn bởi native validation:**
   - `order-lookup.html:11–27` chỉ đặt `required` trên `order_number`, nhãn `lookup_token` trong `storefront_labels.rs:234–237` ghi `(tùy chọn)` / `(optional)` khiến người mua chỉ nhập mã đơn và gặp lỗi không rõ lý do; thiếu `novalidate` khiến trình duyệt chặn trước khi JS hiển thị `role="alert"`.
   - `lookup_public_order_handler` (`public_checkout.rs:372–373`) khóa rate-limit theo `lookup_ord:{order_number}` toàn cục (không gắn peer IP), và `lookup_public_order` (`order_queries.rs:255–261`) thoát sớm khi SQL không thấy đơn.
3. **Giỏ hàng & thanh toán thiếu liên kết, vùng chạm nhỏ, lặp link và lọt chuỗi tiếng Anh:**
   - `CartItemView` (`cart_cookies.rs:12–28`) chưa có `product_url`; `cart.html`, `cart_widgets.rs:164` (SSR mini-cart) và `opendash-commerce.js::buildWidgetCartListItem` chưa dẫn về chi tiết sản phẩm.
   - Nút `-`/`+`/`Xóa` trong `cart.html:42–48` dùng `px-2.5 py-1` (`26–28px`), thiếu `aria-label` kèm tên sản phẩm; ô coupon thiếu `<label>`; xóa dòng cuối không chuyển focus; `cart.html` lặp 2 link `Tiếp tục mua sắm` khi giỏ rỗng; `checkout.html` có điều hướng phụ lặp header.
   - `provisioning.rs:234,241` khởi tạo cứng `'All regions'` / `'Standard shipping'`; `ShippingQuoteInput` (`public_cart.rs:52–57`) và `submit_checkout_handler` (`public_checkout.rs:174–230`) không nhận `locale`, nên `/shipping-quote` và snapshot `commerce_orders.shipping_method_label` bị lệch ngôn ngữ trên site tiếng Việt hoặc đa ngôn ngữ. `checkout.html` (cả vật lý L74 lẫn hàng số L119) và `account.html` (L68) hiển thị mã ISO thô (`VN`, `US`) thay vì tên quốc gia theo locale.
   - CSS theme dễ làm vỡ thanh 3 bước ở `390px` và phóng tiêu đề mặt hàng lên `25px`; `opendash-storefront/assets/style.css:112–116` phải dùng selector vị trí dễ vỡ (`> header > div:last-child`).
4. **Danh mục sản phẩm lệch Shop & điều hướng Tài khoản lặp link:**
   - `taxonomy_render.rs:22–23` gọi `public_context::parse_query` vốn từ chối `min_price=`/`max_price=`/`sort=` rỗng (làm HTTP `400` khi submit form giống `shop.html`), từ chối số thập phân, cấm lặp key `attr.<code>`, và âm thầm bỏ `q`, `brand`, `collection`, `stars`, `attr.*` khỏi `CanonicalUrlBuilder` và `cache.rs::canonicalize_public_query` (gây va chạm cache key & mất bộ lọc khi phân trang).
   - `taxonomy-product.html` dùng mẫu và bộ lọc tối giản riêng, đặt link `account`/`track_order`/`cart` ngay cạnh bộ lọc; `storefront_taxonomy.rs:210` truyền `query_bridge = None` và header cache lệch `public_storefront.rs`.
   - `account.html` & `account-orders.html` lặp liên kết chính trang đang mở (không có `aria-current="page"`); trên mobile `< 768px`, form Đăng nhập & Đăng ký xếp chồng dài thay vì ưu tiên Đăng nhập.

---

## Goals

- **G1 (Media SSOT):** Một hàm hợp nhất duy nhất (`product_media.rs`) điều khiển thứ tự `[featured_image hợp lệ, ...gallery_json hợp lệ (bỏ trùng)]` cho Shop, Home/Blocks (`core/product-list`, `core/product-card`, `core/product-field`, `core/related-products`), trang chi tiết (`core/product-gallery`, JSON-LD `image`), giỏ hàng (sau ảnh biến thể hợp lệ), danh sách sản phẩm Admin và preview Admin (không tự ghi `featured_image` vào `gallery_media_ids`).
- **G2 (Order Lookup UX):** Người mua hiểu ngay cần nhập `Mã đơn + (SĐT hoặc Mã tra cứu)`, lỗi thiếu trường được báo cạnh trường (`role="alert"`, `aria-invalid`, `aria-describedby`, chuyển focus) mà không gửi request thừa; giữ nguyên bảo mật xác minh & phản hồi chung từ server.
- **G3 (Cart & Checkout Ergonomics + L10n):** Sản phẩm trong giỏ/mini-cart liên kết về URL canonical (khi tồn tại); vùng chạm `-`/`+`/`Xóa` `>= 44×44px` kể cả khi tắt CSS theme; tên truy cập đầy đủ, nhãn coupon riêng, phục hồi focus khi xóa dòng; khử link lặp khi giỏ trống và cho phép ẩn từng link phụ qua `data-od-nav-item`/biến CSS; nhãn vận chuyển mặc định & tên quốc gia hiển thị theo locale (giữ nguyên tên do Admin tự sửa, luôn gửi mã ISO); thanh 3 bước gọn 1 hàng ở `390px` (không tràn ngang cả `320px`) và tiêu đề mặt hàng ổn định kích thước.
- **G4 (Taxonomy/Shop & Account Parity):** `/product-category/*` và `/product-tag/*` dùng chung trải nghiệm lọc, danh sách kết quả, chip bộ lọc và phân trang bảo toàn điều kiện trên URL canonical của taxonomy mà không gây va chạm cache hay `400` khi gửi form trống; `/account` và `/account/orders` dùng chung thanh điều hướng có `aria-current="page"`, mobile `< 768px` ưu tiên Đăng nhập (desktop giữ 2 cột, no-JS dùng được cả hai).
- **G5 (Theme Contract Docs):** Công bố danh sách hook `data-od-*`, biến CSS giới hạn theo trang, `data-od-nav-item`, và làm rõ cơ chế `templates/commerce/{slug}.json` so với `get_template_document` trong tài liệu theme authoring.

## Non-Goals

- **Không làm gói địa chỉ hành chính Việt Nam (Tỉnh/Thành → Quận/Huyện → Phường/Xã cascade):** Tách riêng sang **Commerce `S06`** theo [`opendash-commerce-master-plan.md`](opendash-commerce-master-plan.md); giữ nguyên ô nhập tay `address_line1`, `ward_or_district`, `city_or_province`.
- **Không mở rộng `TemplateCandidateKind` / `get_template_document` cho `cart`/`checkout` trong Studio Mode 1:** Đợt PR `#762` đã chốt cơ chế tùy biến 7 trang giao dịch qua `templates/commerce/{slug}.json` với validator `commerce_layout::parse`; việc mở thêm target mới cho `get_template_document` (nếu cần) sẽ thuộc đặc tả Studio riêng.
- **Không thay đổi công thức tính tiền, thuế, tồn kho, giữ chỗ, cổng thanh toán hay thêm SQL migration / dependency ngoài.**
- **Không thay đổi `gallery_media_ids` đã lưu trong DB của các sản phẩm hiện hữu.**

---

## Critical User Journeys (CUJs)

### CUJ-1: Ảnh đại diện & Thư viện sản phẩm nhất quán
- **Given** quản trị viên đặt ảnh đại diện `F` và thư viện `[A, B]` (hoặc `[A, F, B]`) cho một sản phẩm rồi lưu.
- **When** khách truy cập Home, `/shop`, `/product-category/*`, sản phẩm liên quan, trang chi tiết sản phẩm, giỏ hàng và Admin danh sách sản phẩm.
- **Then** thẻ sản phẩm hiển thị `F`, gallery hiển thị `[F, A, B]` với `F` là ảnh chính và slide đầu tiên của lightbox; chọn phân loại có ảnh riêng `V` thì ảnh chính đổi sang `V` (lightbox mở ngay tại `V`); xóa hoặc đổi `F` sang `G` (khi `F` không có trong thư viện) lập tức cập nhật thành `[A, B]` hoặc `[G, A, B]`; nếu `F` bị xóa khỏi Media Library (`deleting`/mất), mọi điểm đọc tự rơi về `A` mà không trả ảnh vỡ `404`. Trong Admin, preview hiện `F` gắn nhãn `Ảnh đại diện` đứng đầu nhưng `gallery_media_ids` vẫn giữ nguyên `[A, B]`.

### CUJ-2: Tra cứu đơn hàng có hướng dẫn và kiểm lỗi rõ ràng
- **Given** khách vãng lai mở `/orders/lookup` ở `vi` hoặc `en`.
- **When** khách bỏ trống cả SĐT lẫn mã tra cứu và bấm `Tra cứu đơn hàng`.
- **Then** trình duyệt không gửi request, hiển thị lỗi `role="alert"` cạnh nhóm SĐT/mã tra cứu, gắn `aria-invalid="true"` và chuyển focus vào ô SĐT; khi khách gõ vào một trong hai ô thì lỗi tự xóa; khi gửi `Mã đơn + SĐT` hoặc `Mã đơn + Mã tra cứu` hợp lệ thì hiển thị đúng thông tin đơn (ẩn số điện thoại theo quy tắc hiện hành); khi sai thông tin nhận phản hồi lỗi chung theo locale, không ghi token/PII vào log.

### CUJ-3: Giỏ hàng & Thanh toán dễ thao tác trên desktop và mobile `390px`
- **Given** khách có 2 sản phẩm trong `/cart` (một sản phẩm có permalink tùy chỉnh) trên mobile `390×844` (và trên bản thử tắt CSS theme / dùng font riêng).
- **When** khách bấm ảnh/tên sản phẩm, tăng/giảm số lượng, áp mã giảm giá, xóa từng dòng rồi xóa dòng cuối.
- **Then** ảnh/tên mở đúng URL canonical sản phẩm; các nút `-`/`+`/`Xóa` đạt vùng chạm `>= 44×44px` với tên truy cập chứa tên sản phẩm; ô coupon có `<label>` riêng; xóa dòng đầu chuyển focus sang dòng kế tiếp, xóa dòng cuối chuyển focus vào vùng giỏ trống và tự ẩn link `Tiếp tục mua sắm` bị lặp ở header (giữ nút CTA trong vùng giỏ trống). Tại `/checkout` tiếng Việt, phương thức mặc định hiện `Giao hàng tiêu chuẩn` (cả lúc tải trang, lúc đổi quốc gia `/shipping-quote` lẫn trên đơn hàng lưu lại), chọn quốc gia hiện `Việt Nam` nhưng gửi `VN`, thanh 3 bước nằm gọn 1 hàng ở `390px` và không tràn ngang ở `320px`.

### CUJ-4: Danh mục sản phẩm đồng bộ Shop & Tài khoản gọn trên mobile
- **Given** khách truy cập `/product-category/bo-ban-an` với từ khóa, giá thập phân, lọc thuộc tính `attr.*`, sắp xếp và chuyển sang trang 2.
- **When** khách gửi biểu mẫu lọc (kể cả khi bỏ trống `min_price`/`max_price` hoặc chọn `Mới nhất`) và bấm trang sau.
- **Then** hệ thống trả `200 OK` (không `400`), hiển thị cùng bố cục thẻ/bộ lọc/chip như `/shop`, giữ nguyên URL canonical `/product-category/bo-ban-an?...` và bảo toàn toàn bộ điều kiện lọc qua phân trang mà không lẫn cache giữa các tổ hợp lọc. Tại `/account` trên `390×844`, thanh điều hướng chung thể hiện `aria-current="page"` không lặp link tự trỏ, màn chưa đăng nhập ưu tiên tab `Đăng nhập` trước (chuyển được sang `Đăng ký`, desktop `>= 768px` vẫn hiện 2 cột song song, tắt JS vẫn hiện cả hai).

---

## Technical Plan (Architecture)

### 1. S01 — Hợp nhất ảnh sản phẩm (`product_media.rs`) & ACL/Cache

- **Module mới:** `cms/crates/opendash-engine/src/storage/commerce/product_media.rs` (`<= 180` LOC, 100% SQL ở `storage/`):
  - `pub(super) fn extract_featured_image_id(values_json: &str) -> Option<String>`
  - `pub(super) fn parse_gallery_media_ids(gallery_json: &str) -> Vec<String>`
  - `pub(super) fn merge_product_media_ids(featured: Option<&str>, gallery: &[String], active_ids: &HashSet<String>) -> Vec<String>`: lọc qua `valid_media_id` + `active_ids.contains(id)`, đặt `featured` hợp lệ đầu tiên, nối `gallery` theo thứ tự đã lưu và bỏ trùng theo `media_id`.
  - `pub(super) async fn filter_active_media_ids_in_conn(conn: &mut SqliteConnection, candidate_ids: &[String]) -> ApiResult<HashSet<String>>`: gom ID duy nhất hợp lệ, truy vấn theo lô tối đa `500` ID bằng `SELECT id FROM media_assets WHERE lifecycle_state = 'active' AND id IN (SELECT value FROM json_each(?))` (0 truy vấn nếu danh sách rỗng).
- **Áp dụng đồng bộ 6 điểm đọc + lọc ảnh biến thể:**
  1. `query_public_products_in_conn` (`storefront.rs`) & `query_related_products_in_conn` (`related.rs`): thu thập tất cả candidate media ID (`featured_image`, `gallery_json`, `variant_thumb`) của toàn trang trong **1 lô** trước khi gọi hàm đồng bộ `map_product_summary_row(r, &url_map, &active_media_ids, &settings.currency)` (0 N+1). Ảnh thẻ: phần tử đầu của `merge_product_media_ids` → lùi về `variant_thumb` đang `active` → `None`.
  2. `get_product_view_for_entry_in_conn` (`storefront.rs:281–344`): gom candidate từ `featured_image`, `gallery_json` và mọi `v.image_media_id`, gọi `filter_active_media_ids_in_conn` 1 lần; truyền `&active_media_ids` vào `variant_view` để chỉ cấp `image_url` cho ảnh biến thể còn `active`; `gallery_urls` = URL của toàn bộ kết quả `merge_product_media_ids`; `thumbnail_url` = `gallery_urls.first()` → lùi về `variants.iter().find_map(|v| v.image_url.clone())`.
  3. `load_card_products` (`storefront.rs:413–476`): bổ sung `JOIN content_entries e ON e.id = v.entry_id` để đọc `e.values_json` cùng `pm.gallery_json` và `v.image_media_id`; gọi `filter_active_media_ids_in_conn` 1 lần cho toàn lô card; gán `gallery_urls`, `thumbnail_url` và `variant_view` thống nhất.
  4. `list_admin_commerce_products` (`product_ops.rs:243–281`): lọc lô `active_media_ids`, đặt `thumbnail_media_id` = phần tử đầu `merge_product_media_ids` → lùi về `variant_thumb` đang `active` → `None`.
  5. `load_cart_snapshot_in_conn` (`cart.rs:71–110`, dùng chung bởi giỏ hàng, `checkout.rs` và `checkout_prep.rs`): lọc lô `active_media_ids` cho `variant_image` + `featured_image` + `gallery_json`; ưu tiên `variant_image` nếu còn `active` (giữ ảnh đúng phân loại khách đã chọn), nếu không có/đã xóa thì lấy phần tử đầu của `merge_product_media_ids`.
  6. `blocks_commerce/product_context.rs:229`: render SSR ban đầu dùng `p.thumbnail_url.as_deref().or(variant.image_url.as_deref())` đồng nhất với `ProductCard`/`shop.html`. Trong `opendash-commerce.js::initBuyBox` (L536–541, L604): truyền cờ `applyVariant(userInitiated)` — chỉ cập nhật giá/SKU/tồn/nút khi boot (`false`), chỉ đổi `[data-od-gallery-main]` sang `selectedVariant.image_url` khi người mua tương tác chọn phân loại (`true`). Trong `initGalleries` (L665–723), nếu `mainImg.src` hiện hành là ảnh biến thể chưa nằm trong `gallery_urls`, chèn tạm lên đầu mảng slide khi mở lightbox để đúng ảnh đang xem.
- **Public Media ACL & Tombstone Cache Invalidation:**
  - `media_is_referenced.rs:132–156`: bổ sung nhánh `OR json_extract(e.values_json, '$.featured_image') = ?` trong khối kiểm tra sản phẩm đã xuất bản của Commerce (đảm bảo ảnh đại diện sản phẩm luôn truy cập công khai `200 OK` kể cả khi ghi qua API/Blueprint ngoài đường entry editor).
  - `media_lifecycle.rs:185–194` (`tombstone_media_in_tx` / caller sau commit ở `routes/media/upload_and_read.rs`): gọi `SiteCacheEpoch::global().bump()` ngay sau khi commit `lifecycle_state = 'deleting'` (không đợi đến `finalize_delete_job`).
- **Admin Preview (`SingleEditWorkspace.tsx` + `ProductCommerceCard.tsx`):**
  - Tại `SingleEditWorkspace.tsx:1134` (giữ dưới ngưỡng ratchet `1342` LOC của `loc-baseline.json`, chỉ thêm `<= 3` dòng): truyền prop `featuredImageMediaId={!clearedFields.includes('featured_image') && typeof values.featured_image === 'string' && values.featured_image.trim() ? values.featured_image.trim() : null}`.
  - Tại `ProductCommerceCard.tsx` (tuân thủ nghiêm Style A `check_admin_style_a.py`, dùng `<AdminBadge>` và `__(...)`): giữ tiêu đề `Product Gallery ({{count}})` đếm đúng `value.gallery_media_ids.length`; hiển thị dải preview hợp nhất gồm `featuredImageMediaId` đứng đầu (gắn `<AdminBadge tone="info">{__("Featured")}</AdminBadge>`) tiếp theo là `value.gallery_media_ids.filter(id => id !== featuredImageMediaId)`. Tuyệt đối không chèn `featuredImageMediaId` vào `value.gallery_media_ids` khi mở `MediaPicker` hay khi lưu. Đồng bộ chuỗi mới vào `cms/l10n/{opendash.pot,vi.po}`.

### 2. S02 — Tra cứu đơn hàng `/orders/lookup`

- **Template (`order-lookup.html`) & Labels (`storefront_labels.rs`, `opendash-core::commerce::labels.rs`):**
  - Đổi `lookup_token` trong `storefront_labels.rs:234–237` từ `"Mã tra cứu (tùy chọn)"` / `"Lookup token (optional)"` thành `"Mã tra cứu"` / `"Lookup token"`.
  - Thêm nhãn `order_lookup_guide` ngay đầu biểu mẫu:
    - `vi`: `"Nhập mã đơn hàng cùng số điện thoại đặt hàng hoặc mã tra cứu để xem trạng thái đơn."`
    - `en`: `"Enter your order number along with either your order phone number or lookup token to view status."`
  - Gắn `novalidate` lên `<form data-od-lookup-form>` (giữ `required` trên `order_number` làm fallback khi tắt JS). Nhóm `customer_phone` và `lookup_token` kèm `<p id="od-lookup-order-error" data-od-lookup-order-error role="alert" hidden>` và `<p id="od-lookup-group-error" data-od-lookup-group-error role="alert" hidden>`.
- **Client Validation (`opendash-commerce.js::initOrderLookupPage`):**
  - Trước `fetch`: (1) nếu `order_number.trim()` rỗng → gắn `aria-invalid="true"` + `aria-describedby="od-lookup-order-error"`, hiện lỗi theo `shellCfg.labels`, focus `order_number`; (2) nếu cả `customer_phone.trim()` và `lookup_token.trim()` rỗng → gắn `aria-invalid="true"` + `aria-describedby="od-lookup-group-error"` trên **cả hai** ô, hiện lỗi theo `shellCfg.labels`, focus `customer_phone`.
  - Lắng nghe `input` để gỡ `aria-invalid` và ẩn thông báo lỗi tương ứng ngay khi người dùng gõ (gõ vào 1 trong 2 ô SĐT/mã tra cứu sẽ xóa lỗi nhóm).
  - Lỗi từ server (`404`/`429`/mạng) được hiển thị gọn trong vùng `role="alert"` bằng thông điệp chung theo locale (không in tiền tố thô `order_not_found:` và tuyệt đối không `console.log` token/SĐT/thông tin khách).
- **Server Hardening (`public_checkout.rs:372–373`, `order_queries.rs:242–289`):**
  - Giữ nguyên thông điệp chung `404` không lộ tồn tại đơn; đổi khóa rate-limit mỗi mã đơn thành `lookup_ord:{peer_ip}:{order_number}` tránh khóa chéo IP từ bên ngoài; thực hiện so sánh giả (`hash_token` + `ct_eq`) khi không tìm thấy `order_number` để tránh chênh lệch thời gian rõ rệt.

### 3. S03 — Giỏ hàng, Thanh toán, Bản địa hóa & CSS Giới hạn Phạm vi

- **URL Canonical cho Giỏ hàng & Mini-Cart:**
  - Thêm `pub product_url: Option<String>` vào `CartItemView` (`cart_cookies.rs:12–28`).
  - Trong `build_cart_view_in_conn` (`cart.rs:150–251`): thu thập `entry_ids` từ `state.rows` và gọi `super::storefront_enrich::resolve_product_urls_in_conn(conn, &entry_ids).await` (tái dùng bộ tra lô từ PR `#760`, tối đa 1 truy vấn SQL, hỗ trợ permalink tùy chỉnh và locale).
  - Bọc ảnh & tiêu đề sản phẩm bằng `<a href="{{ item.product_url }}">` chỉ khi `item.product_url` tồn tại trên **cả 3 bề mặt**: `cart.html`, `cart_widgets.rs::render_mini_cart_node` (SSR `core/mini-cart`, qua `escape_html` và kiểm URL nội bộ an toàn), và `opendash-commerce.js::buildWidgetCartListItem` (qua `isSafeUrl`).
- **Vùng chạm `>= 44×44px`, A11y & Focus Recovery:**
  - Gắn class `.od-cart-step-btn` và `.od-cart-remove-btn` trong `cart.html`, `cart_widgets.rs` và `buildWidgetCartListItem`; định nghĩa trong `opendash-commerce.css` `min-width: var(--od-commerce-control-min-size, 44px); min-height: var(--od-commerce-control-min-size, 44px); display: inline-flex; align-items: center; justify-content: center;` để đảm bảo `>= 44×44px` ngay cả khi tắt CSS theme.
  - Gắn `aria-label` chứa tên sản phẩm cho `-`, `+`, `Xóa` (`Giảm số lượng: <tên>` / `Decrease quantity: <tên>`, `Tăng số lượng: <tên>`, `Xóa: <tên>`) bằng template escape / `setAttribute`.
  - Thêm `<label for="od-cart-coupon-input" class="sr-only">{{ commerce.labels.coupon_label }}</label>` gắn với `id="od-cart-coupon-input"` **nằm trọn bên trong `{# od:cart-coupon #}..{# od:totals #}`** của `cart.html` để giữ nguyên slicing của `transaction_layout.rs`.
  - Focus recovery trong `opendash-commerce.js::initCartPage`: khi `action === "remove"` hoặc (`action === "dec"` và `cur <= 1`), lưu vị trí dòng trước khi gọi API; sau `applyCartPageDom`, nếu còn dòng thì focus vào `[data-od-cart-action="remove"]` của dòng ở chỉ số `min(prevIdx, remaining - 1)`; nếu giỏ trống (`items.length === 0`), focus vào `[data-od-cart-empty] [data-od-cart-empty-focus]` (`tabindex="-1"` trên thông điệp giỏ trống hoặc nút CTA tiếp tục mua sắm).
- **Khử Link Lặp & Cho phép Ẩn Từng Link Phụ:**
  - Gắn `data-cart-empty="{% if commerce.cart.items | length == 0 %}1{% else %}0{% endif %}"` lên `[data-od-cart-page]` và đồng bộ ngay trong `applyCartPageDom` (`root.setAttribute("data-cart-empty", items.length === 0 ? "1" : "0")`). Quy tắc CSS `[data-od-cart-page][data-cart-empty="1"] [data-od-commerce-subnav] [data-od-nav-item="continue_shopping"] { display: none; }` tự ẩn link lặp ở header khi giỏ trống, giữ CTA trong vùng giỏ trống.
  - Chuẩn hóa thuộc tính `data-od-commerce-subnav` và enum cố định `data-od-nav-item` (`continue_shopping` | `back_to_cart` | `account` | `account_orders` | `track_order` | `cart` | `all`) trên các trang Commerce. Công bố biến CSS điều khiển ẩn/hiện từng mục phụ (`--od-commerce-subnav-continue-shopping`, `--od-commerce-subnav-account`, `--od-commerce-subnav-track-order`, `--od-commerce-subnav-cart`, mặc định `inline-flex`; đặt `none` ở CSS theme để ẩn mục tương ứng, luôn bảo toàn `back_to_cart` trên `/checkout` và CTA giỏ trống).
- **Bản địa hóa Vận chuyển Mặc định & Tên Quốc gia theo Locale:**
  - Trong `opendash-core::commerce::labels.rs` (thuần Rust, 0 dependency mới):
    - `default_shipping_zone_and_rate_names(locale: &str) -> (&'static str, &'static str)`: `vi` → `("Tất cả khu vực", "Giao hàng tiêu chuẩn")`; khác → `("All regions", "Standard shipping")`.
    - `localize_default_shipping_label(configured: &str, vi: bool) -> String`: dịch đối xứng **chỉ** khi chuỗi trùng nguyên bản mặc định chưa sửa (`"Standard shipping"` ↔ `"Giao hàng tiêu chuẩn"` theo `vi`); bất kỳ tên nào Admin đã chỉnh sửa đều giữ nguyên tuyệt đối.
    - `country_display_name(code: &str, vi: bool) -> String`: bảng tra tĩnh ISO 3166-1 alpha-2 (gồm nhóm quốc gia châu Á, châu Âu, châu Mỹ, châu Úc phổ biến: `VN`, `US`, `SG`, `JP`, `KR`, `TH`, `MY`, `TW`, `AU`, `GB`, `DE`, `FR`, `CA`, `ID`, `PH`, `LA`, `KH`, `CN`, `HK`, `NZ`, `NL`, `IT`, `ES`, `CH`, `SE`, `NO`, `DK`, `FI`, `IN`, `AE`, `SA`, `BR`, `MX`…) cho `vi`/`en`, fallback về mã ISO in hoa với mã ngoài bảng.
  - Trong `provisioning.rs:228–246`: đọc content default locale (`get_default_locale_code_in_conn(&mut *tx)`) để khởi tạo tên vùng và mức phí mặc định theo locale khi `zone_count == 0`.
  - Thêm `#[serde(default)] pub locale: Option<String>` vào `ShippingQuoteInput` (`public_cart.rs:52–57`) và `CheckoutInput` (nếu chưa có), gửi `locale: shellCfg.locale` từ `opendash-commerce.js` khi gọi `/api/public/commerce/shipping-quote` và `/api/public/commerce/checkout`. Áp `localize_default_shipping_label` nhất quán ở `/checkout` SSR (`storefront_context.rs`), `/shipping-quote` (`public_cart.rs`), `preview_checkout_filter_context` và `execute_checkout` (`commerce_orders.shipping_method_label`). Gọi `SiteCacheEpoch::global().bump()` trong `replace_shipping_zones` (`shipping.rs`).
  - Giữ nguyên `commerce.country_options: Vec<String>` để tương thích ngược theme cũ; bổ sung `commerce.country_choices: Vec<{ code: String, label: String }>`; cập nhật cả **hai** `<select name="country_code">` trong `checkout.html` (L74 vật lý & L119 hàng số) và `account.html` (L68) dùng `commerce.country_choices` (hiển thị `label`, gửi `value="{{ item.code }}"`).
- **Biến CSS Giới hạn Phạm vi theo Trang & Chống Vỡ Mobile `390px`/`320px`:**
  - Công bố biến CSS tại `:where(:root)` trong `opendash-commerce.css`: `--od-commerce-font-heading`, `--od-commerce-font-body`, `--od-commerce-item-title-size` (`1rem`), `--od-commerce-step-font-size` (`0.875rem`), `--od-commerce-step-gap` (`0.5rem 0.75rem`), `--od-commerce-control-min-size` (`44px`), `--od-commerce-card-padding` (`1rem`), `--od-commerce-section-gap` (`1.5rem`).
  - Bảo vệ `.od-cart-item-title` (`font-size: var(--od-commerce-item-title-size, 1rem); line-height: 1.4; margin: 0; font-weight: 600;`) khỏi CSS `h2` lớn (`25px`) từ theme.
  - Tối ưu `.od-commerce-steps` trên mobile (`@media (max-width: 480px)`: `gap: 0.35rem 0.45rem; font-size: 0.8125rem;`, `.od-commerce-step { white-space: nowrap; gap: 0.3rem; }`, `.od-commerce-step-num { width: 1.25rem; height: 1.25rem; font-size: 0.7rem; }`) đảm bảo 3 bước nằm gọn trên 1 hàng ở `390px` và không tràn ngang ở `320px`.
  - Bổ sung quy tắc layout ngữ nghĩa dự phòng (`.od-cart-row`, `.od-cart-controls`, `.od-account-auth-grid`) để trang vẫn dùng tốt khi tắt CSS theme.

### 4. S04 — Đồng nhất Danh mục Sản phẩm với Shop & Điều hướng Tài khoản

- **Tách `storefront_catalog.rs` trước (giữ `storefront_context.rs < 550` LOC):**
  - Tạo `cms/crates/opendash-server/src/routes/commerce/storefront_catalog.rs` (`<= 250` LOC) sở hữu logic dựng `ProductCatalogQuery`, đọc `facets`/`stars`/`categories`/`tags`, tạo `prev_url`/`next_url` và danh sách `active_filter_chips` thuần từ dữ liệu đã validate (tuyệt đối không nối chuỗi query thô) cho **cả `/shop` lẫn `/product-category/*` và `/product-tag/*`**.
- **Sửa `public_context.rs` & `cache.rs` cho Taxonomy Commerce (xử lý Blocker Goldfish #1):**
  - Mở rộng `PublicFilters` (`cms/crates/opendash-engine/src/public_context.rs`) cho `QueryScope::TaxonomyArchive(_)`:
    - Chấp nhận `q` (trim `<= 128` ký tự, rỗng → `None`), `min_price`/`max_price` dạng chuỗi số không âm cho phép rỗng → `None` và hỗ trợ số thập phân tối đa 4 chữ số thập phân (đồng nhất `parse_major_money_filter`, giữ kiểm tra `min <= max`), `sort` cho phép chuỗi rỗng `""` → `None` (tương thích `<option value="">` của `shop.html`), `brand`/`collection` (slug hợp lệ, rỗng → `None`), `stars` (`1..=5`, rỗng → `None`), và `attrs: BTreeMap<String, Vec<String>>` cho khóa `attr.<code>` (cho phép lặp key `attr.<code>` trong giới hạn `Selection::parse`: tối đa `10` thuộc tính, `20` giá trị/thuộc tính; vẫn cấm lặp mọi tham số khác).
    - Cập nhật `CanonicalUrlBuilder::with_query` (`public_context.rs:364–405`) và `canonicalize_public_query` (`cache.rs:173–209`) để tuần tự hóa tất định các trường mới (sắp xếp khóa/giá trị, bỏ qua tham số rác kiểu `utm_*`), đảm bảo phân trang, redirect canonical, `ExtensionRenderCache` (`ByRoute`) và `build_term_seo_view_for_locale` (`hreflang`) không bao giờ mất bộ lọc hay va chạm cache key.
- **Đồng nhất Template, Query Bridge, Cache Header & BFCache:**
  - Truyền `raw_query` từ `taxonomy_render.rs:244` vào `build_taxonomy_commerce_data`; dùng chung `storefront_catalog.rs` với phạm vi term cố định (`category = term_slug` cho `product_cat`, `tag = term_slug` cho `product_tag`) và neo `<form action>`, chip xóa lọc, `prev_url`/`next_url` trên `canonical_base` của taxonomy.
  - Đồng bộ `shop.html` và `taxonomy-product.html` dùng chung kết cấu bộ lọc (gắn `data-od-facets`), thanh `[data-od-active-filters]` (trỏ đúng `commerce.shop_url` hoặc `commerce.taxonomy_url`), lưới thẻ sản phẩm, trạng thái rỗng, phân trang và thanh `data-od-commerce-subnav` gọn (gỡ các link lặp cạnh bộ lọc trên taxonomy). Chia sẻ fragment MiniJinja tích hợp `commerce/_catalog-body.html` bằng cách nạp cố định vào `loader_map` (kể cả khi `active == None`) và gộp nội dung partial vào `digest` cache template; giữ nguyên ưu tiên override `templates/commerce/taxonomy-product.html` của theme.
  - Tại `storefront_taxonomy.rs:199–251` và `public_storefront.rs:493–511`: dùng chung `Some(&qb)` (`TemplateQueryBridge`) và quy tắc `Cache-Control` thống nhất (`private, no-store` + `Vary: Cookie` khi `cart_used || current_customer.is_some() || preview_theme.is_some()`, ngược lại `public, no-cache`).
  - Tại `opendash-commerce.js::initGlobalCartControls`: lắng nghe sự kiện `pageshow` (`ev.persisted`) để đồng bộ lại badge giỏ hàng khi quay lại trang qua BFCache.
  - Cập nhật `cms/crates/opendash-server/src/builtin_themes/opendash-storefront/assets/style.css:111–116` dùng selector ngữ nghĩa `[data-od-commerce-subnav]` thay cho `> header > div:last-child`.
- **Điều hướng Tài khoản dùng chung & Ưu tiên Đăng nhập trên Mobile `< 768px`:**
  - Dùng chung kết cấu `<nav class="od-account-nav">` trên `account.html` và `account-orders.html`: mục đang mở gắn `aria-current="page"` (render dạng `<span>` hoặc nhãn đang chọn không lặp link tự tải lại), các link sang phần khác (`track_order`, `continue_shopping`, `cart`) đặt trong `data-od-commerce-subnav` có `data-od-nav-item`.
  - Trên `account.html` (khối `{% else %}` sau `{# od:end #}` để giữ nguyên `transaction_layout.rs`): HTML tĩnh hiển thị cả hai form `[data-od-auth-panel="login"]` và `[data-od-auth-panel="register"]` (tắt JS vẫn đăng nhập & đăng ký bình thường). `initAccountPage` gắn `data-od-auth-tabs-ready="1"` + `data-od-auth-active="login"` và kích hoạt tab chuyển `Đăng nhập` / `Đăng ký` (`role="tablist"`, `aria-selected`, phím mũi tên); CSS `@media (max-width: 767px)` chỉ ẩn panel không chọn khi có `[data-od-auth-tabs-ready="1"]`, còn `@media (min-width: 768px)` luôn hiển thị 2 cột song song (an toàn khi resize cửa sổ và tương thích 100% E2E desktop hiện có).

---

## Alternatives Considered

1. **Tự chèn `featured_image` vào `gallery_media_ids` khi lưu trong Admin:** Bị bác bỏ vì làm ảnh đại diện cũ dính lại trong thư viện khi người dùng đổi/gỡ ảnh đại diện, vi phạm nguyên tắc bảo toàn ý định chọn thư viện của người bán. Hợp nhất tại thời điểm đọc + hiển thị preview rõ nhãn trong Admin sạch hơn và không cần migration dữ liệu cũ.
2. **Chuyển hướng `/product-category/<slug>` về `/shop?category=<slug>`:** Bị bác bỏ vì phá hủy URL canonical SEO của taxonomy và không cho phép theme/SEO tối ưu riêng từng trang danh mục.
3. **Ẩn hẳn form Đăng ký trên desktop `/account` bằng tab:** Bị bác bỏ vì làm giảm tiện ích trên màn hình rộng và phá vỡ kịch bản đăng ký trực tiếp ở E2E hiện có (`commerce_context_e2e.py`, `commerce_phase2_e2e_steps.py`); kích hoạt tab chỉ ở `< 768px` với progressive enhancement đạt cả UX mobile lẫn tương thích ngược.
4. **Đưa gói địa chỉ hành chính Việt Nam vào cùng spec này:** Bị bác bỏ theo chỉ đạo Owner để tránh phình phạm vi và giữ 0 migration / 0 dataset mới; tách về Commerce `S06`.

---

## Non-Functional Requirements

- **Bảo mật & Quyền riêng tư:** Giữ nguyên xác minh constant-time + phản hồi `404` chung ở `/orders/lookup`, gắn peer IP vào khóa rate-limit theo đơn, không log PII/token ở client hay server; mọi URL động trong giỏ/mini-cart phải đi qua `resolve_product_urls_in_conn` (chỉ trả entry đã xuất bản) và `isSafeUrl`/`escape_html`; không lộ dữ liệu giỏ/khách qua cache công khai (`private, no-store` + `Vary: Cookie`).
- **Hiệu năng & Ngân sách Truy vấn:** `filter_active_media_ids_in_conn` và `resolve_product_urls_in_conn` đều chạy theo lô (`<= 500` ID/lô), đảm bảo `0` N+1 SQL mới trên Shop, Taxonomy, Related, Blocks và Cart.
- **Tổ chức mã nguồn & LOC:** Mọi file Rust/TSX mới `<= 600` LOC; `storefront_context.rs` tách `storefront_catalog.rs` giữ `< 550` LOC; `SingleEditWorkspace.tsx` giữ dưới ngưỡng baseline `1342` LOC; `ProductCommerceCard.tsx` đạt 100% Admin UI Style A và `check-i18n.mjs --strict`.
- **Khả năng phục hồi & Rollback:** `0` SQL migration, không sửa dữ liệu DB hiện hữu; rollback an toàn bằng revert 1 Feature PR duy nhất.

---

## Detailed Implementation Plan

Triển khai tuần tự 5 Slice nội bộ trên **1 Feature Worktree duy nhất** (`feat/commerce-storefront-ux-and-media`), Tầng 0 giữa `S01..S04`, gom Tầng 1 + E2E + drift check một đợt cuối `S05`.

### Slice S01 — Hợp nhất ảnh đại diện + thư viện sản phẩm, ACL & Admin preview
- **Dependencies:** `main` @ `218e9d22`, `storage/media/queries.rs`, `storage/commerce/*`, `SingleEditWorkspace.tsx`, `ProductCommerceCard.tsx`.
- **File Ownership:**
  - Create: `cms/crates/opendash-engine/src/storage/commerce/product_media.rs` (`<= 180` LOC, kèm unit tests cho 6 ma trận hợp nhất + media đã xóa).
  - Modify: `cms/crates/opendash-engine/src/storage/commerce/{mod.rs,storefront_enrich.rs,storefront.rs,related.rs,product_ops.rs,cart.rs}`.
  - Modify: `cms/crates/opendash-engine/src/storage/public_content/taxonomy_queries/media_is_referenced.rs`, `cms/crates/opendash-engine/src/storage/media_lifecycle.rs`, `cms/crates/opendash-server/src/routes/media/upload_and_read.rs`.
  - Modify: `cms/crates/opendash-engine/src/page/blocks_commerce/product_context.rs`, `cms/crates/opendash-server/src/builtin_themes/opendash-commerce.js` (`initBuyBox`, `initGalleries`).
  - Modify: `cms/admin/src/features/editor/SingleEditWorkspace.tsx` (`<= +3` LOC, dưới cap `1342`), `cms/admin/src/features/commerce/ProductCommerceCard.tsx`, `cms/l10n/{opendash.pot,vi.po}`.
- **Acceptance Criteria:**
  - `F + [A,B] → [F,A,B]`, `F + [A,F,B] → [F,A,B]`, `F + [] → [F]`, `None + [A,B] → [A,B]`, đổi `F→G → [G,A,B]`, `F` bị xóa (`deleting`/mất) → `[A,B]` nhất quán ở Shop, Home/Blocks, Related, trang chi tiết, giỏ hàng và Admin list.
  - `variant.image_media_id` đã bị xóa không tạo URL 404; tải trang chi tiết biến thể vẫn giữ `F` làm ảnh chính ban đầu và chỉ đổi sang ảnh biến thể khi người mua chọn phân loại (lightbox mở đúng ảnh đang hiển thị).
  - `featured_image` của sản phẩm xuất bản trả HTTP `200` công khai qua `/media/:id/file`; tombstone ảnh bump `SiteCacheEpoch` ngay khi commit.
  - Admin preview hiện `F` gắn nhãn `Featured` đứng đầu mà không ghi `F` vào `gallery_media_ids`; giữ nguyên `F` trong `gallery_media_ids` nếu người dùng tự chọn trong `MediaPicker`; tuân thủ `clearedFields`, Style A và `check-i18n --strict`.
- **Rollback:** Revert commit Slice S01; `gallery_json` và `values_json.featured_image` trong DB không bị thay đổi.

### Slice S02 — Tra cứu đơn hàng `/orders/lookup` có hướng dẫn & kiểm tra nhóm trường
- **Dependencies:** S01 (không phụ thuộc trực tiếp, giữ chuỗi commit sạch).
- **File Ownership:**
  - Modify: `cms/crates/opendash-core/src/commerce/labels.rs`, `cms/crates/opendash-server/src/routes/commerce/storefront_labels.rs`, `cms/crates/opendash-server/src/routes/commerce/public_checkout.rs`, `cms/crates/opendash-engine/src/storage/commerce/order_queries.rs`.
  - Modify: `cms/crates/opendash-server/src/builtin_themes/commerce/order-lookup.html`, `cms/crates/opendash-server/src/builtin_themes/opendash-commerce.js` (`initOrderLookupPage`).
- **Acceptance Criteria:**
  - Đầu form `/orders/lookup` giải thích rõ cần `Mã đơn + (SĐT hoặc Mã tra cứu)`; nhãn `lookup_token` không còn `(tùy chọn)`/`(optional)`.
  - Gửi thiếu `order_number` hoặc thiếu cả `customer_phone` lẫn `lookup_token` bị chặn tại client (`novalidate`), hiển thị lỗi cạnh trường trong `role="alert"`, gắn `aria-invalid="true"` + `aria-describedby` và chuyển focus vào trường lỗi đầu tiên; gõ lại xóa lỗi tức thì.
  - Cả 2 đường hợp lệ (`Mã đơn + SĐT`, `Mã đơn + Mã tra cứu`) hoạt động đúng; lỗi server hiển thị thông báo chung theo locale, không log PII/token; rate-limit theo đơn có gắn peer IP và giữ ổn định với `templates/commerce/order-lookup.json`.
- **Rollback:** Revert commit Slice S02; không ảnh hưởng schema đơn hàng hay API tra cứu.

### Slice S03 — Giỏ hàng canonical URL, nút 44px, A11y/focus, L10n vận chuyển/quốc gia & CSS theo trang
- **Dependencies:** S01 (dùng chung `cart.rs` và `opendash-commerce.js`), `storefront_enrich::resolve_product_urls_in_conn`.
- **File Ownership:**
  - Create (tách trước để giữ `storefront_context.rs < 550` LOC): `cms/crates/opendash-server/src/routes/commerce/storefront_catalog.rs` (phần khung dùng chung cho `/shop`, mở rộng sang taxonomy ở S04).
  - Modify: `cms/crates/opendash-core/src/commerce/labels.rs`.
  - Modify: `cms/crates/opendash-engine/src/storage/commerce/{cart_cookies.rs,cart.rs,provisioning.rs,shipping.rs,checkout_prep.rs,checkout.rs}`.
  - Modify: `cms/crates/opendash-engine/src/page/blocks_commerce/cart_widgets.rs`.
  - Modify: `cms/crates/opendash-server/src/routes/commerce/{mod.rs,storefront_labels.rs,storefront_context.rs,public_cart.rs,public_checkout.rs}`.
  - Modify: `cms/crates/opendash-server/src/builtin_themes/commerce/{cart.html,checkout.html,order-received.html}`, `cms/crates/opendash-server/src/builtin_themes/opendash-commerce.{css,js}`.
- **Acceptance Criteria:**
  - `CartItemView.product_url` phân giải theo lô qua `resolve_product_urls_in_conn`; ảnh & tên sản phẩm trong `cart.html`, SSR `core/mini-cart` và drawer JS chỉ bọc `<a>` khi có URL canonical hợp lệ.
  - Nút `-`/`+`/`Xóa` đạt `>= 44×44px` kể cả khi tắt CSS theme, có `aria-label` kèm tên sản phẩm; ô coupon có `<label>` riêng nằm trong phạm vi marker `{# od:cart-coupon #}..{# od:totals #}`; xóa dòng (kể cả bấm `-` từ `1→0`) phục hồi focus đúng dòng còn lại hoặc vùng giỏ trống.
  - `[data-od-cart-page]` đồng bộ `data-cart-empty="1"|"0"` cả SSR lẫn JS, tự ẩn link `Tiếp tục mua sắm` lặp ở header khi giỏ trống; `data-od-commerce-subnav` + `data-od-nav-item` + biến CSS cho phép ẩn từng link phụ, giữ `back_to_cart` và CTA giỏ trống.
  - Provisioning mới khởi tạo tên vùng/mức phí theo content `default_locale`; nhãn mặc định chưa sửa dịch đối xứng `"Standard shipping"` ↔ `"Giao hàng tiêu chuẩn"` xuyên suốt SSR, `/shipping-quote` (có `locale`) và `execute_checkout`, giữ nguyên mọi tên Admin đã tự chỉnh; `checkout.html` (cả vật lý lẫn hàng số) và `account.html` hiển thị tên quốc gia theo locale qua `country_choices` và gửi mã ISO 2 ký tự (vẫn giữ `country_options` cho theme cũ).
  - Thanh 3 bước nằm gọn 1 hàng ở `390px` và `0px` overflow ở `320px`; `.od-cart-item-title` không bị CSS `h2` của theme phóng lên `25px`; công bố đầy đủ biến `--od-commerce-*`.
- **Rollback:** Revert commit Slice S03; giữ nguyên dữ liệu giỏ hàng, shipping zones và đơn hàng hiện có.

### Slice S04 — Đồng nhất Danh mục sản phẩm với Shop & Điều hướng Tài khoản
- **Dependencies:** S03 (`storefront_catalog.rs`, `data-od-commerce-subnav`, `opendash-commerce.css`).
- **File Ownership:**
  - Modify: `cms/crates/opendash-engine/src/public_context.rs`, `cms/crates/opendash-engine/src/cache.rs`.
  - Modify: `cms/crates/opendash-server/src/routes/commerce/{storefront_catalog.rs,storefront_context.rs,storefront_taxonomy.rs,public_storefront.rs}`.
  - Modify: `cms/crates/opendash-server/src/routes/public_content/taxonomy_render.rs`.
  - Create/Modify: `cms/crates/opendash-server/src/builtin_themes/commerce/{shop.html,taxonomy-product.html,account.html,account-orders.html}` (và partial tích hợp `commerce/_catalog-body.html` nạp vào `loader_map` + `digest`), `cms/crates/opendash-server/src/builtin_themes/opendash-commerce.{css,js}`, `cms/crates/opendash-server/src/builtin_themes/opendash-storefront/assets/style.css`.
- **Acceptance Criteria:**
  - `/product-category/*` và `/product-tag/*` nhận `q`, `min_price`/`max_price` (kể cả chuỗi rỗng và số thập phân), `in_stock`, `sort` (kể cả `""`), `brand`, `collection`, `stars` và lặp `attr.<code>` (trong giới hạn `Selection::parse`) mà không trả `400`; phân trang và chip lọc giữ nguyên URL canonical của taxonomy và toàn bộ điều kiện hợp lệ.
  - `canonicalize_public_query` phân biệt rõ các tổ hợp lọc trên taxonomy (0 va chạm `ExtensionRenderCache`); header `Cache-Control` và `TemplateQueryBridge` đồng nhất giữa `/shop` và taxonomy; BFCache `pageshow` đồng bộ lại badge giỏ hàng.
  - `taxonomy-product.html` dùng chung lưới kết quả, bộ lọc (`data-od-facets`), `[data-od-active-filters]` và `data-od-commerce-subnav` với `shop.html` (vẫn ưu tiên override `templates/commerce/taxonomy-product.html` của theme); `opendash-storefront/assets/style.css` chuyển sang selector ngữ nghĩa `[data-od-commerce-subnav]`.
  - `/account` và `/account/orders` dùng chung thanh điều hướng có `aria-current="page"` (không lặp self-link); trên `< 768px`, `/account` chưa đăng nhập ưu tiên tab `Đăng nhập` trước, chuyển sang `Đăng ký` mượt mà, resize lên `>= 768px` hiện đủ 2 cột song song, tắt JS vẫn hiện cả hai form.
- **Rollback:** Revert commit Slice S04; không ảnh hưởng permalink hay dữ liệu taxonomy/khách hàng.

### Slice S05 — Tài liệu Hợp đồng Theme Authoring (`data-od-*` & CSS) + E2E Tổng hợp
- **Dependencies:** S01–S04 hoàn tất.
- **File Ownership:**
  - Modify: `.agents/skills/opendash-theme-authoring/references/commerce-remote.md`.
  - Create: `cms/scripts/commerce_storefront_ux_e2e.py`.
- **Acceptance Criteria:**
  - `commerce-remote.md` công bố bảng hook `data-od-*` bắt buộc, biến `--od-commerce-*` + `data-od-nav-item`, và làm rõ precedence `templates/commerce/{slug}.json` > `templates/commerce/{slug}.html` so với giới hạn `TemplateCandidateKind` của `get_template_document`.
  - Kịch bản E2E `commerce_storefront_ux_e2e.py` chạy thực trên site tạm cô lập, kiểm chứng đủ 4 nhóm tính năng trên theme mặc định (`opendash-starter`), `opendash-storefront` và bản thử tắt CSS theme / font riêng ở `1440×900`, `390×844` và `320×640`.
- **Rollback:** Revert commit Slice S05.

---

### Verification Plan

1. **Tầng 0 (giữa các Slice `S01..S04`):**
   - `python3 cms/scripts/run-tests.py --check`
   - `npm --prefix cms/admin run typecheck` (sau S01 khi sửa Admin)
2. **Tầng 1 (gom 1 đợt sau khi xong `S05` và sync `origin/main` 1 lần):**
   - `python3 cms/scripts/check-tier1-fast.py` (gồm `check-standards.py` kiểm LOC + Style A, `check-plans.py`, `check-agent-artifacts.py`, `cargo fmt --all --check`, `node cms/scripts/check-i18n.mjs --strict`, `git diff --check`)
   - `npm --prefix cms/admin run build`
   - `python3 cms/scripts/run-tests.py --changed`
3. **Unit & Integration Tests bắt buộc:**
   - `product_media`: 6 ma trận (`F+[A,B]`, `F+[A,F,B]`, `F+[]`, `None+[A,B]`, `G+[A,B]`, deleted `F+[A,B]`), deleted `variant.image_media_id`, `load_card_products`, `related`, `cart`, `list_admin_commerce_products`, `media_is_referenced` public ACL cho `featured_image`, và `SiteCacheEpoch` bump khi tombstone media.
   - `order_lookup`: cả 2 đường hợp lệ (SĐT & mã tra cứu), sai thông tin/trống, rate-limit theo `(peer_ip, order_number)`.
   - `cart` & `shipping`/`country`: `CartItemView.product_url` với permalink tùy chỉnh + locale, provisioning `vi` vs `en`, dịch đối xứng `"Standard shipping"` ↔ `"Giao hàng tiêu chuẩn"` giữ nguyên tên Admin tự sửa, `quote_shipping_handler` & `execute_checkout` theo `locale`, `country_choices` đầy đủ và fallback mã ISO.
   - `public_context` & `cache`: `parse_query` chấp nhận form trống + số thập phân + `q`/`stars`/`brand`/`collection`/lặp `attr.<code>`, từ chối quá giới hạn, `canonicalize_public_query` phân tách cache key, `transaction_layout::compose` không vỡ với HTML mới.
4. **Playwright Chrome E2E (trên site tạm `--site <tmp>`, cổng động, không đụng `main`):**
   - `python3 cms/scripts/commerce_storefront_ux_e2e.py` (kiểm tra cả `opendash-starter`, `opendash-storefront`, biến thể tắt CSS theme & font riêng ở `1440×900`, `390×844`, `320×640`: đủ 4 CUJ, đo vùng chạm `>= 44px`, kiểm focus sau xóa dòng cuối, xác nhận tổng tiền không đổi khi đổi giao diện).
   - Regression E2E liên quan: `commerce_core_e2e.py`, `commerce_context_e2e.py`, `commerce_transactions_e2e.py`.
5. **Shift-left Drift Check:** Chạy rà soát drift gọn (`/egm-drift-report`) trên `feat/commerce-storefront-ux-and-media` trước khi mở 1 Feature PR duy nhất và báo cáo Owner.
