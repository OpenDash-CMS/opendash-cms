# OpenDash Commerce Core — Storefront Accounts, Inventory Ledger, Digital Goods, Operations & Ecosystem (Phase 2)

- **Status:** Approved
- **Approved By:** Owner
- **Approval Evidence:** Owner chat approval ("duyệt", 2026-12-06) on `feat/opendash-commerce-core` ([PR #698](https://github.com/thientran2359/opendash-cms/pull/698))
- **Goldfish Review:** 4-agent Goldfish swarm (`egm-design`, `egm-codebase-details`, `egm-implementation-readiness`, `egm-structural`) · Rounds 1–2 (`0` remaining Blocker/Major) · 2026-12-05 · [`goldfish_review_report.md`](reviews/opendash-commerce-phase2/goldfish_review_report.md)
- **Date:** 2026-12-05
- **Author:** Orion / Elephant
- **Parent Spec:** [`opendash-commerce-core.md`](opendash-commerce-core.md) (Phase 1 implemented on `feat/opendash-commerce-core` / [PR #698](https://github.com/thientran2359/opendash-cms/pull/698))
- **Reserved Migration:** `0079_commerce_phase2.sql` (`+7` net `sqlite_schema` objects: 3 tables + 2 explicit indexes + 2 `UNIQUE` autoindexes + 2 `ALTER TABLE` columns on `commerce_order_items` (`0` schema objects); sequential after [`0078_commerce_core.sql`](../../cms/migrations/0078_commerce_core.sql); compiled schema count `447 -> 454 / 1,024`, well below the `768` 75% warning threshold; zero `0079` reservations exist in sibling worktrees)

---

## Overview

Đặc tả Phase 2 hoàn thiện **5 nhóm tính năng còn lại của OpenDash Commerce Core** trực tiếp trên nhánh tính năng `feat/opendash-commerce-core` trước khi merge vào `main`, tận dụng tối đa hạ tầng sẵn có từ Gói 3 ([`0076_customer_accounts.sql`](../../cms/migrations/0076_customer_accounts.sql)), Phase 1 Commerce ([`0078_commerce_core.sql`](../../cms/migrations/0078_commerce_core.sql)), Style A Admin UI (`PR #693`) và Open Theme DX (`PR #697`):

1. **Nhóm 1 — Store Overview (`#/commerce/overview`) & Chuẩn hóa Admin UI Style A (`#693`):** Màn hình tổng quan cửa hàng (doanh thu thuần, đơn chờ thanh toán/giao vận, cảnh báo sắp hết kho, top bán chạy, biểu đồ SVG thuần không cần thư viện ngoài) và nâng cấp 100% các trang/component Commerce sang `AdminPrimitives` ([`AdminPrimitives.tsx`](../../cms/admin/src/components/AdminPrimitives.tsx), `.od-input`, modal/confirm chuẩn).
2. **Nhóm 2 — Tài khoản Khách mua Storefront (`/account`, `/account/orders` nối `0076` `customers`):** Đăng ký/đăng nhập/đăng xuất khách mua qua `/api/customer/*` cô lập với CMS Admin, xem lịch sử & chi tiết đơn hàng của chính mình, mở lại mã VietQR cho đơn `unpaid`/`pending`, tải sản phẩm số đã mua, lưu sổ địa chỉ trong `customers.meta_json` và tự điền sẵn khi checkout.
3. **Nhóm 3 — Catalog Nâng cao, Sổ cái Tồn kho & Sản phẩm Số:** Lọc danh mục `product_cat`/loại sản phẩm (`simple`/`variable`/`digital`), thao tác hàng loạt sản phẩm, sửa nhanh giá/tồn kho nội dòng, màn hình Sổ cái Tồn kho (`#/commerce/inventory` ghi nhận `commerce_inventory_ledger` ở cả điều chỉnh thủ công lẫn chỉnh sửa biến thể), và tệp Sản phẩm Số lưu riêng tư (`inline_blob <= 8 MiB`, tổng site `<= 256 MiB` trong SQLite + `external_url` HTTPS) kèm trang nhận link an toàn & `POST` download có kiểm quyền đa lớp + chống XSS.
4. **Nhóm 4 — Quản trị Đơn hàng Chuyên sâu, In Hóa đơn/Phiếu giao & Danh bạ Khách mua (`#/commerce/customers`):** Hoàn tiền lũy kế một phần/toàn phần (`partially_refunded` / `refunded`) kèm hoàn kho chọn lọc từng dòng (`commerce_order_items.restocked_qty`), chỉnh sửa địa chỉ giao hàng/mã vận đơn trên đơn chưa hủy, gửi lại email xác nhận/giao hàng/tải tệp số, trang in Hóa đơn & Phiếu giao hàng chuẩn `@media print`, và danh bạ khách mua kèm modal chi tiết + thống kê đơn/chi tiêu.
5. **Nhóm 5 — Storefront Danh mục/Tag chuẩn Shop, Sản phẩm liên quan, Nhập/Xuất CSV & REST v1 / MCP / `SiteBlueprintV1`:** Template archive shop chuẩn thương mại cho `/product-category/*` và `/product-tag/*`, khối `core/related-products` (Studio block thứ 6) + tự hiển thị trên trang chi tiết sản phẩm mặc định, xuất CSV sản phẩm/đơn hàng chống CSV formula injection & nhập CSV sản phẩm dry-run/upsert nguyên tử, cùng bộ API REST v1 (`OpenAPI 3.1`), MCP tools/resource và trường `commerce` trong `SiteBlueprintV1`.

---

## The Problem

Phase 1 ([`opendash-commerce-core.md`](opendash-commerce-core.md)) đã dựng xong lõi giao dịch an toàn (`product` + sidecar variants, giỏ `od_cart`, checkout `BEGIN IMMEDIATE`, COD + VietQR SVG offline, đơn hàng 2 trục), nhưng khi vận hành một cửa hàng thực tế vẫn còn 5 khoảng trống lớn nếu merge ngay vào `main`:

1. **Lệch chuẩn Admin UI & thiếu bức tranh vận hành:** Phase 1 ra đời trước `PR #693` Style A, nên các màn hình `commerce/` còn dùng nút Tailwind thô (`bg-zinc-900` ở [`VariantMatrixEditor.tsx#L172`](../../cms/admin/src/features/commerce/VariantMatrixEditor.tsx#L172)), chưa có trang Tổng quan cửa hàng để theo dõi doanh thu và hàng sắp hết.
2. **Đứt gãy trải nghiệm khách mua đăng nhập:** Schema `0078` đã gắn khóa ngoại `commerce_orders.customer_id REFERENCES customers(id)`, nhưng storefront chưa có `/account`, `/account/orders` hay sổ địa chỉ — khách đã đăng nhập vẫn phải nhập tay lại thông tin và không có nơi xem lịch sử đơn.
3. **Thiếu quản trị kho trực quan & chưa bán được sản phẩm số:** Bảng `commerce_inventory_ledger` mới ghi tự động khi đặt/hủy đơn; chủ shop chưa xem được lịch sử biến động hay điều chỉnh kho an toàn, sửa giá hàng loạt, hoặc đính kèm tệp tải số không bị lộ qua public `uploads/media`.
4. **Hạn chế xử lý hậu mãi đơn hàng:** [`validate_payment_transition`](../../cms/crates/opendash-core/src/commerce/order_rules.rs#L75-L100) hiện chặn chuyển `PartiallyRefunded -> PartiallyRefunded` (không hoàn tiếp được lần 2), `orders.rs` dùng kiểm tra `LIMIT 1` theo cả đơn thay vì từng dòng, Admin UI chưa nhập số tiền hoàn một phần/sửa địa chỉ/gửi lại email/in phiếu giao hàng, và chưa có màn danh bạ khách mua.
5. **Thiếu chuẩn storefront cho taxonomy shop & hệ sinh thái tự động hóa:** `/product-category/*` và `/product-tag/*` đang rơi vào template `archive.html` chung ([`taxonomy_render.rs`](../../cms/crates/opendash-server/src/routes/public_content/taxonomy_render.rs)) với danh sách tham số lọc giới hạn ở [`public_context.rs#L78-L91`](../../cms/crates/opendash-server/src/public_context.rs#L78-L91), trang sản phẩm chưa có sản phẩm liên quan, chưa có CSV import/export và chưa có REST v1 / MCP / `SiteBlueprintV1` cho agent dựng nhanh một website bán hàng hoàn chỉnh.

---

## Goals

- Hoàn thiện trọn vẹn **5 nhóm tính năng** trên nhánh `feat/opendash-commerce-core` mà không phá vỡ bất biến Phase 1 (`commerce_enabled = false` mặc định, bảo toàn dữ liệu khi tắt, single binary offline, cô lập đường nóng `stock_qty` khỏi `content_entries` triggers).
- Tận dụng schema sẵn có (`0076` `customers`, cột `internal_note`, `partially_refunded`, `requires_shipping`, `sales_count`, bảng `commerce_inventory_ledger`) để giữ bổ sung migration cực gọn (`0079_commerce_phase2.sql` chỉ `+7` objects → `454 / 1,024`).
- Bảo đảm **100% tệp sản phẩm số riêng tư nằm trong quy trình backup/restore mã hóa `.odbackup.age`** mà không làm vỡ kiểm tra toàn vẹn `uploads/media` ([`snapshot_exec.rs`](../../cms/crates/opendash-server/src/backup_worker/service/snapshot_exec.rs), [`restore.rs`](../../cms/crates/opendash-server/src/storage/restore.rs)) và không vượt ngân sách `MAX_BACKUP_DB_BYTES` (`1 GiB`) / `120s` snapshot.
- Tái sử dụng đầy đủ base APIs cốt lõi ([`CORE_FOUNDATION.md`](../contracts/CORE_FOUNDATION.md), [`M8_WRITER_INVENTORY.md`](../contracts/M8_WRITER_INVENTORY.md)): `require_session*` / `require_customer_session*`, `AdmittedMutation`, `check-standards.py`, `escape_csv_formula_cell`, `SmtpService::send_plugin_email`, `AdminPrimitives`, `client.ts`.

---

## Non-Goals

- **Không thêm cổng thanh toán thẻ/ví quốc tế hoặc webhook bên thứ ba** (Stripe/PayPal/VNPay/MoMo): vẫn đi qua plugin Gói 4 nối hook `commerce/order_*` và `filter:commerce/payment_methods`.
- **Không lưu nhị phân sản phẩm số `> 8 MiB` trực tiếp trong SQLite BLOB (hoặc vượt trần `256 MiB` tổng site) và không ghi vào thư mục `uploads/media`:** tệp `> 8 MiB` dùng chế độ `external_url` (`https://`) qua chính cổng `POST` cấp quyền tải tại Server.
- **Không xây dựng gói thuê bao định kỳ (subscriptions), nhiều kho đa chi nhánh (multi-warehouse) hay hóa đơn điện tử VAT tích hợp thuế quốc gia** trong Phase 2.
- **Không tự tạo thêm bảng SQL cho sổ địa chỉ khách mua:** lưu có kiểm chuẩn trong `customers.meta_json["commerce_addresses"]` của `0076`.

---

## Open Questions

Không còn câu hỏi mở (đã chốt toàn bộ phương án kỹ thuật đối chiếu trên mã nguồn thực tế trong worktree `feat/opendash-commerce-core` và rà soát 4 góc nhìn Goldfish).

---

## Critical User Journeys (CUJs)

1. **CUJ-1 — Xem Tổng quan Cửa hàng & Cảnh báo Kho (Admin/Editor):**
   - *Given* Commerce đang bật và site có đơn `paid`, đơn `unpaid` và biến thể có `stock_qty <= 5`.
   - *When* quản trị viên mở `#/commerce` hoặc `#/commerce/overview` và chuyển bộ lọc `7d` / `30d` / `90d`.
   - *Then* trang hiển thị doanh thu thuần theo từng đơn (`SUM(MAX(0, total_minor - refunded_on_order))` cho đơn `paid`/`partially_refunded`), số đơn chờ xử lý, cảnh báo sắp hết kho, biểu đồ SVG theo ngày và Top sản phẩm bán chạy theo chuẩn Style A `#693`.
2. **CUJ-2 — Khách mua Đăng nhập, Lưu Địa chỉ, Đặt hàng & Xem Lại Đơn / VietQR (`/account`):**
   - *Given* khách mua đăng ký/đăng nhập qua `/account` (`od_customer_session` qua `/api/customer/*`), thêm địa chỉ giao hàng vào sổ địa chỉ.
   - *When* khách vào `/checkout` rồi hoàn tất đặt đơn `bank_vietqr` hoặc quay lại `/account/orders`.
   - *Then* form checkout tự điền sẵn tên/email/SĐT/địa chỉ đã lưu; đơn mới gắn `customer_id`; tại `/account/orders` khách chỉ thấy đơn của `customer_id` mình, mở chi tiết đơn thấy lại mã VietQR (nếu chưa thanh toán) và không thể truy cập đơn của khách khác (`404`).
3. **CUJ-3 — Mua & Tải Sản phẩm Số An toàn (`inline_blob` & `external_url`):**
   - *Given* sản phẩm đánh dấu `requires_shipping = 0` và gắn tệp số PDF/ZIP (`<= 8 MiB` hoặc `https://`).
   - *When* khách đặt đơn và đơn chuyển sang `paid` (Admin nhấn `Mark Paid` hoặc checkout đơn 0 đồng).
   - *Then* hệ thống tạo `commerce_download_grants` với `email_token_hash` (SHA-256), tự chuyển đơn thuần số (dựa trên `requires_shipping_snapshot == 0`) sang `fulfillment_status = 'delivered'`, gửi link tới trang xác nhận tải `/downloads/claim?grant=...&token=...` qua email và hiển thị nút tải `POST` ở `/account/orders` + `/order-received`; chỉ khi nhấn tải (`POST /api/public/commerce/downloads/{grant_id}`) server mới kiểm quyền + tồn tại tệp + tăng lượt tải trong `BEGIN IMMEDIATE`, phục vụ kèm `Content-Security-Policy: default-src 'none'; sandbox` & `X-Content-Type-Options: nosniff`, và thu hồi ngay khi đơn bị `refunded` (toàn phần), `cancelled`, hoặc `returned`.
4. **CUJ-4 — Điều chỉnh Kho, Hoàn tiền Một phần Lũy kế & In Hóa đơn:**
   - *Given* đơn đã `paid` giá trị `1.000.000₫` gồm 2 sản phẩm.
   - *When* Admin vào `#/commerce/orders/{id}` thực hiện hoàn tiền `300.000₫` (kèm hoàn kho 1 sản phẩm theo `order_item_id`), sau đó hoàn tiếp `700.000₫`, sửa ghi chú nội bộ và mở nút `In hóa đơn` / `Phiếu giao hàng`.
   - *Then* lần 1 đơn chuyển `partially_refunded`, tăng `commerce_order_items.restocked_qty = 1` và ghi `commerce_inventory_ledger`; lần 2 tổng hoàn đạt `1.000.000₫ == total_minor` nên tự chuyển `refunded` và thu hồi link tải số; bản in hiển thị đầy đủ địa chỉ, dòng hàng, mã QR (nếu chưa trả), ẩn `internal_note` theo CSP chặt không JS & bố cục `@media print`.
5. **CUJ-5 — Duyệt Danh mục Shop, Sản phẩm Liên quan, CSV & Dựng Store từ Blueprint/AI:**
   - *Given* theme hoạt động (kể cả khi theme có `archive.html` / `index.html`) không tự viết template chuyên biệt `taxonomy-product_cat*` / `taxonomy-product_tag*` / `commerce/taxonomy-product.html`.
   - *When* người dùng truy cập `/product-category/<slug>?sort=price_asc&in_stock=1&min_price=...&max_price=...` hoặc trang chi tiết 1 sản phẩm; hoặc quản trị viên/agent nhập CSV / gọi `POST /api/admin/blueprint/apply` kèm mục `commerce`.
   - *Then* trang danh mục giữ đủ tham số lọc trên URL/redirect/cache key và hiển thị lưới sản phẩm có badge giảm giá/tồn kho; trang sản phẩm có block Sản phẩm liên quan (`core/related-products`); CSV export chống formula injection và CSV import / Blueprint apply cập nhật sản phẩm + biến thể nguyên tử trong một transaction.

---

## Technical Plan (Architecture)

### 1. Migration `0079_commerce_phase2.sql` (`+7` `sqlite_schema` Objects → `454 / 1,024`) & Sản phẩm Số Riêng tư

**Phân tích ràng buộc Backup/Restore (`uploads/media`) & Limit thân request (`app.rs`):** [`media_upload`](../../cms/crates/opendash-server/src/routes/media/upload_and_read.rs#L114-L155) chỉ giải mã ảnh (`<= 8 MiB`) hoặc `video/mp4` (`<= 100 MiB`) và mặc định công khai qua `media_is_referenced`; [`snapshot_exec.rs`](../../cms/crates/opendash-server/src/backup_worker/service/snapshot_exec.rs#L157-L185) và [`restore.rs`](../../cms/crates/opendash-server/src/storage/restore.rs#L505-L519) kiểm tra chặt mọi tệp dưới `uploads/media/` đối chiếu với `media_assets`. Đồng thời [`app.rs#L855-L858`](../../cms/crates/opendash-server/src/app.rs#L855-L858) bọc ngoài `mount_commerce_routes` bằng `DefaultBodyLimit::max(MAX_ZIP_BYTES)` = **`64 KiB`** ([`theme/types.rs#L27`](../../cms/crates/opendash-server/src/theme/types.rs#L27)), và [`cms/Cargo.toml#L12`](../../cms/Cargo.toml#L12) pin `axum = "=0.8.9"` không bật feature `multipart`. Vì vậy:
- Tệp số tải thu phí lưu tách biệt bằng **Metadata + SQLite Sidecar BLOB** (tự động đi kèm backup mã hóa `.odbackup.age` qua `VACUUM INTO`). Giới hạn **`8 MiB` (`8,388,608` bytes)/tệp** và trần tích lũy **`256 MiB` (`SUM(byte_size)`) cho toàn site** để không chạm ngưỡng `MAX_BACKUP_DB_BYTES` (`1 GiB`), không gây timeout `120s` khóa ghi `ExclusiveOpsContext` khi backup và khống chế bộ nhớ RAM khi nhiều người tải đồng thời (bọc semaphore giới hạn luồng đọc BLOB song song). Tệp `> 8 MiB` sử dụng `external_url` (`https://`).
- Endpoint upload tệp số dùng luồng nhị phân thô (`HostBytes` + header `X-File-Name` + `Content-Type` + query `title`, `variant_id`, `max_downloads`, `expires_days` — giống hệt `media_upload`), đặt `.layer(DefaultBodyLimit::max(8 * 1024 * 1024 + 64 * 1024))` trực tiếp trên route đó trong `routes/commerce/mod.rs`.

**Schema `0079_commerce_phase2.sql` (`+7` net `sqlite_schema` objects → `454 / 1,024`):**
1. **Hai cột bổ sung trên `commerce_order_items` (`0` schema objects):**
   - `ALTER TABLE commerce_order_items ADD COLUMN requires_shipping_snapshot INTEGER NOT NULL DEFAULT 1 CHECK (requires_shipping_snapshot IN (0, 1));`
   - `ALTER TABLE commerce_order_items ADD COLUMN restocked_qty INTEGER NOT NULL DEFAULT 0 CHECK (restocked_qty >= 0);`
2. `commerce_digital_files` *(1 table + 1 explicit index = `2` objects)*:
   - `id INTEGER PRIMARY KEY AUTOINCREMENT`, `entry_id INTEGER NOT NULL REFERENCES content_entries(id) ON DELETE CASCADE`, `variant_id INTEGER REFERENCES commerce_variants(id) ON DELETE CASCADE`, `title TEXT NOT NULL CHECK (length(title) BETWEEN 1 AND 160)`, `delivery_kind TEXT NOT NULL CHECK (delivery_kind IN ('inline_blob', 'external_url'))`, `filename TEXT NOT NULL CHECK (length(filename) BETWEEN 1 AND 180)`, `mime_type TEXT NOT NULL DEFAULT 'application/octet-stream'`, `byte_size INTEGER NOT NULL DEFAULT 0 CHECK (byte_size >= 0 AND byte_size <= 8388608)`, `sha256_hex TEXT`, `external_url TEXT`, `max_downloads INTEGER CHECK (max_downloads IS NULL OR max_downloads BETWEEN 1 AND 1000)`, `expires_days INTEGER CHECK (expires_days IS NULL OR expires_days BETWEEN 1 AND 3650)`, `position INTEGER NOT NULL DEFAULT 0`, `created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))`
   - `CHECK ((delivery_kind = 'inline_blob' AND byte_size > 0 AND sha256_hex IS NOT NULL AND external_url IS NULL) OR (delivery_kind = 'external_url' AND byte_size = 0 AND external_url IS NOT NULL))`
   - Index: `idx_commerce_digital_files_entry ON commerce_digital_files (entry_id, position, id)`.
3. `commerce_digital_blobs` *(1 table = `1` object)*:
   - `file_id INTEGER PRIMARY KEY REFERENCES commerce_digital_files(id) ON DELETE CASCADE`, `payload BLOB NOT NULL CHECK (octet_length(payload) BETWEEN 1 AND 8388608)`.
4. `commerce_download_grants` *(1 table + 2 `UNIQUE` autoindexes + 1 explicit index = `4` objects)*:
   - `id INTEGER PRIMARY KEY AUTOINCREMENT`, `order_id INTEGER NOT NULL REFERENCES commerce_orders(id) ON DELETE CASCADE`, `order_item_id INTEGER NOT NULL REFERENCES commerce_order_items(id) ON DELETE CASCADE`, `digital_file_id INTEGER REFERENCES commerce_digital_files(id) ON DELETE SET NULL`, `title_snapshot TEXT NOT NULL`, `filename_snapshot TEXT NOT NULL`, `email_token_hash TEXT UNIQUE` *(SHA-256 hex, zero plaintext token trong DB)*, `max_downloads INTEGER CHECK (max_downloads IS NULL OR max_downloads >= 1)`, `download_count INTEGER NOT NULL DEFAULT 0 CHECK (download_count >= 0)`, `expires_at INTEGER`, `revoked INTEGER NOT NULL DEFAULT 0 CHECK (revoked IN (0, 1))`, `last_downloaded_at TEXT`, `created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))`, `UNIQUE (order_item_id, digital_file_id)`
   - Index: `idx_commerce_download_grants_order ON commerce_download_grants (order_id, id)`.

**Cơ chế Admin CRUD, Cấp quyền, Tải tệp An toàn (Zero Mutating `GET`) & Thu hồi:**
- **Admin Digital File APIs (`routes/commerce/admin_downloads.rs`):**
  - `GET /api/admin/commerce/products/{entry_id}/digital-files` (`require_session`) → `{ items: Vec<DigitalFileDto>, total_blob_bytes, max_site_blob_bytes }` *(tải riêng ở `ProductDigitalDownloadsSection.tsx` để giữ nguyên DTO `ProductCommerceDetail` trong `opendash-core`)*.
  - `POST /api/admin/commerce/products/{entry_id}/digital-files/upload` (`require_session_with_csrf` + `!is_safe_mode()` + `AdmittedMutation` + `DefaultBodyLimit::max(8 * 1024 * 1024 + 64 * 1024)`, kiểm `SUM(byte_size) + payload.len() <= 256 MiB` trong `BEGIN IMMEDIATE` ngay trước khi chèn `commerce_digital_blobs`) → `DigitalFileDto`.
  - `POST /api/admin/commerce/products/{entry_id}/digital-files/external` (`require_session_with_csrf` + `!is_safe_mode()` + `AdmittedMutation`, JSON `ExternalDigitalFileInput`) → `DigitalFileDto`; kiểm chuẩn `external_url` qua `url::Url::parse`: bắt buộc `scheme == "https"`, cấm `username`/`password`/ký tự điều khiển, `len <= 2048`, và cấm host loopback/private/link-local/unspecified (`IpAddr` & `"localhost"`).
  - `DELETE /api/admin/commerce/digital-files/{file_id}` (`require_session_with_csrf` + `!is_safe_mode()` + `AdmittedMutation`).
- **Cấp quyền & Tự giao Đơn Thuần Số (`shared helper issue_digital_grants_and_deliver_in_tx`):**
  - Gọi ở **cả hai nơi**: [`transition_order_payment`](../../cms/crates/opendash-server/src/storage/commerce/orders.rs#L232) khi chuyển sang `paid` VÀ [`execute_checkout`](../../cms/crates/opendash-server/src/storage/commerce/checkout.rs#L355) khi `calc.total_minor == 0` (chốt luôn `payment_status = 'paid'` + phát sự kiện `commerce/order_paid` + email link tải nếu có email).
  - Phát hành grant idempotent cho mỗi item khớp `variant_id = item.variant_id OR variant_id IS NULL`; chỉ giao tự động (`fulfillment_status = 'delivered'` + event `auto_digital_delivery`) khi `items.len() > 0 && items.iter().all(|i| i.requires_shipping_snapshot == 0)` và `fulfillment_status == 'unfulfilled'` (dựa 100% trên snapshot, không lệ thuộc live product).
  - Thu hồi (`revoked = 1`) khi đơn chuyển sang `PaymentStatus::Refunded` (toàn phần) hoặc `FulfillmentStatus::Cancelled` hoặc `FulfillmentStatus::Returned` (áp dụng cả cho đơn số 0 đồng).
- **Tải tệp Công khai Chống Scanner & Cross-Site Exhaustion:**
  - **Không bao giờ sửa DB trên `GET`:** Đường dẫn trong email trỏ tới **`GET /downloads/claim?grant={id}&token={raw}`** (`StorefrontRoute::DownloadClaim`, header `Cache-Control: private, no-store`, `Referrer-Policy: no-referrer`, `X-Robots-Tag: noindex, nofollow`, chỉ render nút `POST` không đụng DB — miễn nhiễm với `HEAD`/`GET` email security scanners).
  - Hành động tải thật thực hiện qua **`POST /api/public/commerce/downloads/{grant_id}`** (nằm trong `PUBLIC_COMMERCE_MUTATIONS` của [`check-standards.py`](../../cms/scripts/check-standards.py#L74), gọi `let _lease = admit_public_commerce_mutation(...).await?;` ngay dòng đầu tiên theo [`check-standards.py#L579-L585`](../../cms/scripts/check-standards.py#L579-L585) — Commerce ON, Safe Mode `503`, Strict `Origin` `403`, Rate Limit `429`, `AdmittedMutation` — từ chối header `Range` `400`, rồi trích thân `HostBytes` phân tích `application/json` | `application/x-www-form-urlencoded` | rỗng để hỗ trợ cả `fetch` lẫn `<form>` submit ở `/downloads/claim`).
  - Thứ tự xác thực bằng chứng: kiểm chứng từ thân request trước (`(1)` `token` đối chiếu `grant.email_token_hash` bằng `subtle::ConstantTimeEq` với `email_token_hash IS NOT NULL` và `hex.len() == 64`, rồi `(3b)` `order_number + lookup_token` khớp `public_lookup_token_hash`), sau đó mới kiểm cookie (`(2)` `od_customer_session` có `Some(session.customer.id) == order.customer_id` — **bắt buộc kèm `require_customer_session_with_csrf`** — hoặc `(3a)` cookie `od_receipt`), giúp khách đã đăng nhập bấm form `/downloads/claim` từ email vẫn tải được mà không cần `x-customer-csrf`.
  - Mapping mã lỗi & Transaction an toàn: thiếu grant hoặc sai proof → `404 download_not_found`; đơn chưa `paid`/`partially_refunded` hoặc đã `cancelled`/`returned` hoặc `revoked == 1` / hết hạn → `403 download_access_denied`; vượt lượt → `403 download_limit_reached`; nếu `digital_file_id IS NULL` hoặc không tìm thấy file nguồn trong DB → `410 download_file_unavailable` **trước** bước tăng `download_count` để không làm mất lượt tải của khách!
  - Response `inline_blob` gắn header bắt buộc: RFC 5987 `Content-Disposition: attachment; filename="<ascii>"; filename*=UTF-8''<pct>`, `X-Content-Type-Options: nosniff`, `Content-Security-Policy: default-src 'none'; sandbox`, `Cache-Control: private, no-store`, `Referrer-Policy: no-referrer`. Response `external_url` trả JSON `{ "delivery_kind": "external_url", "url": "..." }` (khi gọi qua JS `fetch`) hoặc `303 See Other` (khi submit form HTML) cùng `no-store` + `no-referrer`.
- **Backup/Restore & Purge:** [`purge_commerce_data`](../../cms/crates/opendash-server/src/storage/commerce/provisioning.rs#L268) xóa `commerce_download_grants`, `commerce_digital_blobs`, `commerce_digital_files` trước `commerce_order_items`; `sanitize_restored_commerce_in_conn` ([`restore.rs#L331`](../../cms/crates/opendash-server/src/storage/restore.rs#L331)) đặt `email_token_hash = NULL` đồng bộ với chính sách dọn phiên/token khôi phục (`restore.rs#L307-L324`), và thêm `79` vào [`budget_tests.rs#L177`](../../cms/crates/opendash-server/src/storage/restore/budget_tests.rs#L177). Cập nhật [`customer_logout`](../../cms/crates/opendash-server/src/routes/customer_auth.rs#L370) xóa thêm cookie `od_receipt` khi khách đăng xuất.

---

### 2. Store Overview Analytics & Chuẩn hóa 100% Admin UI Style A (`PR #693`)

- `GET /api/admin/commerce/overview?range=7d|30d|90d|all` (`require_session`: Admin | Editor, trong `storage/commerce/analytics.rs` + `routes/commerce/admin_analytics.rs`):
  - Tính doanh thu thuần **theo từng đơn** (tránh lỗi trừ lặp hay số âm từ đơn đã hoàn tiền toàn phần):
    `net_revenue_minor = COALESCE(SUM(MAX(0, o.total_minor - COALESCE((SELECT SUM(p.amount_minor) FROM commerce_payments p WHERE p.order_id = o.id AND p.status = 'refunded'), 0))), 0)` với điều kiện `o.payment_status IN ('paid', 'partially_refunded')` trong `range`.
  - Trả `orders_count`, `paid_orders_count`, `pending_payment_count` (`unpaid`/`pending`), `awaiting_fulfillment_count` (`unfulfilled`/`processing`), `low_stock_variants_count` (`track_inventory = 1 AND stock_qty BETWEEN 1 AND 5`), `out_of_stock_products_count` (`in_stock = 0 AND publication_status = 'published'`), `series[]` (gom theo ngày `date(created_at)` cho biểu đồ SVG thuần không cần thư viện ngoài), `top_products[]` (`LIMIT 5`), `low_stock_variants[]` (`LIMIT 10`), `recent_orders[]` (`LIMIT 5`).
- Điều hướng Admin (`router.ts`, `AdminShellMenu.tsx`, `CommerceOutlet.tsx`, `test-admin-navigation.mjs`):
  - `#/commerce` mặc định điều hướng về `#/commerce/overview`.
  - Sidebar nhóm `Commerce`: `Overview` (`#/commerce/overview`), `Products` (`#/commerce/products`), `Add product` (`#/cpt/product/new`), `Categories`, `Tags`, `Inventory` (`#/commerce/inventory`), `Orders` (`#/commerce/orders`), `Customers` (`#/commerce/customers`, `adminOnly: true`), `Discounts` (`#/commerce/discounts`, `adminOnly: true`), `Store settings` (`#/commerce/settings`, `adminOnly: true`).
  - `isRouteAllowed` (`router.ts`) chặn `editor` truy cập `'customers' | 'discounts' | 'settings'`; cập nhật `getAdminSubLabel` (`AdminShellMenu.tsx`) cho `overview`, `inventory`, `customers`; chi tiết khách mua ở `#/commerce/customers` mở qua `ModalDialog` nên không phát sinh hash phụ.
  - Cập nhật `SingleEditWorkspace.tsx` (`+1` dòng, trong trần `1354` baseline) truyền `entryId` xuống `ProductCommerceCard` để `ProductDigitalDownloadsSection` hiển thị (vô hiệu hóa nút upload kèm hướng dẫn lưu sản phẩm trước nếu `entryId === null`).
- Chuẩn hóa Style A (`#693`): toàn bộ trang/component Commerce hiện tại + 4 màn hình/component mới dùng `AdminButton`, `AdminBadge`, `AdminAlert`, `AdminTabs`, `ModalDialog`, `useConfirmDialog`, `.od-input`, `accent-od-accent`, bảng `min-w-[...]` chống vỡ khung Mobile `390×844`.

---

### 3. Tài khoản Khách mua Storefront (`/account`, `/account/orders`, Sổ địa chỉ & Checkout Prefill)

- Kế thừa đúng routes thật trong [`app.rs#L225-L228`](../../cms/crates/opendash-server/src/app.rs#L225-L228) & [`routes/customer_auth.rs`](../../cms/crates/opendash-server/src/routes/customer_auth.rs): **`/api/customer/register`**, **`/api/customer/login`**, **`/api/customer/me`**, **`/api/customer/logout`**, cookie `od_customer_session` và CSRF header `x-customer-csrf`.
- Mở rộng [`StorefrontRoute`](../../cms/crates/opendash-server/src/routes/commerce/storefront_context.rs#L13-L63) và [`public_storefront.rs`](../../cms/crates/opendash-server/src/routes/commerce/public_storefront.rs#L25-L53) thêm `Account` (`/account`), `AccountOrders` (`/account/orders`), và `DownloadClaim` (`/downloads/claim`) kèm biến đường dẫn `account_url`, `account_orders_url`:
  - Đưa cả 3 tuyến vào `is_active_commerce_storefront_path` (chỉ nhận quyền khi `commerce_enabled == true`; khi tắt trả `None` cho page/plugin khác).
  - Thêm `"data-od-account-page"` vào `needs_commerce_js` ([`document_compose.rs#L91-L103`](../../cms/crates/opendash-server/src/content_render/document_compose.rs#L91-L103)) để tự nạp `/assets/opendash-commerce.js` trên `/account*` & `/downloads/claim`. `opendash-commerce.js` gọi `GET /api/customer/me` (`no-store`) lấy `{ customer, csrf_token }` tại runtime trước khi gửi `PATCH /api/customer/me`, `POST /api/customer/logout`, `PUT /api/public/commerce/account/addresses`, hoặc `POST /api/public/commerce/downloads/{grant_id}` (không nhúng CSRF token vào HTML cache).
  - Header phản hồi cho `/account*` và `/downloads/claim` gán **sau** `rendered_layout_with_effective_csp`: `Cache-Control: private, no-store`, `Vary: Cookie`, `X-Robots-Tag: noindex, nofollow`, `Referrer-Policy: no-referrer`. Ngoài ra trên `/shop`, `/product-category/*` và `/product-tag/*` chỉ gắn `public, no-cache` & xóa `Vary` khi `!services.cart_used && services.current_customer.is_none()`.
- Routes JSON tài khoản khách (`routes/commerce/public_account.rs`) & DTO tường minh:
  - `GET /api/public/commerce/account/orders` (`require_customer_session` + Commerce ON) → `{ items: Vec<CustomerOrderSummaryDto> }` *(chỉ lấy theo `WHERE customer_id = ?`)*.
  - `GET /api/public/commerce/account/orders/{order_number}` (`require_customer_session` + Commerce ON) → `CustomerOrderDetailDto` *(đối chiếu `order.customer_id == Some(session.customer.id)` — sai trả `404`; ẩn `internal_note` và admin events; chứa `refunded_minor`, `items`, `vietqr_svg`, `bank_transfer`, `digital_grants: Vec<PublicDownloadGrantView>`)*.
  - `GET /api/public/commerce/account/addresses` (`require_customer_session`) → `{ addresses: Vec<SavedCustomerAddress> }`.
  - `PUT /api/public/commerce/account/addresses` (khẳng định gọi **cả hai** `admit_public_commerce_mutation(...)` vì [`app_origin.rs#L78-L89`](../../cms/crates/opendash-server/src/app_origin.rs#L78-L89) bỏ qua outer Origin check cho `/api/public/commerce/*`, **lẫn** `require_customer_session_with_csrf(...)`; đăng ký vào `PUBLIC_COMMERCE_MUTATIONS` trong [`check-standards.py`](../../cms/scripts/check-standards.py#L74)). Nhận `{ addresses: Vec<SavedCustomerAddressInput> }` (`<= 10` mục, tối đa 1 mặc định, tổng JSON `<= 12 KiB`), lưu vào `customers.meta_json["commerce_addresses"]`.
  - Vá race & bypass trong [`storage/customers.rs#L323`](../../cms/crates/opendash-server/src/storage/customers.rs#L323) (`db.begin()` → `db.begin_with("BEGIN IMMEDIATE")`): cấm khóa `"commerce_addresses"` trên cả `POST /api/customer/register` lẫn `PATCH /api/customer/me` ([`customer_auth.rs#L254,L350`](../../cms/crates/opendash-server/src/routes/customer_auth.rs#L254)), đồng thời trong `customers::update_customer` bảo toàn `current.meta["commerce_addresses"]` khi `merge_meta == false` để cập nhật profile không bao giờ xóa sổ địa chỉ đã lưu; đọc `meta_json["commerce_addresses"]` một cách chống lỗi ở `account.rs`/`customers_admin.rs` tránh `500` nếu gặp dữ liệu cũ lệch định dạng.
- **Checkout Prefill:** `/checkout` nạp thêm `saved_addresses` và `default_address` (kèm `customer_phone` từ địa chỉ mặc định nếu có) khi `services.current_customer.is_some()`, hiển thị bộ chọn địa chỉ nhanh trong `checkout.html`.

---

### 4. Catalog Nâng cao, Sổ cái Tồn kho (`commerce_inventory_ledger`) & Quản trị Đơn/Khách

- **Catalog nâng cao & Sửa nhanh kho (giữ mỗi tệp `<= 600` LOC qua tách submodule `storage/commerce/{product_ops.rs, inventory.rs}`):**
  - Mở rộng `AdminCommerceProductQuery` (`products.rs`): lọc `category` (`product_cat` slug/id gồm term con), `kind` (`all | simple | variable | digital` — trong đó `simple`/`variable` khớp `pm.product_kind`, còn `digital` khớp `COALESCE(pm.requires_shipping, 1) = 0`), và `sort` (`updated_desc | price_asc | price_desc | stock_asc | sales_desc`); `CommerceProductSummaryRow` trả thêm `default_variant_id`, `default_sku`, `default_variant_version`, `requires_shipping`, `digital_file_count`.
  - `POST /api/admin/commerce/products/bulk` (`require_session_with_csrf` + `!is_safe_mode()` + `AdmittedMutation`): `publish | draft | trash | set_taxable | set_untaxable` cho `1..=100` `entry_ids`, đồng bộ FTS5 + `SiteCacheEpoch::global().bump()`.
  - `PATCH /api/admin/commerce/variants/{variant_id}/quick` (`require_session_with_csrf` + `!is_safe_mode()` + `AdmittedMutation` + CAS `If-Match: "vN"` / `expected_version` theo `commerce_variants.version`): chỉ cập nhật `commerce_variants` + `commerce_product_meta` (**không chạm `content_entries` hay `SiteCacheEpoch`**), ghi chênh lệch kho (nếu `track_inventory = 1`) vào `commerce_inventory_ledger` (`reason = 'admin_adjustment'`), trả `VariantQuickUpdateResponse` kèm `ETag: "v<new>"`. Tương tự, thêm `actor_label: Option<&str>` vào [`upsert_product_commerce_in_tx`](../../cms/crates/opendash-server/src/storage/commerce/products.rs#L206) (cập nhật đủ callers gồm [`commit_composite_entry_save.rs#L376`](../../cms/crates/opendash-server/src/storage/entries/body_and_refs/commit_composite_entry_save.rs#L376)) để mọi biến động tồn kho khi thêm/sửa/xóa biến thể đều ghi `admin_adjustment`.
- **Sổ cái Tồn kho (`storage/commerce/inventory.rs`, `#/commerce/inventory`):**
  - `GET /api/admin/commerce/inventory/ledger` (`require_session`): lọc `q`, `variant_id`, `reason`, trả biến thể kèm `stock_qty`, `reserved_qty`, `available_qty`, `version` và lịch sử `commerce_inventory_ledger`.
  - `POST /api/admin/commerce/inventory/adjust` (`require_session_with_csrf` + `!is_safe_mode()` + `AdmittedMutation` + CAS `If-Match: "vN"` / `expected_version` theo `commerce_variants.version`): chạy `BEGIN IMMEDIATE`, từ chối `track_inventory = 0` (`422 variant_inventory_untracked`), kiểm `new_stock >= 0` (`409 insufficient_stock`), cập nhật `stock_qty` + `commerce_product_meta` (không đụng `content_entries`), ghi `commerce_inventory_ledger`.
- **Hoàn tiền lũy kế, Đổi địa chỉ giao, Gửi lại Email, In Hóa đơn & Danh bạ Khách (`storage/commerce/{order_ops.rs, order_print.rs, customers_admin.rs}`, `smtp/commerce_mail.rs`):**
  - Cập nhật [`validate_payment_transition`](../../cms/crates/opendash-core/src/commerce/order_rules.rs#L75) cho phép `(PaymentStatus::PartiallyRefunded, PaymentStatus::PartiallyRefunded)`.
  - Trong `transition_order_payment` (`MarkRefunded`): tính `refunded_so_far_minor` từ `commerce_payments WHERE order_id = ? AND status = 'refunded'`; nếu `amount_minor` bỏ trống mặc định lấy `total_minor - refunded_so_far_minor`; từ chối `rec_amount <= 0 || refunded_so_far + rec_amount > total_minor` (`422 refund_exceeds_total`); nếu tổng đạt `total_minor` chuyển `Refunded` (và thu hồi `commerce_download_grants`), ngược lại đặt `PartiallyRefunded`. Hỗ trợ `restock_items: Option<Vec<RestockItemInput>>` (`{ order_item_id, qty }`): đối chiếu `qty <= item.qty - item.restocked_qty` trực tiếp trên cột `commerce_order_items.restocked_qty`, cộng dồn `restocked_qty`, hoàn kho `commerce_variants` và ghi `commerce_inventory_ledger` (`reason = 'return_restock'`). Đồng thời cập nhật `orders.rs` (`transition_order_fulfillment` `Cancelled`/`Returned`) dùng cùng phép tính `item.qty - item.restocked_qty` (loại bỏ `LIMIT 1` toàn đơn cũ) + bổ sung `refunded_minor`, `digital_grants` vào [`order_types.rs`](../../cms/crates/opendash-server/src/storage/commerce/order_types.rs).
  - `PATCH /api/admin/commerce/orders/{id}/shipping` (`require_session_with_csrf` + `!is_safe_mode()` + `AdmittedMutation` + CAS `If-Match: "vN"`): sửa `customer_name`, `customer_phone`, `customer_email`, `shipping_address`, `tracking_number`, `tracking_url` khi `fulfillment_status != 'cancelled'`, ghi event `shipping_updated`.
  - `POST /api/admin/commerce/orders/{id}/resend-email` (`require_session_with_csrf` + `!is_safe_mode()` + `AdmittedMutation`): `{ kind: "confirmation" | "shipped" | "digital_delivery" }` qua `SmtpService::spawn_commerce_order_email` (tái sử dụng `send_plugin_email`, xoay `email_token_hash` mới cho grant đang hoạt động khi gửi `digital_delivery`), ghi event `order_email_queued`.
  - `GET /api/admin/commerce/orders/{id}/print?kind=invoice|packing_slip` (`require_session`): HTML `@media print`, toàn bộ chuỗi escape HTML, ẩn hoàn toàn `internal_note`, kiểm `tracking_url` chỉ `http`/`https`, invoice hiển thị tiền + VietQR SVG (nếu chưa thanh toán), packing slip chỉ hiển thị đóng gói; gắn header `Content-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; img-src 'self' data:; script-src 'none'; object-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'`, `X-Content-Type-Options: nosniff`, `Referrer-Policy: no-referrer`, `Cache-Control: private, no-store`, `X-Robots-Tag: noindex, nofollow`.
  - `GET /api/admin/commerce/customers` & `GET /api/admin/commerce/customers/{id}` (`require_admin`, `customers_admin.rs`): danh sách + modal chi tiết khách mua kèm thống kê `orders_count`, `paid_orders_count`, `total_spent_minor`, `last_order_at`, sổ địa chỉ & lịch sử đơn (tận dụng [`PATCH /api/admin/customers/{id}`](../../cms/crates/opendash-server/src/routes/customer_auth.rs#L429) để bật/tắt tài khoản).

---

### 5. Shop Taxonomy Archive, Sản phẩm Liên quan, CSV & REST v1 / MCP / `SiteBlueprintV1`

- **Storefront `/product-category/*` & `/product-tag/*` ([`seo.rs#L450-L469`](../../cms/crates/opendash-server/src/routes/seo.rs#L450-L469), [`taxonomy_render.rs`](../../cms/crates/opendash-server/src/routes/public_content/taxonomy_render.rs), [`public_context.rs`](../../cms/crates/opendash-server/src/public_context.rs), [`cache.rs`](../../cms/crates/opendash-server/src/cache.rs), [`pages_and_render.rs`](../../cms/crates/opendash-server/src/routes/public_content/pages_and_render.rs)):**
  - Khi `kind_key` là `"product_cat"` hoặc `"product_tag"` và `is_commerce_enabled == true`:
    - Mở rộng `parse_query` / `CanonicalUrlBuilder` / `canonicalize_public_query` / `redirect_canonical_taxonomy` ([`pages_and_render.rs#L249-L253`](../../cms/crates/opendash-server/src/routes/public_content/pages_and_render.rs#L249-L253) khớp cả `"tag" | "product_tag"`) nhận các tham số shop (`min_price`, `max_price`, `in_stock`, `sort`, `page`) để không bị vứt bỏ khi 301 trailing slash và không lẫn key `ExtensionRenderCache`.
    - Mở rộng `ProductCatalogQuery` (`storefront.rs` / `related.rs`) thêm `in_stock: Option<bool>` và truy vấn CTE đệ quy qua `taxonomy_terms.parent_id` cho danh mục phân cấp `product_cat`.
    - Ở `taxonomy_render.rs`: kiểm tra nếu active theme hoặc `template_overrides` chỉ khớp template chuyên biệt cho sản phẩm (`taxonomy:key:product_cat*`, `taxonomy:key:product_tag*`, hoặc `active.loader_templates` chứa `commerce/taxonomy-product.html` / `templates/commerce/taxonomy-product.html`) → bơm thêm field `commerce` vào `PublicRouteContext` ([`types.rs`](../../cms/crates/opendash-server/src/routes/public_content/types.rs)) rồi render theo theme đó; **ngược lại** (bỏ qua `taxonomy.html`/`archive.html`/`index.html` chung của blog!), render trực tiếp `builtin_themes/commerce/taxonomy-product.html` bọc trong shell `page` / `index` của active theme (theo đúng mẫu [`public_storefront.rs#L295-L348`](../../cms/crates/opendash-server/src/routes/commerce/public_storefront.rs#L295-L348)). Đặt header `private, no-store` nếu `cart_used || current_customer.is_some()`, ngược lại `public, no-cache`.
- **Sản phẩm liên quan (`storage/commerce/related.rs`, `blocks_commerce.rs`, `builtin_blocks/related-products/block.json`, `storage/builder/`):**
  - Định nghĩa `related-products/block.json`: props `title` (string), `limit` (integer `1..=12`, mặc định `4`), `columns` (`"2" | "3" | "4"`, mặc định `"4"`), `product_id` (tùy chọn); `allowed_contexts: ["single:product", "single_custom", "singular", "entry_body", "page", "part_entry"]` *(chỉ dùng token hợp lệ trong `valid_allowed_context_token`, tuyệt đối không dùng `"entry"`)*.
  - Đăng ký `"core/related-products"` trong `BLOCK_CATALOG` ([`storage/page/types.rs`](../../cms/crates/opendash-server/src/storage/page/types.rs)), danh sách tắt `ProviderInactive` ([`storage/page/read.rs#L198`](../../cms/crates/opendash-server/src/storage/page/read.rs#L198)) và `is_commerce_block_id` ([`blocks_commerce.rs#L13`](../../cms/crates/opendash-server/src/page/blocks_commerce.rs#L13)).
  - Truyền `current_entry_id: Option<i64>` vào `BuilderRenderContext` (`builderrendercontext.rs`, điền từ `entry_builder_body.rs#L76`, `render_entry_builder_preview.rs`, `overrides/public_render.rs` với `template_data.and_then(|td| td.entry.map(|e| e.id))` trước dòng `297`, và `template_preview_data.rs`) rồi truyền vào `hydrate_commerce_blocks_in_conn` ([`storefront_hydration.rs#L172`](../../cms/crates/opendash-server/src/storage/commerce/storefront_hydration.rs#L172)) để nạp `related_products: BTreeMap<String, Vec<ProductSummaryView>>`; ở chế độ Classic không có override, [`render_entry_response_with_cache.rs#L209`](../../cms/crates/opendash-server/src/routes/public_content/assets_and_sitemap/render_entry_response_with_cache.rs#L209) nạp sẵn tối đa 4 sản phẩm liên quan và truyền `&related_products` vào `render_default_single_product_section(&view, &related_products)`.
- **CSV Import & Export (`opendash-core/src/commerce/csv.rs`, `storage/commerce/csv_io.rs`, `routes/commerce/admin_csv.rs`):**
  - **Cột CSV chuẩn (`25` cột):** `slug,locale,title,status,excerpt,categories,tags,product_kind,requires_shipping,taxable,weight_grams,option1_name,option1_value,option2_name,option2_value,option3_name,option3_value,sku,variant_title,price_minor,compare_at_minor,cost_minor,track_inventory,stock_qty,is_default`.
  - **Export (`require_admin`):** `GET /api/admin/commerce/export/products.csv` & `GET /api/admin/commerce/export/orders.csv` đọc phân trang ngắn `64` dòng/lần (không giữ read transaction mở qua kết nối HTTP chậm, tối đa `10,000` dòng) và thoát mọi ô text qua [`escape_csv_formula_cell`](../../cms/crates/opendash-core/src/redirects/csv.rs#L307).
  - **Import (`require_admin_with_csrf` + `!is_safe_mode()` + `AdmittedMutation` + `DefaultBodyLimit::max(5 * 1024 * 1024)`):** `POST /api/admin/commerce/import/products.csv` nhận `CommerceCsvImportRequest { csv_text, dry_run, mode: "upsert" | "create_only" }` (cho `csv_text <= 4 MiB`); parser streaming byte UTF-8 (không cấp phát `Vec<char>`) ngắt sớm nếu `rows > 2,000`, `cols > 32`, hoặc cell `> 64 KiB`; trả `CommerceCsvImportReport { ok, dry_run, created_products, updated_products, upserted_variants, errors }`; khi `dry_run = false` ghi nguyên tử trong 1 transaction + sync FTS5 + `SiteCacheEpoch::global().bump()`.
- **REST API v1, MCP & `SiteBlueprintV1`:**
  - Tái sử dụng `ApiScope` hiện hành ([`api_auth.rs`](../../cms/crates/opendash-core/src/api_auth.rs)):
    - `GET /api/v1/commerce/overview` (`ApiScope::SiteRead`)
    - `GET /api/v1/commerce/products` (`ApiScope::ContentRead`)
    - `POST /api/v1/commerce/products` & `GET / PUT /api/v1/commerce/products/{entry_id}`: gắn `.layer(DefaultBodyLimit::max(crate::routes::entries::MAX_CONTENT_ENTRY_JSON_BYTES))` (`12 MiB`, tránh kẹt outer `64 KiB` của [`app.rs#L858`](../../cms/crates/opendash-server/src/app.rs#L858); đồng thời bổ sung `.layer(DefaultBodyLimit::max(1024 * 1024))` cho `PUT /api/admin/commerce/products/{entry_id}` và `POST /api/admin/commerce/products/bulk` trong `routes/commerce/mod.rs`); dùng `ApiScope::ContentWrite` cho nháp/commerce và **bắt buộc `ApiScope::ContentPublish` nếu đặt/chuyển `publication_status = "published"`** tương tự [`api_v1/entries.rs#L297`](../../cms/crates/opendash-server/src/routes/api_v1/entries.rs#L297); nhận `ApiV1ProductUpsertInput { title, slug, locale?, publication_status?, values?, term_ids?, commerce? }`, chuẩn hóa `ETag`/`If-Match: "vN"` gắn trực tiếp vào **`content_entries.version`** (và hỗ trợ thêm `commerce.expected_commerce_version` tùy chọn trong body).
    - `GET /api/v1/commerce/orders` & `GET /api/v1/commerce/orders/{id}` (`ApiScope::ContentRead`)
    - `POST /api/v1/commerce/orders/{id}/fulfillment` (`ApiScope::ContentWrite`, `If-Match: "vN"`)
    - `POST /api/v1/commerce/inventory/adjust` (`ApiScope::ContentWrite`, `If-Match: "vN"`)
    - Cập nhật [`routes/api_v1/openapi.rs`](../../cms/crates/opendash-server/src/routes/api_v1/openapi.rs) & đặt `target.contains("commerce")` **đầu tiên** trong [`record_bearer_audit`](../../cms/crates/opendash-server/src/routes/api_v1/mod.rs#L162) (tránh rơi nhầm vào `"settings"` hay `"content"`). Thêm integration test xác minh toàn bộ scope/401/403 trên `/api/v1/commerce/*` (lưu ý `check-standards.py` hiện quét `app.rs` & `routes/commerce/mod.rs`, không quét `routes/api_v1/mod.rs`).
  - MCP HTTP (`routes/mcp_http/{tools_commerce.rs, dispatch.rs}`) + MCP Stdio (`mcp/tools.rs`): thêm resource `opendash://commerce/overview` trên **HTTP MCP** (`routes/mcp_http/dispatch.rs`, không đưa vào `mcp/resources.rs` vốn không có pool DB) và 4 tools (`commerce_overview`, `commerce_upsert_product` [bắt buộc thêm `ApiScope::ContentPublish` khi publish], `commerce_list_orders`, `commerce_adjust_inventory`), kèm đồng bộ `ai_docs_markdown` & JSON Schema `"blueprint"` trong [`schemas.rs`](../../cms/crates/opendash-core/src/schemas.rs).
  - **`SiteBlueprintV1.commerce` & Hàng rào `forbid_bearer_token`:** Mở rộng [`SiteBlueprintV1`](../../cms/crates/opendash-core/src/blueprint/mod.rs#L179) bằng `#[serde(default)] pub commerce: Option<BlueprintCommerceSpec>` (`enabled`, `settings`, `shipping_zones`, `discounts`, `products`) và `BlueprintApplyCounts` tùy chọn. **Khóa nâng quyền nhất quán 100% với `forbid_bearer_token`:** các trường quản trị (`commerce.enabled`, `commerce.settings`, `commerce.shipping_zones`, `commerce.discounts`) **chỉ được áp qua Cookie Admin Session (`routes/operations/blueprint.rs`) hoặc CLI `opendash blueprint apply`**; mọi Bearer token (`AuthMethod::BearerToken`, gồm cả `DesignWrite` lẫn `LegacyAdmin` qua HTTP/MCP [`tools_design.rs#L366`](../../cms/crates/opendash-server/src/routes/mcp_http/tools_design.rs#L366)) nếu mang theo các trường quản trị đó sẽ bị chặn bởi `BlueprintApplyError::Forbidden` (`403` trên HTTP / `err_text` trên MCP), chỉ được phép dùng `commerce.products`. Khi `commerce.enabled == true` qua kênh hợp lệ, gọi `provisioning::toggle_commerce_in_tx` trong cùng `BEGIN IMMEDIATE` **trước** `terms`, `entries` và `commerce.products`; giữ rõ giới hạn [`storage/blueprint/media.rs#L108-L127`](../../cms/crates/opendash-server/src/storage/blueprint/media.rs#L108-L127) (`$media:<key>` chỉ dùng cho CLI `--assets-dir`, HTTP/MCP truyền trực tiếp media SHA-256 ID) và kiểm đủ trong `validate_dry_run_placeholders` + `check_create_only_conflicts_in_conn` + `media_refs` / FTS5 / permalink sync.

---

## Alternatives Considered

| Chủ đề | Phương án đã cân nhắc | Lựa chọn chốt & Lý do |
| :--- | :--- | :--- |
| **Lưu trữ tệp Sản phẩm Số** | (A) Đẩy chung vào `media_assets` & `uploads/media`.<br>(B) Thư mục riêng ngoài `uploads/media`.<br>(C) **Metadata + SQLite Sidecar BLOB (`<= 8 MiB`/file, `<= 256 MiB`/site) + Gated `external_url`.** | **Chọn (C).** Tôn trọng toàn vẹn `uploads/media` khi backup/restore; nằm tự động trong `.odbackup.age` qua `VACUUM INTO` mà vẫn giữ kích thước DB an toàn dưới `1 GiB` và thời gian khóa `ExclusiveOpsContext` < 120s. |
| **Giao thức tải sản phẩm số** | (A) Mutate `download_count` trực tiếp trên `GET /downloads/{id}`.<br>(B) **Trang claim tĩnh `GET /downloads/claim` + hành động tải `POST /api/public/commerce/downloads/{grant_id}`.** | **Chọn (B).** Chặn triệt để scanner email/prefetcher làm cháy lượt tải, chặn cross-site `SameSite=Lax` rút cạn quota, tách biệt luồng binary (`HostBytes` giống `media_upload`) mà không phải bật thêm feature `multipart` vào `axum`. |
| **Sổ địa chỉ Khách mua** | (A) Bảng SQL `customer_addresses` mới.<br>(B) **Mảng JSON có validate trong `customers.meta_json["commerce_addresses"]` (`<= 12 KiB`) + khóa ghi `BEGIN IMMEDIATE`.** | **Chọn (B).** Tái sử dụng schema `0076`, giảm schema object tiêu tốn, khóa key khỏi `PATCH /api/customer/me` để tránh ghi đè thiếu kiểm chuẩn. |
| **Hoàn kho từng dòng khi hoàn tiền** | (A) Chỉ ghi event JSON hoặc đọc `LIMIT 1` trên `commerce_inventory_ledger`.<br>(B) **Thêm cột `restocked_qty` + `requires_shipping_snapshot` bằng `ALTER TABLE` trên `commerce_order_items`.** | **Chọn (B).** Tiêu tốn `0` schema object, phân biệt chính xác từng dòng dù cùng `variant_id`, tránh xung đột giữa hoàn kho khi hoàn tiền một phần và hoàn kho khi hủy/trả hàng. |
| **Template `/product-category/*`** | (A) Sửa `archive.html` hoặc dựa vào `fallback_html` vốn bị `ActiveTheme` bỏ qua.<br>(B) **Mở rộng `public_context`/`cache` cho tham số shop & bypass `archive`/`index` sang `taxonomy-product.html` khi theme chưa có template sản phẩm.** | **Chọn (B).** Giữ trọn tương thích `od_query_page` khi theme chủ động viết `taxonomy-product_cat*` / `commerce/taxonomy-product.html`, đồng thời hiển thị đúng shop layout khi theme chỉ có `archive.html` blog. |

---

## Non-Functional Requirements

- **Hiệu năng, Backup & Đường nóng Kho:** Overview/Ledger chạy qua SQL có index; chỉnh nhanh giá/kho & điều chỉnh tồn kho không chạm `content_entries` hay `SiteCacheEpoch`; tổng `inline_blob` `<= 256 MiB` + semaphore giới hạn luồng đọc BLOB đồng thời.
- **Bảo mật Tải tệp, Phiên Khách & Print:** Zero plaintext `email_token` trong DB (`email_token_hash` SHA-256 + `ConstantTimeEq`); `customer_logout` xóa cả `od_receipt`; mọi route `/api/public/commerce/*` ghi đều qua `admit_public_commerce_mutation` + `x-customer-csrf` (nếu dùng session khách) và nằm trong `PUBLIC_COMMERCE_MUTATIONS`; tải BLOB gắn `Content-Security-Policy: default-src 'none'; sandbox` & `nosniff`; bản in gắn `script-src 'none'; object-src 'none'; frame-ancestors 'none'` và ẩn `internal_note`.
- **An toàn CSV & Quyền hạn:** Export CSV phân trang ngắn `64` dòng/lượt + `escape_csv_formula_cell`; Import CSV JSON `<= 4 MiB` (`5 MiB` body limit) + parser streaming `<= 2,000` dòng; `/api/v1/commerce/products*` dùng `12 MiB` body limit & `ContentPublish` gate; `SiteBlueprintV1.commerce` quản trị khóa mọi Bearer token (`forbid_bearer_token` + `BlueprintApplyError::Forbidden`).
- **Ngân sách Schema, i18n & LOC:** `0079_commerce_phase2.sql` thêm `+7` objects (`447 -> 454 / 1,024`, `budget_tests.rs` thêm `79`); `0` dependency Cargo/npm mới; mọi file mới `<= 600` LOC (tách submodule tránh vượt ngưỡng ở `products.rs`, `storefront.rs`, `orders.rs`, `checkout.rs`, `smtp/service.rs`, `blueprint/mod.rs`, `commerce.ts`, `AdminShellMenu.tsx`), đăng ký đủ error codes vào `cms/l10n/{error_codes.json, opendash.pot, vi.po}`.

---

## Detailed Implementation Plan

### Target Files to Create/Modify

| File Path | Action | Slice | LOC Strategy (`<= 600`) & Purpose |
| :--- | :--- | :--- | :--- |
| `cms/migrations/0079_commerce_phase2.sql` | Create | S01 | Bảng `commerce_digital_files`, `commerce_digital_blobs`, `commerce_download_grants` (`+7` objects -> `454 / 1,024`) + `ALTER TABLE commerce_order_items` (`requires_shipping_snapshot`, `restocked_qty`). |
| `cms/crates/opendash-core/src/commerce/{mod.rs,csv.rs,order_rules.rs,validation.rs}` | Create/Modify | S01 | Streaming UTF-8 product CSV parser/validator, `SavedCustomerAddressInput`, `PartiallyRefunded -> PartiallyRefunded`, `external_url` strict HTTPS validator (`<= 450` LOC/file). |
| `cms/crates/opendash-server/src/storage/commerce/{mod.rs,downloads.rs,inventory.rs,orders.rs,order_ops.rs,order_types.rs,order_queries.rs,checkout.rs,products.rs,provisioning.rs}` | Create/Modify | S01 | Digital files/grants CRUD & post-paid auto-delivery shared với `checkout.rs` (0-total), `adjust_variant_stock`, cumulative refunds + `restocked_qty`, `actor_label` ledger sync (`commit_composite_entry_save.rs`), `purge_commerce_data`, keeping every file `<= 580` LOC. |
| `cms/crates/opendash-server/src/storage/entries/body_and_refs/commit_composite_entry_save.rs`, `cms/crates/opendash-server/src/storage/restore/budget_tests.rs`, `cms/crates/opendash-server/src/storage/customers.rs`, `cms/crates/opendash-server/src/routes/customer_auth.rs` | Modify | S01 | Thread `actor_label` vào `upsert_product_commerce_in_tx`; thêm `79` vào `budget_tests.rs`; `customers.rs` `BEGIN IMMEDIATE` & khóa `commerce_addresses` ở `customer_patch_me`; `customer_logout` xóa `od_receipt`. |
| `cms/crates/opendash-server/src/routes/commerce/{mod.rs,admin_downloads.rs,public_downloads.rs,rate_limit.rs}`, `cms/scripts/check-standards.py` | Create/Modify | S01 | Route upload `8 MiB` `DefaultBodyLimit` (`HostBytes`), `POST /api/public/commerce/downloads/{grant_id}` (`admit_public_commerce_mutation` + `x-customer-csrf` + `404/403/410` + CSP sandbox), cập nhật `PUBLIC_COMMERCE_MUTATIONS` & `check-standards.py --self-test`. |
| `cms/crates/opendash-server/src/storage/commerce/{mod.rs,account.rs}`, `cms/crates/opendash-server/src/routes/commerce/{mod.rs,public_account.rs,storefront_context.rs,public_storefront.rs}`, `cms/crates/opendash-server/src/content_render/document_compose.rs`, `cms/crates/opendash-server/src/builtin_themes/{commerce/{mod.rs,account.html,account-orders.html,download-claim.html,checkout.html},opendash-commerce.js}`, `cms/scripts/check-standards.py` | Create/Modify | S02 | `/account`, `/account/orders`, `/downloads/claim` (`private, no-store`, `Vary: Cookie`, `noindex`, `no-referrer`), `data-od-account-page` trong `document_compose.rs`, `account.rs` + `/api/public/commerce/account/*` (`CustomerOrder*Dto`, `SavedCustomerAddress` + `admit_public_commerce_mutation` + `x-customer-csrf`), `/api/customer/me` bootstrap & prefill checkout (`<= 480` LOC/file). |
| `cms/crates/opendash-server/src/{public_context.rs,cache.rs}`, `cms/crates/opendash-server/src/routes/{seo.rs,public_content/{pages_and_render.rs,taxonomy_render.rs,types.rs,assets_and_sitemap/render_entry_response_with_cache.rs}}`, `cms/crates/opendash-server/src/content_render/page_render.rs`, `cms/crates/opendash-server/src/builtin_themes/commerce/{mod.rs,taxonomy-product.html}` | Modify/Create | S03 | Phân giải shop taxonomy (`sort`/`min_price`/`max_price`/`in_stock`), giữ filter khi redirect/cache, bypass generic `archive`/`index` sang `taxonomy-product.html` nếu chưa có template shop, truyền `&related_products` vào `render_default_single_product_section` (`<= 580` LOC/file). |
| `cms/crates/opendash-server/src/builtin_blocks/related-products/block.json`, `cms/crates/opendash-server/src/storage/{page/{types.rs,read.rs},builder/context_and_lists/{builderrendercontext.rs,render_entry_builder_preview.rs},overrides/{public_render.rs,template_preview_data.rs},public_content/entry_builder_body.rs,commerce/{storefront.rs,storefront_hydration.rs,related.rs}}`, `cms/crates/opendash-server/src/page/blocks_commerce.rs` | Create/Modify | S03 | Đăng ký `core/related-products` (`ProviderInactive` gating, valid `allowed_contexts`), truyền `current_entry_id` nạp `related_products` kể cả builder preview và render block, lọc `in_stock` & CTE đệ quy `product_cat` trong `related.rs`. |
| `cms/crates/opendash-server/src/storage/commerce/{analytics.rs,customers_admin.rs,product_ops.rs,order_ops.rs,order_print.rs,csv_io.rs}`, `cms/crates/opendash-server/src/smtp/commerce_mail.rs`, `cms/crates/opendash-server/src/smtp/mod.rs`, `cms/crates/opendash-server/src/routes/commerce/{mod.rs,admin_analytics.rs,admin_products.rs,admin_orders.rs,admin_csv.rs}` | Create/Modify | S03 | Overview SQL (per-order net revenue), customers stats, product filters/bulk/quick-edit (`vN` CAS, `1 MiB` body limit), shipping edit, resend email (`smtp/commerce_mail.rs`), HTML in ấn CSP chặt, CSV export/import (`DefaultBodyLimit` `5 MiB`, `escape_csv_formula_cell`). |
| `cms/crates/opendash-core/src/{blueprint/mod.rs,schemas.rs}`, `cms/crates/opendash-server/src/storage/{blueprint/{mod.rs,commerce.rs},commerce/provisioning.rs}` | Create/Modify | S04 | `SiteBlueprintV1.commerce`, `BlueprintApplyError::Forbidden`, `toggle_commerce_in_tx`, `dry_run` placeholder/conflict check, CLI `--assets-dir` parity, `schemas.rs` OpenAPI/AI docs + test (`<= 590` LOC/file). |
| `cms/crates/opendash-server/src/routes/{operations/blueprint.rs,api_v1/{mod.rs,openapi.rs,commerce.rs},mcp_http/{dispatch.rs,tools_design.rs,tools_commerce.rs}}`, `cms/crates/opendash-server/src/mcp/tools.rs` | Create/Modify | S04 | Agent REST API v1 Commerce (`MAX_CONTENT_ENTRY_JSON_BYTES`, `ContentPublish` gate, `ETag` `content_entries.version`, `OpenAPI 3.1`, `"commerce"` đứng đầu `record_bearer_audit`), khóa Bearer trên `blueprint.commerce` admin fields (`tools_design.rs` + `operations/blueprint.rs`), HTTP MCP `opendash://commerce/overview` + tools. |
| `cms/admin/src/api/{commerce.ts,commercePhase2.ts}`, `cms/admin/src/shell/{router.ts,AdminShellMenu.tsx,CommerceOutlet.tsx}`, `cms/admin/src/features/editor/SingleEditWorkspace.tsx`, `cms/admin/src/features/commerce/*`, `cms/admin/scripts/test-admin-navigation.mjs`, `cms/l10n/{error_codes.json,opendash.pot,vi.po}` | Create/Modify | S05 | Màn hình Overview (SVG chart), Inventory Ledger, Customers (+ modal detail), Digital Downloads (`entryId` từ `SingleEditWorkspace.tsx`), Bulk/Quick Catalog, Deep Order Ops + Print, chuẩn Style A `#693`, RBAC `customers`, nav tests & l10n (`<= 580` LOC/new file). |
| `cms/crates/opendash-server/tests/{commerce.rs,commerce/*}`, `cms/scripts/commerce_core_e2e.py`, `docs/{product/PRODUCT_REQUIREMENTS.md,contracts/M8_WRITER_INVENTORY.md}` | Create/Modify | S06 | Rust integration tests + Chrome Playwright E2E đầy đủ Phase 2 & đồng bộ hợp đồng sản phẩm/writer sau khi code xong. |

---

### Slice S01 — Migration `0079`, Digital Goods (`<= 8 MiB` BLOB + Claim/POST Download) & Cumulative Refund/Restock
- **Dependencies:** Phase 1 complete (`0078_commerce_core.sql`).
- **File Ownership:**
  - `cms/migrations/0079_commerce_phase2.sql`
  - `cms/crates/opendash-core/src/commerce/{mod.rs, csv.rs, order_rules.rs, validation.rs}`
  - `cms/crates/opendash-server/src/storage/commerce/{mod.rs, downloads.rs, inventory.rs, orders.rs, order_ops.rs, order_types.rs, order_queries.rs, checkout.rs, products.rs, provisioning.rs}`
  - `cms/crates/opendash-server/src/storage/entries/body_and_refs/commit_composite_entry_save.rs`
  - `cms/crates/opendash-server/src/storage/restore/budget_tests.rs`, `cms/crates/opendash-server/src/storage/customers.rs`
  - `cms/crates/opendash-server/src/routes/customer_auth.rs`, `cms/crates/opendash-server/src/routes/commerce/{mod.rs, admin_downloads.rs, public_downloads.rs, rate_limit.rs}`
  - `cms/scripts/check-standards.py`
- **Acceptance Criteria:**
  1. `0079_commerce_phase2.sql` áp dụng sạch (`compiled_schema_budget` `454 / 1,024` gồm 2 cột `ALTER TABLE commerce_order_items`); `purge_commerce_data` và `sanitize_restored_commerce_in_conn` dọn sạch bảng/email token khi purge hoặc restore; `budget_tests.rs` kiểm đủ tới `79`.
  2. Admin upload nhị phân (`HostBytes`, `DefaultBodyLimit` `8 MiB + 64 KiB`, trần site `256 MiB`) và `external_url` (`https://`, chặn loopback/private IP/userinfo) hoạt động; cả `MarkPaid` lẫn checkout 0 đồng phát hành grant, tự chuyển đơn thuần số (`requires_shipping_snapshot == 0`) sang `delivered`, và thu hồi grant trên `Refunded`/`Cancelled`/`Returned`.
  3. `POST /api/public/commerce/downloads/{grant_id}` qua `admit_public_commerce_mutation` + `x-customer-csrf` (khi auth bằng `od_customer_session`), kiểm file tồn tại trước khi tăng `download_count` (`410` nếu mất), trả header CSP sandbox + RFC 5987 + `nosniff`, và `customer_logout` xóa `od_receipt`. Hoàn tiền lũy kế (`PartiallyRefunded -> PartiallyRefunded | Refunded`) và hoàn kho theo `order_item_id.restocked_qty` tính chính xác không hoàn lặp; `upsert_product_commerce_in_tx` nhận `actor_label` đồng bộ `admin_adjustment`; `check-standards.py` (kèm `--self-test`) xanh.
- **Rollback:** Revert commit `S01` và xóa `0079_commerce_phase2.sql` trước khi merge.

### Slice S02 — Storefront Customer Accounts (`/account`, `/account/orders`, `/downloads/claim`), Saved Addresses & Checkout Prefill
- **Dependencies:** `S01`.
- **File Ownership:**
  - `cms/crates/opendash-server/src/storage/commerce/{mod.rs, account.rs}`
  - `cms/crates/opendash-server/src/routes/commerce/{mod.rs, public_account.rs, storefront_context.rs, public_storefront.rs}`
  - `cms/crates/opendash-server/src/content_render/document_compose.rs`
  - `cms/crates/opendash-server/src/builtin_themes/{commerce/{mod.rs, account.html, account-orders.html, download-claim.html, checkout.html}, opendash-commerce.js}`
  - `cms/scripts/check-standards.py`
- **Acceptance Criteria:**
  1. `/account`, `/account/orders`, `/downloads/claim` (cả bản địa hóa) được bảo vệ bởi `is_active_commerce_storefront_path`, gắn đủ 4 header (`Cache-Control: private, no-store`, `Vary: Cookie`, `X-Robots-Tag: noindex, nofollow`, `Referrer-Policy: no-referrer`), không bao giờ ghi DB trên `GET /downloads/claim`, và nạp `/assets/opendash-commerce.js` qua marker `data-od-account-page`.
  2. Khách gọi `/api/customer/*` + `GET /api/customer/me` lấy `x-customer-csrf`, chỉ xem được đơn `customer_id` của chính mình (`404` khi IDOR), tải file số qua `POST /downloads/{grant_id}`, lưu tối đa 10 địa chỉ qua `PUT /api/public/commerce/account/addresses` (chặn ghi đè ở `PATCH /api/customer/me`, `customers.rs` dùng `BEGIN IMMEDIATE`, `check-standards.py` xanh), và tự điền sẵn `/checkout`.
- **Rollback:** Revert commit `S02`.

### Slice S03 — Shop Taxonomy Templates, `core/related-products`, Analytics, Inventory Ledger, Order Ops & CSV
- **Dependencies:** `S01`, `S02`.
- **File Ownership:**
  - `cms/crates/opendash-server/src/{public_context.rs, cache.rs}`
  - `cms/crates/opendash-server/src/routes/{seo.rs, public_content/{pages_and_render.rs, taxonomy_render.rs, types.rs, assets_and_sitemap/render_entry_response_with_cache.rs}}`
  - `cms/crates/opendash-server/src/content_render/page_render.rs`
  - `cms/crates/opendash-server/src/builtin_themes/commerce/{mod.rs, taxonomy-product.html}`
  - `cms/crates/opendash-server/src/builtin_blocks/related-products/block.json`
  - `cms/crates/opendash-server/src/storage/{page/{types.rs, read.rs}, builder/context_and_lists/{builderrendercontext.rs, render_entry_builder_preview.rs}, overrides/{public_render.rs, template_preview_data.rs}, public_content/entry_builder_body.rs, commerce/{storefront.rs, storefront_hydration.rs, related.rs, analytics.rs, customers_admin.rs, product_ops.rs, order_ops.rs, order_print.rs, csv_io.rs}}`
  - `cms/crates/opendash-server/src/page/blocks_commerce.rs`, `cms/crates/opendash-server/src/smtp/{mod.rs, commerce_mail.rs}`
  - `cms/crates/opendash-server/src/routes/commerce/{mod.rs, admin_analytics.rs, admin_products.rs, admin_orders.rs, admin_csv.rs}`
- **Acceptance Criteria:**
  1. `/product-category/*` & `/product-tag/*` giữ tham số `sort`/`min_price`/`max_price`/`in_stock` qua redirect & cache key, lọc CTE đệ quy danh mục con, bypass template blog `archive.html`/`index.html` để render `taxonomy-product.html` trừ phi có template sản phẩm tường minh; `core/related-products` hoạt động với `current_entry_id` cả trong Builder lẫn Classic `render_default_single_product_section`.
  2. Overview SQL tính đúng doanh thu thuần theo từng đơn; Inventory Ledger + `quick-edit` dùng `If-Match: "vN"`, không chạm `content_entries`; shipping edit, resend email (`smtp/commerce_mail.rs`), bản in CSP `script-src 'none'` ẩn `internal_note`, CSV export/import (`5 MiB` body limit, `escape_csv_formula_cell`, atomic `dry_run`/`upsert`) đều đạt `<= 600` LOC/file và `check-standards.py`.
- **Rollback:** Revert commit `S03`.

### Slice S04 — REST API v1, MCP Tools & `SiteBlueprintV1` Commerce Extension
- **Dependencies:** `S01`–`S03`.
- **File Ownership:**
  - `cms/crates/opendash-core/src/{blueprint/mod.rs, schemas.rs}`
  - `cms/crates/opendash-server/src/storage/{blueprint/{mod.rs, commerce.rs}, commerce/provisioning.rs}`
  - `cms/crates/opendash-server/src/routes/{operations/blueprint.rs, api_v1/{mod.rs, openapi.rs, commerce.rs}, mcp_http/{dispatch.rs, tools_design.rs, tools_commerce.rs}}`
  - `cms/crates/opendash-server/src/mcp/tools.rs`
- **Acceptance Criteria:**
  1. `/api/v1/commerce/*` áp `DefaultBodyLimit` `12 MiB` cho `/commerce/products*`, kiểm đúng scope (`SiteRead`/`ContentRead`/`ContentWrite` và `ContentPublish` khi publish — kể cả MCP `commerce_upsert_product`), `ETag` `content_entries.version`, ghi audit `"commerce"` đầu danh sách `record_bearer_audit`, đồng bộ OpenAPI 3.1; HTTP MCP cung cấp `opendash://commerce/overview` & 4 tools.
  2. `SiteBlueprintV1.commerce` khóa mọi Bearer token trên `enabled`/`settings`/`discounts`/`shipping_zones` (`BlueprintApplyError::Forbidden` → `403` / MCP `err_text`, chỉ cho Admin Cookie / CLI), dùng `toggle_commerce_in_tx` trước bước nạp product khi được phép, kiểm đủ trong `dry_run`, ghi rõ quy tắc `--assets-dir`, và giữ tương thích ngược blueprint cũ + pass `schemas.rs` tests.
- **Rollback:** Revert commit `S04`.

### Slice S05 — Admin UI Phase 2 Screens, Full `#693` Style A Polish, Navigation & Localization
- **Dependencies:** `S01`–`S04`.
- **File Ownership:**
  - `cms/admin/src/api/{commerce.ts, commercePhase2.ts}`
  - `cms/admin/src/shell/{router.ts, AdminShellMenu.tsx, CommerceOutlet.tsx}`
  - `cms/admin/src/features/editor/SingleEditWorkspace.tsx`
  - `cms/admin/src/features/commerce/{CommerceOverviewPage.tsx, CommerceInventoryPage.tsx, CommerceCustomersPage.tsx, ProductDigitalDownloadsSection.tsx, CommerceProductsPage.tsx, CommerceOrdersPage.tsx, CommerceOrderDetailPage.tsx, CommerceDiscountsPage.tsx, CommerceSettingsPage.tsx, CommerceToggleCard.tsx, ProductCommerceCard.tsx, VariantMatrixEditor.tsx}`
  - `cms/admin/scripts/test-admin-navigation.mjs`
  - `cms/l10n/{error_codes.json, opendash.pot, vi.po}`
- **Acceptance Criteria:**
  1. Toàn bộ màn hình Commerce (Overview SVG, Products bulk/filter/quick-edit/CSV, Inventory Ledger, Customers + modal detail, Digital Downloads qua `entryId`, Orders partial refund/restock/shipping edit/resend/print, Settings/Discounts) hoàn thiện theo chuẩn Style A `#693`, Mobile `390×844` không tràn ngang, RBAC khóa `customers`/`discounts`/`settings` với Editor.
  2. `test-admin-navigation.mjs`, `typecheck`, `npm run build`, `check-i18n.mjs --strict`, và `test-i18n-completeness.mjs` đều xanh với `0` lỗi và mọi file mới `<= 600` LOC (`SingleEditWorkspace.tsx <= 1354`).
- **Rollback:** Revert commit `S05`.

### Slice S06 — Comprehensive Rust Tests, Chrome Playwright Phase 2 E2E & Full Tier 1 Verification
- **Dependencies:** `S01`–`S05`.
- **File Ownership:**
  - `cms/crates/opendash-server/tests/{commerce.rs, commerce/*}`
  - `cms/scripts/commerce_core_e2e.py`
  - `docs/{product/PRODUCT_REQUIREMENTS.md, contracts/M8_WRITER_INVENTORY.md}`
- **Acceptance Criteria:**
  1. Rust integration tests bao phủ digital blob backup/restore survival, `POST /downloads/{grant_id}` race/headers/XSS/`410` không trừ lượt/CSP, `/api/customer/*` + `/account` IDOR, `PUT /account/addresses` Strict Origin + CSRF, hoàn tiền lũy kế + `restocked_qty`, shop taxonomy `parse_query`/cache/bypass `archive.html`, `core/related-products`, CSV streaming & formula escape, REST v1 `ContentPublish` + Blueprint `DesignWrite` rejection.
  2. Chrome Playwright `cms/scripts/commerce_core_e2e.py` chạy xanh đầy đủ luồng Phase 1 + Phase 2 trên cổng động & site root tạm; trọn Tầng 1 (`run-tests.py --changed`, static checks, Admin checks, `compiled_schema_budget`) và `/egm-drift-report` đạt `0` Blocker.
- **Rollback:** Revert `S06` tests/docs.

---

### Verification Plan

Tuân thủ quy trình kiểm chứng 3 Tầng trong [`AGENTS.md`](../../AGENTS.md):

- **Tầng 0 (sau mỗi Slice trung gian `S01`..`S05`):**
  ```bash
  python3 cms/scripts/run-tests.py --check
  npm --prefix cms/admin run typecheck   # từ S05 khi sửa cms/admin/
  ```
- **Tầng 1 (một đợt khi hoàn tất `S06`, trước Bước 6 báo cáo Owner):**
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
- **Chrome Playwright E2E:** `python3 cms/scripts/commerce_core_e2e.py` (chạy trên cổng động & site root tạm cô lập).
- **Tầng 2 (theo đợt gom tính năng / trước release):** `python3 cms/scripts/run-tests.py --group all --release`.
