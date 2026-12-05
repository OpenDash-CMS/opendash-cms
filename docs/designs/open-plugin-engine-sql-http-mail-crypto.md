# Open Plugin Engine, SQLite DB, HTTP, Mail & Crypto (Package 2)

- **Status:** Implemented
- **Approved By:** Owner (Autonomous overnight 3-package directive, 2026-12-05)
- **Approval Evidence:** Owner confirmed full autonomous execution for Packages 1–3 in chat on 2026-12-05 ("triển khai các gói này cho đến khi hoàn thành luôn nhá... k cần dừng lại giữa chừng > bạn cứ tự quyết").
- **Goldfish Review:** Round 1 completed & resolved (`egm-design`, `egm-codebase-details` · 2026-12-05; see [goldfish_review_report.md](reviews/open-plugin-engine-sql-http-mail-crypto/goldfish_review_report.md)).
- **Author:** Orion / Elephant
- **Created:** 2026-12-05
- **Baseline:** `origin/main@0389096f8` (post-Package 1 `#690`)
- **Related ADRs & Specs:** [ADR-0021](../decisions/ADR-0021-open-plugin-platform-and-isolated-plugin-db.md), [ADR-0020](../decisions/ADR-0020-open-by-default-trusted-extensions.md), [PLUGIN_ABI.md](../contracts/PLUGIN_ABI.md), [M8_WRITER_INVENTORY.md](../contracts/M8_WRITER_INVENTORY.md), [Package 1 Spec](open-theme-content-and-query-freedom.md)
- **Migrations:** `0` (`cms.db` schema untouched at `<= 1024` objects; plugin relational storage lives in isolated per-plugin SQLite files at `database/plugins/<plugin_id>.db`)
- **New Dependencies:** `0` (zero new Cargo crates or npm packages)
- **Feature Branch:** `feat/open-plugin-engine-sql-http-mail-crypto`

---

## Overview

Sau **Gói 1 (`#690`)** mở khóa tầng Theme/Builder/Query/RichText, **Gói 2 (`open-plugin-engine-sql-http-mail-crypto`)** nâng cấp toàn diện **Plugin Engine** để developer và AI Agent có thể xây dựng plugin quy mô thương mại điện tử (giống WooCommerce) trực tiếp trên kiến trúc single-binary Rust + SQLite của OpenDash:

1. **Warm Persistent Worker Pool + Bỏ `ERR_MIXED_WRITE_SCOPE` + Nới giới hạn runtime (`S01`):** Tái sử dụng `--plugin-worker --persistent` qua giao thức `\x00ODIPC3\x00` với cache module Wasm / source JS nhưng cô lập sạch `boa_engine::Context` / `wasmi::Store` mỗi lần gọi; gỡ bỏ hoàn toàn `ERR_MIXED_WRITE_SCOPE` (cho phép ghi `kv` + `db` + tối đa 16 `content.save` + logs trong một lần chạy); nâng ngân sách host calls (`512`), KV (`256` ops / `8 MiB`), IPC (`8 MiB`), JS output (`4 MiB`), HTTP (`4 MiB` / `15s`), fuel/iterations (`50_000_000`).
2. **Per-Plugin Isolated SQLite (`od.db`) + Backup/Restore (`S02`):** Cấp mỗi plugin file SQLite riêng tại `<site_root>/database/plugins/<plugin_id>.db` với `od.db.{query, queryOne, exec, batch}` (hỗ trợ atomic transaction trong 1 IPC call), bảo vệ chống `ATTACH`/`LOAD_EXTENSION` ở host, `0` SQL migration lên DB lõi, đồng bộ backup/restore qua `BackupFileKind::PluginDb` và bảo toàn dữ liệu khi tắt plugin.
3. **Full-Power HTTP Routes + `od.crypto` + `od.mail.send` (`S03`):** Mở route plugin lên `GET|POST|PUT|PATCH|DELETE`, hỗ trợ `"mount": "root"` để phục vụ URL sạch như `/cart`, `/checkout`, `/shop/:slug` (resolve sau system route và CMS permalinks/redirects), hỗ trợ request `headers`/`cookies`/`raw_body`/form-urlencoded và response `redirect` (`301`–`308`), custom `headers`, `cookies` (`Set-Cookie`, bảo vệ session cookie lõi), binary `body_base64` (tối đa `4 MiB`), kèm `od.crypto.*` (HMAC-SHA256, SHA-256, timing-safe equal, CSPRNG, base64) và `od.mail.send` dùng chung `SmtpService` (hỗ trợ cả `html`).
4. **Plugin Code Editor + REST v1 (`/api/v1/plugins/*`) + MCP Plugin Tools (`S04`):** Mở API & giao diện viết/sửa/tạo/reload folder plugin ngay trong Admin (`PluginCodeEditor.tsx` tái sử dụng `CodeEditorPane`), REST v1 (`ApiScope::PluginCodeWrite`) và MCP tools cho AI Agent.
5. **SDK, Contract Parity, Tests & Mini-Shop E2E (`S05`):** Đồng bộ `cms/sdk/js/opendash.d.ts`, `opendash-plugin-sdk`, `PLUGIN_ABI.md`, `M8_WRITER_INVENTORY.md`, unit/integration tests và kịch bản Chrome E2E `cms/scripts/open_plugin_platform_e2e.py`.

