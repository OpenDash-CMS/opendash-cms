# OpenDash Commerce Core — Bidirectional Plugin Gateway ABI, VietQR Webhook Add-on, Product Reviews, Storefront Starter Theme & Skills V3 (Phase 3)

- **Status:** Implemented
- **Approved By:** Owner
- **Approval Evidence:** Owner confirmed approval in chat on 2026-12-06 ("duyệt, mình thấy bản 0.2.0 trên local build rồi, đang chạy trên github").
- **Goldfish Review:** 4-agent Goldfish swarm (`egm-design`, `egm-codebase-details`, `egm-implementation-readiness`, `egm-structural`) · Rounds 1–2 completed & all findings resolved (`2026-12-06`; see [goldfish_review_report.md](reviews/opendash-commerce-phase3/goldfish_review_report.md))
- **Date:** 2026-12-06
- **Author:** Orion / Elephant
- **Parent Specs:** [opendash-commerce-core.md](opendash-commerce-core.md) (Phase 1) & [opendash-commerce-phase2.md](opendash-commerce-phase2.md) (Phase 2) on `feat/opendash-commerce-core` ([PR #698](https://github.com/thientran2359/opendash-cms/pull/698))
- **Reserved Migrations (Post-`v0.2.0` Sequential Alignment):**
  - `0078_commerce_core.sql` → `0081_commerce_core.sql` (`+38` `sqlite_schema` objects: 14 tables, 7 `UNIQUE` autoindexes, 17 explicit indexes) *(renumbered in `S00` immediately after `main`'s `0080_auth_email_sessions_reset_2fa.sql`, or `max(main) + 1` if `v0.2.0` adds more)*
  - `0079_commerce_phase2.sql` → `0082_commerce_phase2.sql` (`+7` `sqlite_schema` objects: 3 tables, 2 `UNIQUE` autoindexes, 2 explicit indexes, plus 2 `ALTER TABLE` columns)
  - **New Phase 3 Migration:** `0083_commerce_phase3.sql` (`+3` net `sqlite_schema` objects: `1` table `commerce_product_reviews` + `2` explicit indexes; `0` `UNIQUE` autoindexes) → total compiled schema count **`468 / 1,024` (`45.7%`)**, safely below the `768` (`75%`) warning budget (`main` `0001..0080` = `420` objects + `38` + `7` + `3` = `468`)
- **New Dependencies:** `0` (zero new Cargo crates or npm packages)
- **Feature Branch:** `feat/opendash-commerce-core`
- **Related Contracts:** [PRODUCT_REQUIREMENTS.md](../product/PRODUCT_REQUIREMENTS.md), [CORE_FOUNDATION.md](../contracts/CORE_FOUNDATION.md), [PLUGIN_ABI.md](../contracts/PLUGIN_ABI.md), [M8_WRITER_INVENTORY.md](../contracts/M8_WRITER_INVENTORY.md), [ADMIN_UI_STYLE_A.md](../contracts/ADMIN_UI_STYLE_A.md)

---

## Overview

Phase 1 ([opendash-commerce-core.md](opendash-commerce-core.md)) và Phase 2 ([opendash-commerce-phase2.md](opendash-commerce-phase2.md)) đã hoàn thiện lõi giao dịch nội tại, tài khoản khách mua `/account`, sản phẩm số riêng tư, hoàn tiền/hoàn kho, biểu đồ `#/commerce/overview`, CSV/REST v1/MCP/Blueprint và 100% Admin UI Style A trên nhánh `feat/opendash-commerce-core`.

Đặc tả **Phase 3** hoàn tất trọn vẹn **6 Slice (`S00`–`S05`)** ngay trên worktree `feat/opendash-commerce-core` để bản phát hành E-Commerce kế tiếp bản `v0.2.0` của Core CMS đạt trạng thái **trọn vẹn sản phẩm, kiểm chứng & hệ sinh thái**:

1. **Slice S00 — Đồng bộ Cấu trúc 7-Crate hậu `v0.2.0` & Tịnh tiến Migration (`0081`–`0082`):** Hợp nhất `origin/main` (`v0.2.0`, gồm PR `#705` Builder V2 `59` blocks, `#706` Skills V3, `#707` Auth 2FA `0080`, `#708`/`#710` Cloud Library, `#709`/`#711` 7-crate split `opendash-migrations` / `opendash-embedded-assets` / `opendash-template-sec` / `opendash-engine` / `opendash-server`), dời `0078`/`0079` sang `0081`/`0082` nối tiếp sau `0080` để nâng cấp & khôi phục `.odbackup.age` từ `v0.2.0` tương thích 100%, đồng bộ `package_limits.rs` + `auto_discover.rs` (`templates/commerce/*.html`) và định tuyến toàn bộ Commerce vào đúng 7 crates (`65` embedded core blocks tại `S00`).
2. **Slice S01 — Cầu nối Plugin Thương mại 2 Chiều (`od.commerce.*` Host ABI) & `filter:commerce/checkout_redirect`:** Mở khóa plugin cổng thanh toán & hãng vận chuyển (VNPay, MoMo, PayOS, SePay, Stripe, GHN/GHTK) gọi ngược an toàn vào lõi đơn hàng trong `BEGIN IMMEDIATE` qua `HostReadExtras` (xác nhận đã thanh toán kiểm khớp số tiền nguyên tử + idempotent qua `UNIQUE (gateway_id, external_tx_id)` + chặn đơn đã hủy/hoàn trả + tự mở khóa file số + email + hook `commerce/order_paid` giữ trần độ sâu `<= 4`, cập nhật vận đơn, ghi chú đơn) và chuyển hướng khách ra cổng thanh toán ngoài qua URL `https://` / đường dẫn nội bộ hợp lệ.
3. **Slice S02 — Plugin Mẫu Đối soát VietQR Tự động (`vietqr-webhook-plugin`):** Add-on JavaScript zero-build schema 4 nhận webhook biến động số dư có chữ ký HMAC-SHA256 (`env.payload.signature_headers` + `env.payload.raw_body`), chống xử lý trùng trên `status = 'paid'` trong `od.db` cô lập, tách mã đơn có biên ranh giới từ nội dung chuyển khoản và gọi `od.commerce.markOrderPaid(...)` để tự động xác nhận thanh toán & giao sản phẩm số tức thì.
4. **Slice S03 — Đánh giá & Xếp hạng sao Sản phẩm (`commerce_product_reviews`, `0083`):** Cho phép gửi đánh giá 1–5 sao trên sản phẩm đã xuất bản, chỉ cấp nhãn **Đã mua hàng (`verified_purchase`)** dựa trên bằng chứng xác thực (`od_customer_session` hoặc `od_receipt` / `order_number + lookup_token`, tuyệt đối không dựa vào email khách vãng lai chưa xác thực), duyệt/trả lời/xóa theo chuẩn Style A tại `#/commerce/reviews`, xuất block Studio `core/product-reviews` (`65 -> 66` Core Blocks), helper `od_product_reviews`, và bổ sung `AggregateRating` + `Review` rút gọn an toàn dưới trần `16 KiB` vào JSON-LD `schema.org/Product`.
5. **Slice S04 — Theme Cửa hàng Mẫu (`opendash-storefront-theme`), Demo Store Blueprint & Cập nhật Bộ Skills V3:** Đóng gói theme bán hàng mẫu chuẩn Theme Format V1 + Token-First V2 kèm trọn bộ `templates/commerce/*.html`, Demo Blueprint 1-click tuân thủ đúng schema `BlueprintCommerceSpec`, và cập nhật đồng bộ 4 skills `.agents/skills/opendash-*` + `cms/packages/opendash-theme-kit` (cập nhật `BUILTIN_CORE_BLOCKS = 66`, `PERMISSION_KEYS = 27`, `templates/commerce/*.html` và `sync_contract_check.py`).
6. **Slice S05 — Rust Integration Tests, Chrome Playwright E2E, Hợp đồng & Kiểm chứng Tầng 1/2:** Kiểm chứng nâng cấp/restore `0080 -> 0083`, `od.commerce.*` webhook replay/conflict/Safe Mode, `checkout_redirect` HTTPS/anti-open-redirect, đánh giá + `verified_purchase` + JSON-LD + `opendash-storefront-theme`, đồng bộ [PRODUCT_REQUIREMENTS.md](../product/PRODUCT_REQUIREMENTS.md) / [M8_WRITER_INVENTORY.md](../contracts/M8_WRITER_INVENTORY.md) / [PLUGIN_ABI.md](../contracts/PLUGIN_ABI.md), chạy trọn Tầng 1 (`run-tests.py --changed --runner nextest`), Playwright `commerce_core_e2e.py` và `/egm-drift-report`.

---

## The Problem

Qua kiểm tra trực tiếp mã nguồn trên `feat/opendash-commerce-core` và `main`:

1. **Cầu nối Plugin mới đi 1 chiều & `HostReadExtras` còn thiếu ngữ cảnh runtime:** `routes/commerce/public_checkout.rs` đã bắn hook `commerce/order_{created,paid,fulfilled,cancelled}` và áp dụng filter `filter:commerce/{shipping_rates,payment_methods}`, nhưng [permissions.rs](../../cms/crates/opendash-core/src/plugin/permissions.rs#L61-L112), `HostReadRequest`/`HostOperationRequest`, và [opendash.d.ts](../../cms/sdk/js/opendash.d.ts#L607) mới có `od.customer.*` mà **chưa có `od.commerce.*`**. Trên `main`, `plugin/host_ops/policy.rs` đã chạm `588/600` LOC (chỉ còn 12 dòng trước trần ratchet `check-standards.py`), `HostReadExtras` trong `plugin/runtime/store_limits/types.rs` chưa mang `RecoveryState` hay `public_origin`, và `HookDispatcher::spawn_commerce_custom_hook` đang hardcode `caller_depth = 0` nên có nguy cơ vượt ngưỡng đệ quy `MAX_CUSTOM_HOOK_DEPTH = 4` nếu gọi ngược từ hook `commerce/order_*`.
2. **Thanh toán VietQR còn chờ Admin bấm tay & chưa có `filter:commerce/checkout_redirect`:** `public_checkout.rs` đã trả trường `redirect_url` trong `CheckoutExecutionOutcome::Created` và `opendash-commerce.js` đã xử lý `window.location.assign`, nhưng chưa có filter `filter:commerce/checkout_redirect` (với ngân sách thời gian đủ cho HTTPS call ngoài, xử lý `Replayed` idempotent và validator chống open-redirect), cũng chưa có plugin mẫu nhận webhook đối soát VietQR.
3. **Thiếu tương tác đánh giá & dữ liệu sao Rich Results cho SEO:** `storage/commerce/storefront_hydration.rs` (`build_product_json_ld`) mới sinh `Offer`/`AggregateOffer`, chưa có hệ thống đánh giá 1–5 sao, rào chống giả mạo email người mua, giới hạn chống spam bền vững trong SQLite và cơ chế giữ tổng JSON-LD trong ngưỡng `MAX_JSON_LD_TOTAL_BYTES = 16 KiB` (`seo.rs`).
4. **Hệ sinh thái Theme & Skills chưa phủ Commerce + độ lệch script kiểm chất lượng:** Trên `main`, `check_theme_quality.py` hiện mới liệt kê `54` blocks trong `BUILTIN_CORE_BLOCKS` và từ chối mọi tệp `templates/` ngoài `templates/plugins/<id>/*.html`; `check_plugin_quality.py` và `plugin-manifest-and-packaging.md` đang khóa cứng `25` khóa `PluginPermissions`; `check-i18n-inventory.json` kiểm chặt mọi example package trong `cms/examples/`.
5. **Độ lệch kiến trúc 7 crates & số Migration khi đồng bộ `main` (`v0.2.0`):** Sau `#711`, `storage/`, `plugin/host_ops/`, `page/`, `smtp/`, `hooks/`, `theme/package_limits.rs`, `theme/auto_discover.rs` nằm trong `opendash-engine`, tài sản nhúng nằm ở `opendash-embedded-assets`, và `0080_auth_email_sessions_reset_2fa.sql` (`+11` objects → `420`) đã chiếm chỉ số `0080`. Vì `storage/restore.rs` đối chiếu `_sqlx_migrations` theo đúng chỉ số tuần tự, các migration Commerce chưa merge (`0078`, `0079`) **bắt buộc** dời sang `0081`, `0082` nối tiếp sau `0080`.

---

## Goals & Non-Goals

### Goals

- Giữ **100% tương thích nâng cấp & Backup/Restore `.odbackup.age`** từ bản phát hành CMS `v0.2.0` (`0080`) sang bản E-Commerce (`0081`–`0083`), tuân thủ ranh giới 7 crates (`0` SQL ngoài `opendash-engine/src/storage/`, giữ `policy.rs` & `app.rs` dưới trần LOC).
- Bổ sung cầu nối `od.commerce.*` an toàn (chỉ dành cho `ExtensionOwnerKind::Plugin`, quyền `commerce_read`/`commerce_write` yêu cầu `manifest_schema: 4` + `min_host_version` hợp lệ theo `CURRENT_HOST_VERSION`, chặn Safe Mode, đối soát `UNIQUE (gateway_id, external_tx_id)` chống replay xuyên đơn hàng, kiểm khớp `total_minor` & `fulfillment_status`, phát hành digital grant & email/hook tách biệt, giữ trần `dispatch_depth <= 4` qua `active_mutation_lease`) và filter `filter:commerce/checkout_redirect`.
- Cung cấp plugin mẫu `vietqr-webhook-plugin` chạy zero-build trên `boa_engine`, xác thực HMAC-SHA256 thời gian hằng (`timingSafeEqual`) trên `raw_body`, hỗ trợ thử lại an toàn khi gặp lỗi tạm thời, và trang quản trị xem log đối soát `render_mode: "iframe"`.
- Triển khai Đánh giá Sản phẩm (`commerce_product_reviews`, `0083`, `+3` objects → `468 / 1,024` = `45.7%`), block `core/product-reviews` (`59 -> 66` blocks), JSON-LD `AggregateRating` luôn vừa `<= 16 KiB`, và Admin `#/commerce/reviews` 100% Style A.
- Cung cấp `opendash-storefront-theme`, `cms/fixtures/storefront-demo/blueprint.json`, và đồng bộ trọn vẹn 4 skills `.agents/skills/opendash-*` + `cms/packages/opendash-theme-kit` với `0` drift ở `sync_contract_check.py`.

### Non-Goals

- Không triển khai gói thuê bao định kỳ (subscriptions), nhiều kho hàng đa chi nhánh (multi-warehouse), hay xuất hóa đơn điện tử kết nối cơ quan thuế quốc gia.
- Không nhúng khóa API / bí mật cổng thanh toán bên thứ ba vào bảng Core Settings — mỗi cổng thanh toán là một plugin độc lập dùng `SecretStore` (`type: "secret"`).
- Không sửa cấu trúc bảng `commerce_orders` hay `commerce_payments` của `0081` bằng `ALTER TABLE` thừa: tận dụng trọn vẹn `commerce_payments(gateway_id, external_tx_id, amount_minor, status, raw_meta_json)` sẵn có.
- Không mở rộng `BlueprintProductSpec` (`deny_unknown_fields`) cho review/file số ở Phase 3; Demo Blueprint sử dụng đúng hợp đồng `BlueprintCommerceSpec` hiện hành (`simple`, `variable`, `digital` `requires_shipping: false`).

---

## Critical User Journeys (CUJs)

1. **CUJ 1 — Nâng cấp & Khôi phục Backup từ CMS `v0.2.0` (`0080`) lên E-Commerce (`0081`–`0083`):**
   - *Given* một site chạy bản CMS `v0.2.0` (`_sqlx_migrations` đến `0080`, `420` objects) hoặc một tệp `.odbackup.age` sao lưu từ `v0.2.0`.
   - *When* nâng cấp lên binary có E-Commerce hoặc chạy `Restore` file `.odbackup.age` đó rồi bật Commerce.
   - *Then* `upgrade_checks.rs` và `restore.rs` xác thực fingerprint `0080` hợp lệ, chạy tuần tự `0081`–`0083` đạt `468 / 1,024` objects không xung đột chỉ số, dữ liệu Auth/2FA/Builder V2 giữ nguyên vẹn 100%, và sau khi bật Commerce vẫn giữ nguyên dữ liệu khi tắt `OFF`.
2. **CUJ 2 — Đối soát VietQR Webhook Tự động & Redirect Cổng Thanh toán:**
   - *Given* `vietqr-webhook-plugin` được cài đặt, cấu hình `webhook_secret` qua Admin Secrets và bật Commerce `bank_vietqr`.
   - *When* khách đặt đơn `OD-2026-000001` trị giá `250.000₫` (kèm sản phẩm số); hệ thống webhook bắn `POST /api/public/p/vietqr-webhook-plugin/ipn` kèm chữ ký `X-Webhook-Signature` (HMAC-SHA256 hợp lệ trên `raw_body`) chứa mã đơn và `amount: 250000`; sau đó webhook bị bắn lặp lại lần 2 cùng `referenceCode` (hoặc thử bắn lại `referenceCode` này sang một đơn khác / đơn đã hủy).
   - *Then* lần 1 đơn chuyển `unpaid -> paid`, chèn `commerce_payments (gateway_id = "vietqr-webhook-plugin", external_tx_id = referenceCode, status = 'succeeded')`, tự cấp `commerce_download_grants` + chuyển đơn thuần số sang `delivered`, gửi email xác nhận & bắn hook `commerce/order_paid`; lần 2 trả `{ ok: true, idempotent: true }` với `0` email/hook trùng; replay xuyên đơn bị từ chối `409 gateway_conflict`; sai số tiền hoặc chữ ký sai bị từ chối và giữ nguyên `unpaid`.
3. **CUJ 3 — Đánh giá Sản phẩm, Nhãn Đã mua xác thực & SEO Rich Results:**
   - *Given* sản phẩm `ao-thun-opendash` đã xuất bản (`publication_status = 'published'`, `trashed_at IS NULL`) và khách A đã có đơn `paid` (chưa `cancelled`/`returned`) mua sản phẩm này.
   - *When* khách A (đăng nhập `od_customer_session` hoặc có `od_receipt` / `order_number + lookup_token` hợp lệ) gửi đánh giá `5` sao qua `POST /api/public/commerce/products/{id}/reviews`, còn khách vãng lai B gõ bừa email của khách A (không có session/token) để thử đánh giá; Admin vào `#/commerce/reviews` nhấn **Duyệt** + **Trả lời**, rồi tải lại trang sản phẩm công khai.
   - *Then* đánh giá của khách A nhận `verified_purchase = 1`, còn khách B **chỉ nhận `verified_purchase = 0`** và trạng thái `pending` (nếu bật `require_verified_purchase` thì khách B bị từ chối `403 verified_purchase_required` không dò được email); sau khi Admin duyệt, block `core/product-reviews` và template mặc định hiển thị sao, nhận xét, nhãn *Đã mua hàng*, phản hồi của shop (ẩn hoàn toàn `author_email`), và `<head>` xuất `<script type="application/ld+json">` chứa `Product` + `Offer` + `AggregateRating` + `Review` rút gọn an toàn dưới trần `16 KiB`.
4. **CUJ 4 — Dựng Website Bán hàng hoàn chỉnh từ Storefront Theme + Blueprint & Skills V3:**
   - *Given* một site mới bật `opendash-storefront-theme` và áp dụng `cms/fixtures/storefront-demo/blueprint.json` qua CLI `opendash seed` hoặc Admin/REST/MCP Blueprint.
   - *When* khách mở `/`, `/shop`, `/product-category/<slug>`, `/products/<slug>`, `/cart`, `/checkout`, `/account` trên Desktop (`1440×900`) và Mobile (`390×844`).
   - *Then* toàn bộ cửa hàng hiển thị đồng bộ Token-First V2 (Header có `core/cart-badge` + `core/mini-cart` + `core/menu` drawer, trang sản phẩm có gallery + buy-box + `core/product-reviews` + `core/related-products`, không tràn ngang Mobile, Strict CSP sạch), và `check_theme_quality.py`, `check_plugin_quality.py`, `sync_contract_check.py`, `check-i18n.mjs --strict` đều pass `0` lỗi.

---

## Technical Plan (Architecture)

### 1. Đồng bộ Hậu `v0.2.0` (7-Crate Boundary) & Tịnh tiến Migration (`0081`–`0082`, `S00`)

Sau khi nhánh `main` hoàn tất `#711` (tách workspace 7 crates) và `#707` (`0080`), toàn bộ tệp Commerce trong `feat/opendash-commerce-core` được đặt vào đúng vị trí phân tầng mới ngay tại **Slice S00** trước khi viết tính năng mới:

| Thành phần Commerce | Crate / Vị trí Đích hậu `#711` | Quy tắc Ranh giới Bắt buộc |
| :--- | :--- | :--- |
| Domain models, CSV, pricing, VietQR SVG, redirect/review validators, `blueprint/commerce.rs` | `cms/crates/opendash-core/src/{commerce/*, blueprint/*}` | Thuần Rust (`serde`, `serde_json`, `url`), `0` I/O/SQL/HTTP |
| Schema migrations | `cms/migrations/0081_commerce_core.sql`, `0082_commerce_phase2.sql` *(+ `0083` ở `S03`)* | Tuần tự nối sau `0080`; tổng tại `S00` = `465 / 1,024`, sau `S03` = `468 / 1,024` |
| Embedded blocks (`65` tại `S00` → `66` tại `S03`) & built-in Commerce HTML/JS | `cms/crates/opendash-embedded-assets/src/{builtin_blocks.rs, builtin_themes.rs}` | Đọc `../../opendash-server/src/builtin_{blocks,themes}/`; thêm `PUBLIC_COMMERCE_JS` & `builtin_commerce_template` (`9` HTML) để `opendash-engine` không phụ thuộc ngược lên `opendash-server` |
| Builtin themes wrapper, Theme ZIP loader (`auto_discover.rs`, `package_limits.rs`), `content_render/document_compose.rs`, `hooks/types/dispatch_custom.rs`, `smtp/{mod.rs, service.rs, commerce_mail.rs}`, `page/blocks_commerce.rs`, DB Storage (`commerce/*`, `settings/commerce_settings.rs`, `blueprint/*`, `seo/home_seo.rs`, `page/{types,read}.rs`, `template_queries/{bridge,commerce_queries}.rs`, `restore/{mod,budget_tests}.rs`) | `cms/crates/opendash-engine/src/...` | **100% câu lệnh `sqlx::query*`** nằm trong `opendash-engine/src/storage/` (`check-standards.py` thực thi tự động); giữ allowlist `"commerce" \| "templates/commerce"` trong cả `package_limits.rs` lẫn `auto_discover.rs` |
| App wiring (`app.rs`, `app_origin.rs`, `app_setup.rs`), HTTP Routes (`routes/{mod, builder, seo, public_content/*, extensions/root_fallback, commerce/*, api_v1/{mod, openapi, commerce}, mcp_http/*}`), `mcp/tools.rs`, raw `builtin_blocks/*` & `builtin_themes/{commerce/*, opendash-commerce.js}`, Integration Tests | `cms/crates/opendash-server/{src,tests}/...` | Không chứa SQL; `app.rs` gọi `.merge(crate::routes::commerce::router())` + `.merge(crate::routes::api_v1::commerce::router())` giữ dưới trần ratchet (`<= 883` LOC); `app_setup.rs` gắn `CommerceRateLimiter::new()`; `routes/api_v1/mod.rs` giữ category `"commerce"` |
| Build/Test/Standards Tooling | `cms/scripts/{run-tests.py, check-standards.py, loc-baseline.json, check-i18n-inventory.json}` | `--group commerce` ánh xạ unit filters tới cả `opendash-engine --lib` và `UNIT_FILTER_SERVER_PREFIXES` (`routes::commerce::`) trên `opendash-server`, cộng `--test commerce`; `check-standards.py` quét cả `routes/commerce/mod.rs` lẫn `routes/api_v1/commerce.rs` trong `router_files`; `classify_changed_file` nhận diện `commerce` migrations, `storefront-demo/` và `examples/*` mới |

- **Lưu ý Checkpoint `S00`:**
  - Tại `S00`, `EMBEDDED_CORE_BLOCK_SOURCES` có đúng **`65`** blocks (`59` của `main` + `6` Commerce Phase 1–2); cập nhật `s02_block_registry_tests.rs` thành `65` ở `S00` (sau đó `S03` tăng tiếp lên `66` khi thêm `core/product-reviews`).
  - `opendash-engine/src/storage/restore/budget_tests.rs`: cập nhật dải test `[33, 69, 72, 73, 74, 75, 76, 77, 80, 81, 82]` ở `S00` (`83` thêm ở `S03`).
  - Bảo toàn trọn vẹn `PUBLIC_COMMERCE_MUTATIONS` trong `cms/scripts/check-standards.py` và chạy `cargo test` / `check-tier1-fast.py` kiểm biên dịch trước khi bước sang `S01`.

---

### 2. Cầu nối Plugin Thương mại 2 Chiều (`od.commerce.*`) & `filter:commerce/checkout_redirect` (`S01`)

#### 2.1. Quyền, Capabilities & Gate trong `opendash-core/src/plugin/`

- **[permissions.rs](../../cms/crates/opendash-core/src/plugin/permissions.rs):** Thêm 2 khóa vào `PluginPermissions` (`25 -> 27` khóa): `#[serde(default)] pub commerce_read: bool` và `#[serde(default)] pub commerce_write: bool`.
- **[permissions_validate.rs](../../cms/crates/opendash-core/src/plugin/permissions_validate.rs) & `plugin/host_ops/types_ext.rs`:**
  - Cho phép `"commerce_read"` và `"commerce_write"` trong `validate_actions` và `validate_routes`, kiểm tra chéo quyền: action/route khai báo `"commerce_write"` bắt buộc `permissions.commerce_write == true`; khai báo `"commerce_read"` bắt buộc `permissions.commerce_read || permissions.commerce_write`.
  - Cấm kết hợp `"commerce_write"` với `"content_restore"` hoặc `"content_purge"` trong cùng 1 action.
  - Cập nhật `extra_action_cap_allowed` trong `opendash-engine/src/plugin/host_ops/types_ext.rs` (dùng bởi `plugin/manager/owner_action/actions.rs`) và logic kiểm capability cho routes để chấp nhận `"commerce_read"` / `"commerce_write"`.
- **[routes_actions.rs](../../cms/crates/opendash-core/src/plugin/routes_actions.rs) (`validate_v4_manifest_gate`):**
  - Bất kỳ plugin nào khai báo `permissions.commerce_read`, `permissions.commerce_write`, hoặc capability `"commerce_read"` / `"commerce_write"` trong `actions`/`routes` **bắt buộc `manifest_schema: 4` và `min_host_version.is_some()`** (đồng bộ quy tắc với `jobs_enqueue`/`media_write`/`taxonomy_write` và không hardcode `"0.2.0"` để tránh deadlock với `CURRENT_HOST_VERSION`).
- **[schemas.rs](../../cms/crates/opendash-core/src/schemas.rs):** Thêm `"commerce_read"` và `"commerce_write"` vào `"plugin"` match arm (và đồng bộ `"commerce"` vào `"blueprint"` arm + cập nhật `ai_docs_markdown`).

#### 2.2. Hệ thống Host IPC, `HostReadExtras`, `policy.rs` & Đệ quy Hook (`opendash-engine/src/plugin/`)

- **Giữ chặt `policy.rs <= 600` LOC (trần ratchet trên `main` hiện là `588/600`):**
  - Tạo module mới `opendash-engine/src/plugin/host_ops/commerce_ops.rs` (`<= 380` LOC, khai báo `mod commerce_ops;` trong `host_ops/mod.rs`).
  - Trong `policy.rs`: thêm arm ủy quyền 4 dòng tại `check_read_policy` gọi `commerce_ops::check_commerce_read_policy(manifest, owner_kind, execution_mode, action_caps, req)?`, và thay dòng `customer_ops::try_dispatch_customer_host_op` ở `handle_host_call` (`policy.rs#L582-L585`) bằng **`commerce_ops::try_dispatch_customer_or_commerce_host_op(ctx, rest)`** (làm ròng tổng dòng `policy.rs` chỉ `~591 <= 600` LOC).
- **Thêm 4 biến thể tương ứng vào CẢ `HostReadRequest` lẫn `HostOperationRequest` (`host_ops/types.rs`):**
  - `CommerceGetOrder`, `CommerceMarkOrderPaid`, `CommerceUpdateFulfillment`, `CommerceAddOrderNote`.
- **Nối dây `PluginRuntime` → `WorkerExecParams` → `HostReadExtras` → `host_read_ext.rs`:**
  - Trong `plugin/runtime/store_limits/types.rs`: bổ sung `pub recovery: Option<crate::config::RecoveryState>`, `pub public_origin: Option<String>` vào `PluginRuntime` & `HostReadExtras`, và thêm `pub active_mutation_lease: Option<crate::operations::MutationLease>` (`MutationLease` đã implement `Clone`) vào `RuntimeExecExtras` & `HostReadExtras` (`WorkerExecParams` tại `runtime/worker_pool.rs` truyền trọn 3 trường từ `runtime/store_limits/runtime_exec.rs` và `runtime/store_limits/runtime_lifecycle.rs`; các caller giữ `AdmittedMutation(lease)` ở `routes/extensions/{mod.rs, root_fallback.rs}` và `owner_action/actions.rs` truyền `active_mutation_lease: Some(lease.clone())` cùng `has_active_mutation_lease: true`).
  - Trong `plugin/manager/lifecycle.rs` (`with_recovery_state`) và `with_public_origin(origin: String)` (khởi tạo từ `RuntimeConfigV1::trusted_origin_normalized()` tại `cli_main.rs` / `app_setup.rs`; nếu `extras.public_origin` là `None` thì `commerce_ops` tra fallback `settings::get_public(db).public_origin` tránh phụ thuộc thứ tự `TcpListener::bind`): truyền vào `self.runtime`.
  - Trong `plugin/runtime/store_limits/host_read_ext.rs` (`execute_host_read_request_for_owner_with_extras`): thêm 4 arm `HostReadRequest::Commerce*` vào `matches!` đầu hàm và điều hướng tới `commerce_ops::execute_commerce_host_op(...)`.
- **Quy tắc Chặn Owner, Safe Mode, `MutationLease` & Đệ quy Hook:**
  - **Cấm Theme `functions.js`:** `check_commerce_read_policy` từ chối ngay nếu `owner_kind != ExtensionOwnerKind::Plugin` (`permission_denied: commerce APIs are restricted to plugins`).
  - **Chặn Safe Mode:** Mọi op ghi kiểm `extras.recovery.as_ref().is_some_and(|r| r.is_safe_mode())` → `HostOperationResponse::err("service_unavailable: Hệ thống đang ở chế độ an toàn; tạm dừng ghi Commerce.")`.
  - **Admission Lease & Post-Commit Side Effects (không rớt email khi drain bảo trì):**
    - Nếu `extras.active_mutation_lease` là `Some(lease)`, tái sử dụng trực tiếp `Some(lease.clone())` (giữ sống lease ngoài qua cả commit lẫn tác vụ hậu commit).
    - Nếu `extras.active_mutation_lease` là `None`: nếu `extras.coordinator` là `Some(c)` thì gọi `c.admit_mutation()` **trước** `BEGIN IMMEDIATE` (từ chối `"service_unavailable:"` nếu đang drain); nếu `extras.coordinator` là `None` (chỉ trong unit test cô lập), thực thi DB không cần async spawn.
    - Sau khi commit thành công và có `Some(post_lease)`: **luôn** xếp hàng `SmtpService::spawn_commerce_order_email(job, post_lease.clone())` (tách hoàn toàn khỏi `extras.dispatch_depth`), và chỉ gọi **`HookDispatcher::spawn_commerce_custom_hook_with_depth(..., extras.dispatch_depth, post_lease)`** khi `extras.dispatch_depth < MAX_CUSTOM_HOOK_DEPTH` (giữ nguyên trần đệ quy `MAX_CUSTOM_HOOK_DEPTH = 4`).

#### 2.3. Hợp đồng Chi tiết 4 Hàm `od.commerce.*` & `storage/commerce/orders_gateway.rs`

Toàn bộ lỗi trả về `HostOperationResponse::err(...)` theo tiền tố chuẩn: `commerce_disabled:`, `service_unavailable:`, `permission_denied:`, `not_found:`, `amount_mismatch:`, `currency_mismatch:`, `gateway_conflict:`, `order_cancelled:`, `invalid_order_transition:`, `invalid_input:`.

1. **`od.commerce.getOrder({ id?, orderNumber? })` (`op: "commerce_get_order"`):**
   - Quyền/Mode: `commerce_read || commerce_write` (+ cap nếu scoped); cấm trong `FilterContactBeforeSubmit`; kiểm `_commerce_enabled == true`. Đầu vào: cần `id > 0` hoặc `orderNumber` (`1..=64` ký tự).
   - Trả về `{ order: PluginOrderView, items: PluginOrderItemView[] }` (từ chối trả `not_found:` nếu không thấy):
     - `PluginOrderView`: `{ id, order_number, customer_id, payment_status, fulfillment_status, currency_code, subtotal_minor, discount_minor, shipping_minor, tax_minor, total_minor, payment_method, gateway_id, paid_at, tracking_number, tracking_url, created_at, updated_at }` (**tuyệt đối loại bỏ** `internal_note`, `public_lookup_token_hash`, `email_token_hash`). `gateway_id` và `paid_at` (`commerce_payments.created_at AS paid_at`) truy xuất từ bản ghi `commerce_payments WHERE order_id = ? AND status = 'succeeded' ORDER BY id DESC LIMIT 1`.
2. **`od.commerce.markOrderPaid({ id?, orderNumber?, expectedAmountMinor, currencyCode?, gatewayId, transactionRef, note? })` (`op: "commerce_mark_order_paid"`):**
   - Quyền/Mode: `commerce_write`; chỉ `Standard | AsyncPostCommit | RoutePost`; kiểm Safe Mode + `expectedAmountMinor >= 0`, `gatewayId` (`1..=64` `[a-z0-9_-]`), `transactionRef` (`1..=120` ký tự ASCII in được), `note` (`<= 500` `.chars().count()`).
   - Thực thi nguyên tử trong `BEGIN IMMEDIATE` (`storage/commerce/orders_gateway.rs`):
     1. Tra cứu đơn đích `target_order_id` theo `id` hoặc `orderNumber` (`not_found:` nếu thiếu).
     2. **Kiểm Idempotency trước theo khóa duy nhất `UNIQUE (gateway_id, external_tx_id)` trên `commerce_payments`:**
        `SELECT order_id, amount_minor, status FROM commerce_payments WHERE gateway_id = ? AND external_tx_id = ? LIMIT 1`:
        - Nếu tồn tại với `row.order_id != target_order_id` → trả ngay `Err("gateway_conflict: Mã giao dịch đã gắn với đơn hàng khác.")`.
        - Nếu tồn tại với `row.order_id == target_order_id` và `row.status == 'succeeded'`: kiểm `row.amount_minor == expected_amount_minor` và khớp `currency_code` (nếu truyền) → trả `Ok(GatewayPaidOutcome { idempotent: true, order, grants: vec![] })` (không gửi email/hook lặp); nếu số tiền/tiền tệ lệch → trả `Err("gateway_conflict: Mã giao dịch trùng nhưng số tiền hoặc tiền tệ không khớp.")`.
     3. **Chặn đơn đã hủy/hoàn trả & kiểm trạng thái:** Nếu `fulfillment_status IN ('cancelled', 'returned')` → trả `Err("order_cancelled: Không thể thanh toán đơn đã hủy hoặc hoàn trả.")`. Kiểm `validate_payment_transition(from, PaymentStatus::Paid)` (chỉ cho `unpaid`/`pending` → `paid`; nếu đã `paid` bởi `transaction_ref` khác thì trả `Err("gateway_conflict: Đơn đã thanh toán bởi giao dịch khác.")`, nếu `failed`/`refunded` trả `Err("invalid_order_transition: ...")`).
     4. **Kiểm khớp tiền tệ nguyên tử:** Yêu cầu `order.total_minor == expected_amount_minor` (`Err("amount_mismatch: ...")`) và `currency_code` khớp không phân biệt hoa/thường (`Err("currency_mismatch: ...")`).
     5. **Ghi DB đúng cột `0078` (`0081`):**
        - `UPDATE commerce_orders SET payment_status = 'paid', version = version + 1, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = ?`
        - `INSERT INTO commerce_payments (order_id, gateway_id, external_tx_id, amount_minor, status, raw_meta_json) VALUES (?, ?, ?, ?, 'succeeded', ?)`
        - Gọi `issue_digital_grants_and_deliver_in_tx(&mut tx, order_id)` (tự cấp `commerce_download_grants` và chuyển đơn thuần số sang `fulfillment_status = 'delivered'`).
        - `INSERT INTO commerce_order_events (order_id, actor_kind, actor_label, event_type, message, meta_json)` với `actor_kind = 'plugin'`, `actor_label = plugin_id`, `event_type = 'gateway_payment_confirmed'`.
     6. Commit rồi kích hoạt `SmtpService` (dùng `extras.public_origin` tạo link `/downloads/claim`) + hook `commerce/order_paid` (với `extras.dispatch_depth`), trả về JS `{ ok: true, idempotent: false, order }`.
3. **`od.commerce.updateFulfillment({ id?, orderNumber?, status, trackingNumber?, trackingUrl?, restock?, note? })` (`op: "commerce_update_fulfillment"`):**
   - Quyền/Mode giống `markOrderPaid`. Đầu vào: `status` thuộc `unfulfilled | processing | shipped | delivered | cancelled | returned`; `trackingNumber` (`Option<String>`: nếu `None` giữ nguyên, `Some("")` xóa về `NULL`, `Some(v)` max `120` ký tự); `trackingUrl` (`None` giữ nguyên, `Some("")` xóa về `NULL`, `Some(u)` qua `validate_tracking_url`); `restock` (`Option<bool>`, mặc định `false`); `note` (`<= 500` ký tự).
   - Dùng `BEGIN IMMEDIATE`, `validate_fulfillment_transition`, hoàn kho tối đa 1 lần qua `restock_order_items_in_tx(..., None)`, thu hồi `commerce_download_grants` nếu chuyển `cancelled`/`returned`, ghi event `actor_kind = 'plugin'`, gửi mail `shipped` nếu chuyển `shipped`, bắn `commerce/order_fulfilled` hoặc `commerce/order_cancelled`.
4. **`od.commerce.addOrderNote({ id?, orderNumber?, message })` (`op: "commerce_add_order_note"`):**
   - Quyền/Mode giống `markOrderPaid`; `message` sau `.trim()` đạt `1..=500` `.chars().count()`; ghi `commerce_order_events` (`actor_kind = 'plugin'`, `actor_label = plugin_id`, `event_type = 'plugin_note'`).

- **Rust Guest SDK & JS TypeScript Definitions:** Bổ sung `commerce_get_order`, `commerce_mark_order_paid`, `commerce_update_fulfillment`, `commerce_add_order_note` vào `opendash-plugin-sdk/src/host_ext.rs`, wrapper JS `od.commerce` vào `bootstrap_sdk_ext.rs` và `OdSdk.commerce` vào [opendash.d.ts](../../cms/sdk/js/opendash.d.ts).

#### 2.4. Checkout Redirect Filter (`filter:commerce/checkout_redirect`)

- Trong `routes/commerce/public_checkout.rs`:
  - Mở rộng `CheckoutExecutionOutcome::{Created, Replayed}` (`storage/commerce/{checkout.rs, order_types.rs}`) mang theo `{ order_id, order_number, payment_status, payment_method, total_minor, currency_code, redirect_url, ... }` (truy vấn thêm `payment_status` cho nhánh `Replayed` để áp dụng lại filter khi đơn chưa thanh toán `unpaid`/`pending`).
  - Sau khi `execute_checkout` commit (và `!paid_zero_total`), tính `return_url` tuyệt đối qua hàm `routes/commerce/admin_orders::resolve_commerce_public_origin(&state, listener_origin.as_ref())` (`pub(crate)`, đọc `trusted_public_origin` → fallback `listener_origin`, **tuyệt đối không lấy HTTP `Host` header**) ghép với `default_redirect` (`/order-received?order=...`).
  - Gọi `state.hooks.apply_commerce_custom_filter_with_timeout("filter:commerce/checkout_redirect", Value::String(default_redirect.clone()), context_json, Duration::from_secs(6))` (cho phép `6s` đối với outbound HTTP tạo phiên cổng thanh toán; các filter `shipping_rates`/`payment_methods` giữ `2s`).
  - Validator thuần `opendash_core::commerce::validate_checkout_redirect_url(raw: &str)`:
    - Giới hạn `<= 2048` bytes; cấm khoảng trắng dẫn/đuôi ẩn kiểm lỗi, ký tự điều khiển (`c.is_control()` gồm NUL/`0x7F`), và dấu `\`.
    - Chấp nhận duy nhất: (a) `https://` hợp lệ qua `url::Url::parse` với `host_str().is_some()`, `username().is_empty()`, `password().is_none()`; hoặc (b) đường dẫn nội bộ `/...` bắt đầu bằng đúng 1 dấu `/` (cấm `//`, `/\`).
    - Nếu filter lỗi hoặc không hợp lệ → fallback an toàn về `default_redirect`.
- Trong `builtin_themes/opendash-commerce.js` trước `window.location.assign(u)`: kiểm tra bổ sung `/^https:\/\//i.test(u) || /^\/(?![/\\])/.test(u)` và cấm `[\u0000-\u001f\u007f]`, nếu sai fallback về `/order-received?...`.

---

### 3. Plugin Mẫu Đối soát VietQR Tự động (`cms/examples/plugins/vietqr-webhook-plugin`, `S02`)

Đặt trong `cms/examples/plugins/vietqr-webhook-plugin/` (khai báo catalog trong `cms/scripts/check-i18n-inventory.json`):

- **`manifest.json` (`manifest_schema: 4`, `min_host_version: "0.1.1"` *(hoặc khớp `CARGO_PKG_VERSION` `"0.2.0"` sau release)*, `entrypoint: "plugin.js"`):**
  - `permissions`: `{ "sqlite": ["db_read", "db_write", "db_migrate"], "plugin_settings_read": true, "plugin_secrets_read": ["webhook_secret"], "commerce_read": true, "commerce_write": true }`.
  - `routes`:
    - `{ "id": "ipn", "method": "POST", "path": "/ipn", "access": "webhook", "capabilities": ["db_read", "db_write", "db_migrate", "plugin_settings_read", "plugin_secrets_read", "commerce_read", "commerce_write", "log"] }` → public URL `POST /api/public/p/vietqr-webhook-plugin/ipn`.
    - `{ "id": "reconcile-status-page", "method": "GET", "path": "/reconcile-status", "mount": "scoped", "access": "admin", "capabilities": ["db_read"] }` *(kebab-case chuẩn `valid_kebab_segment_with_limit`)* → trả `{ status: 200, layout: "standalone", body: "<clean HTML table không inline script/style/on*>" }` an toàn trước `validate_untrusted_extension_html_fragment`.
  - `settings_schema`:
    - `webhook_secret` (`type: "secret"`, label `"Webhook HMAC Secret"`).
    - `order_prefix` (`type: "text"`, default `"OD-"`).
  - `actions` & `admin_extensions.admin_pages`:
    - `actions`: `[{ "id": "recent_receipts", "title": "Xem nhật ký đối soát VietQR", "required_role": "admin", "capabilities": ["db_read"] }]`.
    - `admin_extensions.admin_pages`: `[{ "local_key": "reconcile_status", "title": "VietQR Webhook", "parent_menu": "system", "required_role": "admin", "render_mode": "iframe", "route_id": "reconcile-status-page" }]` (đúng 100% `AdminPageDecl` + `route.id` kebab-case).
- **`plugin.js` (`PluginEnvelopeV2` & `od.secret.get`):**
  1. Bảng SQLite riêng (`od.db.exec`): `CREATE TABLE IF NOT EXISTS webhook_receipts (transaction_ref TEXT PRIMARY KEY, order_number TEXT, amount_minor INTEGER NOT NULL, status TEXT NOT NULL CHECK (status IN ('paid', 'amount_mismatch', 'error', 'ignored_no_order')), detail TEXT, processed_at TEXT NOT NULL)`.
  2. Trong `od.addRoute("ipn", (env) => ...)`:
     - Lấy secret đúng API SDK: `const sec = od.secret.get("webhook_secret"); const secret = sec && typeof sec.value === "string" ? sec.value : "";` — nếu rỗng trả `{ status: 503, content_type: "application/json", json: { ok: false, error: "webhook_secret_unconfigured" } }`.
     - Lấy `payload = (env && env.payload) || {}`; nếu `!payload.raw_body` trả `400`. Đọc chữ ký từ `payload.signature_headers["x-webhook-signature"] || payload.signature_headers["x-signature"] || payload.signature_headers["x-hub-signature-256"]`, chuẩn hóa bỏ tiền tố `"sha256="`, tính `od.crypto.hmacSha256(secret, payload.raw_body, "hex")` và kiểm bằng `od.crypto.timingSafeEqual` (sai → `401`).
     - Trích `body = payload.body || {}`: bắt buộc `transactionRef` không rỗng (`1..=120` chars) và `Number.isSafeInteger(amount) && amount > 0` (`400` nếu thiếu/sai).
     - Truy vấn `webhook_receipts` theo `transaction_ref`:
       - Nếu đã có hàng với `status === "paid"`: chỉ trả `{ status: 200, json: { ok: true, idempotent: true, order_number } }` khi `row.order_number` và `row.amount_minor === amount` khớp; ngược lại trả `409`.
       - Cho phép thử lại (UPSERT `ON CONFLICT(transaction_ref) DO UPDATE`) nếu lần trước từng rơi vào `error` / `amount_mismatch` / `ignored_no_order`.
     - Escape biểu thức chính quy cho `order_prefix` + rào biên không phân biệt hoa thường (`new RegExp("(?:^|[^A-Z0-9])(" + escapedPrefix + "\\d{4}-\\d{6})(?![A-Z0-9])", "i")`) để khớp chính xác mã đơn (kể cả khi `order_prefix` dùng chữ thường và không khớp nhầm `OD-2026-0000012`).
     - Gọi `od.commerce.getOrder({ orderNumber })`, kiểm sơ bộ, rồi gọi `od.commerce.markOrderPaid({ orderNumber, expectedAmountMinor: amount, gatewayId: "vietqr-webhook-plugin", transactionRef })`, ghi lại `status` (`paid` / `amount_mismatch` / `error`) vào `webhook_receipts`.
- **`README.md` & `.pot`/`.po`:** Ghi rõ quy tắc header webhook được forward bởi `handlers.rs` (`x-webhook-*`, `x-signature*`, `x-hub-signature*`), nên SePay/Casso cần cấu hình header HMAC `X-Webhook-Signature` thay cho `Authorization`/`secure-token`, và ghi rõ ngưỡng rate limit mặc định `30 req / 60s / IP` của `ExtensionRouteRateLimiter`.

---

### 4. Đánh giá & Xếp hạng sao Sản phẩm (`0083_commerce_phase3.sql`, `S03`)

#### 4.1. Migration `0083_commerce_phase3.sql` (`+3` Objects → `468 / 1,024`)

```sql
CREATE TABLE commerce_product_reviews (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    entry_id INTEGER NOT NULL REFERENCES content_entries(id) ON DELETE CASCADE,
    customer_id INTEGER REFERENCES customers(id) ON DELETE SET NULL,
    order_id INTEGER REFERENCES commerce_orders(id) ON DELETE SET NULL,
    rating INTEGER NOT NULL CHECK (rating BETWEEN 1 AND 5),
    author_name TEXT NOT NULL CHECK (length(author_name) BETWEEN 1 AND 80),
    author_email TEXT,
    title TEXT NOT NULL DEFAULT '' CHECK (length(title) <= 120),
    body TEXT NOT NULL CHECK (length(body) BETWEEN 3 AND 2000),
    verified_purchase INTEGER NOT NULL DEFAULT 0 CHECK (verified_purchase IN (0, 1)),
    status TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'approved', 'rejected')),
    admin_reply TEXT CHECK (admin_reply IS NULL OR length(admin_reply) <= 2000),
    admin_replied_at TEXT,
    version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

CREATE INDEX idx_commerce_product_reviews_entry_status
    ON commerce_product_reviews (entry_id, status, created_at DESC, id DESC);

CREATE INDEX idx_commerce_product_reviews_customer
    ON commerce_product_reviews (customer_id, created_at DESC);
```

- Tổng đối tượng cộng thêm: `1` table + `2` explicit indexes = **`+3` objects** (`0` autoindex) → tổng compiled schema = **`468 / 1,024` (`45.7%`)**.
- Cập nhật `purge_commerce_data` (`DELETE FROM commerce_product_reviews`) và `storage/customers::delete_customer` (trong cùng transaction trước khi xóa hàng `customers`, chạy `UPDATE commerce_product_reviews SET author_email = NULL WHERE customer_id = ?` vì `ON DELETE SET NULL` chỉ xóa `customer_id`).
- Thêm `ReviewsSettings` vào `CommerceSettingsV1` (`validation.rs`, `#[serde(default)]`): `enabled: true`, `require_verified_purchase: false`, `auto_approve_verified: false`.

#### 4.2. Nghiệp vụ Public Reviews, Chống giả mạo & `16 KiB` JSON-LD Budget (`reviews.rs`, `public_reviews.rs`, `storefront_hydration.rs`)

- **Kiểm tra Đầu vào & Trạng thái Sản phẩm:**
  - Cả `GET` và `POST /api/public/commerce/products/{entry_id}/reviews`: yêu cầu Commerce bật, `settings.reviews.enabled == true` (nếu tắt trả `404 reviews_disabled`), và `content_entries` tại `entry_id` có `content_type_key = 'product' AND publication_status = 'published' AND trashed_at IS NULL` (`404` nếu draft/trash/sai CPT).
- **`GET /api/public/commerce/products/{entry_id}/reviews?limit=10&offset=0`:**
  - `limit` clamp `1..=20`, trả `{ items: PublicProductReviewView[], summary: ProductReviewSummary, total }` (chỉ `status = 'approved'`, hoàn toàn **không chứa `author_email` hay `customer_id`**).
- **`POST /api/public/commerce/products/{entry_id}/reviews`:**
  - Đăng ký vào `PUBLIC_COMMERCE_MUTATIONS` trong `check-standards.py`, chạy qua `admit_public_commerce_mutation` (Commerce gate, Safe Mode `503`, Strict Origin, IP burst rate-limiter `5 req / 10m / IP`, `SiteCoordinator`). Bắt buộc nhập `author_email` hợp lệ (`normalize_and_validate_email`, giữ kín tuyệt đối) đối với khách vãng lai chưa đăng nhập để giới hạn `2 / 24h` trong SQLite luôn khóa định danh chính xác (`customer_id = ?` hoặc `lower(author_email) = lower(?)`), truy vấn bằng `created_at >= strftime('%Y-%m-%dT%H:%M:%fZ', 'now', '-24 hours')` (khớp dấu `'T'` chuẩn ISO-8601) ngay trong `BEGIN IMMEDIATE`.
  - **Xác thực khách mua (`verified_purchase` — chống giả mạo email):**
    - Nếu có `od_customer_session` header hợp lệ: bắt buộc xác thực `x-customer-csrf`, gắn `customer_id = session.customer.id`, `author_email = Some(session.customer.email.clone())`, kiểm đơn hợp lệ (`customer_id = ?` — hoặc `lower(customer_email) = lower(?)` **chỉ khi `session.customer.email_verified == true`**) với `payment_status IN ('paid', 'partially_refunded') AND fulfillment_status NOT IN ('cancelled', 'returned')` và `commerce_order_items.entry_id = ?`.
    - Hoặc nếu khách gửi kèm bằng chứng đơn hợp lệ (`od_receipt` cookie hoặc `{ order_number, lookup_token }` trong body khớp constant-time `public_lookup_token_hash`): kiểm đơn đó (`payment_status IN ('paid', 'partially_refunded') AND fulfillment_status NOT IN ('cancelled', 'returned')` và chứa `entry_id`) → gắn `verified_purchase = 1`, `order_id = Some(ord_id)`.
    - **Tuyệt đối không** đối chiếu bằng `author_email` thô từ khách chưa xác thực: khách không có session/proof luôn nhận `verified_purchase = 0`, `order_id = NULL`, `status = 'pending'` (và bị từ chối đồng nhất `403 verified_purchase_required` nếu bật `require_verified_purchase`, không tạo oracle dò email).
  - **Chuẩn hóa UTF-8 & Escape HTML:** Kiểm bằng `.chars().count()` (`author_name` `1..=80`, `title` `<= 120`, `body` `3..=2000`), đổi `\r\n` → `\n`, cấm NUL/control chars (trừ `\n` trong `body`), và HTML-escape mọi trường khi render.
- **JSON-LD `16 KiB` Safe Budget (`storefront_hydration.rs` + `home_seo.rs`):**
  - `build_product_json_ld(&product, review_summary: Option<&ProductReviewSummary>, top_reviews: &[PublicProductReviewView], canonical_url)`:
    - Chỉ khi `reviews.enabled == true` và `summary.approved_count >= 1`, chèn `"aggregateRating": { "@type": "AggregateRating", "ratingValue": "<1 decimal>", "reviewCount": <u64>, "bestRating": 5, "worstRating": 1 }`.
    - Cắt ngắn `reviewBody` JSON-LD `<= 300` Unicode chars và bổ sung lần lượt tối đa `5` mục `"review"` sao cho kích thước serialized của `Product` JSON-LD (cộng các block SEO khác) luôn nằm dưới `<= 12 KiB` (`< MAX_JSON_LD_TOTAL_BYTES = 16 KiB`); nếu vượt ngưỡng, cắt bớt `review[]` trước để **bảo đảm `Product` + `Offer` + `AggregateRating` luôn được giữ lại**.
- **Studio Block `core/product-reviews` (`65 -> 66`), MiniJinja & Fallback:**
  - Thêm `builtin_blocks/product-reviews/block.json` (`allowed_contexts: ["single:product", "single_custom", "singular", "entry_body", "page", "part_entry"]`), nhúng trong `opendash-embedded-assets/src/builtin_blocks.rs` (`65 -> 66`, cập nhật `s02_block_registry_tests.rs`), đăng ký vào `is_commerce_block_id`, `storage/page/read.rs` (`ProviderInactive`), `storefront_hydration.rs` (`BuilderCommerceHydration`), `render_default_single_product_section` (`blocks_commerce.rs`, kiểm `settings.reviews.enabled`), `template_queries/` (`od_product_reviews`), `content_render/document_compose.rs` (tiêm `/assets/opendash-commerce.js` khi thấy `data-od-review-form`), và logic tương tác form + tải thêm trong `opendash-commerce.js`.

#### 4.3. Admin `#/commerce/reviews` Style A, REST v1 & MCP (`admin_reviews.rs`, `CommerceReviewsPage.tsx`)

- Tách API client `cms/admin/src/api/commerceReviews.ts` (vì `commercePhase2.ts` đã `375` LOC) và UI `cms/admin/src/features/commerce/CommerceReviewsPage.tsx` (`<= 480` LOC, 100% Style A `AdminPageHeader`, `AdminTabs wrap`, `AdminBadge`, `ModalDialog` reply, `ConfirmDialog` delete, `If-Match` version CAS). Nối `router.ts`, `CommerceOutlet.tsx`, `AdminShellMenu.tsx`, `test-admin-navigation.mjs`, `CommerceSettingsPage.tsx` (3 toggle `reviews.*`), và `cms/l10n/{error_codes.json, opendash.pot, vi.po}`.
- Admin Cookie + CSRF + SafeMode + `AdmittedMutation`: `GET /api/admin/commerce/reviews?status=&entry_id=&page=`, `PATCH /api/admin/commerce/reviews/{id}` (`If-Match` + `status` / `admin_reply`), `DELETE /api/admin/commerce/reviews/{id}` (`If-Match`).
- REST API v1 (`"commerce"` activity log): `GET /api/v1/commerce/reviews` (`ApiScope::ContentRead`, **ẩn/mask `author_email`**), `PATCH /api/v1/commerce/reviews/{id}` (`ApiScope::ContentPublish`, cập nhật `openapi.rs`).
- MCP Tools (cả stdio `mcp/tools.rs` lẫn HTTP `routes/mcp_http/{dispatch.rs, tools_commerce.rs}`): `moderate_commerce_review` (cũng ẩn `author_email`).

---

### 5. Theme Cửa hàng Mẫu, Demo Store Blueprint & Đồng bộ Skills V3 (`S04`)

- **Official Storefront Starter Theme (`cms/examples/themes/opendash-storefront-theme/`):**
  - `manifest_version: 1`, `theme_id: "opendash-storefront"`, `"tailwind": "runtime"`, `design_tokens` Token-First V2 (`--od-token-*`).
  - `template-part/{header,footer}.html` dùng `core/site-brand`, `core/menu` (`mobile_style: "drawer_right"`), `core/search-form`, `core/cart-badge`, `core/mini-cart` + `/account`.
  - Root templates (`index.html`, `page.html`, `single-product.html` chứa `core/product-gallery`, `core/product-buy-box`, `core/product-reviews`, `core/related-products`, `404.html`), `page-layouts/{default,full-width,canvas}.html`, `patterns/` (`store-hero.json`, `featured-categories.json`, `product-showcase.json`), `templates/commerce/{shop,taxonomy-product,cart,checkout,order-received,order-lookup,account,account-orders,download-claim}.html` (không dùng `<!-- od:layout -->`, tuân thủ hợp đồng `data-od-*` và `{{ commerce.vietqr_placeholder }}` để JS/CSP hoạt động đúng; không dùng `archive-product.html` vì CPT `product` cấu hình `has_archive: false` và route `/shop` map sang `templates/commerce/shop.html`).
  - Gói dịch `languages/{opendash-storefront.pot, opendash-storefront-en.po, opendash-storefront-vi.po}` + `.mo` biên dịch; đăng ký trong `cms/scripts/check-i18n-inventory.json`.
- **Demo Storefront Blueprint (`cms/fixtures/storefront-demo/`):**
  - `blueprint.json` tuân thủ nghiêm ngặt `BlueprintCommerceSpec` / `BlueprintProductSpec` (`deny_unknown_fields`: `media[]`, `menus[]`, `categories/tags`, `simple` product, `variable` Size×Color product, `digital` metadata product với `requires_shipping: false`, `discounts`, `shipping_zones`, `settings`, trang chủ Studio `core/product-grid`) + `README.md`. *(Lưu ý: tệp số nhị phân & đánh giá mẫu được seed qua Admin/Public API trong `commerce_core_e2e.py` để giữ nguyên ranh giới `BlueprintProductSpec`).*
- **Đồng bộ 4 Skills + `opendash-theme-kit`:**
  - `.agents/skills/opendash-theme-authoring/`:
    - `references/studio-blocks-catalog.md`: cập nhật `66` Core Blocks (thêm nhóm `**Commerce (7)**` gồm cả `core/product-reviews` vào `<!-- contract:core-blocks:start -->`), cập nhật con số `54`/`59` → `66` và liệt kê 4 block ngữ cảnh (`core/product-gallery`, `core/product-buy-box`, `core/product-reviews`, `core/related-products`) trong danh sách disallowed cho `patterns/*.json`.
    - `references/theme-contract.md` & `references/templates-and-queries.md`: bổ sung hợp đồng `templates/commerce/*.html` (9 slug, `data-od-*` + `vietqr_placeholder`) và helpers `od_products`, `od_product`, `od_product_reviews`, `od_cart`, `od_money`.
    - `scripts/check_theme_quality.py`: đồng bộ `BUILTIN_CORE_BLOCKS` (`54 -> 66` gồm 5 block `#705` + 7 block Commerce), `PATTERN_DISALLOWED_CORE_BLOCKS`, và mở allowlist `templates/commerce/<view>.html` (9 slug chuẩn, cấm `od:layout`, cấm CDN).
  - `.agents/skills/opendash-plugin-authoring/`:
    - `references/plugin-manifest-and-packaging.md`: sửa `25 -> 27 allowlisted permission keys` (cả L55 & L73), thêm `commerce_read`/`commerce_write` vào `<!-- contract:plugin-permissions-fields:start -->` và bảng **Schema `4`** (`min_host_version` bắt buộc).
    - `references/js-runtime-db-and-jobs.md` & `SKILL.md`: ghi đúng `od.secret.get(key)?.value`, `PluginEnvelopeV2`, `AdminPageDecl`, `od.commerce.*`, `filter:commerce/checkout_redirect`, và `vietqr-webhook-plugin`.
    - `scripts/check_plugin_quality.py`: thêm `"commerce_read"` / `"commerce_write"` vào `PERMISSION_KEYS` (`27`), `ROUTE_CAPABILITIES`, `ACTION_CAPABILITIES`, `P4_SCOPED_CAPS`, kiểm tra `perms.get("commerce_read") or perms.get("commerce_write")` cho `manifest_schema: 4` + `min_host_version`, và xung đột `content_restore`/`content_purge` + `commerce_write`.
  - `.agents/skills/{opendash-stitch-to-theme, opendash-theme-qa}/`: cập nhật số block `66` trong `SKILL.md` / `remote-site-assembly.md`, bổ sung luồng QA Shop → Reviews → Mobile `390px`.
  - Đồng bộ & kiểm chứng gói `cms/packages/opendash-theme-kit/pack-plugin.py --verify`.

---

## Alternatives Considered

| Chủ đề | Phương án Đã Cân nhắc | Quyết định Chốt & Lý do |
| :--- | :--- | :--- |
| **Ghi nhận giao dịch cổng thanh toán (`od.commerce.markOrderPaid`)** | (A) `ALTER TABLE commerce_orders ADD gateway_id, paid_at` + bảng idempotency riêng.<br>(B) **Tái sử dụng bảng `commerce_payments` (`UNIQUE (gateway_id, external_tx_id)`) đã có ở `0078` (`0081`) + `commerce_order_events`.** | **Chọn (B).** Tiết kiệm schema budget (`0` object phát sinh), tận dụng chỉ mục `UNIQUE (gateway_id, external_tx_id)` chống replay cả cùng đơn lẫn xuyên đơn hàng ở tầng DB, và giữ 100% tương thích DTO `OrderDto`. |
| **Cơ chế định tuyến `od.commerce.*` trong `opendash-engine`** | (A) Nhồi trực tiếp vào `host_read.rs` & `policy.rs` (`588` LOC) + thêm phụ thuộc `AppState` vào runtime.<br>(B) **Tạo `host_ops/commerce_ops.rs`, nối qua `host_read_ext.rs` (`HostReadExtras` + `recovery` & `public_origin`), giữ `policy.rs <= 591` LOC.** | **Chọn (B).** Không chạm giới hạn ratchet `600` LOC của `policy.rs`, nhận trực tiếp `HostReadExtras` (`dispatch_depth`, `hook_dispatcher`, `coordinator`, `has_active_mutation_lease`) và `smtp_service` mà không kéo `AppState` hay tạo chu kỳ crate. |
| **Xác thực nhãn `Đã mua hàng` (`verified_purchase`) cho Reviews** | (A) So khớp `lower(author_email)` khách nhập trên form với `commerce_orders.customer_email`.<br>(B) **Chỉ gắn `verified_purchase = 1` từ bằng chứng phiên đăng nhập `od_customer_session` hoặc `od_receipt` / `order_number + lookup_token` (constant-time).** | **Chọn (B).** Chặn tuyệt đối hành vi mạo danh email người khác để gắn sao giả hoặc tự duyệt (`auto_approve_verified`) và tránh biến endpoint gửi đánh giá thành email purchase oracle. |
| **Giới hạn anti-spam Reviews `24h` & `16 KiB` JSON-LD** | (A) Dùng chung `CommerceRateLimiter` (`4096` buckets) và nhúng 5 `reviewBody` nguyên văn `2000` ký tự vào JSON-LD.<br>(B) **IP burst qua `CommerceRateLimiter` + giới hạn `24h` trong SQLite; cắt `reviewBody <= 300` chars & tỉa `review[]` theo budget `12 KiB`.** | **Chọn (B).** Không đẩy khóa `checkout`/`lookup` khỏi `4096` bucket trên RAM, bền vững qua restart, và đảm bảo `validate_json_ld_blocks` (`16 KiB`) không bao giờ vứt mất `Product`/`Offer`/`AggregateRating`. |

---

## Non-Functional Requirements

- **Bảo mật & Quyền riêng tư:** Quyền `commerce_read`/`commerce_write` chỉ mở cho `ExtensionOwnerKind::Plugin` ở `manifest_schema: 4` (`min_host_version` hợp lệ theo `CURRENT_HOST_VERSION`); mọi mutation công khai (`/reviews`) đi qua `admit_public_commerce_mutation` và danh sách `PUBLIC_COMMERCE_MUTATIONS` trong `check-standards.py`; `author_email` bị loại khỏi toàn bộ Public API, HTML, JSON-LD, REST v1 và MCP, đồng thời xóa sạch khi xóa tài khoản `customer`; `filter:commerce/checkout_redirect` cấm mọi URL ngoài `https://` hoặc `/...` đơn lớp (chống `//`, `\`, `javascript:`); mọi op ghi Admin & Plugin đều bị khóa `503` trong Recovery Safe Mode.
- **Hiệu năng & Đường nóng Giao dịch:** Đánh giá chỉ đọc trên `commerce_product_reviews` bằng covering index `idx_commerce_product_reviews_entry_status`, không chạm `content_entries` khi gửi đánh giá hay xác nhận thanh toán webhook (`SiteCacheEpoch` chỉ vô hiệu hóa cache trang sản phẩm khi review chuyển sang `'approved'` hoặc sửa/xóa review đã duyệt); filter `checkout_redirect` thực thi ngoài khóa ghi SQLite với timeout riêng `6s` (khác `2s` của giỏ/vận chuyển).
- **Bảo toàn Dữ liệu, Nâng cấp & Khôi phục:** Dời `0078`–`0079` sang `0081`–`0082` nối sau `0080` (`main`) và thêm `0083` (`468 / 1,024` objects, `< 75%` ngưỡng cảnh báo); site `v0.2.0` nâng cấp hoặc khôi phục `.odbackup.age` vào binary mới pass 100% kiểm fingerprint `restore.rs`; tắt Commerce ẩn reviews & API nhưng giữ nguyên toàn bộ đánh giá/đơn hàng, chỉ xóa khi `purge_commerce_data`.
- **Giới hạn Kích thước File & Tương thích 7-Crate:** Mọi file Rust/TS/TSX mới `<= 600` LOC; `policy.rs` (`<= 595/600`) và `app.rs` (`<= 883`) không vượt ngưỡng ratchet `check-standards.py`; `100%` SQL ở trong `opendash-engine/src/storage/`.

---

## Detailed Implementation Plan

### Target Files to Create/Modify

| File Path | Action | Slice | LOC Strategy (`<= 600`) & Purpose |
| :--- | :--- | :--- | :--- |
| `cms/migrations/{0081_commerce_core.sql, 0082_commerce_phase2.sql}` | Rename | S00 | Dời `0078`–`0079` nối sau `0080` (`465 / 1,024`). |
| `cms/crates/opendash-core/src/{commerce/*, blueprint/*}`, `cms/crates/opendash-embedded-assets/src/{builtin_blocks.rs, builtin_themes.rs}` | Move/Modify | S00 | Đặt domain vào `opendash-core`; nhúng `65` blocks + `PUBLIC_COMMERCE_JS` + `builtin_commerce_template` (`9` HTML) trong `opendash-embedded-assets`. |
| `cms/crates/opendash-engine/src/{lib.rs, builtin_themes.rs, theme/{auto_discover.rs, package_limits.rs}, content_render/document_compose.rs, hooks/types/dispatch_custom.rs, smtp/{mod.rs, service.rs, commerce_mail.rs}, page/blocks_commerce.rs, storage/{mod.rs, commerce/*, settings/commerce_settings.rs, blueprint/*, seo/home_seo.rs, page/{types.rs, read.rs, tests/s02_block_registry_tests.rs}, template_queries/{bridge.rs, commerce_queries.rs}, restore/{mod.rs, budget_tests.rs}}}` | Move/Modify | S00 | Đưa toàn bộ SQLite storage, Commerce hydration/blocks (`65`), loader/package allowlist `"commerce"\|"templates/commerce"`, email & hook dispatch vào `opendash-engine`; cập nhật `budget_tests.rs` (`80..82`) & `s02_block_registry_tests.rs` (`65`). |
| `cms/crates/opendash-server/{src/{app.rs, app_origin.rs, app_setup.rs, routes/{mod.rs, builder.rs, seo.rs, public_content/*, extensions/root_fallback.rs, commerce/*, api_v1/{mod.rs, openapi.rs, commerce.rs}, mcp_http/*}, mcp/tools.rs, builtin_blocks/*, builtin_themes/*}, tests/{commerce.rs, commerce/*}}`, `cms/scripts/{run-tests.py, check-standards.py, loc-baseline.json, check-i18n-inventory.json}` | Move/Modify | S00 | Giữ `app.rs <= 883` bằng `.merge(commerce::router())`; gắn `CommerceRateLimiter` tại `app_setup.rs`; ánh xạ `--group commerce` trong `run-tests.py` & giữ `PUBLIC_COMMERCE_MUTATIONS`. |
| `cms/crates/opendash-core/src/{plugin/{permissions.rs, permissions_validate.rs, routes_actions.rs}, commerce/{mod.rs, validation.rs}, schemas.rs}` | Modify | S01 | Thêm `commerce_read`/`commerce_write` (`manifest_schema: 4` + `min_host_version`), `validate_checkout_redirect_url`, đồng bộ `"plugin"` & `"blueprint"` JSON schemas + `ai_docs_markdown` (`schemas.rs`). |
| `cms/crates/opendash-engine/src/{plugin/{host_ops/{mod.rs, types.rs, types_ext.rs, policy.rs, commerce_ops.rs}, manager/{lifecycle.rs, owner_action/actions.rs}, runtime/{worker_pool.rs, store_limits/{types.rs, runtime_exec.rs, runtime_lifecycle.rs, host_read_ext.rs}}, js_runtime/bootstrap_sdk_ext.rs}, hooks/types/dispatch_custom.rs, storage/commerce/{mod.rs, orders_gateway.rs, checkout.rs, order_types.rs}}`, `cms/crates/opendash-plugin-sdk/src/host_ext.rs`, `cms/sdk/js/opendash.d.ts` | Create/Modify | S01 | Tách `commerce_ops.rs` (`<= 380` LOC) giữ `policy.rs <= 591` LOC; nối `RecoveryState`, `public_origin`, `active_mutation_lease` (`MutationLease::clone`) qua `RuntimeExecExtras`/`WorkerExecParams`/`HostReadExtras`; giữ `dispatch_depth <= 4` qua `spawn_commerce_custom_hook_with_depth`; thực thi `BEGIN IMMEDIATE` `orders_gateway.rs` theo cột `0078`/`0081`. |
| `cms/crates/opendash-server/src/{app_setup.rs, cli_main.rs, routes/{extensions/{mod.rs, root_fallback.rs}, commerce/{admin_orders.rs, public_checkout.rs}}, builtin_themes/opendash-commerce.js}` | Modify | S01 | Truyền `active_mutation_lease` & `with_public_origin`; widen `resolve_commerce_public_origin` (`pub(crate)`); áp dụng `filter:commerce/checkout_redirect` (`6s` timeout, hỗ trợ `Replayed`) + validator `opendash-commerce.js`. |
| `cms/examples/plugins/vietqr-webhook-plugin/{manifest.json, plugin.js, README.md, languages/*}`, `cms/scripts/check-i18n-inventory.json` | Create/Modify | S02 | Plugin mẫu JS zero-build schema 4 đối soát HMAC-SHA256 (`od.secret.get().value`), UPSERT `webhook_receipts` + `AdminPageDecl` (`iframe`, route `reconcile-status-page`), đăng ký i18n inventory. |
| `cms/migrations/0083_commerce_phase3.sql`, `cms/crates/opendash-core/src/commerce/validation.rs`, `cms/crates/opendash-engine/src/{storage/{commerce/{mod.rs, reviews.rs, provisioning.rs, storefront_hydration.rs}, customers.rs, template_queries/{bridge.rs, commerce_queries.rs}, seo/home_seo.rs, page/{read.rs, tests/s02_block_registry_tests.rs}, restore/budget_tests.rs}, page/blocks_commerce.rs, content_render/document_compose.rs}`, `cms/crates/opendash-embedded-assets/src/builtin_blocks.rs`, `cms/crates/opendash-server/src/{builtin_blocks/product-reviews/block.json, builtin_themes/opendash-commerce.js, routes/{commerce/{mod.rs, public_reviews.rs, admin_reviews.rs, rate_limit.rs}, public_content/assets_and_sitemap/render_entry_response_with_cache.rs, api_v1/{commerce.rs, openapi.rs}, mcp_http/{dispatch.rs, tools_commerce.rs}}, mcp/tools.rs}`, `cms/admin/src/{api/commerceReviews.ts, features/commerce/{CommerceReviewsPage.tsx, CommerceSettingsPage.tsx}, shell/{router.ts, CommerceOutlet.tsx, AdminShellMenu.tsx}}`, `cms/admin/scripts/test-admin-navigation.mjs`, `cms/l10n/*`, `cms/scripts/check-standards.py` | Create/Modify | S03 | Bảng `commerce_product_reviews` (`+3` → `468/1,024`), `GET`/`POST` reviews chống email spoofing/24h `strftime` DB spam, `AggregateRating` `<= 12 KiB` cap, `core/product-reviews` (`66` blocks), `#/commerce/reviews` Style A (`commerceReviews.ts`), REST v1 + MCP HTTP/stdio, `PUBLIC_COMMERCE_MUTATIONS`. |
| `cms/examples/themes/opendash-storefront-theme/*`, `cms/fixtures/storefront-demo/{blueprint.json, README.md}`, `.agents/skills/{opendash-theme-authoring, opendash-stitch-to-theme, opendash-theme-qa, opendash-plugin-authoring}/*`, `cms/packages/opendash-theme-kit/*`, `cms/scripts/{run-tests.py, check-i18n-inventory.json}` | Create/Modify | S04 | Storefront Starter Theme (`templates/commerce/*.html`, Token-First V2) + Demo Blueprint + cập nhật 4 skills (`66` blocks, `27` permissions, `templates/commerce/*.html`) & `check_{theme,plugin}_quality.py` + `opendash-theme-kit` + i18n/test inventory. |
| `cms/crates/opendash-server/tests/{commerce.rs, commerce/phase3_gateway_reviews.rs}`, `cms/scripts/commerce_core_e2e.py`, `docs/product/PRODUCT_REQUIREMENTS.md`, `docs/contracts/{M8_WRITER_INVENTORY.md, PLUGIN_ABI.md}` | Create/Modify | S05 | Rust integration tests + Playwright E2E đầy đủ Phase 3 + đồng bộ contracts + Tầng 1/2 & `/egm-drift-report`. |

---

### Slice S00 — Sync `origin/main` (`v0.2.0`), 7-Crate Commerce Placement & Migration Renumbering (`0081`–`0082`)
- **Dependencies:** `v0.2.0` hoàn tất trên `origin/main`, Owner duyệt Phase 3 spec (Bước 4).
- **File Ownership:**
  - `cms/migrations/{0081_commerce_core.sql, 0082_commerce_phase2.sql}` *(dời từ `0078`–`0079`)*
  - `cms/crates/opendash-core/src/{commerce/*, blueprint/*}`
  - `cms/crates/opendash-embedded-assets/src/{builtin_blocks.rs, builtin_themes.rs}`
  - `cms/crates/opendash-engine/src/{lib.rs, builtin_themes.rs, theme/{auto_discover.rs, package_limits.rs}, content_render/document_compose.rs, hooks/types/dispatch_custom.rs, smtp/{mod.rs, service.rs, commerce_mail.rs}, page/blocks_commerce.rs, storage/{mod.rs, commerce/*, settings/commerce_settings.rs, blueprint/*, seo/home_seo.rs, page/{types.rs, read.rs, tests/s02_block_registry_tests.rs}, template_queries/{bridge.rs, commerce_queries.rs}, restore/{mod.rs, budget_tests.rs}}}`
  - `cms/crates/opendash-server/src/{app.rs, app_origin.rs, app_setup.rs, routes/{mod.rs, builder.rs, seo.rs, public_content/*, extensions/root_fallback.rs, commerce/*, api_v1/{mod.rs, openapi.rs, commerce.rs}, mcp_http/*}, mcp/tools.rs, builtin_blocks/*, builtin_themes/*}`
  - `cms/crates/opendash-server/tests/{commerce.rs, commerce/*}`
  - `cms/scripts/{run-tests.py, check-standards.py, loc-baseline.json, check-i18n-inventory.json}`
- **Acceptance Criteria:**
  1. `git merge origin/main` sạch xung đột; không còn bất kỳ tệp `0078_commerce*` hay `0079_commerce*` nào; `0081`/`0082` nối tiếp đúng sau `0080` (`compiled_schema_budget` đạt `465 / 1,024`; `budget_tests.rs` kiểm đủ tới `82`).
  2. Toàn bộ `sqlx::query*` Commerce nằm trong `opendash-engine/src/storage/`, `opendash-embedded-assets` nhúng đủ `65` blocks (`59` CMS + `6` Commerce Phase 1–2, `s02_block_registry_tests.rs` = `65`) + `PUBLIC_COMMERCE_JS` + `9` Commerce fallback HTML; `package_limits.rs` & `auto_discover.rs` giữ allowlist `"commerce"` / `"templates/commerce"`; `app.rs` giữ `<= 883` LOC qua `.merge(commerce::router())`; `run-tests.py --group commerce` ánh xạ cả `opendash-engine --lib` & `UNIT_FILTER_SERVER_PREFIXES` (`routes::commerce::`); `check-tier1-fast.py` và `cargo check --workspace --tests` pass `0` lỗi trước `S01`.
- **Rollback:** `git reset --hard <pre-S00-spec-commit>` *(commit spec trước bước merge `origin/main`)* để quay lại trạng thái tiền đồng bộ.

### Slice S01 — Bidirectional `od.commerce.*` Plugin Host ABI & `filter:commerce/checkout_redirect`
- **Dependencies:** `S00`.
- **File Ownership:**
  - `cms/crates/opendash-core/src/{plugin/{permissions.rs, permissions_validate.rs, routes_actions.rs}, commerce/{mod.rs, validation.rs}, schemas.rs}` *(Validation phần `checkout_redirect`)*
  - `cms/crates/opendash-engine/src/{plugin/{host_ops/{mod.rs, types.rs, types_ext.rs, policy.rs, commerce_ops.rs}, manager/{lifecycle.rs, owner_action/actions.rs}, runtime/{worker_pool.rs, store_limits/{types.rs, runtime_exec.rs, runtime_lifecycle.rs, host_read_ext.rs}}, js_runtime/bootstrap_sdk_ext.rs}, hooks/types/dispatch_custom.rs, storage/commerce/{mod.rs, orders_gateway.rs, checkout.rs, order_types.rs}}`
  - `cms/crates/opendash-server/src/{app_setup.rs, cli_main.rs, routes/{extensions/{mod.rs, root_fallback.rs}, commerce/{admin_orders.rs, public_checkout.rs}}, builtin_themes/opendash-commerce.js}` *(Phần client redirect guard trong `opendash-commerce.js`)*
  - `cms/crates/opendash-plugin-sdk/src/host_ext.rs`, `cms/sdk/js/opendash.d.ts`
- **Acceptance Criteria:**
  1. Plugin khai báo `commerce_read` / `commerce_write` bị chặn ở `manifest_schema < 4` hoặc thiếu `min_host_version`; `ExtensionOwnerKind::Theme`, `FilterContactBeforeSubmit`, Recovery Safe Mode, hoặc action/route thiếu capability đều bị từ chối rõ mã lỗi (`permission_denied:` / `service_unavailable:`); `policy.rs` giữ `<= 595/600` LOC nhờ `commerce_ops.rs`; `active_mutation_lease` (`MutationLease::clone`) nối trọn qua `RuntimeExecExtras` → `WorkerExecParams` → `HostReadExtras` giữ an toàn cả commit lẫn email/hook hậu commit khi bảo trì drain.
  2. `od.commerce.markOrderPaid` ghi đúng cột `0078` (`0081`) trên `commerce_orders` & `commerce_payments`, chống replay xuyên đơn và chống thanh toán đơn `cancelled`/`returned` bằng chỉ mục `UNIQUE (gateway_id, external_tx_id)`, kiểm khớp `expected_amount_minor` + `currency_code`, idempotent không gửi trùng email/hook, tách email khỏi `dispatch_depth` nhưng giữ trần hook `<= 4` qua `spawn_commerce_custom_hook_with_depth`, và tách đúng `PluginOrderView` (`payment_status`, `paid_at`, không lộ `internal_note`).
  3. `filter:commerce/checkout_redirect` hỗ trợ timeout `6s` (bao gồm nhánh `Replayed` chưa trả), dùng `return_url` từ `resolve_commerce_public_origin` (cấm `Host` header), và qua `validate_checkout_redirect_url` (`https://` hoặc `/...` không chứa `//`/`\`/control chars) cả server lẫn client.
- **Rollback:** Revert commit `S01`.

### Slice S02 — Official VietQR Auto-Reconciliation Webhook Plugin (`vietqr-webhook-plugin`)
- **Dependencies:** `S01`.
- **File Ownership:**
  - `cms/examples/plugins/vietqr-webhook-plugin/{manifest.json, plugin.js, README.md, languages/vietqr-webhook-plugin.pot, languages/vietqr-webhook-plugin-vi.po}`
  - `cms/scripts/check-i18n-inventory.json` *(Đăng ký catalog `vietqr-webhook-plugin`)*
- **Acceptance Criteria:**
  1. `manifest.json` đạt `manifest_schema: 4`, `min_host_version` tương thích workspace, dùng `AdminPageDecl` (`render_mode: "iframe"`, `route_id: "reconcile-status-page"` kebab-case + HTML standalone sạch không inline `<script>`/`on*`) và pass `opendash --check-plugin` + `check_plugin_quality.py` + `check-i18n.mjs --strict`.
  2. `plugin.js` đọc secret bằng `od.secret.get("webhook_secret")?.value`, xác thực HMAC-SHA256 thời gian hằng trên `env.payload.raw_body` (`401` nếu sai, `503` nếu chưa cấu hình), kiểm `Number.isSafeInteger(amount) && amount > 0`, UPSERT `webhook_receipts` cho phép thử lại khi lỗi tạm thời, khớp mã đơn có ranh giới biên `/i`, và trả `idempotent: true` khi lặp `transaction_ref` đã `'paid'`.
- **Rollback:** Revert commit `S02`.

### Slice S03 — Product Reviews & Ratings (`0083`), `core/product-reviews`, `AggregateRating` JSON-LD & Style A `#/commerce/reviews`
- **Dependencies:** `S00`, `S01` *(tuần tự nối sau `S01` trên `validation.rs`, `opendash-commerce.js`, `storage/commerce/mod.rs`)*.
- **File Ownership:**
  - `cms/migrations/0083_commerce_phase3.sql`
  - `cms/crates/opendash-core/src/commerce/validation.rs` *(Bổ sung `ReviewsSettings`)*
  - `cms/crates/opendash-engine/src/{storage/{commerce/{mod.rs, reviews.rs, provisioning.rs, storefront_hydration.rs}, customers.rs, template_queries/{bridge.rs, commerce_queries.rs}, seo/home_seo.rs, page/{read.rs, tests/s02_block_registry_tests.rs}, restore/budget_tests.rs}, page/blocks_commerce.rs, content_render/document_compose.rs}`
  - `cms/crates/opendash-embedded-assets/src/builtin_blocks.rs`
  - `cms/crates/opendash-server/src/{builtin_blocks/product-reviews/block.json, builtin_themes/opendash-commerce.js, routes/{commerce/{mod.rs, public_reviews.rs, admin_reviews.rs, rate_limit.rs}, public_content/assets_and_sitemap/render_entry_response_with_cache.rs, api_v1/{commerce.rs, openapi.rs}, mcp_http/{dispatch.rs, tools_commerce.rs}}, mcp/tools.rs}`
  - `cms/admin/src/{api/commerceReviews.ts, features/commerce/{CommerceReviewsPage.tsx, CommerceSettingsPage.tsx}, shell/{router.ts, CommerceOutlet.tsx, AdminShellMenu.tsx}}`, `cms/admin/scripts/test-admin-navigation.mjs`
  - `cms/l10n/{error_codes.json, opendash.pot, vi.po}`
  - `cms/scripts/check-standards.py`
- **Acceptance Criteria:**
  1. `0083_commerce_phase3.sql` nâng compiled schema lên `468 / 1,024` (`budget_tests.rs` `80..83`); `purge_commerce_data` & xóa `customer` dọn/ẩn danh sạch dữ liệu; `post_product_review_handler` nằm trong `PUBLIC_COMMERCE_MUTATIONS`, kiểm sản phẩm `published` & chưa trash, chống giả mạo `verified_purchase` (chỉ từ `od_customer_session` / `od_receipt` / `order_number + lookup_token`), giới hạn `2 / 24h` trong SQLite, và **không bao giờ** lộ `author_email` ra Public/REST v1/MCP.
  2. `AggregateRating` + `Review` (`reviewBody <= 300` chars) luôn giữ JSON-LD dưới `12 KiB` (`< 16 KiB`) và chỉ phát khi `approved_count >= 1`; `core/product-reviews` đưa `EMBEDDED_CORE_BLOCK_SOURCES.len()` lên **`66`**; Admin `#/commerce/reviews` (`commerceReviews.ts` tách riêng giữ dưới `<= 600` LOC) đạt Style A, i18n `--strict` `0` lỗi và MCP HTTP/stdio + `test:nav` pass.
- **Rollback:** Revert commit `S03` và xóa `0083_commerce_phase3.sql`.

### Slice S04 — Official Storefront Starter Theme, Demo Blueprint & Skills Suite V3 + `opendash-theme-kit`
- **Dependencies:** `S01`, `S03`.
- **File Ownership:**
  - `cms/examples/themes/opendash-storefront-theme/*`
  - `cms/fixtures/storefront-demo/{blueprint.json, README.md}`
  - `.agents/skills/{opendash-theme-authoring, opendash-stitch-to-theme, opendash-theme-qa, opendash-plugin-authoring}/*`
  - `cms/packages/opendash-theme-kit/*`
  - `cms/scripts/{run-tests.py, check-i18n-inventory.json}` *(Đăng ký `opendash-storefront-theme` & phân loại `storefront-demo/`)*
- **Acceptance Criteria:**
  1. `opendash-storefront-theme` (gồm `templates/commerce/*.html`, `single-product.html`, `patterns/*.json`, `.mo` dịch `en`/`vi`) pass `opendash --check-theme`, `check_theme_quality.py` và `check-i18n.mjs --strict`; `storefront-demo/blueprint.json` tuân thủ `BlueprintCommerceSpec` (`deny_unknown_fields`) và nạp sạch trên site mới.
  2. `check_theme_quality.py` (`BUILTIN_CORE_BLOCKS = 66`, `PATTERN_DISALLOWED_CORE_BLOCKS`, `templates/commerce/*.html`), `check_plugin_quality.py` (`PERMISSION_KEYS = 27`, `commerce_read`/`commerce_write`), `sync_contract_check.py --report-core-drift` (`0` sai lệch), `check-agent-artifacts.py`, và `pack-plugin.py --verify` đều pass `0` lỗi.
- **Rollback:** Revert commit `S04`.

### Slice S05 — Integration Tests, Chrome Playwright E2E, Contracts Sync & Pre-Release Verification Gate
- **Dependencies:** `S01`–`S04`.
- **File Ownership:**
  - `cms/crates/opendash-server/tests/{commerce.rs, commerce/phase3_gateway_reviews.rs}`
  - `cms/scripts/commerce_core_e2e.py`
  - `docs/{product/PRODUCT_REQUIREMENTS.md, contracts/M8_WRITER_INVENTORY.md, contracts/PLUGIN_ABI.md}`
- **Acceptance Criteria:**
  1. Rust integration tests (`phase3_gateway_reviews.rs`) kiểm chứng đủ `0080 -> 0083` upgrade + `.odbackup.age` restore, `od.commerce.*` permissions & Safe Mode gate, `markOrderPaid` idempotent webhook / cross-order conflict / cancelled order / `amount_mismatch` / depth `<= 4`, `filter:commerce/checkout_redirect` HTTPS + `Replayed` + anti-open-redirect, luồng review/`verified_purchase`/chống email spoofing/`16 KiB` JSON-LD/ẩn `author_email`, và nạp `opendash-storefront-theme` + `storefront-demo/blueprint.json`.
  2. Chrome Playwright `commerce_core_e2e.py` pass trọn vẹn Desktop (`1440×900`) & Mobile (`390×844`) gồm tạo đơn → bắn VietQR IPN giả lập → mở khóa tải số → gửi & duyệt đánh giá sao → xem giao diện `opendash-storefront-theme` (`0` console/page error, `0` tràn ngang); chạy Tầng 1 (`run-tests.py --changed --runner nextest`) và `/egm-drift-report` (`0` Blocker) trước Bước 6 báo cáo Owner, sẵn sàng chạy Tầng 2 `--group all --release` trước merge PR `#698`.
- **Rollback:** Revert commit `S05`.

---

### Verification Plan

Tuân thủ quy trình kiểm chứng 3 Tầng trong [AGENTS.md](../../AGENTS.md):

- **Tầng 0 (sau mỗi Slice trung gian `S01`..`S04` — không chạy full test suite):**
  ```bash
  python3 cms/scripts/run-tests.py --check
  npm --prefix cms/admin run typecheck   # khi sửa cms/admin/
  ```
- **Tầng 1 (gom 1 đợt sau khi xong `S05`, trước Bước 6 báo cáo Owner):**
  ```bash
  python3 cms/scripts/check-tier1-fast.py
  npm --prefix cms/admin run typecheck && npm --prefix cms/admin run build
  node --test cms/admin/scripts/test-i18n-completeness.mjs
  npm --prefix cms/admin run test:nav
  python3 .agents/skills/opendash-theme-authoring/scripts/sync_contract_check.py --report-core-drift
  python3 .agents/skills/opendash-plugin-authoring/scripts/check_plugin_quality.py --self-test
  python3 .agents/skills/opendash-theme-authoring/scripts/check_theme_quality.py --self-test
  python3 cms/packages/opendash-theme-kit/pack-plugin.py --verify
  cargo test --manifest-path cms/Cargo.toml -p opendash-engine --lib storage::restore::budget_tests::compiled_schema_budget -- --nocapture
  python3 cms/scripts/run-tests.py --changed --runner nextest
  python3 cms/scripts/commerce_core_e2e.py
  git diff --check
  ```
- **Tầng 2 (trước Bước 7 chốt merge PR `#698` sau đợt phát hành Core CMS `v0.2.0`):**
  ```bash
  python3 cms/scripts/run-tests.py --group all --release
  ```
