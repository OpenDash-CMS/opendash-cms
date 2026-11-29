# Phase 3: Folder-Based Plugins, Boa `async`/`await`, Cron Jobs & Dashboard Widgets

- **Status:** Implemented
- **Author:** Orion / Elephant
- **Approved By:** Owner
- **Approval Evidence:** Owner chat approval (`duyệt`, 2026-11-29) after Goldfish Round 1 resolution
- **Created:** 2026-11-29
- **Baseline SHA:** `804793c9`
- **Related ADR:** [ADR-0020](../decisions/ADR-0020-open-by-default-trusted-extensions.md)
- **Target Scope:** Phase 3 of the Open & AI-First CMS roadmap — Folder-Based Plugins (`plugins/<slug>/`) + `--dev` Hot Reload, Boa JS `async`/`await` Promise Resolution, Plugin Cron Jobs (`cron` in `manifest.json`), and Plugin Dashboard Widgets (`admin_extensions.dashboard_widgets`)
- **Migrations:** `1` (`0066_folder_plugins_and_cron.sql` — `ALTER TABLE plugins/plugin_revisions ADD COLUMN provenance_json` (`+0`) + `CREATE TABLE plugin_cron_runs (...) STRICT, WITHOUT ROWID` (`+1`), `246 -> 247 / 256` `sqlite_schema` objects)
- **New Dependencies:** `0` (zero new Rust crates or npm runtime packages; reuses `boa_engine = "=0.22.0"`, `tokio`, `sqlx`)
- **Goldfish Review:** Round 1 Resolved (`egm-structural`, `egm-design`, `egm-implementation-readiness`) — resolved `async function __od_dispatch` in `bootstrap_js.rs`, bounded microtask `JobQueue`, `plugin_revisions` folder replacement strategy, `<= 600` LOC `folder_exec.rs` extraction, `l10n/registry.rs` & `uninstall.rs` `delete_files`, Cron `MutationLease` + in-flight concurrency guard, Dashboard Widget JSON contract, and full Tầng 1 verification gates.

---

## Overview

Sau Phase 1 (Theme Engine & P0 DX) và Phase 2 (Admin API Tokens, Design Tokens, Blueprints & MCP), **Phase 3** mở khóa hoàn toàn trải nghiệm phát triển **Plugin** theo tinh thần Open-by-Default ([ADR-0020](../decisions/ADR-0020-open-by-default-trusted-extensions.md)):

1. **Folder-Based Plugins (`plugins/<slug>/`) & `--dev` Hot Reload:**
   - Cho phép đặt plugin dạng thư mục trực tiếp tại `plugins/<slug>/` (`manifest.json`, `plugin.js` / `plugin.wasm`, `blocks/`, `languages/`) không cần đóng gói `.zip`.
   - `GET /api/admin/plugins` tự quét `plugins/<slug>/` tương tự cơ chế `themes/<slug>/` ở Phase 1; hỗ trợ bật/tắt/gỡ (`delete_files=true`), nạp bản dịch `plugins/<slug>/languages/`, và tự động reload khi chạy `--dev` (phát SSE `/api/dev/events`).
2. **Boa JS `async`/`await` Support:**
   - Chuyển `__od_dispatch` trong `plugin/js_runtime/bootstrap_js.rs` thành `async function __od_dispatch(env)` (kèm `await` cho mọi handler) và cập nhật `worker_exec.rs` để chạy microtask queue có giới hạn (`MAX_MICROTASK_JOBS = 10_000`) và unwrap `JsPromise`.
3. **Plugin Cron Jobs (`cron` trong `manifest.json`):**
   - Kích hoạt `EnvelopeKind::Cron` trong `opendash-core/src/hooks.rs`, cho phép plugin khai báo tối đa 8 tác vụ định kỳ (`5-field` cron hoặc `@hourly`/`@daily`/`@every Nm`) chạy qua `SiteCoordinator::admit_mutation()` + `MutationLease`, lưu trạng thái vào `plugin_cron_runs`, và hỗ trợ kích hoạt thủ công qua API Admin.