---

## The Problem

Qua kiểm tra mã nguồn sau Gói 1 tại `origin/main@0389096f8`:

| Nút thắt hiện tại | Vị trí mã nguồn | Tác động với plugin cỡ WooCommerce |
| :--- | :--- | :--- |
| Spawn process `--plugin-worker` mới cho mỗi lần chạy, compile lại Wasm/JS từ đầu | `plugin/runtime/store_limits/runtime_exec.rs#L255-L340`, `plugin/worker.rs#L96-L222` | Latency cao trên mỗi HTTP request, filter render và cron. |
| `ERR_MIXED_WRITE_SCOPE` + giới hạn `staged_content_command: Option<_>` (tối đa 1 entry) | `plugin/host_ops/{kv_ops.rs#L84,260, policy.rs#L305}`, `runtime_exec.rs#L465-L473`, `host_ops/types.rs#L78` | Không thể vừa tạo đơn hàng, trừ kho CPT, ghi KV/logs cùng lúc. |
| Không có SQLite table API cho plugin | `storage/mod.rs`, `plugin/host_ops/`, `plugin/runtime/store_limits/host_read.rs` | Không thể query/join/index bảng `orders`, `cart_items`, `coupons`. |
| Route bị ép `/p/{pkg}/*`, chỉ có `GET`/`POST`, không hỗ trợ cookies/redirect/headers/binary/form | `opendash-core/src/plugin/routes_actions.rs#L18-L58`, `routes/extensions/{handlers.rs, mod.rs}`, `routes/seo.rs#L126,289` | Không thể dựng `/cart`, `/checkout`, `Set-Cookie`, `302` redirect hay xuất hóa đơn PDF/CSV. |
| Thiếu `od.crypto` & `od.mail.send` | `plugin/js_runtime/bootstrap_js.rs`, `smtp/mod.rs`, `smtp/service.rs` | Không thể verify HMAC webhook Stripe/VNPay hay gửi email xác nhận đơn. |
| Thiếu Admin Plugin Code Editor & `/api/v1/plugins` / MCP tools | `routes/plugin/mod.rs`, `routes/api_v1/mod.rs`, `routes/mcp_http/dispatch.rs`, `cms/admin/src/features/plugins/` | Developer/Agent không thể tạo và sửa code plugin trực tiếp như Theme. |

---

## Goals & Non-Goals

### Goals
- Cho phép plugin JS (`plugin.js`) và Wasm (`plugin.wasm`) dùng **Warm Worker Pool**, **isolated SQLite `od.db`**, **clean root HTTP routes + cookies/redirects/headers/binary**, **`od.crypto`**, **`od.mail.send`**, và **multi-write không còn `ERR_MIXED_WRITE_SCOPE`**.
- Cung cấp công cụ viết/sửa/validate/reload folder plugin đầy đủ trên **Admin UI**, **REST API v1** (`plugin_code:write`), và **MCP Server**.
- Bảo toàn 100% dữ liệu khi disable/upgrade plugin và sao lưu/khôi phục nguyên vẹn `database/plugins/*.db` qua `BackupFileKind::PluginDb`.

### Non-Goals
- **Thuộc phạm vi Gói 3 (spec tiếp theo):** Plugin custom Admin Sidebar Pages & React/HTML panels, Post/CPT Editor Metaboxes + custom save hooks, `Customer` role & storefront customer auth/account routes, và Theme-overridable Plugin Templates (`templates/plugins/<slug>/*.html`).
- **Không đổi `sqlite_schema` của `opendash.sqlite` (`0` migration):** Không tăng số object schema của core CMS DB.
- **Không bỏ cơ chế cô lập OS (`--plugin-worker`) hay Admin confirmation gate của `content_restore`/`content_purge`.**

---

## Critical User Journeys (CUJs)

### CUJ 1: Tạo & sửa Plugin qua Admin Code Editor / REST v1 / MCP và thực thi Warm Pool
- **Given:** Admin hoặc AI Agent (`plugin_code:write`) gọi tạo folder plugin `mini-shop`, viết `manifest.json` và `plugin.js`, rồi sửa code và gọi reload.
- **When:** Host lưu file nguyên tử dưới `package_fs::gate().write()`, cập nhật `file_digests_json` + manifest routes/hooks và clear cache `WarmWorkerPool`.
- **Then:** Lần gọi thứ nhất warm worker thành công; các lần gọi sau tái sử dụng tiến trình con (zero state bleed giữa 2 request), và sửa code reload xong áp dụng bản mới ngay lập tức.

### CUJ 2: Mini-Shop lưu bảng Sản phẩm/Giỏ hàng/Đơn hàng trong `od.db` & Mixed Writes
- **Given:** Plugin `mini-shop` khai báo `permissions.sqlite: ["db", "kv_read", "kv_write"]` và chạy migration tạo bảng `products`, `carts`, `orders` qua `od.db.batch(...)`.
- **When:** Checkout vừa cập nhật `products` + `orders` qua `od.db.batch`, ghi counter `od.kv.set`, đồng thời cập nhật `content.save` cho hơn 1 entry trong một action/route duy nhất.
- **Then:** `od.db.batch` commit nguyên tử (`BEGIN IMMEDIATE`), không bị lỗi `ERR_MIXED_WRITE_SCOPE`, Backup chụp `VACUUM INTO` từng `database/plugins/*.db` qua `BackupFileKind::PluginDb`, Restore phục hồi nguyên vẹn bảng `products`/`orders`, và Disable plugin giữ nguyên `.db` trên đĩa.

