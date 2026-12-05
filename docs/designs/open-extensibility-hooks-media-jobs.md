# Open Extensibility Bus: Dynamic Custom Hooks, Multipart Media Uploads, Taxonomy Write & Persistent Plugin Jobs (Package 4)

- **Status:** Approved
- **Approved By:** Owner
- **Approval Evidence:** Owner confirmed approval in chat on 2026-12-05 ("duyệt").
- **Goldfish Review:** Round 1 completed & resolved (`egm-design` + `egm-codebase-details` · 2026-12-05 · `0` remaining Blocker/Major; see [goldfish_review_report.md](reviews/open-extensibility-hooks-media-jobs/goldfish_review_report.md)).
- **Author:** Orion / Elephant
- **Created:** 2026-12-05
- **Baseline:** `origin/main@22d93c80e` (post-Package 3 `#694` + CodeGraph standardization `#695`)
- **Related ADRs & Specs:** [ADR-0023](../decisions/ADR-0023-open-extensibility-hooks-media-and-jobs.md), [ADR-0022](../decisions/ADR-0022-plugin-admin-ui-customer-isolation-and-templates.md), [ADR-0021](../decisions/ADR-0021-open-plugin-platform-and-isolated-plugin-db.md), [ADR-0020](../decisions/ADR-0020-open-by-default-trusted-extensions.md), [PLUGIN_ABI.md](../contracts/PLUGIN_ABI.md), [M8_WRITER_INVENTORY.md](../contracts/M8_WRITER_INVENTORY.md), [Package 1 Spec](open-theme-content-and-query-freedom.md), [Package 2 Spec](open-plugin-engine-sql-http-mail-crypto.md), [Package 3 Spec](open-plugin-ui-metabox-customer-templates.md)
- **Reserved Migration:** `0077_plugin_jobs.sql` (`+4` schema objects on `opendash.sqlite`: `plugin_jobs` table + `sqlite_autoindex_plugin_jobs_1` + `idx_plugin_jobs_due` + `idx_plugin_jobs_idempotency` -> `409 / 1,024`, well below the 75% `768` warning threshold)
- **New Dependencies:** `0` (zero new Cargo crates or npm packages)
- **Feature Branch:** `feat/open-extensibility-hooks-media-jobs`

---

## Overview