4. **Plugin Dashboard Widgets (`admin_extensions.dashboard_widgets`):**
   - Mở rộng `AdminExtensions` thêm `dashboard_widgets` (`Stat`, `List`, `Status`, `Action`) lưu chung trong bảng `admin_extensions` (`+0` schema object) và hiển thị trên trang chủ Admin (`DashboardPage.tsx`).

---

## The Problem

1. **Phát triển plugin vẫn phải nén `.zip` hoặc truyền `--dev-plugin` thủ công:** `storage/plugin/` chưa có scanner `plugins/<slug>/` hay provenance `folder:<slug>` như theme.
2. **Boa JS chỉ chạy đồng bộ:** `__od_dispatch` và `worker_exec.rs` chưa hỗ trợ `async`/`await` hay `Promise`, khiến handler `async (env) => ...` thất bại với `invalid_output`.
3. **Thiếu tác vụ định kỳ (Cron) & tiện ích Dashboard cho Plugin:** `EnvelopeKind::Cron` hiện bị từ chối cứng (`400 unsupported_envelope_kind`), và `AdminExtensions` mới chỉ hỗ trợ `columns` trên bảng danh sách bài viết.

---

## Goals

1. Hỗ trợ **Folder-Based Plugins (`plugins/<slug>/`)** bật/tắt/gỡ (`delete_files`) và hot-reload trong `--dev` với `0` thay đổi phá vỡ ZIP plugin hiện hành.
2. Hỗ trợ **`async`/`await` & `Promise`** trong Boa JS worker (`bootstrap_js.rs` + `worker_exec.rs`) có giới hạn microtask queue và giữ nguyên `INVOCATION_DEADLINE = 5s`.
3. Triển khai **Plugin Cron Scheduler** an toàn `SiteCoordinator` / `MutationLease` (có khóa chống chạy trùng) và **Dashboard Widgets** khai báo qua `admin_extensions`.
4. Giữ `sqlite_schema <= 256` (`247 / 256` sau `0066`), `0` SQL ngoài `storage/`, và tuân thủ chặt chẽ ngưỡng LOC (`<= 600` LOC cho file mới, không vượt `loc-baseline.json`).

## Non-Goals

- Không thêm `setTimeout` / `setInterval` hoặc WebSocket server bên trong JS worker (chỉ drain microtask `Promise` trong 1 lần gọi).
- Không cho phép Dashboard Widget chèn HTML/JS tùy ý (render hoàn toàn bằng UI primitives React khai báo theo `WidgetKind`).
- Không triển khai Phase 4 (xuất bản npm/crates.io).

---

## Open Questions

Không có câu hỏi mở — toàn bộ thiết kế đã được kiểm chứng qua Goldfish Review Round 1 (chờ Owner duyệt Bước 4).

---

## Critical User Journeys (CUJs)

### CUJ 1: Dev tạo `plugins/hello-cron/manifest.json` + `plugin.js` (`async`/`await`) không cần ZIP
- **Given:** Dev tạo thư mục `plugins/hello-cron/` chứa `manifest.json` (`manifest_schema: 3`, `entrypoint: "plugin.js"`, `cron`, `admin_extensions.dashboard_widgets`) và `plugin.js` dùng `od.onCron("every_5m", async (env) => { ... })`.
- **When:** Mở Admin (`#/plugins`) → thấy `hello-cron` (`source_kind: "folder"`), nhấn **Enable** (hoặc sửa file khi chạy `--dev`).
- **Then:** Plugin được kích hoạt, đồng bộ `admin_extensions` & `languages/`, và tự động reload khi file thay đổi trong `--dev`.

### CUJ 2: Cron chạy định kỳ & Widget hiển thị trên Dashboard
- **Given:** Plugin `hello-cron` đang bật với job `every_5m` (`*/5 * * * *`) và widget `stat` trên Dashboard.
- **When:** Scheduler tick thấy job đến hạn (hoặc Admin gọi `POST /api/admin/plugins/{id}/cron/{job_id}/run`).
- **Then:** Server xin `coordinator.admit_mutation()`, giữ `MutationLease` qua cả lúc chạy worker (`EnvelopeKind::Cron`) và lúc ghi `plugin_cron_runs`, và Dashboard hiển thị dữ liệu widget của plugin.