### CUJ 3: Clean Root Routes `/cart`, `/checkout`, `/invoice/:id`, Webhook `od.crypto` & `od.mail.send`
- **Given:** Plugin khai báo route `"mount": "root"` cho `GET /cart`, `POST /cart/add`, `POST /checkout`, `GET /invoice/:id` (binary), và `POST /shop-webhook` (`access: "webhook"`).
- **When:** Khách truy cập `/cart/add` với form-urlencoded; handler đặt cookie giỏ hàng (`Set-Cookie`) và trả `302 Location: /cart`; webhook gửi payload + HMAC-SHA256 verifier bằng `od.crypto.timingSafeEqual(od.crypto.hmacSha256(...))`; đơn hoàn tất gửi email HTML qua `od.mail.send(...)`.
- **Then:** Route sạch `/cart` hiển thị giỏ hàng theo cookie, không đè cookie phiên lõi (`od_session`/`opendash_session`), webhook sai chữ ký bị từ chối bằng constant-time check, email gửi qua `SmtpService` (ghi mock/attempt cleanly), và `/invoice/:id` tải file binary (`application/pdf` / `text/csv`).

---

## Technical Plan (Architecture)

### 1. Warm Worker Pool, Relaxed Limits & Removing `ERR_MIXED_WRITE_SCOPE` (`S01`)
- **Persistent Worker Protocol (`\x00ODIPC3\x00` in `plugin/worker.rs`, `operations_worker_process.rs`, & `plugin/runtime/worker_pool.rs`):**
  - Hỗ trợ cả cờ CLI `--persistent` và biến môi trường `OPENDASH_PLUGIN_WORKER_PERSISTENT=1` (để tương thích kiểm thử `cfg!(test)` dùng libtest `--exact --nocapture`). Giao thức bắt đầu bằng magic `\x00ODIPC3\x00`, tiếp theo là vòng lặp nhận `WorkerInvocationPacket { code_sha256: String, code_bytes: Option<Vec<u8>>, req: WorkerInvocationRequest }`.
  - Worker giữ in-memory cache giới hạn theo cả số lượng lẫn byte (`16` entries / `<= 16 MiB`) cho compiled `wasmi::Module` (key = `code_sha256`) và JS source string; trả frame `cache_miss` nếu miss cache để host gửi lại kèm `code_bytes`.
  - Mỗi invocation tạo **`boa_engine::Context::default()`** và **`wasmi::Store::new(...)`** mới hoàn toàn rồi drop sạch trước khi chuyển lượt; mọi `HostReadRequest` chạy qua `WorkerToHostFrame::ReadRequest` / `HostToWorkerFrame::ReadResponse` về Host.
  - Pool phân lớp tương thích semaphore của `PluginRuntime` (không để `RoutePost` chậm chặn `FilterRender`/`RouteGet`, tối đa `4` warm workers ưu tiên **affinity theo `plugin_id`** nhằm cô lập bộ nhớ heap/secrets giữa các plugin; fallback cold/evict khi quá slot), tái sử dụng tối đa `256` calls hoặc idle `300s`; bất kỳ timeout/trap/panic/IO error nào tiêu hủy process ngay qua `ProcessGuard`. Gọi `runtime.invalidate_worker_pool()` khi reload/enable/disable/uninstall/restore plugin hoặc folder dev change.
  - Giữ nguyên mode one-shot (`\x00ODIPC2\x00`) cho tương thích ngược.
- **Bỏ `ERR_MIXED_WRITE_SCOPE` & Nâng trần (`opendash-core/src/plugin/permissions.rs`, `plugin/host_ops/`, `plugin/egress.rs`, `plugin/runtime/store_limits/`, `plugin/js_runtime/bootstrap_js.rs`):**
  - Xóa kiểm tra `ERR_MIXED_WRITE_SCOPE` trong `opendash-core/src/plugin/permissions.rs` (`validate_actions`/`validate_routes`), `host_ops/{kv_ops.rs, policy.rs}`, `runtime/store_limits/runtime_exec.rs` (vẫn **giữ nghiêm** quy tắc `content_restore`/`content_purge` Admin-only & cấm kết hợp `http`).
  - Đổi `staged_content_command: Option<StagedContentCommand>` thành `staged_content_commands: Vec<StagedContentCommand>` (tối đa `16` commands/invocation) trong `HostContext`, `WorkerExecutionResult`, `ActionCommitOutcome` (`Vec<EntryCommitReceipt>`), `runtime_exec.rs`, `manager/owner_action/actions.rs`, `manager/subscriptions/lifecycle.rs`, và `staged_commit.rs` (preflight trước khi ghi tuần tự với CAS/actor fence).
  - Nâng caps đồng bộ ở cả `operations_worker_process.rs`, `host_imports.rs`, `egress.rs`, `wasm_imports.rs`, `host_ops/types.rs`, `bootstrap_js.rs`, `runtime/store_limits/types.rs`: `MAX_HOST_CALLS = 512`, `MAX_RENDER_HOST_CALLS = 128`, `MAX_STAGED_KV_OPS = 256`, `MAX_STAGED_KV_TOTAL_BYTES = 8 * 1024 * 1024`, `MAX_IPC_FRAME_BYTES = 8 * 1024 * 1024`, `MAX_JS_OUTPUT_BYTES = 6 * 1024 * 1024` (cho phép `4 MiB` base64 JSON gọn nhẹ), `MAX_HTTP_BODY_BYTES = 4 * 1024 * 1024`, `INVOCATION_DEADLINE = 15s`, `MAX_HTTP_TIMEOUT_SECS = 15` (`100..=15_000 ms`, mặc định `5000 ms`), `INVOCATION_FUEL = 50_000_000`, `JS_LOOP_ITERATION_LIMIT = 50_000_000`, `MAX_LINEAR_MEMORY_BYTES = 64 MiB`, và `PLUGIN_WORKER_MEMORY_LIMIT_BYTES = 256 MiB` (`PLUGIN_BOOTSTRAP_PROOF = b"opendash-plugin-jetsam-256mib-v1"`). Tách `worker_pool.rs` khỏi `runtime_exec.rs` (hiện `794/794` LOC) để tuân thủ ratchet `< 600` LOC.