Sau khi hoàn thiện Gói 1 ([`#690`](https://github.com/thientran2359/opendash-cms/pull/690)), Gói 2 ([`#691`](https://github.com/thientran2359/opendash-cms/pull/691)) và Gói 3 ([`#694`](https://github.com/thientran2359/opendash-cms/pull/694)), OpenDash chuẩn bị đưa **Commerce Core** vào thẳng lõi Rust/SQLite. Để Commerce Core và mọi plugin mở rộng (cổng thanh toán, vận chuyển, ERP, đánh giá có ảnh, automation webhook) kết nối tự do kiểu WordPress + WooCommerce mà không gặp nút thắt nền tảng về sau, **Gói 4 (`open-extensibility-hooks-media-jobs`)** bổ sung 4 trụ cột còn thiếu:

1. **Dynamic Custom Hooks & Filters Bus + Priority (`S01`):** Mở rộng `HookDispatcher`, `PluginManifest` (`hooks`/`filters` kèm `priority`) và JS/Rust SDK (`od.on`, `od.addFilter`, `od.emit`, `od.applyFilters`) cho custom hook/filter theo namespace (`commerce/order_paid`, `filter:commerce/payment_gateways`, `plugin_a/*`) kèm kiểm soát semaphore tái nhập riêng (`dispatch_depth <= 4`) và chặn leo thang quyền.
2. **RFC 7578 Multipart Form Upload & `od.media.{upload, delete}` (`S02`):** Chuyển body parser route sang `axum::body::Body` kiểm soát sau bước xác thực/Origin/rate-limit, bổ sung parser `multipart/form-data` thuần Rust stdlib kèm `TempUploadStore` cấp `upload_token`, tái sử dụng `decode_image` + WebP variants (`media/ingest.rs`) và `tombstone_media_in_tx` + `execute_delete_job`.
3. **`od.taxonomy` Write & Mở rộng `od.content.list` (`S03`):** Bổ sung `od.taxonomy.{create, update, delete}` (qua internal actor helper không đòi `SessionContext`) và lọc `term_slug`, `taxonomy_key`, `search`, `sort`, scalar `field_filters` ACL-safe ngay trong SQL cho `od.content.list`.
4. **Persistent Plugin Job Queue (`0077_plugin_jobs.sql`) & Dynamic Outbound HTTP (`S04`):** Hàng đợi công việc nền bền vững cho plugin (`od.jobs.enqueue`, `od.jobs.status`, `od.onJob`) kèm `tokio::sync::Notify` wakeup tức thì, per-job `MutationLease`, Safe Mode pause, startup recovery, backoff/retry, quản trị Admin API và opt-in `permissions.http: ["*"]` / `["https://*"]` (port `80`/`443`) giữ nguyên hàng rào chống SSRF.
5. **SDKs, Schemas, Contracts, i18n, Integration Tests & Chrome Playwright E2E (`S05`):** Hoàn thiện TS/Rust SDK, JSON Schemas, tài liệu hợp đồng (`PLUGIN_ABI.md`, `M8_WRITER_INVENTORY.md`), l10n strict và kiểm thử đầy đủ.

---

## The Problem

Đối chiếu trực tiếp mã nguồn thực tế trên `origin/main@22d93c80e`:

| Giới hạn hiện tại | Vị trí mã nguồn thực tế | Hệ quả đối với Commerce Core & Plugin mở rộng |
| :--- | :--- | :--- |
| `HookEvent` là enum đóng 19 event cố định; `od.emit` chỉ có ở Rust nội bộ và không trả filter chain | `cms/crates/opendash-core/src/hooks.rs#L71-L167`, `cms/crates/opendash-server/src/hooks/types/dispatch_core.rs#L3-L100`, `cms/crates/opendash-server/src/plugin/manager/subscriptions/{registration.rs#L59-L130, lifecycle.rs#L242-L246}` | Commerce Core hoặc Plugin A không thể phát `commerce/order_paid` hay `filter:commerce/payment_gateways` cho Plugin B/C nối vào theo `priority`; route `capabilities: []` bị hạ thành `None`. |
| Route mở rộng ép `DefaultBodyLimit::max(MAX_PLUGIN_JSON_BYTES)` (`1 MiB`) / `MAX_ZIP_BYTES` (`64 KiB` ở fallback) & chưa hỗ trợ `multipart/form-data`; `od.media` mới chỉ có `get` | `cms/crates/opendash-server/src/app.rs#L148-L181,854`, `cms/crates/opendash-server/src/routes/{public.rs#L125-L169, api_v1/media.rs#L57-L150, media/metadata.rs#L109-L125, extensions/root_fallback.rs#L77-L131}`, `cms/crates/opendash-server/src/plugin/runtime/store_limits/host_read.rs#L336-L380` | Không thể upload ảnh review/chứng từ qua route plugin (>64 KiB/1 MiB bị 413), thiếu `upload_token` chống phình IPC, và `HostReadRequest::MediaGet` còn hardcode `"alt": null`. |
| `od.taxonomy` chỉ có `list`; `create_term_full`/`patch_term_full`/`delete_term` bắt buộc `&SessionContext`; `od.content.list` chỉ lọc cơ bản | `cms/crates/opendash-server/src/storage/taxonomy/{types/create_term_with_locale.rs#L45-L99,258-L295, delete_term.rs#L9-L16, definitions.rs#L565-L599}`, `cms/crates/opendash-server/src/storage/entries/{list_query.rs#L15-L99, fences_and_terms.rs#L170-L212}`, `cms/crates/opendash-server/src/plugin/runtime/store_limits/host_read.rs#L167-L335` | Plugin không có `SessionContext` để ghi taxonomy; `list_host_entries_in_tx` không lọc `term_slug`/`search`/`sort`/`values_json` và `PublicExposure::Public` phải được bảo vệ chặt khi lọc. |
| Plugin chỉ có `onCron` định kỳ trong `main.rs#L497`; `permissions.http` đòi host tĩnh; `egress.rs` còn sót chuỗi lỗi `"1 MB"` và khe IP/path SSRF | `cms/crates/opendash-server/src/main.rs#L497-L503`, `cms/crates/opendash-server/src/plugin/{cron.rs#L77-L160, egress.rs#L10-L53,265-360}`, `cms/crates/opendash-core/src/plugin/{permissions.rs#L59-L193,364-371, routes_actions.rs#L232-L277,454-558}` | Tác vụ sau thanh toán (webhook, sync kho, gửi mail hàng loạt) không enqueue/retry ngay được; URL webhook động bị từ chối nếu không sửa `plugin.json`. |

---

## Goals & Non-Goals

### Goals
- Triển khai trọn bộ 4 trụ cột Gói 4 tương thích ngược với `manifest_schema` `1`–`4` (khai báo tính năng mới của Gói 4 yêu cầu `manifest_schema >= 4` trên `PluginManifest`), dùng `0` crate Rust hoặc package npm mới.
- Giữ ranh giới bảo mật & tài nguyên lõi: kiểm tra capability tường minh trên mọi action/route (không bỏ qua kiểm tra khi `route.capabilities` rỗng `[]`), dùng `nested_custom_hook_semaphore` + `dispatch_depth <= 4` để tránh deadlock semaphore `2`/`4` permits, chỉ đọc body multipart sau bước kiểm tra auth/rate-limit/Origin, cấm `od.media.delete`/`od.taxonomy.*` trên `Public` routes, giữ nguyên DNS-pinned SSRF fencing (mở wildcard port `80`/`443`), và giữ toàn bộ file `.rs`/`.ts`/`.tsx` `<= 600` LOC (file legacy nằm dưới mức `loc-baseline.json`).

### Non-Goals
- **Commerce Core** (sản phẩm, giỏ hàng, đơn hàng, tồn kho) thuộc đặc tả riêng tiếp theo chạy trên nền Gói 1–4.
- Không mở rộng `FilterRender` (`filter:render/*`) hay `FilterProjection` để gọi custom hook liên-plugin đồng bộ trong lúc render HTML.
- Không hỗ trợ upload video hoặc file tùy ý ngoài pipeline ảnh `decode_image` hiện có (`JPEG`, `PNG`, `WebP`) trong `od.media.upload` của Gói 4.
- Không bổ sung Node.js native runtime hay tiêm script trực tiếp vào React DOM của Admin shell.

---

## Critical User Journeys (CUJs)

### CUJ 1: Commerce Core / Plugin A phát Custom Hook & Filter Priority sang Plugin B và Plugin C
- **Given:** Hai plugin `gateway-vnpay` (`priority: 5`) và `gateway-stripe` (`priority: 15`) khai báo `manifest_schema: 4` và đăng ký `filter:commerce/payment_gateways` + `commerce/order_paid` trong `manifest.json` (`hooks`/`filters`), còn `shop-core` khai báo `permissions.custom_hooks_emit: ["commerce/*"]`.
- **When:** `shop-core` gọi `od.applyFilters("filter:commerce/payment_gateways", [], { total: 500000 })` rồi gọi `od.emit("commerce/order_paid", { order_id: 101 })`.
- **Then:** Filter pipe giá trị tuần tự từ `gateway-vnpay` (`priority: 5`) sang `gateway-stripe` (`priority: 15`) qua `nested_custom_hook_semaphore` và trả mảng kết hợp về `shop-core`; `commerce/order_paid` kích hoạt subscribers theo priority; nếu chuỗi vượt quá `MAX_CUSTOM_HOOK_DEPTH = 4` host chặn bằng `recursion_limit_exceeded`.

### CUJ 2: Khách gửi Ảnh Review qua `multipart/form-data` & Gắn vào Bài/CPT (`od.media.upload` / `delete`)
- **Given:** Plugin `product-reviews` khai báo `manifest_schema: 4`, `permissions.media_write: true`, `media_read: true`, `content_write: ["product_review"]`, và route `POST /reviews/submit` đặt `accepts_multipart: true` cùng `capabilities: ["media_write", "content_write", "db_write"]`.
- **When:** Trình duyệt gửi `multipart/form-data` gồm `rating=5` và file ảnh PNG hợp lệ trên trường `photo`.
- **Then:** Sau khi qua admission/rate-limit/Origin, parser `multipart.rs` đưa `rating` vào `req.form` và lưu file qua `TempUploadStore` cấp `req.files[0].upload_token`. Plugin gọi `od.media.upload({ upload_token, alt })` tạo asset WebP variants ở `uploads/YYYY/MM/`; khi gắn vào entry `product_review` (`od.content.save` -> `media_is_referenced == true`), `/media/{id}/file` phục vụ công khai bình thường (nếu chưa gắn entry, Admin xem qua `/api/admin/media/{id}/file`). Khi gỡ bài và gọi `od.media.delete({ media_id, expected_generation, expected_version })` từ Admin action, CMS tombstone và `execute_delete_job` dọn file sạch.

### CUJ 3: Plugin Đồng bộ Catalog qua `od.taxonomy` Write & Lọc `od.content.list`
- **Given:** Plugin `erp-sync` có `manifest_schema: 4`, quyền `taxonomy_write: true` và `content_read: ["post"]`, chạy qua Admin action (`ExecutionPrincipal::Admin`).
- **When:** Plugin gọi `od.taxonomy.create` tạo term `"dien-tu"` (auto slug hoặc explicit slug) rồi term con `"tai-nghe"`, gán bài và gọi `od.content.list({ type_key: "post", taxonomy_key: "category", term_slug: "dien-tu", search: "bluetooth", sort: "title_asc", field_filters: { brand: "sony" }, limit: 20 })`.
- **Then:** Cây term tạo đúng và `od.content.list` lọc + đếm `total` chính xác ngay trong SQL `values_json`, đồng thời chặn lọc trên các trường `Private` mà plugin không được phép đọc. Gọi `od.taxonomy.create` từ route `Public` bị từ chối với `permission_denied`.

### CUJ 4: Enqueue Background Job tức thì (`od.jobs.enqueue`), Webhook URL động (`permissions.http: ["https://*"]`) & Backup Restore
- **Given:** Plugin `webhook-relay` khai báo `manifest_schema: 4`, `permissions.jobs_enqueue: true`, `http: ["https://*"]` và cài `od.onJob("send_order_webhook", handler)`.
- **When:** Chủ shop cấu hình URL webhook động; khi đơn hàng phát sinh, plugin gọi `od.jobs.enqueue("send_order_webhook", { order_id: 101 }, { idempotency_key: "order-101" })`. Lần 1 server đích trả `500`, lần 2 trả `200`. Sau đó thực hiện Backup/Restore site.
- **Then:** Worker nền thức dậy qua `tokio::sync::Notify` (chỉ nhận `MutationLease` mới nếu không ở Safe Mode / maintenance trước khi tiêu thụ `attempts`), retry exponential backoff rồi `succeeded` ở lần 2; `od.http.request` tới URL webhook công khai port `443` thành công trong khi `127.0.0.1` / `169.254.169.254` / `:22` / `//api/admin/` bị chặn tuyệt đối; và khi Backup/Restore, `storage::restore` chạy `DELETE FROM plugin_jobs`.

---

## Technical Plan (Architecture)

### 1. Dynamic Custom Hooks & Filters Bus + Priority (`S01`)

#### Hợp đồng Kiểu, Manifest & Version Gate (`opendash-core`)
- Giữ nguyên enum `HookEvent` (`Copy`) cho 19 core events.
- Thêm `HookEventId` (`Core(HookEvent) | Custom(String)`):
  - Action/Hook hợp lệ: `<namespace>/<event>`, mỗi vế `^[a-z][a-z0-9_]{1,47}$`, **cấm/reserve** prefixes `core/`, `plugin/manual_run`, `action/`, `route/`, `cron/`, `job/`, và không trùng chuỗi 19 core events.
  - Filter hợp lệ: `filter:<namespace>/<event>`.
- Thêm `HookSubscriptionDecl` (`#[serde(untagged)] Simple(HookEventId) | Detailed { event: HookEventId, priority: Option<i32> }`) dùng cho `PluginManifest.hooks`, `PluginManifest.filters`, và giữ tương thích sạch trong `ThemeFunctionsSpec` + `plugin/package.rs` + `cms/admin/.../pluginPermissions.ts` (hiển thị chuỗi readable `"event"`).
- Mở rộng `PluginPermissions` thêm `custom_hooks_emit: Vec<String>` (valid pattern: exact `<ns>/<event>`, prefix `<ns>/*`, `filter:<ns>/<event>`, `filter:<ns>/*`, hoặc `"*"`).
- Bổ sung capability `"custom_hooks"` vào `validate_actions` và `validate_routes`.
- **Version Gate (`routes_actions.rs`):** Nếu `PluginManifest` sử dụng bất kỳ tính năng mới nào của Gói 4 (`HookSubscriptionDecl::Detailed`, custom hooks/filters, `custom_hooks_emit`, `accepts_multipart`, `media_write`, `taxonomy_write`, `jobs_enqueue`, `permissions.http` wildcard `"*"` / `"https://*"`, hoặc các capabilities mới), `PluginManifest::validate` yêu cầu `manifest_schema >= 4` (tương tự cơ chế `uses_v3_features` hiện có).

#### Điều phối Rust, Semaphore Chống Deadlock & JS API (`opendash-server`)
- **Chống `Arc` cycle & Semaphore Deadlock:**
  - `PluginManager` giữ `dispatcher: std::sync::OnceLock<Weak<HookDispatcher>>` (không bao giờ giữ `Arc<HookDispatcher>`, vì `HookDispatcher` đang giữ `Arc<PluginManager>`).
  - Trong `PluginRuntime`, thêm `nested_custom_hook_semaphore: Arc<tokio::sync::Semaphore>` (`MAX_NESTED_CUSTOM_HOOK_CONCURRENCY = 8`). Khi `dispatch_depth > 0`, `run_owner_action_with_principal` cấp permit từ `nested_custom_hook_semaphore` thay vì gọi `try_acquire_owned()` lên `admin_semaphore` (`4`) hoặc `background_public_semaphore` (`2`), tránh deadlock/false `ConcurrencyLimit` khi lồng tới `MAX_CUSTOM_HOOK_DEPTH = 4`.
  - Truyền `dispatch_depth: u8`, `custom_hook_calls_count`, `media_uploads_count`, và remaining caller `deadline` (`timeout_override`) từ server qua `WorkerExecParams` -> `HostContext` -> `WorkerInvocationRequest` -> `PluginEnvelopeV2` (server-owned 100%, không tin dữ liệu payload guest).
- **Chống leo thang quyền & Staging invariant:**
  - Sửa `subscriptions/lifecycle.rs#L242-L246` và `owner_action/actions.rs#L293-L334`: đối với `"custom_hooks"`, `"media_write"`, `"taxonomy_write"`, `"jobs"`, luôn kiểm tra tường minh `action_capabilities.as_deref().is_some_and(|c| c.iter().any(|x| x == req_cap))` trên mọi action/route — `route.capabilities: []` KHÔNG bao giờ mở quyền này!
  - `CustomHookEmit` và `CustomFilterApply` chỉ chạy từ `HookExecutionMode::{Standard, ContentAfterSave, AsyncPostCommit, RouteGet, RoutePost}` (**cấm** trong `ContentBeforeSave`, `FilterRender`, `FilterProjection`).
  - Lời gọi từ `RouteGet` truyền cờ `read_only_nested = true` khiến các listener lồng bên trong tiếp tục giữ `HookExecutionMode::RouteGet` (chặn ghi DB/KV/content/mail) và giữ nguyên `principal` của caller; đồng thời payload của custom hook/filter đính metadata `emitter_plugin_id` (nhấn mạnh trong `PLUGIN_ABI.md`: `od.kv.set` được staged đến cuối worker cha, còn `od.db.exec` commit ngay).
  - Giới hạn: `dispatch_depth < MAX_CUSTOM_HOOK_DEPTH` (`4`), tối đa `16` calls/`HostContext`, payload `<= 256 KiB`.
- **JS Runtime (`bootstrap_js.rs` & `bootstrap_sdk_ext.rs`):**
  - `od.on(event, fn, priority = 10)` và `od.addFilter(name, fn, priority = 10)` sắp nội bộ theo `priority` tăng dần.
  - Sửa bug trong `bootstrap_js.rs#L431-L444`: giữ nguyên hợp đồng `(env)` cho 7 core filters, còn với **custom filters (`filter:<ns>/<event>`)** truyền `(currentValue, context, env)` và **pipe** `currentValue = res` (nếu handler trả `undefined` thì giữ nguyên `currentValue` trước đó thay vì biến thành `null`).
  - Thêm `od.emit(event, payload)` và `od.applyFilters(name, value, context?)`.

---

### 2. Multipart Form Uploads & `od.media.{upload, delete}` (`S02`)

#### Streaming Body Safety & Pure-Std RFC 7578 Parser (`app.rs`, `routes/public.rs`, `routes/extensions/multipart.rs`)
- **Tránh lỗi `413` 1 MiB / 64 KiB và chống Pre-Auth RAM DoS:**
  - Trong `app.rs#L148-181`, nới outer `DefaultBodyLimit::max(MAX_MULTIPART_BODY_BYTES)` (`16 MiB`) trên `/api/p/*` và `/api/public/p/*` (hoặc `disable()` + đọc bounded inside handler), và trên `public_fallback_with_admin_bar` (`app.rs#L854`) chuyển `body` sang `axum::body::Body` (đọc tối đa `MAX_ZIP_BYTES` `64 KiB` cho mọi non-extension fallback route).
  - Trong `extensions/mod.rs`, `api_handlers.rs`, `root_fallback.rs`: nhận `axum::body::Body`, **chạy kiểm tra route (`resolve_extension_route`), access (`session`/`csrf`), `rate_limiter`, `Origin` check TRƯỚC**, sau đó mới kiểm `Content-Type` và gọi `axum::body::to_bytes(body, limit)` với `limit = MAX_MULTIPART_BODY_BYTES` (`16 MiB`, **chỉ** khi `resolved.route.accepts_multipart && is_multipart`) hoặc `MAX_PLUGIN_JSON_BYTES` (`1 MiB`). Cập nhật regexp `check-standards.py#L414-422` khớp `body: Body` / helper.
- **RFC 7578 Parser & `TempUploadStore`:**
  - `ExtensionRouteDecl.accepts_multipart: bool` chỉ hợp lệ khi `method` thuộc `Post | Put | Patch` và `access != RouteAccess::Webhook` (bảo toàn UTF-8 `raw_body` signature verify cho webhooks).
  - Parser `routes/extensions/multipart.rs` (`<= 280` LOC, thuần Rust stdlib) trích tối đa `64` text fields với **tổng bytes toàn bộ `req.form` `<= 2 MiB`** (luôn nằm gọn dưới `MAX_IPC_FRAME_BYTES = 8 MiB`), và tối đa `8` file (mỗi file `<= 8 MiB` = `MAX_MEDIA_BYTES`), chuẩn hóa MIME parameters (`image/png; ...` -> `image/png`, đồng thời fallback sniff `image::guess_format` khi browser gửi `application/octet-stream` cho JPEG/PNG/WebP).
  - `TempUploadStore` (`Arc<Mutex<HashMap<String, ScopedUploadEntry>>>`, dùng chuẩn stdlib như `ExtensionRouteRateLimiter`, **không thêm `DashMap`**) gắn vào `PluginManager` / `HookDispatcher` qua `upload_scope_id` (RAII guard tự dọn khi kết thúc HTTP request + giới hạn tổng bộ nhớ multipart in-flight toàn server `<= 64 MiB`). Payload `req.files[]` gửi `{ field, filename, content_type, size, upload_token, data_base64? }` — chỉ điền `data_base64` khi `size <= 128 KiB`.

#### Shared Media Pipeline & Host Ops (`media/ingest.rs`, `host_ops/media_ops.rs`)
- Trích xuất `upload_image_bytes` và `sanitize_filename` từ `routes/api_v1/media.rs#L103-L195` sang `cms/crates/opendash-server/src/media/ingest.rs` (đồng thời dọn đoạn decode lặp `L65-L88` trong `routes/api_v1/media.rs`). Hỗ trợ truyền `existing_lease: Option<&MutationLease>` (tránh re-acquire deadlock khi caller `RoutePost` đã giữ lease) và optional `title`/`alt_text` cho **insert mới** (khi trùng SHA-256 deduplication trên `allocate_or_save_with_variants`, trả asset hiện có và **không** cho phép `ExecutionPrincipal::Public` ghi đè `title`/`alt_text` của asset cũ).
- Thêm `permissions.media_write: bool` + capability `"media_write"`.
- `HostReadRequest::MediaUpload`:
  - Yêu cầu `permissions.media_write == true` + explicit capability `"media_write"` (trên `RoutePost` công khai chỉ hợp lệ khi route khai báo `"media_write"`), giới hạn `MAX_MEDIA_UPLOADS_PER_RUN = 5`.
  - Tiêu thụ 1 lần bytes từ `TempUploadScope` theo `upload_token` (gắn chặt với `upload_scope_id` + `owner_id`) hoặc `data_base64` (`<= 8 MiB`), gọi `media::ingest::upload_image_bytes`, sau đó gọi `storage::media::find_details` trả đầy đủ DTO chuẩn (cũng vá `MediaGet` trong `host_read.rs#L373` trả đúng `details.asset.alt_text`). Giữ nguyên bảo mật `/media/{id}/file` yêu cầu `media_is_referenced == true`.
- `HostReadRequest::MediaDelete`:
  - Yêu cầu `permissions.media_write == true`, explicit `"media_write"`, và **cấm tuyệt đối** trên `ExecutionPrincipal::Public` hoặc `execution_mode != Standard`.
  - Truyền `Arc<MediaStore>` vào runtime context; mở `BEGIN IMMEDIATE` với `MutationLease`, gọi `crate::media_lifecycle::tombstone_media_in_tx`, commit tx rồi gọi `crate::media_lifecycle::execute_delete_job(&db, media_store, job, &lease).await` để xóa thực sự khỏi disk & DB (từ chối nếu còn tham chiếu/pinned hoặc sai CAS).

---

### 3. `od.taxonomy` Write & Mở rộng `od.content.list` (`S03`)

#### Taxonomy Write (`taxonomy_ops.rs` & `storage/taxonomy/`)
- Bổ sung helpers nội bộ trong `storage/taxonomy/` (`TaxonomyWriteActor { System, User { id, role } }` + `&MutationLease` thay vì `&SessionContext`), xác minh user active via `is_actor_role_active`:
  - `create_term_for_host`: tự sinh `slug` từ `name` (dùng logic slugify sẵn có) nếu `slug` bị bỏ trống; hỗ trợ `kind`, `name`, `slug?`, `parent_id?`, `locale?`, `description?`, `sort_order?`, `featured_image_media_id?`, `values?`, `seo?` (`Admin`/`Editor`/`System`).
  - `patch_term_for_host`: kiểm tra CAS `expected_version`; giữ đúng quy tắc RBAC hiện hành (`Editor` sửa được extension fields; sửa core `name`/`slug`/`parent_id`/`description` hoặc `delete_term_for_host` đòi `Admin` hoặc `System`).
- Host ops `od.taxonomy.{create, update, delete}` kiểm tra `permissions.taxonomy_write == true` + explicit `"taxonomy_write"`, **cấm tuyệt đối** khi `principal == ExecutionPrincipal::Public` hoặc chế độ render.

#### Mở rộng `od.content.list` (`storage/entries/` & `host_read_ext.rs`)
- Mở rộng `HostReadRequest::ContentList` và JS `od.content.list`:
  - `limit`: `1..=100` (mặc định `20`).
  - `taxonomy_key: Option<String>` + `term_slug: Option<String>`: resolve term trong transaction với `resolved_locale`, yêu cầu `taxonomy_definitions.provider_status = 'active'` và `declaration_state = 'declared'`, đồng thời yêu cầu `taxonomy_definitions.public = 1` nếu `is_public_scope || principal != Admin`. Khi term không tồn tại hoặc lệch quyền -> trả rỗng (`items: [], total: 0`) thay vì lộ `400`/`403` về slug ẩn (khác với `validate_filter_in_tx` cũ).
  - `search: Option<String>`: `<= 120` chars, escape `\`, `%`, `_` và lọc `LIKE '%' || ? || '%' ESCAPE '\'` trên `e.title` và `e.slug` trước `LIMIT/OFFSET`.
  - `sort: Option<ContentListSort>`: `Newest` (`id DESC`), `Oldest` (`id ASC`), `TitleAsc` (`e.title COLLATE NOCASE ASC, e.id ASC`), `TitleDesc` (`e.title COLLATE NOCASE DESC, e.id DESC`), `MenuOrder` (`e.menu_order ASC, e.id ASC`), `UpdatedDesc` (`e.updated_at DESC, e.id DESC`), mở rộng an toàn trên `PublishedListSort` trong `fences_and_terms.rs`. Cũng bổ sung `menu_order` và `updated_at` trên payload chiếu `project_entry_for_host` khi khả dụng.
  - `field_filters: BTreeMap<String, Value>`: tối đa `4` khóa; với mỗi khóa, xác minh tồn tại trong `effective.effective_fields`, `plugin_can_read_field_for_owner(...) == true`, **AND** `(!is_public_scope || fe.definition.effective_acl().2 == PublicExposure::Public)`; chỉ cho phép `FieldType::{Text, Textarea, Select, RadioButtons, Number, Range, Boolean, Email, Url, Date, Datetime, Time, Color}` (khớp chính xác `"radio_buttons"`, loại `"checkbox"` vốn lưu mảng JSON); từ chối giá trị filter `Null`/`Array`/`Object`; dựng predicate trên cột **`e.values_json`** qua `sqlx::QueryBuilder` chia sẻ chung cho cả `COUNT(*)` lẫn `SELECT` (xử lý đúng SQLite `1`/`0` cho boolean trong `json_extract(e.values_json, '$.' || ?)`).

---

### 4. Persistent Plugin Job Queue (`0077_plugin_jobs.sql`) & Dynamic Outbound HTTP (`S04`)

#### Migration `0077_plugin_jobs.sql` (`+4` schema objects -> `409 / 1,024`)
```sql
CREATE TABLE plugin_jobs (
    id TEXT PRIMARY KEY,
    plugin_id TEXT NOT NULL REFERENCES plugins(id) ON DELETE CASCADE,
    job_name TEXT NOT NULL,
    idempotency_key TEXT,
    payload_json TEXT NOT NULL DEFAULT '{}',
    enqueued_by_principal TEXT NOT NULL DEFAULT 'system' CHECK (enqueued_by_principal IN ('admin', 'editor', 'public', 'system')),
    status TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'running', 'succeeded', 'failed')),
    attempts INTEGER NOT NULL DEFAULT 0,
    max_attempts INTEGER NOT NULL DEFAULT 5 CHECK (max_attempts BETWEEN 1 AND 10),
    available_at TEXT NOT NULL,
    locked_at TEXT,
    last_error TEXT,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
) STRICT;

CREATE INDEX idx_plugin_jobs_due
    ON plugin_jobs(status, available_at, created_at);

CREATE UNIQUE INDEX idx_plugin_jobs_idempotency
    ON plugin_jobs(plugin_id, job_name, idempotency_key)
    WHERE idempotency_key IS NOT NULL;
```
- **Restore & Uninstall Hygiene:**
  - `storage/restore.rs` chạy `DELETE FROM plugin_jobs;` ngay sau migration restore (xác minh trong `budget_tests.rs#L177` + `L236..`).
  - `storage/plugin/write.rs#L440-459` (`delete_plugin_owned_rows_in_tx`) và `package_installations/lifecycle.rs` xóa sạch `DELETE FROM plugin_jobs WHERE plugin_id = ?` khi uninstall plugin.

#### Worker Loop, Lease/Safe-Mode & Host Ops (`plugin/jobs.rs`, `routes/plugin/jobs.rs`)
- Mở rộng `EnvelopeKind::Job`, `permissions.jobs_enqueue: bool`, explicit capability `"jobs"`.
- `od.jobs.enqueue(jobName, payload?, opts?)`: hợp lệ trong `Standard`, `ContentAfterSave`, `AsyncPostCommit`, `RoutePost`, `Cron`, `Job` (**cấm** `RouteGet`/`ContentBeforeSave`/`FilterRender`/`FilterProjection`). Giới hạn `payload <= 256 KiB`, `delay_secs <= 86400`, `1,000` pending/running per plugin, idempotency trả job hiện tại; lưu `enqueued_by_principal` = caller's `ExecutionPrincipal`. Kích hoạt `PluginJobWakeup` (`tokio::sync::Notify`) sau khi handler hoàn tất (tránh job đọc trước dữ liệu chưa commit của `StagedCommitGuard`!).
- `od.jobs.status(jobId)`: đọc trạng thái job của chính `plugin_id`.
- `od.onJob(jobName, handler)` trong `bootstrap_js.rs`: thêm nhánh `if (kind === "job")` rõ ràng (tách biệt với `cron` và `hooks`). Khi job chạy từ `enqueued_by_principal == Public`, runtime đặt `effective_principal = ExecutionPrincipal::Public` cho các kiểm tra viết CMS lõi (`content_save`, `media_delete`, `taxonomy_write`), trong khi vẫn cho phép `od.db.*`, `od.http.request`, `od.mail.send`, `od.kv.*`, `od.emit` theo manifest của plugin -> chặn triệt để `Public` route mượn job để nâng quyền viết lõi!
- Scheduler `plugin/jobs.rs` (gọi từ helper trong `main.rs` bên cạnh `spawn_cron_scheduler`):
  - Startup chạy `recover_interrupted_plugin_jobs_on_startup` (trả các job `running` từ lần tắt server trước về `pending`).
  - Vòng lặp chờ `Notify` / `2s` interval / `maint_rx` / `shutdown_rx`; kiểm tra `!recovery.is_safe_mode() && !*maint_rx.borrow() && !*shutdown_rx.borrow()`, lấy `MutationLease` mới cho từng job (không giữ lease dài qua nhiều job làm quá `MAX_MAINTENANCE_DRAIN = 30s`), rồi mới atomic claim & chạy tuần tự theo batch (drain loop đến hết due jobs; nếu gặp `ConcurrencyLimit` hoặc `MaintenanceActive` trước khi chạy thì hoàn `status = 'pending'` **không** đốt `attempts`).
  - Backoff: `(30 * 2^(attempts - 1)).min(3600)` giây; terminal cleanup `> 7` ngày (`max 500`/pass).
- Admin Endpoints (`routes/plugin/jobs.rs` mount qua `routes/mod.rs`):
  - `GET /api/admin/plugins/{id}/jobs` (`require_admin`, lọc `?status=...`, limit `50`).
  - `POST /api/admin/plugins/{id}/jobs/{job_id}/retry` (`require_admin_with_csrf`, kiểm Safe Mode, `AdmittedMutation`, reset `status = 'pending'`, `attempts = 0`, `available_at = now`, gọi `PluginJobWakeup.notify_one()`).

#### Dynamic Outbound HTTP (`permissions.http` wildcard) & Hardened `egress.rs`
- Trong `permissions.rs` + `routes_actions.rs`: chấp nhận `"*"` (HTTP/HTTPS) và `"https://*"` (chỉ HTTPS) khi `manifest_schema >= 4`.
- Giữ nguyên DNS-pinning chống SSRF & gia cố 4 điểm thực tế:
  1. Wildcard `"*"` / `"https://*"` **chỉ** cho phép kết nối tới cổng web tiêu chuẩn **`80` hoặc `443`** (ngăn dùng webhook wildcard quét port nội bộ như `:22`, `:6379`, `:25`; port khác vẫn phải khai báo `permissions.network` cụ thể).
  2. `is_forbidden_internal_path` (`egress.rs#L272-L286`): gộp leading `//` thành `/` trước khi kiểm tra và bổ sung chặn `/api/v1`, `/mcp`, `/oauth`, `/auth`, `/api/customer`, `/api/public`.
  3. `is_http_allowed` ủy quyền thẳng sang `is_http_allowed_with_method("GET", target_url)` để kế thừa toàn bộ check traversal/credentials.
  4. `is_forbidden_ip` (`egress.rs#L35-L52`): chặn thêm IPv4-compatible IPv6 (`::/96`), 6to4 (`2002::/16`), Teredo (`2001::/32`); cập nhật 2 thông báo lỗi `"1 MB"` tại `egress.rs#L265,342` -> `"4 MiB"`.

---

### 5. SDKs, JSON Schemas, Contracts, i18n, Tests & Chrome E2E (`S05`)

- **TS SDK (`cms/sdk/js/opendash.d.ts`):** Thêm `OdUploadedFile`, `files?: OdUploadedFile[]` trên `OdRoutePayload`, optional `priority?: number` trên `od.on`/`od.addFilter`, `od.emit`/`od.applyFilters`, `od.media.{upload, delete}`, `od.taxonomy.{create, update, delete}`, mở rộng `OdContentListParams` (`term_slug`, `taxonomy_key`, `search`, `sort`, `field_filters`), thêm `od.jobs.{enqueue, status}` & `od.onJob`.
- **Rust SDK (`cms/crates/opendash-plugin-sdk/src/{host.rs, host_ext.rs, types.rs, mock.rs, lib.rs}`):** Bổ sung wrappers + `MockHost` parity + unit tests.
- **Schemas, Contracts & L10n:** Cập nhật `cms/crates/opendash-core/src/schemas.rs`, `docs/contracts/PLUGIN_ABI.md` (gồm cập nhật mục `EnvelopeKind::Cron` / `Job`, `MAX_HTTP_BODY_BYTES = 4 MiB`, staged KV vs sync custom hooks/jobs), `docs/contracts/M8_WRITER_INVENTORY.md`, `cms/l10n/{error_codes.json, opendash.pot, vi.po}`, `cms/scripts/check-i18n-inventory.json`.
- **Tests & E2E:** `cms/crates/opendash-server/tests/plugin/extensibility_p4.rs` + unit tests + `cms/scripts/open_extensibility_p4_e2e.py`.

---

## Alternatives Considered

1. **Thêm crate `multer` / `tokio-cron-scheduler` bên ngoài:** *Loại.* Vi phạm bất biến không tự thêm dependency; parser RFC 7578 thuần stdlib và loop Tokio + SQLite (`plugin_jobs`) gọn, kiểm soát chặt ngân sách bộ nhớ và thời gian biên dịch.
2. **Dùng lại `admin_semaphore` (`4`) / `background_public_semaphore` (`2`) cho custom hook lồng nhau:** *Loại.* Khi `WarmWorkerPool` giữ permit của parent trong lúc block đợi IPC, nested dispatch chắc chắn gặp `ConcurrencyLimit` hoặc deadlock; `nested_custom_hook_semaphore` riêng cho `depth > 0` giải quyết triệt để.
3. **Bỏ luôn `egress.rs` IP/port checks khi đặt `"*"` trong `permissions.http`:** *Loại.* Giới hạn wildcard vào domain công khai qua DNS pinning + port `80`/`443` vẫn cho phép mọi webhook HTTPS/HTTP động của bên thứ ba nhưng bảo vệ hệ thống self-host khỏi SSRF vào `169.254.169.254`, localhost hoặc dịch vụ mạng nội bộ.

---

## Non-Functional Requirements

- **Hiệu năng:** `od.jobs.enqueue` dùng `tokio::sync::Notify` đánh thức `< 100ms` (sau commit IPC); `od.content.list` dùng `QueryBuilder` unified count/select trước `LIMIT/OFFSET`; `plugin_jobs` có index `(status, available_at, created_at)` và từng job giữ `MutationLease` ngắn độc lập dưới `MAX_MAINTENANCE_DRAIN = 30s`.
- **Bảo mật:** Không leo thang quyền qua empty `route.capabilities: []`, `RouteGet` -> `od.emit`, hay `Public` `RoutePost` -> `od.jobs.enqueue`; `od.media.delete` & `od.taxonomy.*` cấm tuyệt đối ở `Public`; `field_filters` kiểm đủ cả ACL plugin lẫn `PublicExposure::Public`; `plugin_jobs` bị xóa sạch khi restore.
- **Giới hạn LOC & Boundary:** Tách module con theo tính năng ngay từ kế hoạch để **mọi file `.rs`/`.ts`/`.tsx` `<= 600` LOC** và các file legacy giữ nghiêm dưới mức `cms/scripts/loc-baseline.json`; 100% SQL nằm trong `storage/`.

---

## Detailed Implementation Plan

### Slice S01 — Dynamic Custom Hooks & Filters Bus + Priority
- **Dependencies:** None (baseline `origin/main@22d93c80e`).
- **File Ownership:**
  - `cms/crates/opendash-core/src/hooks.rs` *(thêm `HookEventId`, regex/validator `valid_custom_hook_name` / `valid_custom_filter_name`)*
  - `cms/crates/opendash-core/src/plugin/{permissions.rs, permissions_validate.rs, routes_actions.rs, field_access.rs, tests/hook_tests.rs}` *(permissions_validate.rs mới `<= 250` LOC giữ `permissions.rs` & `routes_actions.rs` `< 600` LOC; `HookSubscriptionDecl`, `custom_hooks_emit`, capability `"custom_hooks"`, `manifest_schema >= 4` gate)*
  - `cms/crates/opendash-core/src/theme/{manifest.rs, enqueue.rs}` *(`ThemeFunctionsSpec` dùng `HookSubscriptionDecl`)*
  - `cms/crates/opendash-server/src/plugin/{package.rs, package_tests.rs}`
  - `cms/crates/opendash-server/src/hooks/{mod.rs, types/definitions.rs, types/dispatch_core.rs, types/dispatch_custom.rs, tests/tests.rs}` *(dispatch_custom.rs mới `<= 280` LOC giữ `dispatch_core.rs <= 857` baseline)*
  - `cms/crates/opendash-server/src/storage/plugin/read/{hook_subscriptions.rs, install_plugin_revision.rs}`
  - `cms/crates/opendash-server/src/routes/{plugin/packages_and_lifecycle.rs, themes/{options_and_import.rs, packages_and_overrides/theme_functions_get_settings.rs}}`
  - `cms/crates/opendash-server/src/plugin/manager/{mod.rs, types_cache.rs, owner_action/actions.rs, subscriptions/{lifecycle.rs, registration.rs, custom_hooks.rs}}` *(custom_hooks.rs mới `<= 260` LOC giữ `registration.rs <= 767` và `actions.rs <= 946` baseline; wiring `OnceLock<Weak<HookDispatcher>>`)*
  - `cms/crates/opendash-server/src/plugin/host_ops/{mod.rs, types.rs, types_ext.rs, policy.rs, custom_hook_ops.rs}` *(custom_hook_ops.rs `<= 220` LOC, types_ext.rs `<= 160` LOC)*
  - `cms/crates/opendash-server/src/plugin/{worker.rs, runtime/{worker_pool.rs, store_limits/{types.rs, runtime_exec.rs, host_read.rs, host_read_ext.rs}}}` *(host_read_ext.rs `<= 240` LOC giữ `host_read.rs <= 600`; thêm `nested_custom_hook_semaphore`, `dispatch_depth`, remaining `deadline`)*
  - `cms/crates/opendash-server/src/plugin/js_runtime/{bootstrap_js.rs, bootstrap_sdk_ext.rs}` *(`od.on`/`od.addFilter` + `priority`, pipe custom filters, `od.emit`, `od.applyFilters`)*
  - `cms/admin/src/features/plugins/pluginPermissions.ts`, `cms/crates/opendash-server/src/main.rs` *(gắn `PluginManager` weak ref tới `HookDispatcher`)*
- **Acceptance Criteria:**
  1. Manifest `hooks`/`filters` nhận cả string lẫn `{ event, priority }` cho custom event `<ns>/<event>` & `filter:<ns>/<event>`, chặn prefixes `core/`/`action/`/`route/`/`cron/`/`job/` và `plugin/manual_run`; đặt `manifest_schema >= 4` khi dùng tính năng Gói 4.
  2. `od.applyFilters` pipe tuần tự qua nhiều plugin theo `(priority, owner)` và handler cùng plugin theo priority (trả `undefined` giữ nguyên giá trị trước); `od.emit` kích hoạt subscribers từ Plugin A -> Plugin B/C không bị `ConcurrencyLimit` deadlock tới `depth = 4`.
  3. Chặn leo thang quyền ở empty `route.capabilities: []`, `ContentBeforeSave`, `FilterRender`, `FilterProjection`, và giữ read-only fence khi gọi từ `RouteGet`.
- **Rollback:** Revert commit `S01` (`0` migration).

### Slice S02 — Multipart Route Uploads & `od.media.{upload, delete}`
- **Dependencies:** `S01`.
- **File Ownership:**
  - `cms/crates/opendash-core/src/plugin/{permissions.rs, routes_actions.rs}` *(`accepts_multipart`, `media_write`)*
  - `cms/crates/opendash-server/src/app.rs` *(cập nhật body limit `/api/p/*` & `/api/public/p/*`; giữ `app.rs <= 883` baseline)*
  - `cms/crates/opendash-server/src/media/{mod.rs, ingest.rs}` *(ingest.rs mới `<= 150` LOC, trích từ `api_v1/media.rs`)*
  - `cms/crates/opendash-server/src/routes/{public.rs, api_v1/media.rs, media/upload_and_read.rs}` *(dọn decode lặp `api_v1/media.rs#L65-88`; chuyển `public_fallback_with_admin_bar` đọc `Body` sau kiểm tra fallback `MAX_ZIP_BYTES`)*
  - `cms/crates/opendash-server/src/routes/extensions/{mod.rs, multipart.rs, api_handlers.rs, root_fallback.rs, types.rs}` *(multipart.rs `<= 280` LOC, `TempUploadStore` dùng `Mutex<HashMap>`, giữ `root_fallback.rs <= 600` LOC)*
  - `cms/crates/opendash-server/src/plugin/{manager/mod.rs, runtime/{worker_pool.rs, store_limits/{types.rs, runtime_exec.rs, host_read.rs, host_read_ext.rs}}, host_ops/{mod.rs, types_ext.rs, policy.rs, media_ops.rs}}` *(media_ops.rs `<= 240` LOC; truyền `Arc<MediaStore>` & `Option<&MutationLease>`, gọi `execute_delete_job`, sửa `MediaGet` `alt`)*
  - `cms/crates/opendash-server/src/plugin/js_runtime/bootstrap_sdk_ext.rs`, `cms/crates/opendash-server/src/main.rs` *(wire `MediaStore` nếu cần)*
  - `cms/scripts/check-standards.py` *(cập nhật matcher `public_extension_post_guarded` + `--self-test`)*
- **Acceptance Criteria:**
  1. `Body` stream kiểm auth/rate-limit/Origin & `accepts_multipart` trước khi đọc payload (`64 KiB` fallback, `1 MiB` JSON, `16 MiB` multipart); parser RFC 7578 cấp `upload_token` tự dọn (form `<= 2 MiB`, inline `data_base64 <= 128 KiB`).
  2. `od.media.upload` qua `media/ingest.rs` tái sử dụng `&MutationLease` khi sẵn có, không cho `Public` ghi đè metadata khi dedup SHA-256, giữ nguyên `/media/{id}/file` `media_is_referenced`; `od.media.delete` cấm ở `Public` và hoàn tất `tombstone_media_in_tx` + `execute_delete_job`.
- **Rollback:** Revert commit `S02` (`0` migration).

### Slice S03 — `od.taxonomy` Write Ops & Extended `od.content.list` Filters
- **Dependencies:** `S02`.
- **File Ownership:**
  - `cms/crates/opendash-core/src/plugin/{permissions.rs, routes_actions.rs}` *(`taxonomy_write`, `ContentListSort`)*
  - `cms/crates/opendash-server/src/storage/taxonomy/{mod.rs, definitions.rs, delete_term.rs, types/{create_term_with_locale.rs, host_write.rs}}` *(host_write.rs mới `<= 240` LOC không đòi `SessionContext`)*
  - `cms/crates/opendash-server/src/storage/entries/{types.rs, list_query.rs, fences_and_terms.rs, host_query_builder.rs}` *(host_query_builder.rs mới `<= 260` LOC thống nhất count/rows `QueryBuilder`, `values_json`, `"radio_buttons"`, `PublicExposure::Public`, `ESCAPE '\'`)*
  - `cms/crates/opendash-server/src/storage/plugin/read/hook_subscriptions.rs`
  - `cms/crates/opendash-server/src/plugin/{host_ops/{mod.rs, types_ext.rs, policy.rs, taxonomy_ops.rs}, runtime/store_limits/{host_read.rs, host_read_ext.rs}, js_runtime/bootstrap_sdk_ext.rs}` *(taxonomy_ops.rs `<= 220` LOC)*
- **Acceptance Criteria:**
  1. `od.taxonomy.{create, update, delete}` hoạt động qua `MutationLease` + `TaxonomyWriteActor` (tự sinh slug nếu thiếu, giữ nguyên RBAC cho `Editor` vs `Admin`/`System`) và từ chối ở `Public`.
  2. `od.content.list` hỗ trợ `limit <= 100`, `term_slug` + `taxonomy_key` (kiểm `taxonomy_definitions.public` + locale), escaped `search`, allowlisted `sort`, và `<= 4` scalar `field_filters` trên `values_json` chặn rò rỉ field `Private`.
- **Rollback:** Revert commit `S03` (`0` migration).

### Slice S04 — Persistent Plugin Job Queue (`0077_plugin_jobs.sql`) & Dynamic Outbound HTTP
- **Dependencies:** `S03`.
- **File Ownership:**
  - `cms/migrations/0077_plugin_jobs.sql` *(mới, +4 objects)*
  - `cms/crates/opendash-core/src/{hooks.rs, plugin/{permissions.rs, permissions_validate.rs, routes_actions.rs}}` *(`EnvelopeKind::Job`, `jobs_enqueue`, capability `"jobs"`, wildcard HTTP port `80`/`443`)*
  - `cms/crates/opendash-server/src/storage/{restore.rs, restore/budget_tests.rs, package_installations/lifecycle.rs, plugin/{mod.rs, write.rs, jobs.rs}}` *(storage/plugin/jobs.rs `<= 320` LOC; restore `DELETE FROM plugin_jobs`; uninstall dọn `plugin_jobs`; `restore.rs <= 600` LOC)*
  - `cms/crates/opendash-server/src/plugin/{mod.rs, jobs.rs, egress.rs, manager/mod.rs, host_ops/{mod.rs, types_ext.rs, policy.rs, job_ops.rs}, runtime/store_limits/{types.rs, runtime_exec.rs, host_read_ext.rs}, js_runtime/{bootstrap_js.rs, bootstrap_sdk_ext.rs}}` *(plugin/jobs.rs `<= 280` LOC, job_ops.rs `<= 180` LOC)*
  - `cms/crates/opendash-server/src/routes/{mod.rs, plugin/{mod.rs, jobs.rs}}` *(routes/plugin/jobs.rs `<= 160` LOC, mount ở `routes/mod.rs#L48` giữ `settings_and_actions.rs` sạch)*
  - `cms/crates/opendash-server/src/{state.rs, main.rs}` *(wire `PluginJobWakeup` + gọi helper `spawn_plugin_job_worker` từ `plugin::jobs`, giữ `main.rs <= 600` LOC)*
- **Acceptance Criteria:**
  1. `0077_plugin_jobs.sql` pass `compiled_schema_budget` (`409 / 1,024`); restore xóa sạch `plugin_jobs`; `delete_plugin_owned_rows_in_tx` dọn sạch jobs khi xóa plugin.
  2. `od.jobs.enqueue` wake worker sau commit (không chạy sớm trước `StagedCommitGuard`), từng job tự xin `MutationLease` sau check Safe Mode / maintenance, không đốt `attempts` nếu chưa kịp dispatch, crash recovery lúc startup + `retry` Admin reset `attempts = 0`; jobs từ `Public` route giữ ranh giới quyền `Public` khi chạm core CMS writes.
  3. `permissions.http: ["*"]` / `["https://*"]` gọi domain public port `80`/`443` bất kỳ nhưng chặn mọi IP riêng/loopback/IPv6 transition (`::/96`, `2002::/16`, `2001::/32`) và internal path (`//api/admin`, `/api/v1`, `/mcp`, `/oauth`, `/auth`, `/api/customer`, `/api/public`); sửa `"1 MB"` -> `"4 MiB"` trong `egress.rs`.
- **Rollback:** Revert commit `S04` (kèm gỡ migration `0077`).

### Slice S05 — SDKs, Schemas, Contracts, i18n, Rust Integration Tests & Chrome Playwright E2E
- **Dependencies:** `S01`–`S04`.
- **File Ownership:**
  - `cms/sdk/js/opendash.d.ts`, `cms/crates/opendash-plugin-sdk/src/{host.rs, host_ext.rs, types.rs, mock.rs, lib.rs}`, `cms/crates/opendash-core/src/schemas.rs`
  - `docs/contracts/{PLUGIN_ABI.md, M8_WRITER_INVENTORY.md}`
  - `cms/l10n/{error_codes.json, opendash.pot, vi.po}`, `cms/scripts/check-i18n-inventory.json`
  - `cms/crates/opendash-server/tests/{plugin.rs, plugin_egress_ssrf.rs, plugin/extensibility_p4.rs}` *(extensibility_p4.rs `<= 550` LOC)*
  - `cms/scripts/open_extensibility_p4_e2e.py` *(mới `<= 350` LOC)*
  - `docs/verification/open-extensibility-hooks-media-jobs.md`, `docs/designs/SITEMAP.md`
- **Acceptance Criteria:**
  1. TS/Rust SDK (`MockHost`), `schemas.rs`, `PLUGIN_ABI.md`, `M8_WRITER_INVENTORY.md` và l10n strict (`check-i18n.mjs --strict` = `0 failures`) khớp 100% mã nguồn thực tế.
  2. Toàn bộ Tier 1 (standards + `--self-test` gồm `43`/`16`/`10` regressions, plans + `--self-test`, agent-artifacts, fmt, `compiled_schema_budget`, workspace Rust tests + `extensibility_p4.rs` + `plugin_egress_ssrf.rs`) và Chrome Playwright `open_extensibility_p4_e2e.py` PASS 100%.
- **Rollback:** Revert Feature PR (gỡ `0077_plugin_jobs.sql`).

---

### Verification Plan
- **Tầng 0 (giữa `S01`..`S04`):** `TMPDIR=/private/tmp python3 cms/scripts/run-tests.py --check`
- **Tầng 1 (khi xong `S05`):**
  - `python3 cms/scripts/check-standards.py && python3 cms/scripts/check-standards.py --self-test`
  - `python3 cms/scripts/check-plans.py && python3 cms/scripts/check-plans.py --self-test`
  - `python3 .agents/scripts/check-agent-artifacts.py && cargo fmt --manifest-path cms/Cargo.toml --all --check && git diff --check`
  - `node cms/scripts/check-i18n.mjs --strict && node --test cms/admin/scripts/test-i18n-completeness.mjs`
  - `TMPDIR=/private/tmp cargo test --manifest-path cms/Cargo.toml -p opendash-server --bin opendash storage::restore::budget_tests::compiled_schema_budget -- --nocapture`
  - `TMPDIR=/private/tmp RUST_TEST_THREADS=1 python3 cms/scripts/run-tests.py --changed`
  - `TMPDIR=/private/tmp RUST_TEST_THREADS=1 cargo test --manifest-path cms/Cargo.toml --locked -p opendash-core -p opendash-plugin-sdk`
  - `TMPDIR=/private/tmp RUST_TEST_THREADS=1 cargo test --manifest-path cms/Cargo.toml --locked -p opendash-server --test plugin --test content --test ops --test plugin_egress_ssrf -- --test-threads=1`
  - Chrome Playwright E2E: `TMPDIR=/private/tmp python3 cms/scripts/open_extensibility_p4_e2e.py`
- **Tầng 2:** Giữ `run-tests.py --group all --release` cho đợt release batch theo [`AGENTS.md`](../../AGENTS.md).