---

## Technical Plan (Architecture)

### 1. Migration `0066_folder_plugins_and_cron.sql` (`+1` object → `247 / 256`)
```sql
ALTER TABLE plugins ADD COLUMN provenance_json TEXT NOT NULL DEFAULT '{}';
ALTER TABLE plugin_revisions ADD COLUMN provenance_json TEXT NOT NULL DEFAULT '{}';

CREATE TABLE plugin_cron_runs (
    plugin_id TEXT NOT NULL REFERENCES plugins(id) ON DELETE CASCADE,
    job_id TEXT NOT NULL,
    last_run_at TEXT,
    next_run_at TEXT,
    last_status TEXT NOT NULL DEFAULT 'pending' CHECK (last_status IN ('pending', 'ok', 'error')),
    last_error TEXT,
    PRIMARY KEY (plugin_id, job_id)
) STRICT, WITHOUT ROWID;
```

### 2. Folder-Based Plugins (`storage/plugin/read/folder.rs`, `plugin/manager/folder_exec.rs`, `dev_mode/watcher.rs`)
- **Scanner & Provenance:** `storage/plugin/read/folder.rs` cung cấp `valid_folder_slug` (cấm `.staging`, `revisions`, `archives`, dot-prefix), `scan_folder_plugins`, `read_folder_plugin_package` (gọi `PluginPackage::from_dir`), và `activate_folder_plugin(db, plugins_root, slug)`.
- **Xử lý `plugin_revisions` dual `UNIQUE` (`0022`):** Khi `activate_folder_plugin` cập nhật/hot-reload plugin `id`, xóa mọi dòng revision cũ có `provenance_json LIKE '%"source":"folder"%'` của `plugin_id` trong cùng transaction trước khi chèn dòng mới với `version = format!("{}@folder:{slug}", manifest.version)` và `revision_digest = format!("folder-{slug}")`, đồng thời cập nhật `plugins.active_revision_id`, `plugins.wasm_blob = X''`, `plugins.provenance_json`, và tăng `revision_generation`.
- **Listing & Enable/Uninstall:**
  - `PluginSummary` (`plugin/manager/types_cache.rs`) bổ sung `source_kind: String` (`"folder" | "package"`) và `folder_slug: Option<String>`.
  - `POST /api/admin/plugins/{id}/enable`: nếu `{id}` chưa có trong bảng `plugins` nhưng khớp `manifest.id` hoặc `slug` trong `plugins/<slug>/`, tự động gọi `activate_folder_plugin` rồi enable.
  - `DELETE /api/admin/plugins/{id}?delete_files=true`: trong `storage/plugin/uninstall.rs`, kiểm tra `valid_folder_slug` + `ensure_no_reparse_or_symlink` trước khi xóa thư mục `plugins/<slug>/` (giữ nguyên file trên đĩa nếu `delete_files=false`).
- **Execution & L10n (giữ LOC ratchet):**
  - `CachedActivePluginRow` (`storage/plugin/types.rs`) và `load_all_enabled_plugins_for_cache` (`hook_subscriptions.rs`) chọn thêm `provenance_json`.
  - Tạo `plugin/manager/folder_exec.rs` cung cấp `load_owner_executable_resolving_folder(...)` đọc trực tiếp bytes entrypoint từ `plugins/<slug>/<entrypoint>` khi `provenance.source == "folder"`, bỏ qua kiểm tra `plugins/revisions/<digest>/.complete`. `owner_action/actions.rs`, `subscriptions/registration.rs`, `subscriptions/lifecycle.rs`, và `install_confirm.rs` chỉ gọi helper này (`<= 0` net LOC).
  - `l10n/registry.rs`: hỗ trợ nạp `plugins/<slug>/languages/` cho folder plugin đang bật.
  - `dev_mode/watcher.rs`: theo dõi folder plugin đang bật khi `DevOverlayConfig::global().is_dev_enabled()`, gọi `activate_folder_plugin` + bump `SiteCacheEpoch` + phát SSE `plugin_changed`.