### 2. Per-Plugin Isolated SQLite (`od.db`) & Backup/Restore (`S02`)
- **Storage Layer (`cms/crates/opendash-server/src/storage/plugin_db/`):**
  - Quản lý `<site_root>/database/plugins/<plugin_id>.db` qua `PluginDbManager` (cầm trong `PluginRuntime`/`PluginManager`, lấy gốc từ `SitePaths` hoặc parent của `plugins_root` trong test; LRU pool tối đa `16` DB đồng thời, mỗi DB `4` connections, `WAL`, `busy_timeout = 5000`, `foreign_keys = ON`, `PRAGMA trusted_schema = OFF`, `PRAGMA max_page_count = 65536` tương đương cứng `256 MiB`, tạo thư mục an toàn `ensure_no_reparse_or_symlink` & ACL).
  - Tách riêng **read-only pool/connection** bật `read_only(true)` + `PRAGMA query_only = ON` cho `od.db.query`/`queryOne` và mọi chế độ chỉ đọc (`FilterRender`, `RouteGet`, `FilterProjection`, v.v.) để SQLite tự từ chối mọi `INSERT`/`UPDATE`/`DELETE`/`RETURNING`/DDL ở tầng engine C.
  - `sql_guard.rs` dùng bộ **SQL Lexer/Tokenizer đầy đủ** (xử lý chuẩn comment `--`, `/* ... */`, string/identifier quotes) kiểm chặt câu lệnh đầu theo allowlist: `DbQuery` chỉ cho `SELECT | WITH ... SELECT | EXPLAIN`; `DbExec`/`DbBatch` cho `SELECT | WITH | INSERT | UPDATE | DELETE | REPLACE` và (chỉ khi có `"db_migrate"`/`"db"`) `CREATE/ALTER/DROP {TABLE|INDEX|VIEW|TRIGGER}`; cấm tuyệt đối `ATTACH`, `DETACH`, `VACUUM`, `PRAGMA`, `LOAD_EXTENSION`, `BEGIN`/`COMMIT`/`ROLLBACK` thủ công (transaction trong `batch` dùng `BEGIN IMMEDIATE ... COMMIT` do Host bọc), cấm ghi trực tiếp `sqlite_schema`/`sqlite_master`, từ chối multi-statement trong single `query`/`exec`, chặn `randomblob`/`zeroblob` quá lớn và bọc timeout thực thi `2s`/query, giới hạn `128` queries/invocation, `1000` rows/query, `4 MiB` serialized result.
- **Permissions & IPC:**
  - `PluginPermissions::has_sqlite_perm` (`permissions.rs`) chấp nhận `"kv_read"`, `"kv_write"`, `"db_read"`, `"db_write"`, `"db_migrate"`, `"db"` (mở full `db_read`/`db_write`/`db_migrate`). Chặn `db_write`/`db_migrate` trong `FilterRender`, `FilterProjection`, `FilterContentPrepareSave`, `FilterContactBeforeSubmit`, `ContentBeforeSave`, `ContentAfterSave`, `RouteGet` (lưu ý `Cron` thực thi dưới `HookExecutionMode::Standard`); cho phép `db_read` ở mọi mode trừ `FilterContactBeforeSubmit`.
  - Tách wrapper `bootstrap_sdk_ext.rs` để `bootstrap_js.rs` giữ `<= 600` LOC: `od.db.query(sql, params?)`, `od.db.queryOne(sql, params?)`, `od.db.exec(sql, params?)`, `od.db.batch([{ sql, params? }])`.
