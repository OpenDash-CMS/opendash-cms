# Phase 4: Dev CLI Subcommands, JS Offline Test Harness & SDK Distribution

- **Status:** Implemented
- **Author:** Orion / Elephant
- **Approved By:** Owner
- **Approval Evidence:** Owner chat approval (`duyệt`, 2026-11-29) after Goldfish Round 1 resolution
- **Goldfish Review:** Round 1 Resolved (`egm-structural`, `egm-design`, `egm-implementation-readiness`)
- **Created:** 2026-11-29
- **Baseline SHA:** `dd718d18`
- **Related ADR:** [ADR-0020](../decisions/ADR-0020-open-by-default-trusted-extensions.md)
- **Target Scope:** Phase 4 of the Open & AI-First CMS roadmap — Dev CLI (`--help`/`--version`, `serve`, `new`, `pack`, `check`, `logs --follow`), JS Offline Test Harness (`@opendash/sdk`), and publish-ready `opendash-plugin-sdk` (`crates.io`) + `@opendash/sdk` (`npm`)
- **Migrations:** `0` (`sqlite_schema` stays `247 / 256`)
- **New Dependencies:** `0` (zero new Rust crates or npm runtime dependencies; reuses `zip = "=9.3.0"`, `reqwest = "=0.12.12"`, `serde_json`, `sqlx`, Node.js built-in `assert` / `fs`)

---

## Overview

Sau khi hoàn tất Phase 1 (Open Theme Engine & P0 DX), Phase 2 (API Tokens, Design Tokens, Blueprints & MCP), và Phase 3 (Folder Plugins, Boa `async`/`await`, Cron & Dashboard Widgets), **Phase 4** hoàn thiện chặng cuối của lộ trình [ADR-0020](../decisions/ADR-0020-open-by-default-trusted-extensions.md) về trải nghiệm dòng lệnh (Dev CLI) và phân phối SDK độc lập:

1. **Dev CLI chuẩn trên binary `opendash` duy nhất:**
   - Bổ sung `--help` / `-h` / `help` và `--version` / `-V`.
   - Chuẩn hóa `opendash serve [--dev] ...` (song song với `opendash [--dev ...]` tương thích ngược).
   - Bổ sung `opendash check <theme|plugin|config> [path]` hợp nhất các lệnh kiểm tra tĩnh.
   - Bổ sung `opendash new <theme|plugin> <slug> [--lang js|rust|as] [--dir <path>] [--force]` để khởi tạo nhanh Theme V1 hoặc Plugin `manifest_schema: 3`.
   - Bổ sung `opendash pack <theme|plugin> <dir> [--out <file.zip>]` lọc file nguồn/rác, nén ZIP trong bộ nhớ và kiểm tra hợp lệ fail-closed trước khi ghi file `.zip`.
   - Bổ sung `opendash logs <plugin-id> [--owner theme|plugin] [--follow] [--limit <n>] [--url <url>] [--token <token>] [--json]` đọc log từ SQLite cục bộ hoặc Admin HTTP API, hỗ trợ `--follow` polling an toàn.
2. **JS Offline Test Harness & Package `@opendash/sdk` (`cms/packages/opendash-sdk/`):**
   - Cập nhật `cms/sdk/js/opendash.d.ts` đồng bộ với runtime Phase 3 (`EnvelopeKind` bổ sung `"cron"`, `OpenDashHostApi.onCron(...)`).
   - Xây dựng `@opendash/sdk` (`cms/packages/opendash-sdk/`) có `package.json`, `index.mjs`, `index.d.ts`, `test-harness.mjs` (`createTestHost` mô phỏng `globalThis.od` + `async`/`await` + kiểm tra cấm Host Call ở top-level), và `as/opendash.ts` cho AssemblyScript.
3. **Chuẩn hóa `opendash-plugin-sdk` cho `crates.io`:**
   - Bổ sung đầy đủ metadata xuất bản trong `cms/crates/opendash-plugin-sdk/Cargo.toml` (`description`, `license`, `repository`, `homepage`, `documentation`, `keywords`, `categories`, `readme`, `exclude`) và kiểm chứng `cargo package --allow-dirty --no-verify`.

---

## The Problem