### 3. Boa JS `async`/`await` (`plugin/js_runtime/bootstrap_js.rs`, `worker_exec.rs`)
- **`bootstrap_js.rs`:**
  - Đổi `function __od_dispatch(env)` thành `async function __od_dispatch(env)` và `await` kết quả của handler (`actions`, `routes`, `filters`, `hooks`, `manual_run`, và `cron`).
  - Thêm `od.onCron(jobId, handler)` (đăng ký vào bảng `cronHandlers[jobId]`) và nhánh `if (env.kind === "cron")`: tìm `cronHandlers[env.event]` (hoặc fallback `defaultHandler`), `await handler(env)` và trả `{ ok: true, value }`.
- **`worker_exec.rs`:**
  - `dispatch_fn.call(&JsValue::undefined(), &[env_js], &mut ctx)` trả về một `JsPromise` (do `__od_dispatch` là `async`).
  - Dùng `boa_engine::job::SimpleJobQueue` hoặc custom bounded `JobQueue` (giới hạn `MAX_MICROTASK_JOBS = 10_000` và kiểm tra `bridge.ctx.is_cancelled()` ở mỗi job) để chạy `ctx.run_jobs()`.
  - Kiểm tra `JsPromise::from_object`:
    - `PromiseState::Fulfilled(v)` → `v.to_json(&mut ctx)`
    - `PromiseState::Rejected(e)` → map thành lỗi JS rõ ràng (`e.display()`)
    - `PromiseState::Pending` → trả lỗi `unresolved_pending_promise` (chặn treo vô hạn).

### 4. Plugin Cron Jobs (`opendash-core/src/plugin/cron.rs`, `plugin/cron.rs`, `routes/plugin/`)
- **Manifest (`permissions.rs`, `routes_actions.rs`):** Thêm `pub cron: Vec<PluginCronDecl>` (`id: String`, `schedule: String`, `description: Option<String>`, tối đa 8 jobs) vào `PluginManifest`. Cập nhật `uses_v3_features` trong `PluginManifest::validate` để yêu cầu `manifest_schema >= 3` khi `!self.cron.is_empty()`.
- **Cron Parser (`opendash-core/src/plugin/cron.rs`):** Thuần Rust hỗ trợ 5 trường (`min hour dom mon dow`: `*`, `*/N`, số, `a-b`, `a,b`) và `@hourly`, `@daily`, `@every <N>m`.
- **Scheduler & Concurrency (`plugin/cron.rs`):**
  - `spawn_cron_scheduler` chạy tick `30s` trong `main.rs`, dùng `tokio::select!` lắng nghe `shutdown_rx` và `maintenance_cancel_rx`.
  - Dùng `InFlightCronGuard` (`Arc<Mutex<HashSet<(String, String)>>>`) chia sẻ giữa scheduler và manual run API để không bao giờ chạy trùng `(plugin_id, job_id)`.
  - Với mỗi job đến hạn: gọi `coordinator.admit_mutation()` (bỏ qua tick nếu `MaintenanceActive`), **giữ `MutationLease` trong suốt quá trình `PluginManager::run_owner_cron` và cập nhật `plugin_cron_runs` (`last_run_at`, `next_run_at`, `last_status`, `last_error` theo chuẩn RFC3339 UTC)**.