- **Backup, Restore & Uninstall (`opendash-core/src/backup.rs`, `backup_manifest_v2.rs`, `backup_worker/`, `restore.rs`, `storage/plugin/uninstall.rs`):**
  - Thêm `BackupFileKind::PluginDb` (`logical_key: "plugins_db/<plugin_id>.db"`, kiểm `validate_package_id` ở cả `backup.rs` v1 lẫn `backup_manifest_v2.rs`).
  - Trong `storage/plugin_db/` thêm helper **`vacuum_into_plugin_db_snapshot`** (gọi `VACUUM INTO` sạch, **không** đọc `_sqlx_migrations` như DB lõi); `snapshot_exec.rs` chỉ quét các file `.db` hợp lệ trong `database/plugins/` (bỏ qua `-wal`/`-shm`, kiểm `ensure_no_reparse_or_symlink`).
  - Trong `restore.rs`: kiểm mọi `PluginDb` bằng `PRAGMA trusted_schema = OFF` + `PRAGMA integrity_check` trước `READY.json`, copy nguyên tử vào `<target>/database/plugins/<plugin_id>.db`, và evict `PluginDbManager` trước khi activate restore (`operations.rs` / `restore_and_maintenance.rs`). Disable plugin giữ nguyên `.db`; uninstall mặc định giữ `.db` an toàn và hỗ trợ optional `purge_data: true` (đóng/evict pool `PluginDbManager` trước khi xóa file để tương thích Windows file locks).

### 3. Clean Root HTTP Routes, Full Methods, Cookies/Redirects/Binary, `od.crypto` & `od.mail.send` (`S03`)
- **HTTP Routes (`opendash-core/src/plugin/{routes_actions.rs, permissions.rs}`, `app_origin.rs`, `check-standards.py`, `routes/{extensions/, public.rs, seo.rs}`, `app.rs`):**
  - `RouteMethod`: bổ sung `Put`, `Patch`, `Delete`; cho phép `Webhook` dùng `Post | Put | Patch | Delete`.
  - `ExtensionRouteDecl`: thêm `#[serde(default)] pub mount: RouteMount` (`Scoped` mặc định | `Root`). Với `mount: Root`, validator cấm `path == "/"` (home luôn thuộc Theme/CMS), cấm segment đầu trùng `is_reserved_system_root(seg)` hoặc `"oauth" | "mcp" | "plugins" | "sitemap" | ".well-known"`, và chặn trùng root route giữa các plugin đang bật.
  - Cập nhật `app_origin.rs` để miễn trừ bắt buộc `Origin` trên `PUT|PATCH|DELETE /api/public/p/` và chuyển kiểm soát `Origin`/`Webhook`/CSRF của fallback `Root` extension routes về handler route resolver (`Webhook`: miễn `Origin`, đọc `raw_body` + signatures; `Public`: buộc `check_strict_contact_origin`; `Session`/`Admin`: buộc `require_session_with_csrf` khi state-changing). Cập nhật `check-standards.py` (`PUBLIC_EXTENSION_MUTATIONS` + `--self-test`).
  - Tách `routes/extensions/{response_fmt.rs, root_fallback.rs}` (`handlers.rs` hiện `596/600`, `seo.rs` hiện `597/600`, `app.rs` `878/883`): nối `PUT`/`PATCH`/`DELETE` cho `/api/p/{pkg}/*` & `/api/public/p/{pkg}/*`; trong `public_fallback_with_admin_bar` (`routes/public.rs`) -> `public_fallback_with_services` (`routes/seo.rs`), kiểm tra root plugin route (cho cả `GET`/`HEAD` khi `resolved == None` và `POST`/`PUT`/`PATCH`/`DELETE`), **bỏ qua `maybe_inject_admin_bar`** với mọi response từ plugin route (hoặc non-`GET`, `3xx`, JSON, binary).
  - Request payload thêm `headers` (lọc header an toàn, loại bỏ `authorization`/`cookie` thô), `cookies` (**bắt buộc lọc bỏ `opendash_session`/`od_session`** trên `Public`/`Webhook` để chống lộ Admin session cookie!), `raw_body`, `form` (khi `application/x-www-form-urlencoded`).
  - `format_route_output` (bật `allow_html_document: true` cho cả `RoutePost` form HTML lẫn `RouteGet`): hỗ trợ `redirect: { url, status? }` (`301`–`308`, chống CRLF), `headers` an toàn (chặn `content-type`, `content-security-policy`, `x-content-type-options`, `x-frame-options`, `location`, `set-cookie`, `access-control-*`, CRLF), `cookies` (`Set-Cookie`, cấm trùng tên `od_session`/`opendash_session` không phân biệt hoa thường hay prefix `__Host-`/`__Secure-`, cấm `;`/CRLF/arbitrary `domain`), và `body_base64` (decode tối đa `3 MiB` nằm gọn trong `MAX_JS_OUTPUT_BYTES = 6 MiB` và `MAX_EXTENSION_ROUTE_RESPONSE_BYTES = 4 MiB`, **cấm** `image/svg+xml` inline để tránh stored XSS cùng origin).
- **`od.crypto` (`plugin/host_ops/crypto_ops.rs` + `bootstrap_sdk_ext.rs`):**
  - Host ops (`CryptoRandomBytes`, `CryptoSha256`, `CryptoHmacSha256`, `CryptoTimingSafeEqual` dùng `sha2::Sha256`, RFC-2104 HMAC, `subtle::ConstantTimeEq`, `OsRng`) và base64 helpers: exposed qua `od.crypto.{randomBytes, randomUuid, sha256, hmacSha256, timingSafeEqual, base64Encode, base64Decode}`.