1. **CLI hiện tại rời rạc và thiếu `--help`:** Người dùng chạy `opendash --help` không có hướng dẫn tổng hợp; các lệnh kiểm tra đang là flag rời (`--check-theme`, `--check-plugin`, `--check-config`), chưa có `new` để scaffold, `pack` để đóng gói `.zip`, hay `logs --follow` để theo dõi log plugin khi dev.
2. **Tác giả Plugin JS chưa có Offline Test Harness:** `opendash-plugin-sdk` (Rust) đã có `MockHost`, `cms/sdk/as/` đã có `test_sdk_v11.mjs`, nhưng plugin JS (`plugin.js` / `functions.js`) chưa có gói `@opendash/sdk` và `createTestHost()` để unit test offline trên Node.js.
3. **SDK chưa sẵn sàng xuất bản (`crates.io` / `npm`):** `opendash-plugin-sdk/Cargo.toml` thiếu metadata bắt buộc của `crates.io`, còn JS/TS/AS SDK chưa có `package.json` cho `@opendash/sdk`.

---

## Goals

1. Toàn bộ subcommand CLI mới (`--help`, `--version`, `serve`, `check`, `new`, `pack`, `logs`) hoạt động trực tiếp trên binary `opendash` duy nhất, giữ **100% tương thích ngược** với các flag cũ (`--dev`, `--check-theme`, `--check-plugin`, `--check-config`, `--l10n-*`, `token`, `schema`, `docs`, `blueprint`, `mcp`).
2. `opendash new theme <slug>` và `opendash new plugin <slug> --lang js` tạo gói hợp lệ chạy được ngay qua `opendash check` và `opendash pack`; `--lang rust|as` tạo dự án nguồn chuẩn (cần build ra `plugin.wasm` trước khi `check`/`pack`).
3. `@opendash/sdk` có thể test offline bằng Node.js (`node cms/packages/opendash-sdk/test.mjs`) và đóng gói sạch qua `npm pack --dry-run`.
4. `opendash-plugin-sdk` đóng gói sạch qua `cargo package --manifest-path cms/Cargo.toml -p opendash-plugin-sdk --allow-dirty --no-verify` với `0` cảnh báo thiếu metadata.
5. Giữ mọi file `.rs` mới và sửa đổi (`main.rs` hiện `557` LOC, `cli.rs` `290` LOC, `cli_dev.rs`) tuân thủ `<= 600` LOC (`check-standards.py`).

## Non-Goals

- Không tự động đẩy (live publish) lên `crates.io` hay `npmjs.com` trong CI/PR này (chỉ chuẩn hóa cấu hình, tài liệu và kiểm chứng `--dry-run` / `cargo package` / `npm pack`).
- Không nhúng Node.js hay `npm` vào runtime của binary `opendash`.
- Không thay đổi giao thức ABI `opendash_v1` hay `Envelope` trên server.

---

## Alternatives Considered

1. **Giữ parser CLI thuần `OsString` trong `cli_dev.rs` vs thêm `clap`:** Chọn parser thuần `OsString` để giữ `0` dependency mới, tránh tăng thời gian biên dịch và kích thước binary `opendash`.
2. **`logs --follow` dùng polling `1000ms` vs thêm endpoint SSE mới:** Chọn polling tái sử dụng `list_owner_logs` và `GET /api/admin/plugins/{id}/logs` hiện có để không phải sửa HTTP router hay `app.rs` ở Phase 4.
3. **Đặt `@opendash/sdk` tại `cms/packages/opendash-sdk/`:** Tách khỏi `cms/sdk/` để không làm xáo trộn `cms/sdk/as/test_sdk_v11.mjs`, đồng thời kiểm tra parity `as/opendash.ts` tự động trong `test.mjs`.

---

## Non-Functional Requirements