- **Host-op policy cho `EnvelopeKind::Cron` (`ExecutionPrincipal::System`, `HookExecutionMode::Standard`):** Cho phép `kv_read`, `kv_write`, `http`, `log`, `content_read`, `content_write`, `content_delete` (theo permission đã cấp); **cấm tuyệt đối** `content_restore` và `content_purge` (vì `PLUGIN_ABI.md` yêu cầu `actor` tương tác & xác nhận).
- **Admin Endpoints (`routes/plugin/settings_and_actions.rs`):**
  - `GET /api/admin/plugins/{id}/cron` (`require_admin`) → `{ items: [{ job_id, schedule, description, last_run_at, next_run_at, last_status, last_error }] }`.
  - `POST /api/admin/plugins/{id}/cron/{job_id}/run` (`require_admin_with_csrf` + `AdmittedMutation`) → `200 { ok, job_id, status, last_run_at, logs_count }` (`404` nếu plugin/job không tồn tại, `409` nếu plugin đang tắt hoặc job đang chạy).

### 5. Plugin Dashboard Widgets (`opendash-core/src/admin_extensions.rs`, `routes/dashboard.rs`, `DashboardPage.tsx`)
- **Schema (`admin_extensions.rs`):** Mở rộng `AdminExtensions` thêm `#[serde(default, skip_serializing_if = "Vec::is_empty")] pub dashboard_widgets: Vec<AdminDashboardWidget>` (`MAX_WIDGETS_PER_OWNER = 8`, `MAX_WIDGETS_EFFECTIVE = 24`):
  - `local_key`, `title`, `description?`, `kind: WidgetKind` (`Stat | List | Status | Action`), `route_id?` (bắt buộc là route `GET` trong `manifest.routes`), `action_id?` (khớp `manifest.actions`), `order: i32`, `required_role: "admin" | "editor"`.
  - `AdminExtensions::validate` nhận thêm `declared_plugin_routes: &[ExtensionRouteDecl]` để kiểm tra `route_id` hợp lệ.
- **Storage (`storage/admin_extensions.rs`):** Thêm `Declaration::DashboardWidget(AdminDashboardWidget)` (`+0` bảng DB) và xử lý nhánh này an toàn trong `active_column_field_keys_in_conn` + thêm `active_dashboard_widgets_in_conn`.
- **Backend (`routes/dashboard.rs`):** `GET /api/admin/dashboard/widgets` (`require_session`, lọc theo `session.user.role`) trả `{ items: [{ owner_id, local_key, title, description, kind, order, required_role, route_path, route_method, action_id }] }` (giải sẵn `route_id` → `/api/p/{owner_id}/{path}`).
- **Frontend Contract (`DashboardWidgetsSection.tsx`):**
  - `Stat`: `GET` route trả `{ value: string|number, label?: string, tone?: "neutral"|"success"|"warning" }`
  - `List`: `GET` route trả `{ items: [{ title: string, subtitle?: string, href?: string }] }`
  - `Status`: `GET` route trả `{ status: "ok"|"warn"|"error", message: string }`
  - `Action`: nút gọi `POST /api/admin/plugins/{owner_id}/actions/{action_id}` (kèm `csrfToken`).

---

## Alternatives Considered

1. **Thêm bảng `plugin_dashboard_widgets` riêng:** *Bác bỏ* để giữ ngân sách `sqlite_schema` (`247 / 256`); tái sử dụng `admin_extensions` tiêu tốn `+0` schema object.
2. **Dùng `tokio` multi-threaded async runtime bên trong JS worker:** *Bác bỏ* vì làm phức tạp `HostContext` IPC; dùng `async __od_dispatch` + bounded `ctx.run_jobs()` trên `boa_engine = "=0.22.0"` giải quyết sạch `async`/`await` với `0` crate mới.

---

## Non-Functional Requirements

- **An toàn `SiteCoordinator`:** Cron scheduler giữ `MutationLease` xuyên suốt `run_owner_cron` + ghi `plugin_cron_runs`, có `InFlightCronGuard` chống race, và thoát/bỏ qua khi `MaintenanceActive`.
- **Giới hạn `<= 600` LOC:** Tách `storage/plugin/read/folder.rs`, `plugin/manager/folder_exec.rs`, `storage/plugin/cron.rs`, `plugin/cron.rs`, `opendash-core/src/plugin/cron.rs`, và `cms/admin/src/features/dashboard/DashboardWidgetsSection.tsx`.

---

## Detailed Implementation Plan