- **`od.mail.send` (`main.rs`, `state.rs`, `app_setup.rs`, `smtp/{mod.rs, service.rs, smtp_transport.rs, http_transport.rs}`, `plugin/host_ops/mail_ops.rs`):**
  - Khởi tạo `Arc<SmtpService>` trong `main.rs` -> truyền vào `PluginManager` / `PluginRuntime` / `AppState`.
  - Bổ sung `html: Option<String>` vào `MailMessage` (`smtp/mod.rs`), nâng `MAX_SMTP_BODY_BYTES = 128 * 1024` (`128 KiB` cho hóa đơn/đơn hàng HTML), triển khai `LettreSmtpSender` và cả 5 `HttpMailSender` gửi `html` + `text`.
  - Giới hạn `od.mail.send` **chỉ chạy trong `HookExecutionMode::{Standard, AsyncPostCommit, RoutePost}`** (cấm trong `RouteGet` và mọi `Filter*`), tối đa `5` emails/invocation, kiểm `OwnerFence` & Safe Mode, validate email/CRLF headers, đòi `permissions.mail_send: true` + capability `"mail_send"`.

### 4. Plugin Code Editor, REST v1 & MCP Plugin Authoring (`S04`)
- **Core Auth Scope (`opendash-core/src/api_auth.rs`):** Thêm `ApiScope::PluginCodeWrite` (`"plugin_code:write"`), đưa vào `TokenPreset::FullSiteBuilder` và `oauth_supported_scopes()`.
- **Storage & Hot-Reload (`cms/crates/opendash-server/src/storage/plugin/editor_ops.rs`):**
  - Dùng chung helper an toàn đường dẫn + `package_fs::gate().write().await`: tạo folder plugin mới (`create_folder_plugin` sinh scaffold `manifest.json` v4 + `plugin.js`), list/read/write/batch/delete files (trừ chối `.git`, traversal, kích thước > `V2_MAX_TEXT_BYTES` / `MAX_WASM_BYTES`, kiểm cú pháp JS qua `validate_js_module_syntax` & `PluginManifest::from_json_with_package_assets` trước khi lấy write lock), cập nhật `file_digests_json` + sync `blocks`/`declarations`/`hooks` vào DB + gọi `invalidate_worker_pool()` & refresh cache `PluginManager` khi reload.
- **Endpoints & MCP (`routes/plugin/file_editor.rs`, `routes/api_v1/plugins.rs`, `routes/mcp_http/tools_plugin.rs`):**
  - Admin endpoints (`/api/admin/plugins/create`, `/api/admin/plugins/{slug}/files`, `/api/admin/plugins/{slug}/files/{*path}`, `/api/admin/plugins/{slug}/reload`).
  - REST v1 (`/api/v1/plugins/*`) + `openapi.rs` & MCP (`list_plugins`, `create_plugin`, `list_plugin_files`, `read_plugin_file`, `write_plugin_file`, `write_plugin_files`, `delete_plugin_file`, `validate_plugin`, `reload_plugin`, `toggle_plugin`) bảo vệ bằng `ApiScope::PluginCodeWrite` (read tools `SiteRead`), `AdmittedMutation`, `record_bearer_audit`.
- **Admin UI (`cms/admin/src/features/plugins/PluginCodeEditor.tsx` & `PluginsPanel.tsx`):**
  - Tái sử dụng [CodeEditorPane.tsx](../../cms/admin/src/features/theme-editor/CodeEditorPane.tsx) + file tree, thêm nút tạo Plugin mới & nút `Edit Code` mở `/#/plugins/:slug/code`, đồng bộ `cms/l10n/{opendash.pot,vi.po}`.

---

## Detailed Implementation Plan

### Slice S01 — Warm Worker Pool, Relaxed Runtime Budgets & Removal of `ERR_MIXED_WRITE_SCOPE`
- **Dependencies:** None (baseline `main@0389096f8`).
- **File Ownership:**
  - `cms/crates/opendash-core/src/plugin/{permissions.rs, routes_actions.rs}`
  - `cms/crates/opendash-server/src/{cli_dev.rs, main.rs, operations_worker_process.rs}`
  - `cms/crates/opendash-server/src/plugin/{worker.rs, egress.rs}`
  - `cms/crates/opendash-server/src/plugin/runtime/{wasm_imports.rs, worker_pool.rs}` *(worker_pool mới `<= 450` LOC)*, `plugin/runtime/store_limits/{mod.rs, types.rs, host_imports.rs, runtime_exec.rs}`
  - `cms/crates/opendash-server/src/plugin/host_ops/{types.rs, kv_ops.rs, content_ops.rs, policy.rs}`
  - `cms/crates/opendash-server/src/plugin/manager/{types_cache.rs, owner_action/actions.rs, staged_commit.rs, runtime_exec.rs, subscriptions/lifecycle.rs}`
  - `cms/crates/opendash-server/src/plugin/js_runtime/{bootstrap_js.rs, worker_exec.rs}`
