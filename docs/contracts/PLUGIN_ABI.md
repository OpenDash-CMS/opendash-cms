# Hợp đồng Plugin ABI v1 / v1.1 — OpenDash

> Storage format 2 ([Direct folders and calendar media](../designs/direct-package-and-calendar-media-storage.md)) is standard across live themes/plugins and calendar uploads. Historical offline Format-1 conversion notes live in [archived storage layout migration](../archive/operations/storage-layout-migration.md).

**Phiên bản ABI:** `1` & `1.1` (bắt buộc `manifest_schema: 4` + `min_host_version`; bổ sung Unified JS Runtime `plugin.js` / `functions.js` qua `boa_engine = "=0.22.0"`, Render Hooks, Scoped Custom Routes & Dev Live-Edit)\
**Trạng thái:** `AGREED` · `Implemented` (M6 baseline + [Spec 2](../designs/plugin-hooks-host-ops-and-projections.md) + [Spec B: Unified JS Runtime, Render Hooks & Dev Mode](../designs/unified-js-runtime-render-hooks-and-dev-mode.md))\
**Tài liệu tham chiếu:** [docs/product/PRODUCT_REQUIREMENTS.md](../product/PRODUCT_REQUIREMENTS.md), [CORE_FOUNDATION.md](CORE_FOUNDATION.md), [M6 Plugin Extensions (Archived)](../archive/contracts/M6_PLUGIN_EXTENSIONS.md), [M8 Writer Inventory](M8_WRITER_INVENTORY.md), [Wasmi 2.0.0 Documentation](https://docs.rs/wasmi/2.0.0/wasmi/)

---

## 1. Cấu trúc Gói Plugin (ZIP / Directory) & Kiểm tra Offline (`check plugin`)

Gói plugin cài đặt vào OpenDash (dạng `.zip` qua Admin API hoặc thư mục/ZIP qua CLI) phải tuân thủ nghiêm ngặt các giới hạn an toàn:

1. **Các file được hỗ trợ trong gói (`cms/crates/opendash-engine/src/plugin/package.rs`):**
   - `manifest.json` (bắt buộc, tối đa `64 KiB` — `MAX_MANIFEST_BYTES`): Định danh, phiên bản, phạm vi quyền, hooks/filters, actions, declarations và `settings_schema`.
   - `plugin.wasm` **hoặc** `plugin.js` (bắt buộc đúng 1 entrypoint khớp `manifest.entrypoint`, tối đa `2 MiB` — `MAX_WASM_BYTES`): Module WebAssembly (`wasm32-unknown-unknown`) hoặc script JavaScript ES2024 chạy zero-build trên `boa_engine = "=0.22.0"` dùng API `globalThis.od.*` (`cms/sdk/js/opendash.d.ts`). Theme V1 có thể đặt tùy chọn `functions.js` ở root khớp trường `functions` trong `theme.json`.
   - `README.md` (tùy chọn).
   - `blocks/<slug>/block.json` + `blocks/<slug>/render.html` (tùy chọn, luôn đủ cặp, mỗi file text tối đa `256 KiB` — `V2_MAX_TEXT_BYTES`): Khai báo block Builder theo `BlockSchemaV1` (`cms/crates/opendash-core`) và template MiniJinja `Trusted` (`AutoEscape::Html`, giới hạn fuel/byte và chống marker `OD_*` / `</style>` breakout); tối đa **32 blocks**, mỗi `slug` tối đa 32 ký tự kebab-case, `schema.id == "<plugin-id>/<slug>"`, cấm `plugin-id` là `core` hoặc `legacy`, không chứa helper partial `<helper>.html`.
   - `languages/*.{pot,po,mo}` (tùy chọn, tối đa **32 file**, mỗi file tối đa `256 KiB`): File bản địa hóa GNU gettext theo `text_domain` (mặc định là `plugin_id`).
2. **Quy tắc an toàn khi giải nén ZIP & quét thư mục:**
   - Tối đa **104 file thường** (`MAX_PLUGIN_FILES`), tối đa **256 ZIP entries**; kích thước ZIP tối đa **5 MiB** (`MAX_PLUGIN_ZIP_BYTES`), tổng kích thước giải nén tối đa **10 MiB** (`MAX_UNCOMPRESSED_TOTAL_BYTES`), tỷ lệ giải nén mỗi file ZIP tối đa **100:1** (`V2_MAX_EXPANSION_RATIO`).
   - Từ chối đường dẫn tuyệt đối, traversal (`..`), backslash, entry ẩn (bắt đầu bằng `.`), tên non-UTF-8, FIFO/socket/device, symlink/reparse point nội bộ, độ sâu thư mục vượt quá **`MAX_PLUGIN_DIR_DEPTH = 4`**, file ngoài hợp đồng, hoặc xung đột tên không phân biệt chữ hoa/thường (`to_ascii_lowercase()`).
   - Đọc mọi file (ZIP và directory) qua `.take((cap + 1) as u64)` có giới hạn trước khi parse. Không thực thi Wasm hoặc JS lúc cài đặt hoặc kiểm tra; chỉ biên dịch tĩnh bằng `wasmi::Module::new` (cho `plugin.wasm`) hoặc kiểm tra cú pháp tĩnh bằng `boa_engine` (`validate_js_module_syntax`, không thực thi top-level, cho `plugin.js` / `functions.js`).
3. **Validator CLI offline `opendash check plugin <path>`:**
   - Chạy hoàn toàn offline **trước** `SiteCoordinator::acquire` và SQLite init (hỗ trợ cả file ZIP kể cả không có đuôi `.zip` và thư mục giải nén).
   - Thành công (`exit(0)`): In 1 dòng JSON lên `stdout` với tất cả mảng sort ASCII tăng dần:
     ```json
     { "ok": true, "summary": { "plugin_id": "...", "version": "...", "manifest_schema": 4, "hooks": [], "filters": [], "actions": [], "blocks": [], "settings_count": 0 } }
     ```
   - Thất bại (`exit(1)`): In `{ "ok": false, "error": "..." }` lên `stdout`.
4. **Package Metadata & Format-2 Directories (`plugins/<slug>/`):**
   - Thư mục trực tiếp `plugins/<slug>/`, staging qua `runtime/staging/`, bảng `installed_packages` (`0001_v1_baseline.sql`).
   - Plugin có block ghi `blocks.json` canonical sort theo slug và đồng bộ `builder_block_definitions`; xung đột ID block với owner khác trả `409`. Tắt plugin chuyển declarations sang `provider_inactive` mà không xóa dữ liệu/nội dung.

---

## 2. Đặc tả `manifest.json` (`PluginManifest`) & Owner Settings (`SecretStore`)

```json
{
  "id": "my-plugin",
  "version": "1.1.0",
  "api_version": 1,
  "manifest_schema": 4,
  "min_host_version": "0.1.1",
  "name": "Tên hiển thị của Plugin",
  "description": "Mô tả ngắn gọn về chức năng của plugin",
  "entrypoint": "plugin.wasm",
  "hooks": ["content/before_save", "content/after_publish", "settings/after_save"],
  "filters": ["filter:content/prepare_save", "filter:seo/head", "filter:entry/view"],
  "hook_priority": 100,
  "permissions": {
    "sqlite": ["kv_read", "kv_write"],
    "network": [{ "scheme": "https", "host": "api.example.com", "port": 443, "methods": ["GET", "POST"], "path_prefix": "/v1/" }],
    "content_read": ["post"],
    "content_write": ["post"],
    "content_delete": ["post"],
    "content_trash_read": ["post"],
    "content_restore": ["post"],
    "content_purge": ["post"],
    "content_read_private": [{ "content_type": "post", "field_keys": ["internal_note"] }],
    "content_write_private": [{ "content_type": "post", "field_keys": ["internal_note"] }],
    "taxonomy_read": true,
    "media_read": true,
    "site_options_read": true,
    "plugin_settings_read": true,
    "plugin_secrets_read": ["api_key"]
  },
  "actions": [],
  "declarations": {},
  "editor_panels": [],
  "admin_extensions": {},
  "settings_schema": [
    { "key": "api_key", "label": "API Key", "type": "secret", "required": false },
    { "key": "mode", "label": "Mode", "type": "text", "default": "auto" }
  ]
}
```

### Quy tắc `PluginManifest` (`cms/crates/opendash-core/src/plugin/`) & Theme `functions.js` (`opendash-core/src/theme/`):
- **`manifest_schema` & `entrypoint`:** Chỉ hỗ trợ `manifest_schema: 4` và bắt buộc khai báo `min_host_version` (schema `1`–`3` đã ngưng hỗ trợ). `entrypoint` chấp nhận `"plugin.wasm"` (Wasmi `=2.0.0`) hoặc `"plugin.js"` (Boa `=0.22.0`). Theme V1 có thể khai báo mục `functions` trong `theme.json` trỏ tới `"functions.js"` ở root (mặc định mở `content_read_all_public`, `taxonomy_read`, `media_read`, `site_options_read`, `plugin_settings_read`, `sqlite: ["kv_read", "kv_write"]`; cấm khai báo `content_trash_read`/`content_restore`/`content_purge`). Khai báo bất kỳ quyền vòng đời Trash nào (`content_trash_read`, `content_restore`, `content_purge`) bắt buộc **`min_host_version >= "0.1.1"`**. Khai báo `permissions.http` trên plugin chỉ chấp nhận wildcard `"*"` hoặc `"https://*"` (endpoint cụ thể dùng `permissions.network`); Theme `functions.js` không được khai báo `permissions.http`.
- **Public assets (schema 4).** Khai báo `min_host_version` và danh sách tùy chọn `public_assets` gồm đường dẫn chính xác dưới `assets/` trong gói. Ví dụ `assets/widget.mjs` được phục vụ ở `/plugins/<folder-slug>/assets/widget.mjs` khi plugin đã bật và file khớp bản đã đăng ký. Khai báo cả file được import tương đối. CMS không tự chèn script. Gói cũ không có quyền công khai file mới. Xem [hợp đồng URL công khai](../designs/readable-public-asset-urls.md).
- **Lifecycle `hooks`:** `page/after_save`, `content/before_save`, `content/after_save`, và các post-commit async events (`content/after_delete`, `content/after_publish`, `content/after_unpublish`, `contact/after_submit`, `plugin/after_enable`, `plugin/after_disable`, `settings/after_save`, `theme/after_activate`). Không chứa `plugin/manual_run` hay `filter:*`.
- **Synchronous `filters`:**
  - Write/Submit/Projection/Checkout filters: `filter:content/prepare_save`, `filter:contact/before_submit`, `filter:seo/head`, `filter:entry/view`, `filter:commerce/checkout_redirect` (chỉ nhận relative path `/...` an toàn hoặc URL `https://` hợp lệ qua `validate_checkout_redirect_url`, timeout `6s`).
  - Public Render filters (Spec B S02): `filter:render/head`, `filter:render/footer`, `filter:render/slot` (nhúng qua `{{ od_hook("slot", expr?) }}` trong template/block; cache qua `ExtensionRenderCache` theo `SiteCacheEpoch` và `render_cache: "by_route" | "global" | "none"`), thực thi qua chính sách template `Trusted` thống nhất (cờ opt-out `render_trusted_html: false` đã được gỡ bỏ ở V1).
- **Scoped Custom Routes (`routes`, tối đa 32/gói — Spec B S03):** Khai báo `{ id, method: "GET"|"POST", path, access: "public"|"session"|"admin"|"webhook", capabilities?, cache?: "by_route"|"global"|"none" }` (`ExtensionRouteDecl` với `#[serde(deny_unknown_fields)]`; `content_type` là trường response runtime trong `OdRouteResponse`, không phải trường manifest) phục vụ qua `/p/{pkg}/*`, `/api/p/{pkg}/*`, `/api/public/p/{pkg}` và `/api/public/p/{pkg}/*` (`GET` cấm `access: "webhook"`; `/api/public/p/` áp `Public` strict Origin hoặc `Webhook` raw-body + allowlisted HMAC headers + RateLimit và chặn `content_save`/`content_delete`).
- **Actions & `capabilities`:** Allowlist gồm `kv_read`, `kv_list`, `kv_write`, `kv_delete`, `db_read`, `db_write`, `db_migrate`, `db`, `mail_send`, `http`, `content_read`, `content_read_private`, `content_write`, `content_write_private`, `content_delete`, `content_trash_read`, `content_restore`, `content_purge`, `taxonomy_read`, `taxonomy_write`, `media_read`, `media_write`, `site_options_read`, `plugin_settings_read`, `plugin_secrets_read`, `customer_read`, `customer_write`, `commerce_read`, `commerce_write`, `custom_hooks`, `jobs`, `log`. Cho phép kết hợp `kv_write`/`db_write` với `content_write` (tới `16` `content_save` trong 1 invocation); riêng action khai báo `content_restore` hoặc `content_purge` tiếp tục bị cấm kết hợp với các scope ghi khác hoặc với `http`/`mail_send` ở cả manifest validation lẫn runtime defense-in-depth. Quyền/capability `commerce_read` và `commerce_write` yêu cầu `manifest_schema >= 4` + `min_host_version >= "0.2.0"` và chỉ mở cho `Plugin` (cấm Theme `functions.js`, `FilterContactBeforeSubmit`, `FilterRender`; `commerce_write` cũng cấm `RouteGet` và Safe Mode).
- **Settings, Isolation & `SecretStore` (`0001_v1_baseline.sql`):**
  - Tách `owner_kind` (`'plugin'` vs `'theme'` / `'theme_functions'`) trên `plugin_kv`, `plugin_entry_projections`, `plugin_logs`, và `theme_option_{values,versions,media_refs}` (không giữ FK cứng trỏ tới `plugins(id)`).
  - `settings_schema` tối đa `64` trường (`OwnerSettings` trong [`UNIFIED_FIELD_SCHEMA.md`](UNIFIED_FIELD_SCHEMA.md): 13 kiểu dữ liệu `text`, `textarea`, `number`, `range`, `boolean`, `select`, `radio_buttons`, `checkbox`, `email`, `url`, `media`, `secret`, `group` + 3 UI layouts `tab`, `accordion`, `message`; cấm đặt `secret` bên trong `group`). Trường `secret` cấm đặt `default` khác `null`, lưu ngoài SQLite qua `SecretStore` tại `database/secrets/plugins/<plugin_id>/<64-hex>.json` và `database/secrets/themes/<theme_id>/<64-hex>.json` (giới hạn `4096 B` plaintext, quyền thư mục `0700` / file `0600` trên Unix, Protected DACL trên Windows; được sao lưu & phục hồi qua `BackupFileKind::ExtensionSecret`).
  - Admin endpoints `GET`/`PUT /api/admin/plugins/{id}/settings` và `GET`/`PUT /api/admin/themes/active/functions/settings` (yêu cầu Admin + CSRF + `If-Match`) luôn ẩn `secret` và `secret_ref`, chỉ trả `{"configured": bool}`; `PUT` với `null` giữ nguyên secret cũ và `{"clear": true}` xóa sạch cả DB lẫn file. Theme Functions còn cung cấp `POST /api/admin/themes/active/actions/{action_id}` và `GET /api/admin/themes/active/functions/logs`.

---

## 3. WebAssembly Interface (`opendash_v1`) & Envelope Formats

### 3.1. Guest Exports
1. `memory`: Linear memory WebAssembly chuẩn.
2. `opendash_run() -> i32`: `0` = thành công, khác `0` = mã lỗi guest.

### 3.2. Host Imports (`opendash_v1` + `env:abort`)
- **ABI v1 (cốt lõi):**
  - `host_get_input_len() -> i32`
  - `host_read_input(dest_ptr: i32, max_len: i32) -> i32`
  - `host_write_output(src_ptr: i32, len: i32) -> i32`
  - `host_call(op_ptr: i32, op_len: i32, resp_ptr: i32, max_resp_len: i32) -> i32`: trả về số byte đã ghi khi vừa buffer, hoặc **`-2`** (`BUFFER_TOO_SMALL`) khi `resp.len() > max_resp_len` (và `<= MAX_IPC_FRAME_BYTES` `8 MiB`).
  - `env:abort(i32, i32, i32, i32)` (tùy chọn cho guest WASM runtime).
- **ABI v1.1 (Readback không chạy lại `host_call`):**
  - `host_last_resp_len() -> i32`: trả về độ dài byte phản hồi `host_call` gần nhất chưa đọc hết (hoặc `0`).
  - `host_read_last_resp(dest_ptr: i32, max_len: i32) -> i32`: sao chép tối đa `max_len` byte phản hồi gần nhất vào guest memory (kiểm bounds/overflow, trả `-1` nếu lỗi con trỏ hoặc rỗng; tự xóa buffer nội bộ sau khi đọc đủ độ dài hoặc khi `host_call` mới được gọi).

### 3.3. Envelope Format (`PluginEnvelopeV2`)
- Mọi plugin (`manifest_schema: 4`) nhận **`PluginEnvelopeV2`** (`cms/crates/opendash-core/src/hooks.rs`):
  ```json
  {
    "envelope_version": 2,
    "kind": "hook | filter | action | route | cron | job",
    "event": "content/after_publish",
    "occurred_at_ms": 1732450000000,
    "correlation_id": "...",
    "locale": "vi",
    "principal": "admin | editor | public | system",
    "dispatch_depth": 0,
    "payload": {}
  }
  ```
  *(Cả `EnvelopeKind::Route`, `EnvelopeKind::Cron`, và `EnvelopeKind::Job` đều đang hoạt động; `od.onJob(jobName, handler)` nhận `(payload, env)` với `kind === "job"`.)*
- **JavaScript Runtime API (`cms/sdk/js/opendash.d.ts`, `plugin/js_runtime/`):** Mọi `plugin.js` / `functions.js` chạy trong Boa `Context` sạch mỗi invocation với đối tượng `globalThis.od` bất biến (`od.on`, `od.addFilter`, `od.addAction`, `od.addRoute`, `od.onCron`, `od.onJob`, `od.emit`, `od.applyFilters`, `od.kv`, `od.content`, `od.taxonomy`, `od.media`, `od.site`, `od.settings`, `od.secret`, `od.http`, `od.log`, `od.i18n`, `od.jobs`, `od.escapeHtml`, `od.escapeAttr`). Mọi lời gọi host I/O ở top-level khi load script đều bị chặn (`top_level_host_call_forbidden`); `od.on`/`od.addFilter` hỗ trợ `priority` (mặc định `10`); `od.applyFilters` truyền tuần tự qua các plugin theo `(priority, owner)` và giữ nguyên giá trị trước khi callback trả `undefined`.

---

## 4. Binary Worker IPC Framing & Ma trận 50 Host Operations (`HostPolicy`)

- **Worker IPC Framing (`cms/crates/opendash-engine/src/plugin/worker.rs`, `plugin/runtime/`):**
  - Tiến trình con `--plugin-worker` hỗ trợ cả framing đơn phát `\x00ODIPC2\x00` lẫn persistent worker pool `--persistent` (`\x00ODIPC3\x00`, tối đa `4` pooled workers, max `256` calls / idle `300s`, Jetsam `256 MiB`, cache compile JS/Wasm <= `16` entries, evict tức thì khi timeout/crash/reload/disable/uninstall), truyền frame **binary `u32 LE` length prefix + UTF-8 JSON payload** (`MAX_IPC_FRAME_BYTES = 8 MiB`, `MAX_JS_OUTPUT_BYTES = 6 MiB`, `MAX_HOST_CALLS = 512`, deadline `15s` chuẩn).
  - Worker không giữ `SqlitePool`; mọi `HostReadRequest` (`kv_get`, `kv_list`, `content_get`, `content_list`, `content_trash_get`, `content_trash_list`, `taxonomy_list`, `media_get`, `site_options_get`, `plugin_settings_get`, `plugin_secret_get`, `l10n_translate`, `l10n_translate_batch`, `db_query`, `customer_get`, `customer_list`, `customer_verify_password`, `template_render`, `job_status`, `commerce_get_order`) đi qua `WorkerToHostFrame::ReadRequest` / `HostToWorkerFrame::ReadResponse` về Host chính chịu kiểm soát `HostPolicy` và `Actor`/`Principal`.

### Bảng 50 Host Operations (`HostOperationRequest` trong `plugin/host_ops/types.rs`)

| Host Op (`op`) | Quyền Manifest | Mode Cho phép (`HookExecutionMode`) | Phạm vi, Giới hạn & Ghi chú |
|---|---|---|---|
| `kv_get` | `sqlite:kv_read` | Tất cả | Đọc `staged_kv` (kể cả tombstone `None`) trước khi truy vấn DB; trả `{"ok":true,"found":bool,"value":...}`. |
| `kv_set` | `sqlite:kv_write` | `Standard`, `AsyncPostCommit`, `RoutePost` | Key `<= 256 B`, value `<= 1 MiB` (`MAX_KV_VALUE_BYTES`); tổng `staged_kv <= 256` ops / `8 MiB`. Được phép kết hợp `content_save`; cấm trộn với `content_restore`/`content_purge`. |
| `kv_delete` | `sqlite:kv_write` | `Standard`, `AsyncPostCommit`, `RoutePost` | Ghi tombstone `None` vào `staged_kv`; trả `{"ok":true,"data":{"deleted":true}}`. |
| `kv_list` | `sqlite:kv_read` | `Standard`, `AsyncPostCommit`, `FilterRender`, `RouteGet`, `RoutePost` | `{ prefix?, limit? }` (`limit` clamp `1..=100`, mặc định `50`; riêng `FilterRender`/`RouteGet` clamp `1..=50`); hợp nhất DB + `staged_kv`; trả `{"items":[{"key","value"}]}`. |
| `http_request` | `http` / `network` | `Standard`, `AsyncPostCommit`, `FilterContactBeforeSubmit` *(max 1)*, `RoutePost`, `RouteGet` *(max 8)*, `FilterRender` *(max 8 khi `render_cache != "none"`)* | SSRF DNS-pinning qua `egress.rs`, `MAX_HTTP_CALLS_PER_INVOCATION = 50`, default `HTTP_TIMEOUT = 5s` (tối đa `MAX_HTTP_TIMEOUT_SECS = 15s`), max **`4 MiB`** body/response (`MAX_HTTP_BODY_BYTES`), wildcard `"*"` / `"https://*"` (`manifest_schema >= 4`) chỉ mở cổng `80`/`443`, chặn IPv6 transition (`::/96`, `2002::/16`, `2001::/32`) và control-plane paths (`/api/admin`, `/api/v1`, `/mcp`, `/oauth`, `/auth`, `/api/customer`, `/api/public`, `/save`, `/preview`, `/theme`, `/p/`, `/api/p/`, `/api/public/p/`). |
| `content_save` | `content_write` (+ private) | `Standard` (Action), `RoutePost` *(Admin/Session; cấm `Public`)* | Tối đa `16` command/invocation (`MAX_STAGED_CONTENT_COMMANDS`); kiểm `plugin_can_write_field_for_owner` theo `actor_role`, fence + CAS. Được phép kết hợp `kv_write`/`db_write`; cấm trộn với `content_restore`/`content_purge`. |
| `content_delete` | `content_delete` | `Standard` (Action), `RoutePost` *(Admin/Session; cấm `Public`)* | `{ type_key, entry_id, expected_version }`; chuyển vào **Thùng rác có thể khôi phục** (`StagedLifecycleOperation::Trash`) với fence + CAS; giữ alias tương thích `deleted_entry_id`/`deleted_type_key` và trả thêm `data.lifecycle`. Không phát `content/after_delete`. Cấm trộn với `content_restore`/`content_purge`. |
| `content_trash_get` | `content_trash_read` *(schema 4, `min_host_version >= 0.1.1`)* | `Standard` (Action) | `{ type_key, entry_id, locale? }`; trả `{ entry: TrashEntryMetadata \| null }` chỉ gồm siêu dữ liệu (không trả body/values/private SEO/public URL). Cấm trên route và hook. |
| `content_trash_list` | `content_trash_read` *(schema 4, `min_host_version >= 0.1.1`)* | `Standard` (Action) | `{ type_key, locale?, limit?, offset? }`; `limit` clamp `1..=50` (mặc định 20), `offset <= 10_000`, sắp xếp `trashed_at DESC, id DESC`, trả `{ items, total, limit, offset }`. Cấm trên route và hook. |
| `content_restore` | `content_restore` *(schema 4, `min_host_version >= 0.1.1`)* | `Standard` (Action, cấm trộn `http`/`kv_write`/`db_write`/`content_write`/`mail_send`) | `{ type_key, entry_id, expected_version }`; khôi phục `draft_publish` về `draft` trực tiếp; CPT `immediate` công khai yêu cầu **Host Confirmation** (`409 confirmation_required` → `POST .../confirm-lifecycle`). |
| `content_purge` | `content_purge` *(schema 4, `min_host_version >= 0.1.1`, Admin-only)* | `Standard` (Action, cấm trộn `http`/`kv_write`/`db_write`/`content_write`/`mail_send`) | `{ type_key, entry_id, expected_version }`; luôn yêu cầu **Host Confirmation** một lần (`409 confirmation_required`, TTL 120s, ràng buộc actor/session/plugin generation/maintenance epoch); chỉ khi xác nhận mới xóa vật lý và phát duy nhất 1 `content/after_delete`. |
| `content_get` | `content_read` (+ private / `content_read_all_public`) | Tất cả *(trừ `FilterContactBeforeSubmit`)* | `{ type_key, entry_id, locale? }`; chỉ trả bài active (`trashed_at IS NULL`); ở public scope (`principal == Public` như `FilterRender` / `/p/` `RouteGet`, hoặc `FilterProjection`) chỉ trả bài `published` thuộc CPT active & public, lọc field qua `plugin_can_read_field_for_owner` (còn `/api/p/` `RouteGet` dùng principal phiên `Admin`/`Editor`). |
| `content_list` | `content_read` (+ private / `content_read_all_public`) | Tất cả *(trừ `FilterContactBeforeSubmit`)* | `{ type_key, locale?, limit?, offset?, published_only?, taxonomy_key?, term_slug?, search?, sort?, field_filters? }`; chỉ liệt kê bài active (`trashed_at IS NULL`); `limit` clamp `1..=100`, `offset <= 10_000`; hỗ trợ lọc theo term + scalar `values_json` (`<= 4` khóa public-visible), escaped `search <= 120` chars, và sort allowlist (`newest`/`oldest`/`title_asc`/`title_desc`/`menu_order`/`updated_desc`); ở public scope ép `published_only = true`. |
| `taxonomy_list` | `taxonomy_read` | Tất cả *(trừ `FilterContactBeforeSubmit`)* | `{ kind, locale?, limit? }`; `limit` clamp `1..=100`; từ chối taxonomy private nếu `principal != Admin`. |
| `media_get` | `media_read` | Tất cả *(trừ `FilterContactBeforeSubmit`)* | `{ media_id }`; ở public scope (`principal == Public` hoặc `FilterProjection`) yêu cầu `media_is_referenced` và trả URL public `/media/{id}/file?v={version}`; trả đầy đủ `version`, `generation`, `content_sha256`, `thumbnail_url`, `variants`, `webp_srcset` và `fallback_srcset`. |
| `site_options_get` | `site_options_read` | Tất cả *(trừ `FilterContactBeforeSubmit`)* | `{ locale? }`; trả global + theme options đã gộp với `public = true`, hydrate theo Unified Field Engine V1 (`media`/`gallery`/`link`/`icon`/`spacing`/`entry_ref`/`term_ref` dạng object, `richtext` trả HTML đã sanitize). |
| `plugin_settings_get` | `plugin_settings_read` | Tất cả *(trừ `FilterContactBeforeSubmit`)* | Trả settings của chính owner (`plugin` hoặc `theme_functions`); mọi trường `secret` chỉ xuất `{"configured": bool}`. |
| `plugin_secret_get` | `plugin_secrets_read` chứa `key` | `Standard`, `AsyncPostCommit`, `FilterContactBeforeSubmit`, `RoutePost` | Giải mã plaintext từ `SecretStore` (`plugins/` hoặc `themes/`); bị cấm trong `FilterProjection`, `FilterRender`, `RouteGet` và `ContentBeforeSave`. |
| `log` | *(mọi plugin/theme)* | Tất cả *(bị từ chối lúc gọi trong `FilterContactBeforeSubmit`; bị bỏ qua không ghi DB ở `FilterRender`/`RouteGet`)* | `{ level: "info"\|"warn"\|"error", message }`; tối đa `100` logs/invocation (`MAX_STAGED_LOGS`), sanitize `512` chars vào `plugin_logs` (theo `owner_kind`). |
| `l10n_translate` | *(mọi plugin/theme)* | Tất cả | `{ text_domain?, msgid, msgid_plural?, count?, context?, locale? }` (và `od.i18n.__`/`_x`/`_n`/`_nx` trong JS); quota riêng `MAX_L10N_CALLS = 256` calls/run, không trừ vào `MAX_HOST_CALLS` (`512`). |
| `l10n_translate_batch` | *(mọi plugin/theme)* | Tất cả | `{ items: [{ text_domain?, msgid, msgid_plural?, count?, context?, locale? }] }` (và `od.i18n.batch` trong JS); dịch hàng loạt `1..=256` mục, trừ `items.len()` vào `MAX_L10N_CALLS`. |
| `db_query` | `sqlite:db_read`/`db` | Tất cả *(query_only)* | Truy vấn `SELECT`/`WITH`/`EXPLAIN` trên CSDL SQLite cô lập `database/plugins/<plugin_id>.db` (mở RO `query_only = ON`, timeout `2s`, tối đa `5000` hàng / `4 MiB`); JS có wrapper `od.db.query` và `od.db.queryOne`. |
| `db_exec` | `sqlite:db_write`/`db_migrate`/`db` | `Standard`, `AsyncPostCommit`, `RoutePost` | Thực thi `INSERT`/`UPDATE`/`DELETE` hoặc DDL (`CREATE`/`ALTER`/`DROP`) khi có `db_migrate`/`db`; chặn `ATTACH`/`DETACH`/`LOAD_EXTENSION`/multi-statement, tối đa `64` trang (`max_page_count = 65536`), timeout `2s`. |
| `db_batch` | `sqlite:db_write`/`db_migrate`/`db` | `Standard`, `AsyncPostCommit`, `RoutePost` | Thực thi nguyên tử tối đa `64` câu SQL trong một transaction `BEGIN IMMEDIATE` (timeout `5s`, kết hợp CRUD + DDL nếu có `db_migrate`). |
| `crypto_sha256`, `crypto_hmac_sha256`, `crypto_random_bytes`, `crypto_timing_safe_equal`, `crypto_hash_password`, `crypto_verify_password` | *(mọi plugin/theme)* | Tất cả | `sha256`, `hmacSha256`, `randomBytes` (1..=1024 B), `timingSafeEqual`, `hashPassword` (Argon2id), `verifyPassword`; kiểm giới hạn độ dài để không treo worker. |
| `mail_send` | `permissions.mail_send: true` + `mail_send` | `Standard`, `AsyncPostCommit`, `RoutePost` | Gửi email text + HTML (`<= 128 KiB`) qua `SmtpService`; tối đa `5` emails/invocation, chặn trong Safe Mode, `RouteGet`, `Filter*`, kiểm CRLF/địa chỉ nhận. |
| `customer_get`, `customer_list`, `customer_verify_password` | `permissions.customer_read` | Tất cả *(hoặc theo capability action)* | Đọc/tìm/xác thực tài khoản khách storefront (`customers`, tách biệt hoàn toàn bảng `users` Admin); không lộ `password_hash`; public routes đồng thời nhận `payload.customer` từ cookie `od_customer_session`. |
| `customer_create`, `customer_update` | `permissions.customer_write` | `Standard`, `AsyncPostCommit`, `RoutePost` | Tạo/cập nhật khách hàng & `meta` JSON (`od.customer.{create,update,updateMeta}`); từ chối ở chế độ read-only/`RouteGet`. |
| `template_render` | *(mọi plugin)* | `Standard`, `AsyncPostCommit`, `FilterRender`, `RouteGet`, `RoutePost` | Render template MiniJinja 3 tầng (`templates/plugins/<plugin_id>/<name>` trên theme -> `templates/<name>` của plugin -> `PluginFallback`) với `od.renderTemplate(name, data)` và phản hồi route `{ template, data, layout }`; hàm MiniJinja `od_customer()` trả `CustomerView \| null`. |
| `custom_hook_emit`, `custom_filter_apply` | `custom_hooks_emit` + capability `"custom_hooks"` (`manifest_schema >= 4`) | `Standard`, `ContentAfterSave`, `AsyncPostCommit`, `RouteGet`, `RoutePost` | Phát sự kiện `<ns>/<event>` / pipe `filter:<ns>/<event>` giữa nhiều plugin tới `depth = 4`, max `16` calls/run, payload `<= 256 KiB` qua pool riêng `nested_custom_hook_semaphore` (`8` permits); thực thi tức thì qua host IPC (lưu ý `staged_kv` của handler cha chưa commit khi handler con chạy). |
| `media_upload`, `media_delete` | `permissions.media_write` + capability `"media_write"` (`manifest_schema >= 4`) | `Upload`: `Standard`, `ContentAfterSave`, `AsyncPostCommit`, `RoutePost` · `Delete`: `Standard` *(cấm `Public`)* | `upload` tiêu thụ `upload_token` dùng 1 lần từ route `accepts_multipart: true` (`<= 16 MiB` request, `<= 8 MiB`/file) hoặc `data_base64`, max `5`/run; `delete` gọi `tombstone_media_in_tx` + `execute_delete_job`. |
| `taxonomy_create`, `taxonomy_update`, `taxonomy_delete` | `permissions.taxonomy_write` + capability `"taxonomy_write"` (`manifest_schema >= 4`) | `Standard`, `ContentAfterSave`, `AsyncPostCommit`, `RoutePost` *(cấm `Public`)* | Auto-slugify nếu bỏ trống slug, kiểm `TaxonomyWriteActor` RBAC (`Editor` chỉ sửa extension meta; core/delete yêu cầu `Admin`/`System`) và CAS `expected_version`. |
| `job_enqueue`, `job_status` | `permissions.jobs_enqueue` + capability `"jobs"` (`manifest_schema >= 4`) | `Enqueue`: `Standard`, `ContentAfterSave`, `AsyncPostCommit`, `RoutePost` *(cấm `RouteGet`/`before_save`/`render`)* | Lưu vào `plugin_jobs` (`0001_v1_baseline.sql`, payload `<= 256 KiB`, `delay <= 86400s`, idempotency, `<= 1000` active jobs/plugin); `PluginJobWakeup` chỉ đánh thức worker sau commit KV; job sinh từ `Public` giữ nguyên `principal = Public` để chặn leo thang quyền ghi lõi. |
| `commerce_get_order` (`od.commerce.getOrder`) | `permissions.commerce_read` + capability `"commerce_read"` (`manifest_schema >= 4`, `min_host_version >= "0.2.0"`) | `Standard`, `ContentAfterSave`, `AsyncPostCommit`, `RouteGet`, `RoutePost` *(cấm `Theme`, `FilterContactBeforeSubmit`, `FilterRender`)* | Đọc `PluginOrderView` an toàn (không lộ `internal_note` hay `public_lookup_token_hash`); hỗ trợ `order_id` hoặc `order_number`. |
| `commerce_mark_order_paid`, `commerce_update_fulfillment`, `commerce_add_order_note` (`od.commerce.{markOrderPaid,updateFulfillment,addOrderNote}`) | `permissions.commerce_write` + capability `"commerce_write"` (`manifest_schema >= 4`, `min_host_version >= "0.2.0"`) | `Standard`, `ContentAfterSave`, `AsyncPostCommit`, `RoutePost` *(cấm `Theme`, `RouteGet`, `Filter*`, Safe Mode)* | Ghi đơn/thanh toán trong `BEGIN IMMEDIATE`, truyền `active_mutation_lease` sang email & custom hook hậu commit (`dispatch_depth <= 4`), chặn replay xuyên đơn qua `UNIQUE (gateway_id, external_tx_id)`, và kiểm khớp `expected_amount_minor` + `currency_code`. |

---

## 5. Giới hạn Tài nguyên, `StagedCommitGuard`, Pipelines & Materialized Projections

| Tài nguyên | Giới hạn | Cơ chế kiểm soát |
|---|---|---|
| **CPU / Loops** | Wasm `50.000.000` fuel · Boa `50.000.000` loops (`128` recursion, `512` stack) | Wasmi fuel metering (`OutOfFuel`) + Boa `RuntimeLimits`. |
| **Memory (Wasm + OS Worker Cap)** | Wasm `64 MiB` linear memory · `--plugin-worker` OS cap **`256 MiB`** | `StoreLimitsBuilder::memory_size(64 << 20)` + OS Job Object (Windows) / `RLIMIT_AS` (Linux) / kernel Jetsam `posix_spawnattr_setjetsam_ext` (`256 MiB`, `BOOTSTRAP_FD = 3`, macOS) qua `operations_worker_process.rs`. |
| **Input / Output / IPC Frame** | `6 MiB` JS output (`MAX_JS_OUTPUT_BYTES`) · **`8 MiB`** IPC frame (`MAX_IPC_FRAME_BYTES`) | `MAX_IPC_FRAME_BYTES` + `MAX_JS_OUTPUT_BYTES` + `host_write_output`. |
| **KV Key / Value / Staged Batch** | `256 B` key · **`1 MiB`** val (`MAX_KV_VALUE_BYTES`) · **`256`** ops / **`8 MiB`** total | `host_ops.rs` & single `BEGIN IMMEDIATE` tx (cô lập theo `owner_kind`). |
| **Host Calls / HTTP Sub-quota** | `512` calls/run (`128` trong `FilterRender`/`RouteGet`, `256` L10n tách riêng) · HTTP `<= 50` calls/run (`8` trong render/route), default `5s` (max `15s`), max **`4 MiB`** body/response | `MAX_HOST_CALLS = 512`, `MAX_RENDER_HOST_CALLS = 128`, `MAX_L10N_CALLS = 256`, `MAX_RENDER_HTTP_CALLS = 8`, `MAX_HTTP_CALLS_PER_INVOCATION = 50`, `HTTP_TIMEOUT = 5s`, `MAX_HTTP_TIMEOUT_SECS = 15s`, `MAX_HTTP_BODY_BYTES = 4 MiB`. |
| **Invocation Deadline** | **`15s`** chuẩn (`INVOCATION_DEADLINE`; `2s` cho `prepare_save`/`contact/before_submit`; `1000ms` per-call / `1500ms` phase budget cho `FilterRender`; `1000ms` cho `RouteGet`; `5s` cho `RoutePost`) | Tokio deadline (`INVOCATION_DEADLINE = 15s`, `ROUTE_GET_TIMEOUT = 1000ms`, `ROUTE_POST_TIMEOUT = 5s`) + `ProcessGuard` (`--plugin-worker`). |
| **Concurrency Pool** | `4` Admin + `2` Background/Async (`8s` wait cho `AsyncPostCommit`) + `4` Public Render/Route (`200ms` wait) + `4` Cart Validation (`200ms` wait) + `8` Nested Custom Hook = `22` permits | Năm Tokio Semaphores độc lập (`MAX_CONCURRENT_INVOCATIONS = 4`, `MAX_BACKGROUND_PUBLIC_INVOCATIONS = 2`, `MAX_PUBLIC_RENDER_INVOCATIONS = 4`, `MAX_CART_VALIDATION_INVOCATIONS = 4`, `MAX_NESTED_CUSTOM_HOOK_INVOCATIONS = 8`). |
| **`AsyncHookQueue`** | `2` workers · queue `64` jobs · `dispatch_depth < 2` | Giữ `MutationLease`, hủy & drain tức thì khi `SiteCoordinator::maintenance_cancel_rx() == true`, thoát khi `shutdown_rx == true`. |

- **Single-Tx `StagedCommitGuard` (`plugin/runtime/`) & Trusted Commit Receipts (`hooks/`, `plugin/manager/`, `plugin/lifecycle_confirmation.rs`):** Chỉ cho phép commit `staged_kv` trong `HookExecutionMode::{Standard, AsyncPostCommit, RoutePost}`, `staged_logs` (`<= 100` logs) trong mọi mode trừ `FilterRender`/`RouteGet`/`FilterContactBeforeSubmit` (không ghi DB trên đường nóng public GET), `staged_content_command` (`<= 16` commands) và `staged_lifecycle_command` (`Trash`) trong `HookExecutionMode::{Standard, RoutePost}` (khi có `actor` đăng nhập hợp lệ), và `Restore`/`Purge` độc quyền trong `HookExecutionMode::Standard`. Hành động khai báo `content_restore` hoặc `content_purge` bị cấm kết hợp với `kv_write`, `db_write`, `content_write`, `content_delete`, `commerce_write`, `http`, hoặc `mail_send` ở cả bước kiểm manifest lẫn defense-in-depth trên host runtime. Toàn bộ writes + tombstones + `plugin_logs` commit trong một transaction `BEGIN IMMEDIATE` sau khi kiểm `OwnerFence` (`revision_generation` cho Plugin hoặc `(revision_id, selection_version)` cho Active Theme) + `actor_role`. `HookDispatcher::enqueue_plugin_action_hooks` chỉ nhận `Option<&EntryCommitReceipt>` do storage tạo trong transaction đã commit (không bao giờ suy diễn từ JSON phản hồi của guest). Các giao thức xác nhận do Host sở hữu (`POST /api/admin/plugins/{id}/actions/{action}/confirm-lifecycle`) không bao giờ giữ SQLite writer hay chạy lại Wasm/JS khi người dùng xác nhận.
- **Typed Synchronous Pipelines (`hooks/`, `routes/entries/`, `routes/contact.rs`, `routes/public_content/`):**
  - `filter:content/prepare_save`: chạy **trước** `content/before_save`, áp sparse patch kiểm quyền CPT & từng field qua `plugin_can_write_field_for_owner` theo `actor_role` thật (`Admin`/`Editor`), sau đó bắt buộc re-validate đầy đủ (`validate_against_effective` + media refs + slug). Trên đường dẫn Sửa nhanh (`PATCH .../entries/{id}/metadata`), payload đính kèm `mutation_scope: { mode: "metadata", requested_title, requested_slug, taxonomy_key }`; bộ lọc vẫn chịu đầy đủ kiểm quyền field ACL trước, được phép echo không đổi (no-op) nhưng mọi thay đổi thực sự vào `values_patch`, trường không được yêu cầu hoặc phân loại ngoài `taxonomy_key` đều bị từ chối với `422 metadata_hook_scope_conflict` (hướng dẫn mở Single Edit). `publication_status` và `published_at` chỉ do tác nhân chỉ định, không thuộc đầu ra filter.
  - `filter:contact/before_submit`: chạy sau Honeypot/Origin/RateLimit/FormSchema (đã drop `rate_lease` ngắn hạn) và **trước** khi cấp `MutationLease` ghi `contact_submissions`; rejection trả HTTP `422` escaped HTML + `Cache-Control: no-store`.
  - `filter:render/{head,footer,slot}`: chạy trên public GET qua `ExtensionRenderCache` (bounded LRU `512` entries, max `256 KiB`/entry, vô hiệu hóa thuần theo `SiteCacheEpoch` không dùng TTL, bypass ở draft preview & Safe Mode, fail-open không cache lỗi); `sanitize_render_head_fragment` bảo toàn tuyệt đối Core SEO (`<title>`, `robots`, `http-equiv`, `canonical`/`alternate`, `application/ld+json`).
- **Write-Time Materialized Projections (`0001_v1_baseline.sql`, `storage/plugin_projections.rs`, `seo.rs`, `content_render.rs`):**
  - Bảng `plugin_entry_projections (entry_id, owner_kind, plugin_id, locale, seo_json, ext_json, updated_at)` được tính sẵn bằng `ExecutionPrincipal::Public` cho cả Plugin (`entry.ext`) và Active Theme (`entry.theme_ext`) theo thứ tự ưu tiên **`Admin > Plugin > Theme`** khi tạo/sửa/xuất bản entry (xóa khi chuyển về `draft`/`deleted`), và tính lại theo batch async khi enable plugin / kích hoạt theme / lưu settings (kèm `SiteCacheEpoch::global().bump()` sau mỗi commit).
  - Đường nóng public `GET` chỉ chạy 1 batch `SELECT` (`batch_load_entry_projections_in_conn`) với **`0` Wasm/JS spawn** cho projection: nạp `EntryView.ext[<plugin_id>]` và `EntryView.theme_ext`, trộn `SeoView`, bảo vệ bất biến **`final_noindex = core_noindex || plugin_noindex`**, kiểm bounds `json_ld` (`<= 4` blocks, `<= 16 KiB`, depth `<= 8`, `Value::Object`), và escape `<`/`>`/`&`/U+2028/U+2029 khi serialize `<script type="application/ld+json">`.

---

## 6. Clean Root HTTP Routes & Open Plugin Authoring (Package 2) & Admin UI / Customers / Templates (Package 3)

- **Clean Root Routes (`routes/extensions/root_fallback.rs`, `response_fmt.rs`):** Route khai báo `"mount": "root"` và `"method": "GET|POST|PUT|PATCH|DELETE"` được mount tại đường dẫn gốc site (cấm `"/"` và reserved core prefixes `/admin`, `/api`, `/assets`, `/media`, `/p`, `/plugins`, `/themes`, `/oauth`, `/mcp`, `/sitemap*.xml`, `/robots.txt`); không ghi log 404 và bỏ qua admin bar; `Public`/`Webhook` tự động lọc cookie phiên đăng nhập CMS; hỗ trợ phản hồi `headers`, `cookies` (tối đa `8` `Set-Cookie`, cấm tên cookie phiên CMS), `redirect` (`301`–`308`), và binary `body_base64` (`<= 3 MiB` decoded, cấm `image/svg+xml`).
- **Backup & Authoring:** CSDL riêng của plugin được snapshot an toàn bằng `VACUUM INTO` qua `BackupFileKind::PluginDb` (`plugins_db/<plugin_id>.db`) kèm `integrity_check` lúc restore; gỡ cài đặt mặc định giữ nguyên DB trừ khi truyền `?purge_data=true`. Developer & AI Agent quản lý folder plugin trực tiếp qua Admin Code Editor (`/#/plugins/:slug/code`), `/api/v1/plugins/*` (`ApiScope::PluginCodeWrite`), và 10 MCP plugin tools.
- **Customer Accounts, Custom Admin Pages & Editor Metaboxes ([ADR-0022](../decisions/ADR-0022-plugin-admin-ui-customer-isolation-and-templates.md)):**
  - Public storefront auth tại `/api/customer/{register,login,me,logout}` (`od_customer_session` + `X-Customer-CSRF`) và `/api/admin/customers*` tách biệt tuyệt đối khỏi `users`/`opendash_session` (khách hàng storefront luôn bị `401` khi gọi `/api/admin/*`).
  - `manifest.json` (`manifest_schema: 4`) hỗ trợ `admin_extensions.admin_pages` (`render_mode: "declarative" | "iframe"`, tối đa `16`/plugin, `48` hiệu lực) hiển thị trong Admin Sidebar qua `GET /api/admin/plugin-pages`; chỉ route GET `/api/p/{pkg}/*` trả header `frame-ancestors 'self'` + `X-Frame-Options: SAMEORIGIN` và bơm `<meta name="od-csrf-token">` + `window.__OD_ADMIN__`, trong khi `/p/*` và root mount luôn giữ `frame-ancestors 'none'` và không bao giờ nhận `__OD_ADMIN__`.
  - `editor_panels` hỗ trợ `mode: "metabox"` (hiển thị trong `main_top`/`main_primary`/`main_bottom`/`sidebar`, schema `fields` cố định hoặc iframe `render_route_id`, lưu nguyên tử post-commit qua `save_action_id` và handoff mượt khi create chuyển sang `/edit`).

### Host-only icon declarations

Schema 4 accepts an optional top-level `ui_icons` array in the original 64 KiB manifest. Each row requires a unique local `name` (lowercase ASCII kebab-case, up to 37 bytes), inline geometry-only `svg` and optional theme icon `metadata`. Maximum 16 rows, 8192 bytes per SVG and 32768 SVG bytes combined. Duplicate fields, duplicate locales, unknown row fields and unsafe geometry fail installation. The host retains the declaration in the registered package and strips it from the worker manifest. No callback or external asset is loaded.

Use discovery to copy the resolved name. The host prefixes each local name with `p-`, the first 24 lowercase hex digits of SHA-256 of the package ID and a hyphen. Explicit theme artwork wins over Core and plugin contributions. Disabling a package preserves saved names. See [R15 limits and coverage](../designs/theme-plugin-icons-and-discovery.md).

---

## 7. Wave 1 Declarative Admin UI Slots, Auth/Customer Guards & Outbound Mail Hooks (`v0.7.1`)

- **Version Gate:** Mọi plugin đăng ký ít nhất 1 trong 19 hook/filter Wave 1 (`is_wave1_v071()`) phải khai báo `min_host_version >= "0.7.1"` (cùng `manifest_schema: 4`); theme Active `functions.js` chỉ được subscribe khi `theme.json` dùng `manifest_schema: 4` và `min_host_version >= "0.7.1"` (nếu khai báo). Safe Mode (`--safe-mode`) vô hiệu hóa toàn bộ UI slots và auth guards để không khóa quản trị viên.
- **Declarative Admin & Login Slots (`FilterAdminUi` — `filter:admin/login_slot`, `filter:admin/notices`, `filter:admin/shell_slot`, `filter:admin/row_actions`):**
  - Thực thi qua semaphore `public_render_semaphore` (tối đa `8` subscriber, `800ms`/call, `1500ms`/phase), **cấm** toàn bộ ghi DB/HTTP/KV/media/job (`skips_db_execution_logs() == true`).
  - `login_slot` chỉ nhận `position` `"before_form" | "after_form" | "footer"` (cấm `inside_form`) và button `"secondary" | "ghost"` (cấm `"primary"`). URL ngoài chỉ chấp nhận `https://` không userinfo (hiển thị kèm destination host); Quick-Fill chỉ kích hoạt ở `mode === "login"`.
  - Authenticated slots (`notices`, `shell_slot`, `row_actions`) chỉ nhận đường dẫn tương đối `/` hoặc `#/...` và kiểm tra quyền `action_allowed_for_role` (+ capability `"content_read"` với `row_actions`); `row_actions` chạy theo batch tối đa 100 entry ID mỗi lần tải trang và được xác minh lại tại `POST /api/admin/content-types/{type_key}/entries/{id}/admin-actions/{plugin_id}/{action_id}`.
- **Auth, Users & Storefront Customers (`FilterAuthGuard` + Async Hooks):**
  - `filter:auth/before_login` chỉ chạy **sau** kiểm tra Argon2 (`DUMMY_AUTH_TIMING_HASH` nếu user không tồn tại), từ chối qua HTTP `403` và kích hoạt `auth/login_failed`.
  - `auth/after_login` (`method: "password" | "totp"`) phát bên trong `complete_cookie_session_login` sau khi xác thực 2FA hoàn tất; `auth/login_failed` dùng hàng đợi không giữ `MutationLease` với ngưỡng backpressure riêng (`MAX_PENDING_LOGIN_FAILED = 8`).
  - `user/after_{create,update,delete}` (bỏ qua `after_update` khi `updated_fields` rỗng) và `filter:customer/before_register` (HTTP `422` pre-hash) + `customer/after_{register,login,update,delete}` không bao giờ phát mật khẩu, hash, TOTP secret hoặc token.
- **Outbound Mail Pipeline (`FilterMailBeforeSend`, `mail/after_send`, `mail/send_failed`):**
  - `smtp_test` bỏ qua toàn bộ 3 mail hooks; `auth_password_reset` bật `body_redacted: true` (`text: null`, `html: null`), cấm `{ handled: true }` hoặc chỉnh sửa nội dung/người nhận (fail-open về gửi nguyên bản, không log token).
  - Các email khác chạy `filter:mail/before_send` trước kiểm tra `settings.enabled` (cho phép `{ decision: "suppress", handled: true }` trên môi trường playground tắt SMTP và cắt preview `<= 4 KiB` text / `<= 8 KiB` html cho `mail/after_send`).
  - Ngăn đệ quy bằng `mail_hook_depth: u8` truyền qua toàn bộ chuỗi IPC (`AsyncHookJob` -> `PluginManager` -> `RuntimeExecExtras` -> `WorkerExecParams` -> `HostReadExtras` -> `host_read_ext` / `HostContext` -> `SmtpService`); khi `mail_hook_depth >= 1` bỏ qua `filter:mail/before_send` và không phát tiếp `mail/after_send` / `mail/send_failed`.

---

## 8. Wave 2 Content, Navigation, Media, Taxonomy & SEO/Public Edge Hooks (v0.7.1)

- **Version Gate & Read-Only Modes:** Toàn bộ 13 hook/filter Wave 2 (`is_wave2_v071()`) yêu cầu `manifest_schema: 4` và `min_host_version >= "0.7.1"` (cả Plugin lẫn Theme `functions.js` khi khai báo `min_host_version`). Wave 2 bổ sung 4 mode thực thi read-only mới (`FilterMediaBeforeUpload` — `1` HTTP call, `FilterTaxonomyPrepareSave` — `0` HTTP, `FilterPublicEdge` — `0` HTTP & semaphore `public_render`, `FilterSeoSitemap` — `0` HTTP); tất cả đều có `skips_db_execution_logs() == true` và bỏ qua khi bật Safe Mode (`--safe-mode`).
- **Domain 4 — Content & Navigation (`content/after_{trash,restore}`, `filter:content/render_html`, `filter:nav/menu_items`):**
  - `content/after_{trash,restore}` được phát đồng bộ qua `enqueue_entry_lifecycle_hooks` theo `EntryCommitReceipt` (giữ semantics legacy với `trash`/`restore`, chỉ phát `content/after_delete` khi `Purge`, đồng thời phát thêm `content/after_publish` khi immediate `Restore` về `published`).
  - `filter:content/render_html` chạy qua `ExtensionRenderCache` theo `SiteCacheEpoch` với quyền `can_read_content_type(type_key)`; chế độ `builder` chỉ lọc phần thân trước khi bung nonce và bắt buộc bảo toàn multiset token sentinel `OD_*` / `__OD_*` (`transform_builder_entry_body`), còn chế độ Classic (`editor`) làm sạch qua `sanitize_richtext_with_limits` và cấm chèn sentinel giả mạo (`transform_classic_entry_body`).
  - `filter:nav/menu_items` chỉ lọc trên luồng public (`ThemeLayoutMenuCtx`, `PublicMenuFilterCtx`, `public_content`, `commerce`) qua `NavMenuCacheKey` tách biệt theo `(site_data_epoch, origin_host, menu_key, locale, is_customer_logged_in)`, chặn URL nguy hiểm / vượt `8` cấp / `> 200` node, rồi tự tính lại `is_active` và `is_ancestor` theo từng `current_path`.
- **Domain 5 — Media & Taxonomy (`filter:media/before_upload`, `media/after_{upload,delete}`, `filter:taxonomy/prepare_save`, `taxonomy/after_{save,delete}`):**
  - `filter:media/before_upload` chạy **sau** kiểm tra magic-byte/MP4 & SHA-256 nhưng **trước** `admit_mutation()` với `0` byte binary qua IPC (`permissions.media_read`); `{ decision: "reject" }` trả HTTP `422` và dọn sạch file tạm mà không giữ `MutationLease`. Khi trùng SHA (`deduplicated: true`), host bảo toàn metadata gốc trong DB nhưng vẫn phát `media/after_upload`; replace nguyên tử cập nhật `title`/`alt_text` trong cùng `commit_replace_job_tx2_with_metadata`.
  - `filter:taxonomy/prepare_save` fail-closed (`422` / `503`) trước ghi (hoặc pre-`admit_mutation()` ở REST API v1 & MCP), cô lập trường `candidate_values` & `values_patch` qua `plugin_can_{read,write}_term_field_for_owner` (`taxonomy_read` + `taxonomy_write`; chặn Theme khi `public == false`), giữ bất biến `kind`/`parent_id`/`locale`/`source_term_id` và quyền cốt lõi của `Editor` (`403`).
- **Domain 6B — SEO & Public Edge (`filter:seo/robots_txt`, `filter:seo/sitemap_entries`, `filter:public/not_found`):**
  - `filter:seo/robots_txt` bỏ qua extension khi `indexing_enabled == false`, kiểm giới hạn (`<= 32 KiB`, `<= 500` dòng), rồi ép chuẩn RFC 9309 tước mọi `Allow:` trùng `/admin`, `/builder`, `/api`, `/auth`, chèn đủ 4 `Disallow:` vào mọi block `User-agent`, lọc `Sitemap:` ngoại lai và cache theo `RobotsTxtCacheKey`.
  - `filter:seo/sitemap_entries` chạy ở pha cuối của `sitemap_index_worker` **ngoài** kết nối DB và `MutationLease` (`ext_fetch` -> `StagedExtSitemapBatch`), công bố tối đa `128` dòng/chunk (`route_kind = 3`, `numeric_id = 1`, non-null `public_label`/`public_group`), khử trùng lặp với `permalink_route_claims` & `sitemap_index_rows`, và nhận rebuild qua `request_sitemap_rebuild` khi cài đặt/file theme/plugin thay đổi.
  - `filter:public/not_found` chạy ở 4 lối ra 404 không phải root trong `routes/seo.rs` (`not_found_filter::finish_not_found`), chỉ nhận redirect `301|302|307|308` (`<= 2048` byte, `/...` hoặc `https://`), chặn bypass `%61dmin` và tự chuyển hướng vòng lặp, rồi cache theo `NotFoundCacheKey`.

---

## 9. Wave 3 Standard Public/Storefront Slots & Extended Commerce Hooks (v0.7.1)

- **Convention `od_hook` Slots (16 khe chuẩn công khai — `cms/crates/opendash-plugin-sdk/src/wave3_hooks.rs`):**
  - **Editorial & Theme Shell (`opendash-starter` + `opendash-storefront`):** `body_open` *(mọi template root kể cả `page-layouts/canvas.html`)*, `header_after` và `footer_before` *(trừ `canvas.html`)*, `entry_before_content` và `entry_after_content` *(chỉ phát khi `td.entry.is_some()` & `!is_preview`, không phát trên `/cart`, `/checkout`, `/shop`, `/p/*`)*, `archive_before_loop` *(chỉ phát khi block archive không tự ẩn vì rỗng)*.
  - **Commerce Storefront & Checkout (`commerce/*` + block commerce):** `shop_before_loop` và `shop_after_loop` *(trên `_catalog-body.html` & `core/product-list` khi `is_main_catalog && !html.is_empty()`)*, `product_before_summary`, `product_after_price`, `product_after_add_to_cart`, `product_after_summary` *(cả Builder block `core/product-buy-box` công khai lẫn trang Single Product mặc định)*, `cart_before_items`, `cart_after_totals`, `checkout_before_submit`, `order_received_after`.
  - **Cô lập Public Render & Cache:** Chỉ `RenderBudget::new_public()` (`entry_lookup.rs`, `PublicCompositionBudget`) đặt `enable_convention_slots = true`; Draft Preview (`RenderBudget::default()`), `/sitemaps/html*`, và route plugin `/p/*` / `/api/p/*` tắt khe quy ước (`enable_convention_slots = false`), khử trùng lặp theo render qua `HookNonceTable::register_slot_once` (`args: null`, nên `env.payload.args` được lược bỏ / `undefined` trong JS khi gọi `filter:render/slot`), bỏ qua ở `--safe-mode`, không spawn worker khi site không có subscriber, và đóng sạch 100% nonce `OD_*` trên toàn bộ storefront, sitemap và theme layout. Các route cá nhân hóa (`cart_used`, `[data-od-product-context]`, `/cart`, `/checkout`, `/order-received`) luôn đặt `bypass_cache = true`, trong khi `/shop` & taxonomy thương mại chuẩn hóa khóa cache qua `canonicalize_commerce_catalog_query`.
- **Extended Commerce Bus Events (`min_host_version >= "0.7.1"` & `manifest_schema: 4`):**
  - `filter:commerce/cart_validation` (`HookExecutionMode::FilterCommerceCartValidation`): chạy đồng bộ trên `POST /api/public/commerce/cart/items` và `PATCH /api/public/commerce/cart/items/{variant_id}` (`qty >= 1`; bỏ qua khi `PATCH qty == 0` xóa dòng). Giữ nguyên thứ tự `admit_public_commerce_mutation` ở đầu handler, nhả `MutationLease` trước IPC (`<= 800ms`/call, tổng `1500ms`, pool riêng `cart_validation_semaphore` `4` permits / `200ms` wait), rồi lấy lại `coordinator.admit_mutation()` trước `upsert_cart_item`. JS subscriber nhận **3 đối số** `(decision, context, env)` (`OdCustomFilterEnvelope<OdCartValidationDecision, OdCartValidationContext>`); `{ valid: false }` hoặc `{ decision: "reject" }` trả HTTP `422` (`code: message`), timeout/lỗi runtime fail-open qua `eprintln!` và **không ghi `plugin_logs`**. Cho phép `kv_get`, `kv_list`, `l10n_translate*`, `customer_get`, `customer_list`, `commerce_get_order` (khi có quyền manifest tương ứng); cấm HTTP (`0`), Argon2, `plugin_secret_get`, `customer_verify_password`, và mọi thao tác ghi (`content_*`/`kv_*`/`commerce_write`/`mail_send`).
  - `commerce/order_refunded` (`AsyncPostCommit`, giữ `MutationLease`): phát từ `transition_order_payment` khi chuyển sang `PartiallyRefunded` hoặc `Refunded`, truyền `refunded_amount_minor`, `cumulative_refunded_minor`, `is_full_refund`, `restocked` (kết quả `bool` thật của `restock_order_items_in_tx`), và `note` đã sanitize; loại bỏ hoàn toàn `customer_email`, `customer_phone` và địa chỉ.
  - `commerce/low_stock` (`LOW_STOCK_THRESHOLD = 5`, `AsyncPostCommit`): chỉ phát khi tồn kho biến thể đang bật `track_inventory` giảm thật sự về `<= 5` (`next_stock < prev_stock && next_stock <= 5`) trên sản phẩm active (`trashed_at IS NULL`) ở 4 luồng giảm kho: Checkout (`reason: "checkout"`), Inventory Adjustment (`"admin_adjustment"`), Quick Variant Update (`"quick_update"`), và Product Commerce Save (`"product_save"`). Payload mang `crossed_threshold = previous_stock > 5 && stock_qty <= 5` và `out_of_stock = stock_qty == 0`.
  - `commerce/review_submitted` & `commerce/review_approved` (`AsyncPostCommit`): phát PII-free (`customer_id: Option<i64>` cho phép tích hợp loyalty nội bộ nhưng luôn bỏ `author_email` và `lookup_token`) kèm `locale` sản phẩm. Đánh giá xác minh mua hàng được tự động duyệt (`auto_approve_verified`) phát đồng thời `review_submitted` và `review_approved` với `auto_approved: true`; Admin / REST API v1 / MCP moderation chỉ phát `review_approved` (`auto_approved: false`) khi trạng thái chuyển từ khác `"approved"` sang `"approved"`.