### Target Files to Create/Modify
- `cms/migrations/0066_folder_plugins_and_cron.sql` (new) — thêm `provenance_json` và `plugin_cron_runs`.
- `cms/migrations/README.md` — cập nhật danh mục migration `0066`.
- `cms/crates/opendash-core/src/plugin/cron.rs` (new) — `PluginCronDecl` & `parse_cron_schedule` / `compute_next_run_utc`.
- `cms/crates/opendash-core/src/plugin/{mod.rs, permissions.rs, routes_actions.rs}` — thêm `cron` field & `manifest_schema >= 3` validation.
- `cms/crates/opendash-core/src/admin_extensions.rs` — thêm `AdminDashboardWidget`, `WidgetKind`, `validate` route check.
- `cms/crates/opendash-server/src/storage/plugin/read/folder.rs` (new) — `scan_folder_plugins`, `read_folder_plugin_package`, `activate_folder_plugin`.
- `cms/crates/opendash-server/src/storage/plugin/{mod.rs, types.rs, cron.rs (new), uninstall.rs, read/{mod.rs, install_plugin_revision.rs, hook_subscriptions.rs}}` — `provenance_json`, `delete_files`, `plugin_cron_runs`.
- `cms/crates/opendash-server/src/plugin/manager/{mod.rs, folder_exec.rs (new), lifecycle.rs, install_confirm.rs, types_cache.rs, runtime_exec.rs, owner_action/actions.rs, subscriptions/{registration.rs, lifecycle.rs}}` — `source_kind`, `folder_exec` helper, `run_owner_cron`.
- `cms/crates/opendash-server/src/plugin/{mod.rs, cron.rs (new), js_runtime/{bootstrap_js.rs, worker_exec.rs}}` — `async __od_dispatch`, `od.onCron`, bounded `JobQueue`, `spawn_cron_scheduler`.
- `cms/crates/opendash-server/src/{main.rs, app.rs, dev_mode/watcher.rs, l10n/registry.rs, storage/admin_extensions.rs, routes/{dashboard.rs, plugin/{packages_and_lifecycle.rs, settings_and_actions.rs}}}` — wiring, folder l10n, hot-reload, cron/widget endpoints.
- `cms/admin/src/{api/{dashboard.ts, plugins.ts}, features/{dashboard/{DashboardPage.tsx, DashboardWidgetsSection.tsx (new)}, plugins/PluginsPanel.tsx}}`, `cms/l10n/{opendash.pot, vi.po}`.
- `cms/crates/opendash-server/src/storage/search/tests/migration_and_restore.rs`, `cms/crates/opendash-server/tests/{plugin.rs, plugin/folder_async_cron_widgets.rs (new)}`, `cms/scripts/phase3_plugin_dx_e2e.py (new)`.

### Slice S01: Migration `0066` & Folder-Based Plugins (`plugins/<slug>/` + `--dev` Hot Reload)
- **Dependencies:** `main@804793c9`.
- **File Ownership:** `cms/migrations/{0066_folder_plugins_and_cron.sql, README.md}`, `cms/crates/opendash-server/src/{storage/plugin/{mod.rs, types.rs, uninstall.rs, read/{mod.rs, folder.rs, install_plugin_revision.rs, hook_subscriptions.rs}}, plugin/manager/{mod.rs, folder_exec.rs, lifecycle.rs, install_confirm.rs, types_cache.rs, owner_action/actions.rs, subscriptions/{registration.rs, lifecycle.rs}}, routes/plugin/packages_and_lifecycle.rs, dev_mode/watcher.rs, l10n/registry.rs}`, `cms/crates/opendash-server/src/storage/search/tests/migration_and_restore.rs`, `cms/admin/src/{api/plugins.ts, features/plugins/PluginsPanel.tsx}`, `cms/l10n/{opendash.pot, vi.po}`.
- **Acceptance Criteria:**
  - `0066` giữ `sqlite_schema = 247 / 256`; `plugins/<slug>/` xuất hiện trong `GET /api/admin/plugins` (`source_kind: "folder"`), bật/tắt/gỡ (`delete_files=true`) hoạt động, nạp `languages/*.mo`, và `--dev` watcher tự reload khi `plugin.js`/`manifest.json` thay đổi.