- **Acceptance Criteria:**
  1. Worker `--persistent` / `OPENDASH_PLUGIN_WORKER_PERSISTENT=1` (`\x00ODIPC3\x00`) tái sử dụng module/JS cache (`<= 16 MiB` / `16` entries, affinity theo `plugin_id`) với `boa_engine::Context`/`wasmi::Store` sạch 100%, Jetsam `256 MiB`, evict khi timeout/crash/reload, và giữ `\x00ODIPC2\x00` hoạt động.
  2. Không còn `ERR_MIXED_WRITE_SCOPE` ở cả `permissions.rs` lẫn runtime; 1 invocation thực hiện được `kv` + tối đa `16` `content_save` (`Vec<EntryCommitReceipt>`) + logs trong ngưỡng `512` host calls / `8 MiB` IPC / `6 MiB` JS output / `15s` deadline; vẫn giữ cấm `content_restore`/`content_purge` + `http`.
- **Rollback:** Revert commit `S01` (`0` migration).

### Slice S02 — Isolated Per-Plugin SQLite DB (`od.db`) & Backup/Restore Integration
- **Dependencies:** `S01`.
- **File Ownership:**
  - `cms/crates/opendash-core/src/{backup.rs, backup_manifest_v2.rs, plugin/{permissions.rs, routes_actions.rs}}`
  - `cms/crates/opendash-server/src/{paths.rs, main.rs, state.rs, operations.rs, routes/operations/restore_and_maintenance.rs}`
  - `cms/crates/opendash-server/src/storage/plugin_db/{mod.rs, pool.rs, sql_guard.rs, exec.rs, tests.rs}` *(mới, mỗi file `<= 400` LOC)*, `cms/crates/opendash-server/src/storage/{mod.rs, plugin/uninstall.rs}`
  - `cms/crates/opendash-server/src/plugin/{host_ops/{types.rs, policy.rs, db_ops.rs}, runtime/store_limits/{mod.rs, host_read.rs, types.rs, runtime_exec.rs}, manager/{mod.rs, types_cache.rs}, js_runtime/{bootstrap_js.rs, bootstrap_sdk_ext.rs}}`
  - `cms/crates/opendash-server/src/{backup_worker/service/snapshot_exec.rs, restore.rs}`
- **Acceptance Criteria:**
  1. `od.db.{query, queryOne, exec, batch}` truy vấn `<site_root>/database/plugins/<plugin_id>.db` (`WAL`, `trusted_schema = OFF`, `foreign_keys = ON`, `max_page_count = 65536`), `query`/`FilterRender`/`RouteGet` chạy qua `query_only = ON`, lexer allowlist + `2s` query timeout chặn `ATTACH`/`DETACH`/`LOAD_EXTENSION`/multi-statement/DDL trái phép.
  2. `BackupFileKind::PluginDb` (`backup.rs` v1 & `backup_manifest_v2.rs`) snapshot bằng `vacuum_into_plugin_db_snapshot`, kiểm tra `integrity_check` khi restore; uninstall đóng pool trước khi xóa (chỉ xóa khi `purge_data = true`); `compiled_schema_budget` của `opendash.sqlite` không đổi (`0` migration).
- **Rollback:** Revert commit `S02` (`0` CMS DB migration).

### Slice S03 — Clean Root HTTP Routes, Cookies/Redirects/Binary, `od.crypto` & `od.mail.send`
- **Dependencies:** `S01`.
- **File Ownership:**
  - `cms/crates/opendash-core/src/plugin/{permissions.rs, routes_actions.rs}`
  - `cms/crates/opendash-server/src/{app.rs, app_origin.rs, app_setup.rs, main.rs, state.rs, seo.rs}`
  - `cms/crates/opendash-server/src/routes/{public.rs, seo.rs, extensions/{mod.rs, handlers.rs, types.rs, response_fmt.rs, root_fallback.rs}, public_content/pages_and_render.rs}` *(tách `response_fmt.rs` & `root_fallback.rs` <= 450 LOC)*
  - `cms/crates/opendash-server/src/plugin/{host_ops/{mod.rs, types.rs, policy.rs, crypto_ops.rs, mail_ops.rs}, runtime/store_limits/{host_read.rs, runtime_exec.rs, types.rs}, js_runtime/{bootstrap_js.rs, bootstrap_sdk_ext.rs}, manager/{mod.rs, types_cache.rs, subscriptions/lifecycle.rs}}`
  - `cms/crates/opendash-server/src/{hooks/types/dispatch_async.rs, plugin/runtime/wasm_imports.rs}`
  - `cms/crates/opendash-server/src/smtp/{mod.rs, service.rs, smtp_transport.rs, http_transport.rs}`
  - `cms/scripts/check-standards.py` *(cập nhật `PUBLIC_EXTENSION_MUTATIONS` & `--self-test`)*
- **Acceptance Criteria:**
  1. Route hỗ trợ `GET|POST|PUT|PATCH|DELETE` + `"mount": "root"` (chặn `"/"`, reserved roots, collision, hoạt động qua `app_origin.rs`, bỏ qua admin bar ở plugin route), lọc session cookies khỏi `Public`/`Webhook`, hỗ trợ `redirect` `301`–`308`, custom `headers` an toàn, `Set-Cookie` an toàn, binary `body_base64` (`<= 3 MiB` decoded, cấm `image/svg+xml`). `check-standards.py` & `--self-test` PASS.
  2. `od.crypto.*` đúng vector RFC; `od.mail.send` hoạt động chỉ ở `Standard`/`AsyncPostCommit`/`RoutePost` qua `SmtpService` (hỗ trợ `html` & `128 KiB`, rate cap `5`, Safe Mode chặn).