- **An toàn đường dẫn khi `pack`:** Từ chối symlink và đường dẫn chứa `..` / `\` / đường dẫn tuyệt đối; bỏ qua `.git`, `node_modules`, `target`, `.DS_Store`, `*.swp` và file `--out` nếu nằm trong `<dir>`; kiểm tra kích thước tối đa (`V2_MAX_ZIP_BYTES` / `MAX_PLUGIN_ZIP_BYTES`) và validate ZIP trong RAM trước khi ghi ra đĩa.
- **An toàn `logs --follow`:** Không lộ Bearer token ra stdout/error; in theo thứ tự thời gian (đảo chiều `DESC` ban đầu, lọc `id > last_id`), dừng ngay với exit code khác `0` khi gặp lỗi `401`/`403`/`404` hoặc lỗi SQLite, và thoát `0` khi nhận `Ctrl+C`.
- **Giới hạn LOC:** `main.rs` hiện `557 / 600` LOC nên chỉ thêm wiring tối thiểu (`<= 15` dòng); toàn bộ logic subcommand mới đặt trong `cli_dev.rs` (`<= 600` LOC).

---

## Open Questions

Không có câu hỏi mở — toàn bộ phạm vi kế thừa trực tiếp từ [ADR-0020](../decisions/ADR-0020-open-by-default-trusted-extensions.md) và khớp với hạ tầng `cli.rs`, `theme::package`, `plugin::package`, `storage::plugin::list_owner_logs` hiện có.

---

## Critical User Journeys (CUJs)

### CUJ 1: Dev khởi tạo, kiểm tra và đóng gói Theme/Plugin bằng CLI
- **Given:** Dev có binary `opendash` trên máy.
- **When:** Chạy `opendash new theme my-blog`, rồi `opendash check theme my-blog`, rồi `opendash pack theme my-blog --out my-blog.zip` (và tương tự với `opendash new plugin my-plugin --lang js`).
- **Then:** `opendash check` trả về `ok` (`exit 0`), và file `.zip` tạo ra hợp lệ để upload/install trực tiếp vào OpenDash CMS.

### CUJ 2: Dev theo dõi log plugin và test JS plugin offline bằng `@opendash/sdk`
- **Given:** Dev viết `plugins/my-plugin/plugin.js` dùng `od.onCron(...)` / `od.kv` / `od.content` và file test Node.js import `createTestHost` từ `@opendash/sdk/test-harness`.
- **When:** Chạy test Node.js offline và chạy `opendash logs my-plugin --follow` trên site đang chạy.
- **Then:** Test harness bắt đúng lỗi `top_level_host_call_forbidden` nếu gọi Host Op ở top-level, thực thi handler `async`/`await` và ghi nhận state `kv`/`logs`; lệnh `opendash logs` in ra các bản ghi log theo thứ tự thời gian.

---

## Technical Plan (Architecture)

### 1. Dev CLI (`cms/crates/opendash-server/src/cli.rs` + `cli_dev.rs` + `main.rs`)
- Tách nhóm lệnh Phase 4 sang module `cms/crates/opendash-server/src/cli_dev.rs` (`<= 600` LOC) và chỉ nối dispatch tối thiểu ở `cli.rs` / `main.rs`:
  - **`--help` / `-h` / `help` & `--version` / `-V`:** Kiểm tra trước `async_main` (áp dụng cả cho `opendash --help`, `opendash serve --help`, `opendash --dev --help`, nhưng giữ nguyên fast-path `--plugin-worker`, `--operations-worker`, `--check-*`, `--l10n-*`). In tài liệu ngắn gọn gồm Server flags, Subcommands (`serve`, `new`, `pack`, `check`, `logs`, `token`, `schema`, `docs`, `blueprint`, `mcp`) và Validation/L10n flags.
  - **`serve`:** Bỏ token `"serve"` đầu tiên (nếu có `--help`/`-h` thì in help và thoát `0`) rồi chuyển phần còn lại (`--dev`, `--dev-theme`, `--dev-plugin`, `--allow-dev-remote`) vào `async_main(args)` trong `main.rs`.
  - **`check <theme|plugin|config> [path]`:** Gọi trực tiếp `theme::check_theme_path`, `plugin::check_plugin_path`, hoặc `config::RuntimeConfigV1::load` và in JSON summary giống các flag `--check-*`.
  - **`new <theme|plugin> <slug> [--lang js|rust|as] [--dir <path>] [--force]`:**
    - Kiểm tra `slug` hợp lệ qua `opendash_core::id::validate_package_id`.
    - Theme V1 (`<dir>` mặc định `./<slug>`): tạo `theme.json` (`"theme_id": slug`, `"manifest_version": 1`, `"name"`, `"version": "1.0.0"`, `"templates": { "index": "index.html", "single": "single.html", "not_found": "404.html" }`, `"assets": ["assets/style.css"]`), các template gốc `index.html`, `single.html`, `404.html` tại root theme (đúng allowlist `theme_entry_cap_and_allowlist`), và `assets/style.css`.
    - Plugin `manifest_schema: 3`:
      - `--lang js` (mặc định): `manifest.json` (`entrypoint: "plugin.js"`) + `plugin.js` (dùng `od.on("content/after_save", ...)`).
      - `--lang rust`: `manifest.json` (`entrypoint: "plugin.wasm"`) + `Cargo.toml` (trỏ `opendash-plugin-sdk`) + `src/lib.rs` (dùng `export_plugin!`).
      - `--lang as`: `manifest.json` (`entrypoint: "plugin.wasm"`) + `package.json` + `assembly/index.ts`.
  - **`pack <theme|plugin> <dir> [--out <file.zip>]`:**
    - Mặc định `--out` là `<dir-name>.zip` ở thư mục hiện hành.
    - Duyệt `<dir>` trước với bộ lọc loại trừ (`.git`, `node_modules`, `target`, `.DS_Store`, `*.swp`, symlink, và file `--out` đã canonicalize nếu nằm trong `<dir>`), kiểm tra đường dẫn tương đối bằng `theme::package::validate_theme_relative_path` (hoặc tương đương), nén theo thứ tự alphabet vào `Vec<u8>` (giới hạn `V2_MAX_ZIP_BYTES` / `MAX_PLUGIN_ZIP_BYTES`).
    - Validate chính buffer ZIP kết quả bằng `theme::package::parse_theme_zip` / `plugin::package::PluginPackage::from_zip` **trước** khi ghi ra `--out <file.zip>`.
  - **`logs <plugin-id> [--owner theme|plugin] [--follow] [--limit <n>] [--url <url>] [--token <token>] [--json]`:**
    - Chế độ local (mặc định): mở SQLite tại `SitePaths::from_env()`, gọi `storage::plugin::list_owner_logs` với `limit` (`1..=100`, mặc định `50`).
    - Chế độ remote (`--url`): với `--owner plugin` gọi `GET <url>/api/admin/plugins/<plugin-id>/logs?limit=<n>`; với `--owner theme` gọi `GET <url>/api/admin/themes/active/functions/logs?limit=<n>` (kèm header `Authorization: Bearer <token>`).
    - Đảo ngược danh sách `DESC` trả về để in theo thứ tự thời gian tăng dần; ở chế độ `--follow`, lưu `last_id`, poll mỗi `1000ms` (giới hạn cửa sổ `100` dòng/lần), dừng ngay nếu gặp `401`/`403`/`404` hoặc lỗi DB, và thoát `0` khi có `tokio::signal::ctrl_c()`.

### 2. Đồng bộ TypeScript & `@opendash/sdk` (`cms/packages/opendash-sdk/`)
- Cập nhật `cms/sdk/js/opendash.d.ts`: bổ sung `"cron"` vào `EnvelopeKind` và `onCron(jobId: string, handler: (env: OdEnvelope) => unknown | Promise<unknown>): void` vào `OpenDashHostApi`.
- Tạo `cms/packages/opendash-sdk/`:
  - `package.json`: `"name": "@opendash/sdk"`, `"version": "0.1.0"`, `"type": "module"`, `"exports": { ".": { "types": "./index.d.ts", "default": "./index.mjs" }, "./test-harness": { "types": "./test-harness.d.ts", "default": "./test-harness.mjs" }, "./as/opendash": "./as/opendash.ts" }`.
  - `index.d.ts`: đồng bộ đầy đủ với `cms/sdk/js/opendash.d.ts`.
  - `index.mjs` & `test-harness.mjs`: cung cấp `createTestHost(options)` tạo sandboxed `od` mock object khớp ngữ nghĩa Boa trong `bootstrap_js.rs`:
    - Host Ops đồng bộ bên trong handler `async`/`await`.
    - `top_level_host_call_forbidden` chỉ ném lỗi khi gọi Host Op trong pha đăng ký (vẫn cho phép `od.escapeHtml` / `od.escapeAttr` ở top-level).
    - `od.kv.get` trả về `null` khi không tìm thấy; `od.kv.set`, `od.content.save`, `od.log.*` trả về `undefined`.
    - `od.on("content/before_save", ...)` mặc định `{ decision: "allow" }` và ngắt sớm khi gặp `{ decision: "veto" }`.
    - Hỗ trợ `onCron(jobId, fn)` (`cron:<id>` fallback), `addAction` (`action:<id>`), `addRoute` (`payload.route_id` / `route:<id>`).
  - `as/opendash.ts`: bản copy đồng bộ từ `cms/sdk/as/opendash.ts` (kiểm tra parity trong `test.mjs`).

### 3. Chuẩn hóa `opendash-plugin-sdk` cho `crates.io`
- Cập nhật `cms/crates/opendash-plugin-sdk/Cargo.toml`: thêm `description`, `license = "MIT OR Apache-2.0"`, `repository`, `homepage`, `documentation`, `readme = "README.md"`, `keywords = ["opendash", "cms", "plugin", "wasm", "sdk"]`, `categories = ["wasm", "web-programming"]`, `exclude = ["target/"]`.

---

## Detailed Implementation Plan

### Target Files to Create/Modify
- **Create:** `cms/crates/opendash-server/src/cli_dev.rs`, `cms/crates/opendash-server/tests/ops/cli_dev_test.rs`, `cms/packages/opendash-sdk/{package.json,README.md,index.mjs,index.d.ts,test-harness.mjs,test-harness.d.ts,test.mjs,as/opendash.ts}`
- **Modify:** `cms/crates/opendash-server/src/{cli.rs,main.rs}`, `cms/crates/opendash-server/tests/ops.rs`, `cms/crates/opendash-plugin-sdk/{Cargo.toml,README.md}`, `cms/sdk/{README.md,js/opendash.d.ts}`, `docs/designs/SITEMAP.md`

### Slice S01: Dev CLI Subcommands (`--help`, `--version`, `serve`, `check`, `new`, `pack`, `logs`)
- **Dependencies:** None
- **File Ownership:**
  - `cms/crates/opendash-server/src/cli.rs`
  - `cms/crates/opendash-server/src/cli_dev.rs` *(mới, `<= 600` LOC)*
  - `cms/crates/opendash-server/src/main.rs`
  - `cms/crates/opendash-server/tests/ops.rs` & `cms/crates/opendash-server/tests/ops/cli_dev_test.rs` *(mới)*
- **Acceptance Criteria:**
  - `opendash --help`, `opendash serve --help`, `opendash --version` thoát `0` và in đủ danh sách lệnh.
  - `opendash new theme <slug>` và `opendash new plugin <slug> --lang js` tạo cấu trúc hợp lệ và pass `opendash check <theme|plugin> <dir>` ngay lập tức; `--lang rust|as` tạo dự án nguồn chuẩn.
  - `opendash pack <theme|plugin> <dir> [--out <zip>]` lọc file rác/symlink/path traversal, validate ZIP trong bộ nhớ và tạo `.zip` hợp lệ.
  - `opendash logs <plugin-id>` đọc đúng log theo thứ tự thời gian từ SQLite và từ HTTP `--url` mock server (`--owner plugin|theme`).
- **Rollback:** `git revert` commit của Slice; không đụng DB schema.

### Slice S02: `@opendash/sdk` Package, JS Offline Test Harness & `opendash-plugin-sdk` Metadata
- **Dependencies:** None (song song độc lập với S01)
- **File Ownership:**
  - `cms/sdk/js/opendash.d.ts`
  - `cms/packages/opendash-sdk/{package.json,README.md,index.mjs,index.d.ts,test-harness.mjs,test-harness.d.ts,test.mjs,as/opendash.ts}` *(mới)*
  - `cms/crates/opendash-plugin-sdk/Cargo.toml`
- **Acceptance Criteria:**
  - `node cms/packages/opendash-sdk/test.mjs` PASS toàn bộ test case (`on`, `addFilter`, `addAction`, `addRoute`, `onCron`, `async`/`await`, `top_level_host_call_forbidden`, `kv`, `content`, `http`, `log`, parity `as/opendash.ts` với `cms/sdk/as/opendash.ts`).
  - `npm --prefix cms/packages/opendash-sdk pack --dry-run` PASS.
  - `cargo package --manifest-path cms/Cargo.toml -p opendash-plugin-sdk --allow-dirty --no-verify` PASS không còn warning thiếu metadata `crates.io`.
- **Rollback:** Xóa `cms/packages/opendash-sdk/` và revert `Cargo.toml` / `opendash.d.ts`.

### Slice S03: Tài liệu & Kiểm chứng Toàn diện Tầng 1
- **Dependencies:** S01, S02
- **File Ownership:**
  - `cms/sdk/README.md`
  - `cms/crates/opendash-plugin-sdk/README.md`
  - `docs/designs/SITEMAP.md`
- **Acceptance Criteria:**
  - Tài liệu phản ánh đúng lệnh CLI Phase 4, `@opendash/sdk`, và `opendash-plugin-sdk`.
  - Toàn bộ kiểm chứng Tầng 1 PASS.
- **Rollback:** Revert commit tài liệu.

### Verification Plan

1. **Tầng 0 (giữa S01–S02):**
   - `python3 cms/scripts/run-tests.py --check`
2. **Tầng 1 (sau khi hoàn tất S01–S03):**
   - `python3 cms/scripts/check-standards.py && python3 cms/scripts/check-standards.py --self-test`
   - `python3 cms/scripts/check-plans.py && python3 cms/scripts/check-plans.py --self-test`
   - `python3 .agents/scripts/check-agent-artifacts.py`
   - `cargo fmt --manifest-path cms/Cargo.toml --all --check`
   - `cargo test --manifest-path cms/Cargo.toml --locked -p opendash-server --test ops -- cli_dev`
   - `node cms/packages/opendash-sdk/test.mjs`
   - `npm --prefix cms/packages/opendash-sdk pack --dry-run`
   - `cargo package --manifest-path cms/Cargo.toml -p opendash-plugin-sdk --allow-dirty --no-verify`
   - `python3 cms/scripts/run-tests.py --changed`
   - `git diff --check`