- **Rollback:** Revert commit S01 (DB rollback dùng backup trước `0066`).

### Slice S02: Boa JS `async`/`await` + Plugin Cron Jobs
- **Dependencies:** S01.
- **File Ownership:** `cms/crates/opendash-core/src/plugin/{mod.rs, cron.rs, permissions.rs, routes_actions.rs}`, `cms/crates/opendash-server/src/{main.rs, app.rs, plugin/{mod.rs, cron.rs, js_runtime/{bootstrap_js.rs, worker_exec.rs}, manager/runtime_exec.rs}, storage/plugin/{mod.rs, cron.rs}, routes/plugin/settings_and_actions.rs}`.
- **Acceptance Criteria:**
  - Plugin JS dùng `async (env) => { ... }` chạy thành công; Promise bị reject trả lỗi rõ ràng; microtask loop vô hạn bị chặn bởi `MAX_MICROTASK_JOBS`.
  - `manifest.json` `cron` (`<= 8` jobs) validate biểu thức cron, chạy qua `EnvelopeKind::Cron` + `admit_mutation()` + `InFlightCronGuard`, ghi `plugin_cron_runs`, và hỗ trợ `GET /api/admin/plugins/{id}/cron` + `POST /api/admin/plugins/{id}/cron/{job_id}/run`.
- **Rollback:** Revert commit S02.

### Slice S03: Plugin Dashboard Widgets & Phase 3 E2E Verification
- **Dependencies:** S01, S02.
- **File Ownership:** `cms/crates/opendash-core/src/admin_extensions.rs`, `cms/crates/opendash-server/src/{storage/admin_extensions.rs, routes/dashboard.rs, app.rs}`, `cms/admin/src/{api/dashboard.ts, features/dashboard/{DashboardPage.tsx, DashboardWidgetsSection.tsx}}`, `cms/l10n/{opendash.pot, vi.po}`, `cms/crates/opendash-server/tests/{plugin.rs, plugin/folder_async_cron_widgets.rs}`, `cms/scripts/phase3_plugin_dx_e2e.py`.
- **Acceptance Criteria:**
  - `admin_extensions.dashboard_widgets` đồng bộ khi kích hoạt plugin và trả về qua `GET /api/admin/dashboard/widgets`.
  - `DashboardPage.tsx` hiển thị widget `Stat`/`List`/`Status`/`Action`; `phase3_plugin_dx_e2e.py` và integration tests PASS.
- **Rollback:** Revert commit S03.

### Verification Plan
- **Tầng 0 (giữa các Slice S01..S02):**
  - `python3 cms/scripts/run-tests.py --check`
  - `npm --prefix cms/admin run typecheck`
- **Tầng 1 (1 lần duy nhất sau S03, trước Bước 6):**
  - `python3 cms/scripts/check-standards.py && python3 cms/scripts/check-standards.py --self-test`
  - `python3 cms/scripts/check-plans.py && python3 cms/scripts/check-plans.py --self-test`
  - `python3 .agents/scripts/check-agent-artifacts.py`
  - `cargo fmt --manifest-path cms/Cargo.toml --all --check`
  - `npm --prefix cms/admin run typecheck && npm --prefix cms/admin run build && node cms/scripts/check-i18n.mjs --strict`
  - `python3 cms/scripts/run-tests.py --changed`
  - `cargo test --manifest-path cms/Cargo.toml --locked -p opendash-core`
  - `cargo test --manifest-path cms/Cargo.toml --locked -p opendash-server --test plugin -- folder_async_cron_widgets`
  - `cargo test --manifest-path cms/Cargo.toml --locked -p opendash-server --bin opendash migration_0060_fresh_and_baseline_upgrade_and_restore_validation`
  - `python3 cms/scripts/phase3_plugin_dx_e2e.py`
  - `git diff --check`