- **Rollback:** Revert commit `S03`.

### Slice S04 — Admin Plugin Code Editor, REST v1 & MCP Plugin Authoring
- **Dependencies:** `S01`–`S03`.
- **File Ownership:**
  - `cms/crates/opendash-core/src/api_auth.rs`
  - `cms/crates/opendash-server/src/{app.rs, dev_mode/watcher.rs}`
  - `cms/crates/opendash-server/src/storage/{package_installations/mod.rs, plugin/{mod.rs, read/folder.rs, editor_ops.rs}}` *(editor_ops mới `<= 500` LOC)*
  - `cms/crates/opendash-server/src/routes/{plugin/{mod.rs, file_editor.rs}, oauth/admin.rs}` *(file_editor mới `<= 450` LOC)*
  - `cms/crates/opendash-server/src/routes/api_v1/{mod.rs, openapi.rs, plugins.rs}` *(hỗ trợ `/files/batch`, `validate`, `reload`, `DefaultBodyLimit >= 4 MiB`, `409` trên ZIP)*
  - `cms/crates/opendash-server/src/routes/mcp_http/{dispatch.rs, mod.rs, tools_plugin.rs}`
  - `cms/admin/src/{App.tsx, shell/{router.ts, AdminShell.tsx, useAdminDirtyNavigation.ts}, api/plugins.ts, features/plugins/{PluginsPanel.tsx, PluginCodeEditor.tsx}, features/users/{OAuthAuthorizePage.tsx, OAuthAppsPanel.tsx, ApiTokensPanel.tsx}}`, `cms/l10n/{opendash.pot, vi.po}`
- **Acceptance Criteria:**
  1. Tạo/list/đọc/ghi/batch/xóa/validate/reload/toggle folder plugin hoạt động qua Admin Code Editor (`/#/plugins/:slug/code`), REST v1 (`/api/v1/plugins/*`), và MCP (`plugin_code:write`) dưới `package_fs::gate()` + `AdmittedMutation`, đồng bộ `plugins` + `installed_packages` (`file_digests_json`) & evict `WarmWorkerPool` ngay khi lưu/reload/`dev_mode` change; trả `409` với ZIP plugin.
  2. `check-standards.py`, `check-i18n.mjs --strict`, `npm run typecheck && npm run build` PASS.
- **Rollback:** Revert commit `S04`.

### Slice S05 — SDK/Contract Parity, Tests, Mini-Shop Chrome E2E & Tier 1 Verification
- **Dependencies:** `S01`–`S04`.
- **File Ownership:**
  - `cms/crates/opendash-core/src/schemas.rs` *(cập nhật schema `"plugin"` & `ai_docs_markdown()`)*
  - `cms/sdk/js/opendash.d.ts`, `cms/crates/opendash-plugin-sdk/src/lib.rs`
  - `docs/contracts/{PLUGIN_ABI.md, M8_WRITER_INVENTORY.md}`
  - `cms/crates/opendash-server/src/{plugin/tests/*, smtp/*_tests.rs}` & `cms/crates/opendash-server/tests/{plugin/*, ops/*}`
  - `cms/scripts/open_plugin_platform_e2e.py` *(mới)*
- **Acceptance Criteria:**
  1. Mọi unit/integration test mới & cũ (`plugin`, `ops`, `storage::plugin_db`, `smtp`, `opendash-core`, `opendash-plugin-sdk`), Tier 1 static checks, Admin build/i18n checks, và Chrome Playwright `open_plugin_platform_e2e.py` PASS 100%.
  2. Toàn bộ file sửa/tạo mới trong `cms/` giữ `<= 600` LOC.
- **Rollback:** Revert PR Gói 2 (`0` core DB migration).

---

### Verification Plan
- **Tầng 0 (sau mỗi Slice `S01`..`S04`):** `TMPDIR=/private/tmp python3 cms/scripts/run-tests.py --check` (+ `npm --prefix cms/admin run typecheck` từ `S04`).
- **Tầng 1 (khi hoàn tất `S05`):**
  - `python3 cms/scripts/check-standards.py && python3 cms/scripts/check-standards.py --self-test`
  - `python3 cms/scripts/check-plans.py && python3 cms/scripts/check-plans.py --self-test`
  - `python3 .agents/scripts/check-agent-artifacts.py && cargo fmt --manifest-path cms/Cargo.toml --all --check && git diff --check`
  - `npm --prefix cms/admin run typecheck && npm --prefix cms/admin run build && node cms/scripts/check-i18n.mjs --strict && node --test cms/admin/scripts/test-i18n-completeness.mjs`
  - `TMPDIR=/private/tmp python3 cms/scripts/run-tests.py --changed`
  - `TMPDIR=/private/tmp RUST_TEST_THREADS=1 cargo test --manifest-path cms/Cargo.toml --locked -p opendash-server --test plugin --test ops --test content -- --test-threads=1`
  - Chrome Playwright E2E: `TMPDIR=/private/tmp "/Users/thientran/Local Sites/opendash-workspace/.venv-e2e/bin/python3" cms/scripts/open_plugin_platform_e2e.py --binary cms/target/debug/opendash`
- **Tầng 2:** Reserve `run-tests.py --group all --release` for batch release cadence per `AGENTS.md`.
