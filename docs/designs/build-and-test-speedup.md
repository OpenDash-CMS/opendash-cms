# Build & Test Pipeline Speedup — Package 1 (`build-and-test-speedup`)

**Status:** Implemented
**Author:** Orion / Elephant
**Created:** 2026-12-06
**Last Updated:** 2026-12-06
**Approved By:** Owner
**Approval Evidence:** Owner confirmed "duyệt" in chat on 2026-12-06 after Step 3 review of Draft spec on `feat/build-and-test-speedup` (base `bb534c9e6`).
**SQL Migrations:** 0 (`0` net `sqlite_schema` objects)
**New Dependencies:** 0 (reuses pinned `rust-embed =8.6.0`, `argon2 =0.5.3`, `sqlx =0.9.0`, Python 3.11+ stdlib, existing local `cargo-nextest`)
**Target Branch / Worktree:** `feat/build-and-test-speedup` (`../worktrees/orion-build-and-test-speedup`)
**Goldfish Review:** Round 1 completed & resolved (`egm-design`, `egm-codebase-details`, `egm-structural` · 2026-12-06 · `origin/main@bb534c9e6` · `0` remaining Blocker/Major — see [report](reviews/build-and-test-speedup/goldfish_review_report.md))

---

## Overview

Đặc tả này triển khai **Gói 1 (`Quick Wins`)** nhằm cắt giảm mạnh thời gian chờ biên dịch, chạy test và kiểm tra chất lượng cho mỗi tính năng OpenDash CMS trên máy phát triển (đặc biệt trên macOS APFS đa worktree) mà **giữ nguyên 100% hành vi, cấu trúc đóng gói 1 binary và các ràng buộc bảo mật của bản phát hành `--release`**:

1. **Tách micro-crate `opendash-embedded-assets` (`AdminAssets` & `EMBEDDED_VI_MO`):** Cô lập `#[derive(RustEmbed)]` cho `cms/admin/dist/` (kèm feature `debug-embed`) và bước `build.rs` biên dịch `cms/l10n/vi.po` → `vi.mo` ra khỏi monolith `opendash-server` (`241,117` LOC) qua ranh giới hàm (`get_admin_asset` / `embedded_vi_mo`), bỏ hẳn `build.rs` khỏi `opendash-server`.
2. **Chế độ Khởi tạo Test Nhanh chỉ có ở bản Debug (`OPENDASH_DEBUG_FAST_TEST` + Template SQLite DB):** Được khóa chặt trong `#[cfg(debug_assertions)]` (biên dịch mất hoàn toàn trong `--release`), giúp giảm chi phí Argon2id test (~90ms → <0.1ms), tắt `F_FULLFSYNC`/`sync_all()` trên DB/package test tạm và clone từ một template SQLite khóa digest + file lock đã chạy sẵn `76` migrations + `59` core blocks qua `std::fs::copy` nguyên tử thay vì chạy lại toàn bộ migration cho mỗi trong `144` điểm spawn server tích hợp.
3. **Hoàn thiện định tuyến thông minh trong `run-tests.py` + `cargo-nextest`:** Phân loại lại chính xác các module miền đang fallback sang `escalate_all` (kèm đủ `unit_filters` trong `GROUPS`), tích hợp `cargo nextest run` có truyền `-p`/`--bin`/`--test` + `-E` filterset (`--runner {auto,nextest,cargo}`) để tránh compile/link thừa các test binary không liên quan, và tự động quản lý thư mục tạm `0o700` cho `OPENDASH_TEST_TEMPLATE_DB` trên bản debug.
4. **Dùng chung `CARGO_TARGET_DIR` theo từng Agent cho các Feature Worktree tuần tự (`worktree.py`):** Liên kết `<worktree>/cms/target` tới `<worktrees_root>/.cargo-target-<agent_lower>` khi chưa có worktree active nào khác của agent đó đang dùng (tự chuyển `--isolated-target` nếu chạy song song nhiều lane cùng agent, và không bao giờ chạm `opendash-cms/cms/target` của demo `main`); sửa `.gitignore` bỏ trailing slash để không lộ symlink `node_modules`/`target` trong `git status`; bảo vệ `paths_resolve.rs`/`dev.py` & Windows junction/macOS `.DS_Store` cleanup.
5. **Chạy song song các cổng tĩnh Tầng 1 (`check-tier1-fast.py`) & đồng bộ `origin/main` trước Tầng 1 cuối Bước 5:** Giảm thời gian chạy loạt kiểm tra tĩnh đa luồng (dùng `sys.executable`, bao gồm `worktree.py --self-test`) và tránh phải build + test lại ở Bước 7 khi nhánh `main` chưa có thay đổi liên quan.

---

## The Problem

Đo đạc trực tiếp trên `opendash-cms` tại `bb534c9e6` (Intel Core i7-8700B 6 nhân / 12 luồng, 32 GB RAM, macOS APFS) ghi nhận các điểm nghẽn chính:

1. **Monolith `[[bin]]` 241K LOC & biên dịch lặp (`5–12 phút`/đợt):**
   - `cms/crates/opendash-server/src` hiện có `902` file (`241,117` LOC) nằm gọn trong một crate `[[bin]]` không có `[lib]`. Theo thống kê `sccache --show-stats`, tỷ lệ trúng cache của thư viện ngoài đạt `89.02%` nhưng với `opendash-server` là `0%` (`crate-type (bin): 62`, `incremental: 45`).
   - Mỗi worktree khởi đầu với `cms/target` trống rỗng phải codegen/link `opendash-server` 3 lần (`check`, `test --bin opendash` ra `173 MB`, `CARGO_BIN_EXE_opendash` ra `159 MB` — riêng bước link integration đã mất `4m 55s`).
   - Do [`app.rs`](../../cms/crates/opendash-server/src/app.rs#L83-L85) nhúng `#[derive(RustEmbed)]` trực tiếp và `cms/crates/opendash-server/build.rs` theo dõi `cms/l10n/vi.po`, mỗi lần sửa `vi.po` hoặc build chế độ `--release` / `--features rust-embed/debug-embed` đều kích hoạt lại `build.rs` + macro embedding ngay trên monolith `opendash-server`.
2. **Định tuyến `run-tests.py --changed` bị tụt hậu:**
   - Trong `opendash-core/src` và `opendash-server/src`, tổng cộng `174` file `.rs` (`47` trong `routes/`, `42` trong `storage/`, `25` trong `field_schema/`, `8` trong `seo/`, `6` trong `mcp/`, `cli*.rs`, `schemas.rs`, `api_auth.rs`, `blueprint/`...) chưa có trong bảng ánh xạ của [`run-tests.py`](../../cms/scripts/run-tests.py#L280-L545) nên đều rơi vào `escalate_all = True` (trong đó nhiều file thực chất thuộc phạm vi miền cụ thể, bên cạnh các file kernel thật sự như `field_schema/` hay `auth*` cần giữ nguyên escalate).
3. **Chi phí runtime test lặp lại trên macOS APFS:**
   - Thư mục `cms/crates/opendash-server/tests/` (`173` file, `282` hàm test) có **`144` điểm spawn `CARGO_BIN_EXE_opendash`**, **`129` lượt `/auth/setup`** và **`142` lượt `/auth/login`**.
   - Mỗi lần khởi động server test đều chạy lại `76` migration SQLite (`0001`–`0077`) với `SqliteSynchronous::Normal` (gây `F_FULLFSYNC` trên APFS), cài lại Starter theme + `59` embedded core blocks (`+ 26 Starter = 85`) và băm mật khẩu qua `Argon2::default()` (`19 MiB` × `2` lượt). Điều này không chỉ chậm mà còn gây timeout giả 12–15s ở các test spawn nhiều server (`cli_setup_test`, `tests/builder`).
4. **Lãng phí đĩa & công cụ chưa tận dụng:**
   - Bốn repo/worktree cùng lúc đang giữ gần `40 GB` `cms/target` trùng lặp (`4.9G + 11G + 5.0G + 19G`), và máy đã có sẵn `cargo-nextest 0.9.152` nhưng `run-tests.py` vẫn gọi tuần tự từng `cargo test` binary.
   - Bước Tầng 1 chạy nối tiếp `check-standards.py`, `check-plans.py`, `cargo fmt`, `check-i18n` mất ~38–45s, và việc đợi tới Bước 7 mới kéo `origin/main` thường ép build + test lại thêm 1 vòng.

---

## Goals & Non-Goals

### Goals
- Tách `AdminAssets` (hỗ trợ forwarded feature `debug-embed = ["rust-embed/debug-embed"]`) và `build.rs` (`vi.po` → `vi.mo`) sang `opendash-embedded-assets` sao cho `opendash-server` không còn `build.rs` và giữ gọn ranh giới phụ thuộc qua hàm công khai.
- Giảm đáng kể thời gian chạy integration test bằng chế độ `debug_assertions`-only (`OPENDASH_DEBUG_FAST_TEST` + Template SQLite DB nguyên tử khóa digest + lockfile) mà **0 ảnh hưởng tới binary `--release`** và **0 làm gãy/bỏ qua test migration/backup/restore thật**.
- Ánh xạ chính xác các module miền trong `run-tests.py` kèm đầy đủ `GROUPS[*].unit_filters`, giữ nguyên escalate với mọi file bảo mật/auth/token/MCP dispatcher/shared kernel, hỗ trợ `cargo nextest run` có target filter (`-p`/`--bin`/`--test` + `-E`), và fallback `cargo test` trên CI.
- Cho phép `worktree.py create` tái sử dụng `<worktrees_root>/.cargo-target-<agent_lower>` giữa các worktree tuần tự của cùng agent (tự động `--isolated-target` nếu agent đó đang có worktree active khác; tách biệt hoàn toàn `opendash-cms/cms/target`), sửa `.gitignore` cho symlinks, thêm guard vào `paths_resolve.rs`/`dev.py`, và dọn sạch không vấp `ENOTEMPTY`/NTFS junction/broken symlink.
- Cung cấp `check-tier1-fast.py` chạy song song nhóm kiểm tra tĩnh Tầng 1 và cập nhật quy trình `AGENTS.md` / `opendash-elephant/SKILL.md` kéo `origin/main` ngay trước Tầng 1 ở cuối Bước 5.

### Non-Goals
- **Không** thực hiện Gói 2 trong đặc tả này (chưa tách `opendash-server` 241K LOC thành `[lib]` + các sub-crate `opendash-storage` / `opendash-plugin-host` / `opendash-template-engine`, chưa chuyển 144 test HTTP sang `Router::oneshot`, chưa dọn `546` compiler warnings sẵn có, chưa sửa `plugin/host_ops/crypto_ops.rs`).
- **Không** tự ý sửa `~/.cargo/config.toml` hoặc cài đặt gói hệ thống (`brew install lld`) từ trong script repo; chỉ tối ưu trong mã nguồn repo và giữ tương thích macOS / Linux / Windows.
- **Không** nới lỏng hoặc thay đổi hành vi bảo mật/độ bền dữ liệu của bản `--release` (`Argon2::default()`, `SqliteSynchronous::Normal`, `File::sync_all()` giữ nguyên 100% trong release và cả trong debug khi không bật `OPENDASH_DEBUG_FAST_TEST`).

---

## Critical User Journeys

1. **CUJ-1 (Cô lập biên dịch `build.rs` & embedded assets khỏi `opendash-server`):**
   - *Given* worktree đã build xong workspace.
   - *When* developer cập nhật `cms/l10n/vi.po` (trong `dev`) hoặc cập nhật `cms/admin/dist/` (trong `--release` / `--features opendash-server/debug-embed` hoặc `opendash-embedded-assets/debug-embed`), rồi kiểm tra `cargo build`/`check`.
   - *Then* chỉ `opendash-embedded-assets` thực thi `build.rs` / macro nhúng tài nguyên; `opendash-server` giữ nguyên incremental cache nội bộ khi tái liên kết, không chạy lại script build `l10n` ở cấp server (lưu ý: trong `dev` mặc định không bật `debug-embed`, `rust-embed` đọc trực tiếp từ thư mục `cms/admin/dist/` trên đĩa nên không cần recompile Rust; trong `--release` vẫn nhúng đầy đủ vào 1 binary duy nhất).
2. **CUJ-2 (Tái sử dụng cache worktree tuần tự, an toàn song song & dọn sạch trên macOS/Windows):**
   - *Given* Feature A của `Orion` đã merge và dọn worktree, để lại `<worktrees_root>/.cargo-target-orion`.
   - *When* chạy `python3 cms/scripts/worktree.py create feat-b --agent Orion`.
   - *Then* `cms/target` kế thừa cache `<worktrees_root>/.cargo-target-orion` nếu không có worktree active khác của `Orion` đang giữ nó (nếu có worktree active khác của `Orion`, `worktree.py` tự chuyển sang isolated target kèm cảnh báo); `git status` không hiện symlink `cms/target`/`cms/admin/node_modules` là untracked; running `opendash` từ cache chia sẻ fail-closed nếu thiếu `--site`/`OPENDASH_SITE_ROOT` (không ghi DB vào `.cargo-target-*`); `dev.py` tự unlink `node_modules` symlink trước `npm ci`; và `worktree.py remove` dọn sạch trên cả macOS `.DS_Store` lẫn Windows NTFS junction.
3. **CUJ-3 (Chạy test nhanh theo miền qua `run-tests.py --changed` với `nextest` & `OPENDASH_DEBUG_FAST_TEST`):**
   - *Given* developer chỉ sửa một file thuộc miền (ví dụ `routes/mcp_http/tools_contact.rs`, `storage/blueprint/entries.rs`, hoặc `opendash-core/src/schemas.rs`).
   - *When* chạy `python3 cms/scripts/run-tests.py --changed`.
   - *Then* `run-tests.py` chọn đúng nhóm test + `unit_filters` liên quan (giữ escalate với file bảo mật), chỉ truyền Cargo flags cho đúng các target được chọn qua `cargo nextest run`, tự thiết lập `OPENDASH_DEBUG_FAST_TEST=1` + thư mục `0o700` cho `OPENDASH_TEST_TEMPLATE_DB` (tự dọn trong `finally:`), và mọi test migration/backup/auth đều xanh.
4. **CUJ-4 (Bảo toàn tuyệt đối bản `--release` & Tầng 1 song song):**
   - *Given* CI hoặc developer chạy `python3 cms/scripts/run-tests.py --group all --release` hoặc build `--release`, và chạy `python3 cms/scripts/check-tier1-fast.py`.
   - *When* nhị phân `--release` khởi chạy dù môi trường có đặt `OPENDASH_DEBUG_FAST_TEST=1`.
   - *Then* `debug_fast_test_mode()` compile thành hằng số `false`, DB dùng `Normal` sync + full migrations, mật khẩu dùng `Argon2::default()` (`m=19456,t=2,p=1`), còn `check-tier1-fast.py` chạy song song toàn bộ check tĩnh Tầng 1 (kể cả `worktree.py --self-test`) và báo rõ gợi ý nếu thiếu `cms/admin/node_modules/typescript`.

---

## Technical Plan (Architecture)

### 1. Slice S01 — Tách Micro-Crate `cms/crates/opendash-embedded-assets`
- **Tạo crate mới `cms/crates/opendash-embedded-assets/{Cargo.toml,build.rs,src/lib.rs}`:**
  - `Cargo.toml`: `version = "0.1.1"`, `edition = "2024"`, `[features] debug-embed = ["rust-embed/debug-embed"]`, `[dependencies] rust-embed = { workspace = true }`.
  - Di chuyển logic biên dịch `../../l10n/vi.po` → `$OUT_DIR/vi.mo` từ `cms/crates/opendash-server/build.rs` sang `cms/crates/opendash-embedded-assets/build.rs` (giữ nguyên đường dẫn `../../l10n/vi.po` và `../opendash-core/src/l10n/*.rs`), sau đó xóa `cms/crates/opendash-server/build.rs`.
  - Trong `cms/crates/opendash-server/Cargo.toml`: gỡ dependency `rust-embed`, thêm `opendash-embedded-assets = { path = "../opendash-embedded-assets" }`, và bật feature chuyển tiếp `[features] debug-embed = ["opendash-embedded-assets/debug-embed"]` (lưu ý: cũng cập nhật hướng dẫn smoke test đóng gói nếu cần từ `--features rust-embed/debug-embed` sang `--features opendash-server/debug-embed` hoặc `opendash-embedded-assets/debug-embed`).
  - Trong `cms/crates/opendash-embedded-assets/src/lib.rs`:
    ```rust
    #[derive(rust_embed::RustEmbed)]
    #[folder = "../../admin/dist/"]
    struct AdminAssets;

    const EMBEDDED_VI_MO: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/vi.mo"));

    pub fn get_admin_asset(path: &str) -> Option<std::borrow::Cow<'static, [u8]>> {
        AdminAssets::get(path).map(|file| file.data)
    }

    pub fn embedded_vi_mo() -> &'static [u8] {
        EMBEDDED_VI_MO
    }
    ```
  - Lưu ý kỹ thuật chính xác: trong `dev` (không bật `debug-embed`), `rust-embed` đọc `admin/dist/` từ đĩa ở runtime nên build Admin UI không làm compile lại Rust; khi sửa `cms/l10n/vi.po` (hoặc sửa `admin/dist/` khi bật `debug-embed`/`--release`), chỉ `opendash-embedded-assets` phải chạy `build.rs` / macro `include_bytes!`, còn `Cargo` chỉ liên kết lại + tái sử dụng incremental CGU của `opendash-server` thay vì chạy `build.rs` và `RustEmbed` proc-macro ngay trên crate 241K LOC.
  - Trong `cms/crates/opendash-server/`:
    - Gỡ `struct AdminAssets` khỏi `src/app.rs` (`L83-85`); cập nhật `src/routes/builder.rs` (`L21, L57, L141`) gọi `opendash_embedded_assets::get_admin_asset(...)`.
    - Thay `pub const EMBEDDED_VI_MO` trong `src/l10n/mod.rs` (`L13`) thành `pub fn embedded_vi_mo() -> &'static [u8]` gọi `opendash_embedded_assets::embedded_vi_mo()`, và cập nhật 4 chỗ gọi trong `opendash-server/src/` (`content_render/l10n.rs#L111`, `l10n/registry.rs#L225`, `l10n/metadata_middleware_benchmark_tests.rs#L47`, `plugin/runtime/store_limits/host_read.rs#L541`).
  - Đồng bộ `cms/Cargo.toml`, `cms/Cargo.lock` (`cargo check --workspace` để tạo lock entry cho `opendash-embedded-assets` rồi chạy `--locked`), `cms/scripts/bump-version.py` (`WORKSPACE_CRATES` ở `L15` và dòng in output ở `L181`), `cms/scripts/check-standards.py` (`check_loc_limits` thêm `cms/crates/opendash-embedded-assets/src`; thêm guard ranh giới chỉ cho phép `rust-embed` dependency trong `opendash-embedded-assets/Cargo.toml` và cấm `sqlx`/`tokio`/`axum` trong `opendash-embedded-assets/src/*.rs`, đồng thời cập nhật `check-standards.py::self_test()` tạo fixture cho crate mới kèm negative test!), và cập nhật các tài liệu kiến trúc (`README.md`, `cms/README.md`, `cms/crates/opendash-server/README.md`, `cms/scripts/README.md`, `docs/README.md`, `docs/architecture/CMS_ARCHITECTURE.md`).

### 2. Slice S02 — Debug-Only Fast Test Mode (`OPENDASH_DEBUG_FAST_TEST` & Template SQLite DB)
- **Vị trí xác định của `debug_fast_test_mode()` (`cms/crates/opendash-server/src/config.rs`) và thiết kế không phụ thuộc `OnceLock` cho unit test:**
  - `#[cfg(not(debug_assertions))]` (bao gồm 100% `--release`):
    - `pub const fn debug_fast_test_mode() -> bool { false }` — hoàn toàn compile-time, zero overhead.
    - `pub(crate) fn debug_fast_test_mode_from_env(_: Option<&str>, _: Option<&str>, _: Option<&str>, _: Option<&str>) -> bool { false }`.
  - `#[cfg(debug_assertions)]`:
    - Helper thuần `pub(crate) fn debug_fast_test_mode_from_env(fast_val: Option<&str>, live_server: Option<&str>, bind_addr: Option<&str>, public_origin: Option<&str>) -> bool`: chỉ trả `true` khi `fast_val == Some("1")`, `live_server.is_none()`, `bind_addr` (nếu có và khác rỗng sau `.trim()`) parse được `IpAddr` với `!ip.is_unspecified()` (`0.0.0.0`/`::`), và `public_origin` (nếu có và khác rỗng) là loopback (`localhost`/`127.0.0.1`/`[::1]`).
    - `pub fn debug_fast_test_mode() -> bool`: gọi `debug_fast_test_mode_from_env(...)` trực tiếp từ `std::env::var` (chi phí ~100ns mỗi lần gọi ở boot/hash, không bị `OnceLock` khóa cứng trong unit test).
    - **Khóa bổ sung sau khi đọc `config/site.json` trong `main.rs::async_main` (ngay sau `RuntimeConfigV1::load_with_port_override` ở `main.rs#L250`):** nếu `runtime_cfg.bind_mode == config::BindMode::ContainerProxy` (hoặc `listen_ip` là `0.0.0.0`/`::`), gọi `config::disable_debug_fast_test_for_process()` (`DISABLE_DEBUG_FAST_TEST` `AtomicBool`) để ép `debug_fast_test_mode()` về `false`, fallback về đầy đủ `Argon2::default()`, `SqliteSynchronous::Normal` và `MIGRATOR.run` ngay cả khi `bind_mode` đọc từ `config/site.json` và giữ tương thích với `tests/ops/runtime_bind_test.rs`.
    - Đặt `env["OPENDASH_LIVE_SERVER"] = "1"` trong `dev.py#L340` (`launch_server`) để dev launcher không bao giờ bị ảnh hưởng nếu shell có biến `OPENDASH_DEBUG_FAST_TEST`.
- **3 tối ưu thực thi & API có tham số cho unit test:**
  1. **Argon2id test (`auth.rs#L125-L132`):** Tách hàm nội bộ `pub(crate) fn hash_password_with_fast_mode(password: &str, fast: bool) -> Result<String, &'static str>` (khi `fast == true` dùng `Params::new(8, 1, 1, None)` tạo `$argon2id$v=19$m=8,t=1,p=1$...`; khi `fast == false` dùng `Argon2::default()` `m=19456,t=2,p=1`). `hash_password(password)` gọi `hash_password_with_fast_mode(password, crate::config::debug_fast_test_mode())`. `verify_password` và `plugin/host_ops/crypto_ops.rs` giữ nguyên `Argon2::default()` (`DUMMY_CUSTOMER_TIMING_HASH` ở `customer_auth.rs#L38` tự nhanh theo `hash_password`, không ảnh hưởng `verify_password`).
  2. **Tắt `F_FULLFSYNC` trên dữ liệu test tạm:**
     - `storage/mod.rs#L73` & `storage/plugin_db/pool.rs#L66`: dùng `SqliteSynchronous::Off` khi `debug_fast_test_mode() == true` (tách `init_db_with_fast_mode(db_path, fast)` trong `storage/mod.rs` để unit test test cả `fast=false` lẫn `fast=true`!).
     - `package_fs/fs_ops.rs#L79` & `package_fs/mod.rs#L47-L55,107`: tạo helper `maybe_sync_file(&file)` và trong `sync_dir(path)` **vẫn giữ `File::open(path)?`** kiểm tra thư mục tồn tại, chỉ bỏ qua `.sync_all()` khi `debug_fast_test_mode() && std::env::var_os("OPENDASH_TEST_FORCE_FSYNC").is_none()`.
  3. **Atomic Template SQLite DB (`storage/fast_test_template.rs`, `#[cfg(debug_assertions)]`):**
     - Hàm thuần `compute_template_schema_digest() -> String` tính SHA-256 trên danh sách `(version, checksum)` của `MIGRATOR.iter()` + tất cả `(block_id, revision_digest)` của `crate::storage::page::embedded_core_block_defs()`, tạo tên tệp gắn digest `<tpl_dir>/od-tpl-<digest16>.sqlite` (nếu caller truyền file path qua `OPENDASH_TEST_TEMPLATE_DB`, chèn `-<digest16>` trước `.sqlite`!).
     - Thứ tự gọi bên trong `storage::init_db_with_options(db_path, fast, use_template)`:
       1. Kiểm tra `crate::paths::sqlite_open_path(db_path)` và `create_dir_all(parent)` **trước** khi kiểm tra template.
       2. Chỉ chạy nhanh nếu `fast && use_template`, `OPENDASH_TEST_TEMPLATE_DB` khác rỗng, **`fs::symlink_metadata(db_path)` trả `NotFound`** (ngăn dangling symlink), và không có sidecar `db_path-wal`/`db_path-shm` tồn tại. Mọi DB đã có sẵn (`acf_migration_0061`, `upgrade_content_only_database`, `check migration`, `restore_failpoints`) đi thẳng nhánh `MIGRATOR.run` chuẩn!
       3. Canonicalize & kiểm tra `ensure_no_reparse_or_symlink` cho thư mục cha template (`create_dir_all` + `0o700` trên Unix nếu mới tạo) và tệp template.
       4. Chống thundering herd + Windows sharing violation:
          - Serialize trong cùng process bằng `tokio::sync::Mutex` tĩnh (`TEMPLATE_INIT_MUTEX`).
          - Serialize liên tiến trình bằng file khóa `<tpl_final>.lock` (`OpenOptions::create(true).write(true)` + `std::fs::File::lock()` như mẫu đang dùng ở `cli_setup/doctor.rs#L256`!).
          - Trong lúc giữ lock (double-checked locking): kiểm tra xem `tpl_final` đã tồn tại và hợp lệ chưa (`query_scalar` kiểm bảng `_sqlx_migrations` count `>= MIGRATOR.iter().count()` AND `builder_block_definitions` count `core` `== 59`!).
          - Nếu chưa tồn tại/chưa đạt: tạo `<tpl_final>.tmp.<pid>.<atomic_seq>` bằng `OpenOptions::create_new(true)` (`0o600` trên Unix), mở bằng `crate::paths::sqlite_open_path(&tmp_tpl)` với **`SqliteJournalMode::Delete`** + `foreign_keys(true)` + `SqliteSynchronous::Off`, chạy `preflight_builtin_key_collisions`, `MIGRATOR.run`, `ensure_embedded_core_blocks`, **đóng `tmp_pool.close().await`**, kiểm tra không còn `-wal`/`-shm`, rồi `package_fs::fs_ops::rename(&tmp_tpl, &tpl_final)` (tái sử dụng `bounded_sharing_retry` sẵn có cho Windows!). Nhả lockfile.
       5. Copy từ `tpl_final` sang `<db_path>.tmp.<pid>.<atomic_seq>` (`create_new(true)` + `std::fs::copy`), `rename` nguyên tử sang `db_path`, rồi mở runtime `SqlitePool` (`SqliteJournalMode::Wal`, `SqliteSynchronous::Off`, `foreign_keys(true)`) trả về caller!
     - Giữ coverage migration & durability thật khi chạy dưới `run-tests.py`:
       - Trong `cms/crates/opendash-server/tests/ops/cli_setup_test.rs#L306` (`serve_banner_check_migration_and_db_compat_roundtrip`), thêm `.env_remove("OPENDASH_TEST_TEMPLATE_DB").env_remove("OPENDASH_DEBUG_FAST_TEST")` vào `Command` spawn `opendash serve` để CLI thật vẫn test được fresh migration.
       - Trong `storage/mod.rs` `#[cfg(test)]`, thêm unit test kiểm chứng: (a) `init_db_with_fast_mode(..., false)` tạo DB mới dùng `MIGRATOR.run` + `PRAGMA synchronous = 1` (`Normal`), và (b) `init_db_with_options(..., true, true)` dùng template tạo DB có đủ migrations & `59` core blocks, đồng thời DB đã tồn tại không bị template ghi đè.
     - Không viết các chuỗi `Err("...")` hoặc `ApiError::*("...")` mới chưa đăng ký ngoài `#[cfg(test)]`; nếu phát sinh diagnostic thuộc `rust-error`, đồng bộ `cms/scripts/check-i18n-inventory.json`.

### 3. Slice S03 — Hoàn thiện Định tuyến `run-tests.py` & `cargo-nextest` Unified Runner
- **Rà soát chặt `classify_changed_file()` & `GROUPS[*].unit_filters` trong `cms/scripts/run-tests.py`:**
  - **Nhóm GIỮ NGUYÊN `escalate_all` (an toàn là trên hết):**
    - Manifest/toolchain: `cms/Cargo.{toml,lock}`, `cms/rust-toolchain.toml`, `cms/crates/{opendash-core,opendash-server,opendash-plugin-sdk}/Cargo.toml`.
    - `opendash-core/src/`: `lib.rs`, `id.rs`, `registry.rs`, `field_schema/*` (giữ test boundary `L1097`), `api_auth.rs` (dùng chéo cho Bearer auth mọi domain!).
    - `opendash-server/src/`: `main.rs`, `app.rs`, `app_origin.rs`, `auth.rs`, `error.rs`, `state.rs`, `operations.rs`, `routes/mod.rs`, `storage/mod.rs`, `routes/auth.rs`, `routes/auth_tokens.rs`, `routes/users.rs`, `routes/oauth/*`, `routes/api_v1/mod.rs` (chứa `ApiV1Error`/`parse_if_match_version`/`record_bearer_audit`/router chung), `routes/mcp_http/mod.rs`, `routes/mcp_http/dispatch.rs`, `storage/api_tokens.rs`, `storage/oauth.rs`, `storage/auth.rs`, `storage/auth_bootstrap.rs`, `storage/auth_users_query.rs`.
    - `tests/` helpers: `tests/support/*`, `tests/content.rs` / `tests/ops.rs`... khi tự sửa root harness.
  - **Ánh xạ chính xác các file miền (~100+ file đang rơi sai vào `ALL`):**
    - `routes/api_v1/`: `themes.rs`, `themes_files.rs`, `themes_overrides.rs`, `themes_preview.rs` → `{"theme"}`; `builder.rs`, `design.rs` → `{"builder", "theme"}`; `entries.rs` → `{"content"}`; `media.rs`, `contact_forms.rs` → `{"site-media-seo"}`; `seo_openapi.rs` → `{"site-media-seo", "ops"}`; `plugins.rs`, `plugin_ops.rs` → `{"plugin"}`; `blueprint.rs` → `{"ops", "theme", "content", "site-media-seo"}`; `site_ops.rs`, `site_ops_ext.rs`, `overview.rs`, `openapi.rs` → `{"ops", "site-media-seo"}`.
    - `routes/mcp_http/`: `tools_theme.rs`, `tools_theme_lifecycle.rs` → `{"theme"}`; `tools_design.rs`, `block_digest.rs` → `{"builder", "theme"}`; `tools_content.rs` → `{"content"}`; `tools_plugin.rs`, `tools_plugin_ops.rs` → `{"plugin"}`; `tools_contact.rs`, `tools_seo.rs` → `{"site-media-seo"}`; `tools_site.rs` → `{"ops", "site-media-seo"}`.
    - Các `routes/*` còn lại: `routes/public_csp.rs` → `{"theme", "builder", "plugin", "ops"}`; `routes/customer_auth.rs` → `{"plugin", "site-media-seo"}`; `routes/contact_export.rs`, `routes/contact_triage.rs`, `routes/seo_analysis_limits.rs`, `routes/seo_authoring.rs`, `routes/seo_proposals.rs` → `{"site-media-seo"}`; `routes/activity.rs`, `routes/health.rs` → `{"ops"}`.
    - Server top-level & CLI: `mcp/*`, `cli.rs`, `cli_logs.rs`, `cli_storage.rs`, `cli_setup/*`, `activity.rs`, `api_audit.rs`, `backup_artifact_tests.rs`, `storage_migration/*` → `{"ops"}`; `cli_theme.rs` → `{"ops", "theme"}`; `cli_dev.rs`, `package_fs/*` → `{"ops", "theme", "plugin"}`; `seo_sitemap_worker.rs` → `{"site-media-seo"}`.
    - `storage/*`: `storage/template_queries/*` → `{"theme", "builder", "plugin", "content"}`; `storage/l10n_compile_sync.rs` → `{"theme", "plugin", "i18n"}`; `storage/plugin_db/*`, `storage/customers.rs` → `{"plugin", "ops"}`; `storage/plugin_templates.rs` → `{"plugin", "theme"}`; `storage/blueprint/*` → `{"ops", "theme", "content", "site-media-seo"}`; `storage/restore/*` → `{"ops", "site-media-seo"}`; `storage/contact_export*`, `storage/contact_triage.rs`, `storage/admin_ops_tests.rs`, `storage/media_pin_views.rs` → `{"site-media-seo"}`; `storage/activity_logs.rs`, `storage/package_installations/*`, `storage/storage_layout*` → `{"ops"}`.
    - `opendash-core/src/`: `schemas.rs` → `{"ops", "builder", "theme"}`; `blueprint/*` → `{"ops", "theme", "content", "site-media-seo"}`; `seo/*` → `{"site-media-seo", "content", "i18n"}`; `block_schema/*`, `icons/*` → `{"builder", "theme"}`; `media/*` → `{"site-media-seo", "theme", "ops"}`; `package_storage/*` → `{"ops", "theme", "plugin"}`; `backup_manifest_v2.rs` → `{"ops"}`; `hooks_tests.rs` → `{"plugin"}`; `runtime_policies.rs` → `{"theme", "builder", "ops"}`.
    - `cms/crates/opendash-embedded-assets/`: `Cargo.toml`, `src/lib.rs` → `{"theme", "builder", "i18n", "ops"}`; `build.rs` → `{"i18n", "ops"}`.
  - **Bổ sung đầy đủ `10` `unit_filters` còn thiếu vào `GROUPS` (`run-tests.py#L51-L181`):**
    - `plugin`: thêm `storage::template_queries`.
    - `builder`: thêm `routes::mcp_http::block_digest`, `routes::public_csp`, `storage::template_queries`.
    - `theme`: thêm `routes::public_csp`, `storage::template_queries`.
    - `content`: thêm `storage::template_queries`.
    - `site-media-seo`: thêm `routes::api_v1::media`, `storage::contact_triage`, `storage::contact_export`, `storage::restore`.
    - `ops`: thêm `api_audit::`, `backup::artifact_tests::`, `routes::public_csp`, `storage::activity_logs`, `storage::restore` (bao phủ `compiled_schema_budget` dưới `storage::restore::budget_tests::`).
    - Bổ sung unit test trong `RunTestsSelfTest` xác minh mọi nhóm ánh xạ mới và đảm bảo các file có `#[test]` không rơi vào `unit_filters` rỗng!
- **Tích hợp `cargo-nextest` (`--runner {auto,nextest,cargo}`, `--no-fast-test`):**
  - `resolve_test_runner(mode)`: kiểm tra `shutil.which("cargo-nextest")` hoặc `cargo nextest --version` (`returncode == 0`); `--runner auto` chọn `nextest` khi có sẵn (không dùng cho `--check`).
  - **Quan trọng (tránh compile thừa 13 integration binaries & tránh bão hòa CPU):** Khi dựng lệnh `cargo nextest --no-pager run`, **luôn truyền cờ chọn package/target của Cargo** khớp với `plan`, mặc định `-j min(4, max(2, cpus // 2))`, `RUST_TEST_THREADS=4`, `TOKIO_WORKER_THREADS=2`, và bổ sung `cms/.config/nextest.toml` giới hạn `heavy-ops` (`max-threads = 1`) + `plugin-workers` (`max-threads = 2`):
    - `plan.run_all_workspace`: `cargo nextest --no-pager run --manifest-path ... --locked --workspace -j <threads> [--release]` (nếu có `test_filter`: thêm `-E 'test(/<escaped>/)'`).
    - `plan` theo nhóm: truyền `-p opendash-core`, `-p opendash-plugin-sdk` (nếu `run_plugin_sdk`), `-p opendash-server --bin opendash` (nếu `unit_filters`), và `--test <stem>` cho từng `plan.integration_tests` — sau đó gắn `-E <expr>` để lọc đúng `unit_filters` trên `binary(=opendash)` (`package(=opendash-server) & binary(=opendash) & (test(/^foo::/) | ...)` | `package(=opendash-core)` | `package(=opendash-plugin-sdk)` | `package(=opendash-server) & kind(=test)`), và nếu có `--filter <substr>`, giao toàn bộ với `& test(/<escaped>/)` (`_nextest_filter_clause`).
    - Tăng ngưỡng chờ song song trong `cli_setup_test.rs` (`80 -> 160`, `16s`) và `backup_restore_e2e.rs::poll_job` (`180 -> 300`, `30s`) để không timeout giả khi chạy đồng thời dưới `nextest`.
  - Cập nhật `canonical_tmpdir_env` (`L833-L843`) chuẩn hóa cả `TEMP`/`TMP` trên Windows (`nt`) bên cạnh `TMPDIR` trên `darwin`.
  - Trong `main()` (`L1381`), khi `not args.release and not args.check and not args.no_fast_test`: tạo thư mục tạm `tempfile.mkdtemp(prefix="od-fast-test-", dir=env_tmp)` quyền `0o700` trên Unix, đặt `OPENDASH_DEBUG_FAST_TEST=1` và `OPENDASH_TEST_TEMPLATE_DB=<dir>/template.sqlite`, rồi `shutil.rmtree(tpl_dir, ignore_errors=True)` trong khối `finally:`. Khi `--release`, tuyệt đối **không** đặt hai biến môi trường này!

### 4. Slice S04 — Shared Worktree Target Cache, `.gitignore`, `paths_resolve` & Dọn Dẹp An toàn
- **Sửa `.gitignore#L25-L26`:** Đổi `/cms/target/` → `/cms/target` và `/cms/admin/node_modules/` → `/cms/admin/node_modules` (bỏ dấu `/` cuối để Git ignore cả thư mục lẫn symlink/`120000`).
- **Bảo vệ `paths_resolve.rs#L37-L71` (`paths.rs::default_site_root` ủy quyền trực tiếp qua `paths_resolve::resolve_default_site_root`):**
  - Cập nhật `is_shared_bin_dir(dir)` nhận diện thêm đường dẫn có segment `.cargo-target-*` (và trong `default_site_root` tránh dùng `.cargo-target-*` làm `site_root`), nên chạy trực tiếp nhị phân trong shared target cache mà không truyền `--site`/`OPENDASH_SITE_ROOT` hoặc đứng trong initialized cwd sẽ **fail-closed**, không bao giờ tự tạo `database/` hoặc `runtime/` trong `.cargo-target-*`.
- **Cập nhật `cms/scripts/worktree.py`:**
  - `worktree.py create <slug> --agent <Agent> [--isolated-target | --force-share-target] [--no-shared-node-modules]`:
    - Quét `parse_worktree_list(main_root)`: nếu không có worktree linked nào khác của cùng `agent` đang dùng `<worktrees_root>/.cargo-target-<agent_lower>` (hoặc người dùng truyền `--force-share-target`), liên kết `<target>/cms/target` → `<worktrees_root>/.cargo-target-<agent_lower>`. Nếu đã có worktree active khác của `agent` đang dùng cache chia sẻ đó, in cảnh báo và mặc định dùng isolated `cms/target` riêng (tránh overwrite `debug/opendash` và tranh chấp lock giữa 2 lane song song!).
    - Trên Windows (`os.name == "nt"`), thử `mklink /J` (directory junction, không cần quyền Admin/Developer Mode); nếu lỗi quyền hoặc khác ổ đĩa, in cảnh báo và fallback sạch sang isolated target.
    - Đối với `cms/admin/node_modules`: chỉ tạo symlink/junction sang `<main_root>/cms/admin/node_modules` khi `<main_root>/cms/admin/node_modules` là thư mục có thật **VÀ SHA-256 `cms/admin/package-lock.json` của hai bên trùng khớp** (và không truyền `--no-shared-node-modules`).
  - Bảo vệ trong `dev.py#L294`: trước khi chạy `npm ci` trong `dev.py::build()`, kiểm tra nếu `(admin / "node_modules")` là symlink/reparse point thì **unlink/rmdir** trước để `npm ci` không bao giờ ghi đè sang `node_modules` của repo gốc `main`!
  - `worktree.py remove`: thêm helper `is_reparse_or_symlink(path)` (kiểm `path.is_symlink()` || `getattr(os.path, "isjunction", ...)` || Windows `FILE_ATTRIBUTE_REPARSE_POINT 0x400`, **không gọi `path.exists()` trước** để bắt đúng cả broken symlink); gỡ directory link/junction bằng `os.rmdir()` trên Windows / `.unlink()` trên POSIX; xóa `cms/target` thật bằng `rmtree_resilient()` có retry khi gặp `ENOTEMPTY`; dọn sạch rác gitignored còn kẹt (`.DS_Store`, `__pycache__`, `cms/admin/dist`, `plugins/.staging`, `plugins/revisions`) sau khi chắc chắn ZERO symlinks còn lại bên trong `target`, rồi `git worktree remove`, `worktree prune`, và xóa nhánh local (`--delete-branch`).
  - Thêm subcommand `clean-cache [--agent <Agent> | --all]` và mở rộng `WorktreeScriptTests`.

### 5. Slice S05 — Parallel Tier-1 Static Runner (`check-tier1-fast.py`) & Quy trình Sync Trước Tầng 1
- **Tạo `cms/scripts/check-tier1-fast.py`:**
  - Python 3.11+ stdlib (`concurrent.futures.ThreadPoolExecutor`, mặc định 4 workers), dùng **`sys.executable`** thay cho hardcoded `"python3"` (chạy mượt trên Windows/macOS/Linux) cho mọi lệnh Python:
    1. `[sys.executable, "cms/scripts/check-standards.py"]`
    2. `[sys.executable, "cms/scripts/check-standards.py", "--self-test"]`
    3. `[sys.executable, "cms/scripts/check-plans.py"]`
    4. `[sys.executable, "cms/scripts/check-plans.py", "--self-test"]`
    5. `[sys.executable, ".agents/scripts/check-agent-artifacts.py"]`
    6. `[sys.executable, "cms/scripts/bump-version.py", "--self-test"]`
    7. `[sys.executable, "cms/scripts/run-tests.py", "--self-test"]`
    8. `[sys.executable, "cms/scripts/worktree.py", "--self-test"]`
    9. `["cargo", "fmt", "--manifest-path", "cms/Cargo.toml", "--all", "--check"]`
    10. `["node", "cms/scripts/check-i18n.mjs", "--strict"]` (kiểm tra trước xem `cms/admin/node_modules/typescript` có tồn tại không; nếu thiếu in gợi ý rõ chạy `npm --prefix cms/admin ci` hoặc truyền `--skip-i18n`, fail-closed khi không truyền `--skip-i18n`)
    11. `["git", "diff", "--check"]`
  - Hỗ trợ `--skip-i18n`, `--json`, `--dry-run`, `--workers`, và `--self-test` (dùng fake subprocess/repo tạm kiểm tra pass + fail).
- **Cập nhật [`AGENTS.md`](../../AGENTS.md) & [`.agents/skills/opendash-elephant/SKILL.md`](../../.agents/skills/opendash-elephant/SKILL.md):**
  - Đổi thứ tự cuối Bước 5: kéo `origin/main` vào `feat/<slug>` **ngay trước** đợt chạy Tầng 1 duy nhất cuối tính năng, để sang Bước 7 nếu `main` chưa có commit mới thì merge luôn **0 lần build/test lại**.
  - Bổ sung lệnh `python3 cms/scripts/check-tier1-fast.py` (giữ các lệnh lẻ trong CI `.github/workflows/governance.yml`), và ghi chú cơ chế shared target tuần tự / `--isolated-target` + truyền `--site` / `OPENDASH_SITE_ROOT` khi chạy binary worktree.

---

## Alternatives Considered

1. **Tách toàn bộ `opendash-server` `241K` LOC sang nhiều workspace crates ngay bây giờ (Gói 2):**
   - *Bị loại khỏi phạm vi đợt này:* Sửa ranh giới phụ thuộc chéo giữa `storage`, `template_sec`, `plugin` và `page` chạm hàng trăm file `.rs` và các bài test `#[cfg(test)]` dùng chung nội bộ `crate::*`. Gói 1 xử lý phần nút thắt lớn nhất (`nextest` + target flags, template SQLite, Argon2id test, `F_FULLFSYNC`, `run-tests.py` routing, worktree cache) với độ rủi ro thấp hơn nhiều, và là nền sạch nếu sau này triển khai tiếp Gói 2.
2. **Dùng chung 1 thư mục `cms/target` với `opendash-cms` (`main`):**
   - *Bị từ chối:* `opendash-cms` đang chạy demo server `main` trên cổng `18766` (`docs/operations/live-main-demo.md`). Chia sẻ `target` với feature worktree sẽ ghi đè binary `cms/target/debug/opendash` của `main` và xung đột khóa Cargo. Dùng `<worktrees_root>/.cargo-target-<agent>` cho các lane tuần tự tách biệt tuyệt đối với `opendash-cms/cms/target`.
3. **Đặt `ARGON2` yếu hoặc `synchronous=OFF` qua Cargo `feature` flag:**
   - *Bị từ chối:* Kích hoạt Cargo `feature` sẽ làm thay đổi compilation fingerprint (`cfg`) giữa binary test và binary thường, buộc Cargo biên dịch lại toàn bộ crate `241K` LOC thêm 1 lần nữa. Dùng `#[cfg(debug_assertions)]` + tham số runtime nội bộ giữ nguyên **100% cùng một build cache** và tự biến mất ở `--release`.

---

## Non-Functional Requirements

- **Security & Release Parity:** Mọi tối ưu test (`OPENDASH_DEBUG_FAST_TEST`, `OPENDASH_TEST_TEMPLATE_DB`) bắt buộc nằm dưới `#[cfg(debug_assertions)]`, từ chối kích hoạt khi `OPENDASH_BIND_ADDR` unspecified / `OPENDASH_PUBLIC_ORIGIN` không phải loopback / `OPENDASH_LIVE_SERVER=1`, và **tự vô hiệu hóa qua `disable_debug_fast_test_for_process()` trong `main.rs::async_main` nếu `runtime_cfg.bind_mode == BindMode::ContainerProxy`**. Binary `--release` trả `const fn debug_fast_test_mode() -> bool { false }` và giữ nguyên 100% `Argon2::default()`, `SqliteSynchronous::Normal`, `File::sync_all()` và `MIGRATOR.run`.
- **Database Integrity & Cross-Process Safety in Tests:** Template SQLite tạo bên trong thư mục `0o700` với `<schema_block_digest>` trong tên tệp, khóa hai tầng (`Mutex` nội bộ + `File::lock()` liên tiến trình), mở qua `sqlite_open_path` với `SqliteJournalMode::Delete`, kiểm chứng `_sqlx_migrations` & `59` core blocks trước khi `close().await`, rồi rename qua Windows sharing-retry helper. Các test kiểm tra nâng cấp DB có sẵn (`symlink_metadata(db_path)` không phải `NotFound`) bỏ qua hoàn toàn cơ chế copy template và luôn thực thi full SQLx migrations.
- **LOC & Standards Compliance:** Tất cả file `.rs` mới (`opendash-embedded-assets/src/lib.rs`, `storage/fast_test_template.rs`) giữ gọn `<= 250` LOC (dưới xa trần `600` LOC của `check-standards.py`); `check-standards.py` quét thêm `opendash-embedded-assets/src/*.rs` và tự kiểm chứng qua `--self-test`.

---

## Detailed Implementation Plan

### Target Files to Create/Modify

| File Path | Action | Reason & Key APIs | Approx. Size |
| --- | --- | --- | --- |
| `cms/crates/opendash-embedded-assets/Cargo.toml` | Create | Micro-crate manifest (`version = "0.1.1"`, `debug-embed`, `rust-embed`) | ~18 LOC |
| `cms/crates/opendash-embedded-assets/build.rs` | Create | Di chuyển compile `../../l10n/vi.po` → `$OUT_DIR/vi.mo` từ `opendash-server` | ~75 LOC |
| `cms/crates/opendash-embedded-assets/src/lib.rs` & `README.md` | Create | `get_admin_asset(&str)` & `embedded_vi_mo()` với ranh giới hàm mờ + tài liệu crate | ~25 / ~20 LOC |
| `cms/crates/opendash-server/build.rs` | Delete | Đã chuyển sang `opendash-embedded-assets/build.rs` | -74 LOC |
| `cms/Cargo.toml` & `cms/Cargo.lock` | Modify | Đăng ký workspace member `crates/opendash-embedded-assets` | Lock sync |
| `cms/crates/opendash-server/Cargo.toml` | Modify | Đổi `rust-embed` sang `opendash-embedded-assets` + feature `debug-embed` | ~50 LOC |
| `cms/crates/opendash-server/src/app.rs` & `cms/crates/opendash-server/src/routes/builder.rs` | Modify | Gỡ `AdminAssets` khỏi `app.rs`, chuyển `routes/builder.rs` sang `opendash_embedded_assets::get_admin_asset` | ~860 / ~575 LOC |
| `cms/crates/opendash-server/src/l10n/{mod.rs,registry.rs,metadata_middleware_benchmark_tests.rs}`, `cms/crates/opendash-server/src/content_render/l10n.rs`, `cms/crates/opendash-server/src/plugin/runtime/store_limits/host_read.rs` | Modify | Thay `EMBEDDED_VI_MO` const thành `embedded_vi_mo()` gọi `opendash_embedded_assets::embedded_vi_mo()` | Nhỏ (1–3 dòng/file) |
| `cms/crates/opendash-server/src/config.rs` & `cms/crates/opendash-server/src/main.rs` | Modify | Thêm `debug_fast_test_mode()` / `_from_env` (`config.rs`) & tự vô hiệu hóa fast mode khi `BindMode::ContainerProxy` (`main.rs`) | ~375 / ~525 LOC |
| `cms/crates/opendash-server/src/auth.rs` | Modify | `hash_password_with_fast_mode` (`m=8,t=1,p=1` khi fast mode) + unit tests | ~530 LOC |
| `cms/crates/opendash-server/src/storage/{mod.rs,fast_test_template.rs,plugin_db/pool.rs}` | Create/Modify | `fast_test_template::try_prepare_db_from_template`, `init_db_with_options`, `SqliteSynchronous::Off` khi fast test + unit tests | ~290 / ~280 LOC |
| `cms/crates/opendash-server/src/package_fs/{fs_ops.rs,mod.rs}` | Modify | `maybe_sync_file`, giữ `File::open` trong `sync_dir`, bỏ `sync_all()` khi `debug_fast_test_mode()` | ~140 / ~460 LOC |
| `cms/crates/opendash-server/tests/ops/{cli_setup_test.rs,backup_restore_e2e.rs}` | Modify | Clear `OPENDASH_TEST_TEMPLATE_DB`/`OPENDASH_DEBUG_FAST_TEST` & tăng poll chờ (`80->160`, `180->300`) | ~450 / ~400 LOC |
| `cms/crates/opendash-server/src/paths_resolve.rs` | Modify | Fail-closed `.cargo-target-*` trong `is_shared_bin_dir` / `default_site_root` (không ghi DB vào cache chung) | ~170 LOC |
| `.gitignore` & `dev.py` | Modify | Bỏ trailing slash `/cms/target` & `/cms/admin/node_modules`; `dev.py` đặt `OPENDASH_LIVE_SERVER=1` & unlink `node_modules` symlink trước `npm ci` | ~80 / ~540 LOC |
| `cms/.config/nextest.toml` | Create | Giới hạn test-group song song (`heavy-ops max-threads = 1`, `plugin-workers max-threads = 2`) | 13 LOC |
| `cms/scripts/run-tests.py` | Modify | Ánh xạ miền đầy đủ + 10 `unit_filters`, giữ security escalations, tích hợp `cargo nextest --no-pager run` (`-j 4`, `test(/.../)`), quản lý dir tạm `0o700`, `TOKIO_WORKER_THREADS=2`, Windows `TEMP`/`TMP` canonical + self-tests | ~1,810 LOC |
| `cms/scripts/worktree.py` | Modify | Shared `.cargo-target-<agent>` cho lane tuần tự + auto-isolate khi agent đang bận, Windows `mklink /J`/fallback, reparse-point & `ENOTEMPTY` safe `remove`, SHA lock check cho `node_modules`, `clean-cache` + unit tests | ~790 LOC |
| `cms/scripts/check-tier1-fast.py` | Create | Script chạy song song nhóm kiểm tra tĩnh Tầng 1 (`sys.executable`, `worktree --self-test`) + `--self-test` | ~225 LOC |
| `cms/scripts/{bump-version.py,check-standards.py}` | Modify | Thêm `opendash-embedded-assets` vào `WORKSPACE_CRATES` & `bump-version` print, `check_loc_limits`/`self_test()`/boundary guard | ~205 / ~1,300 LOC |
| `AGENTS.md`, `.agents/skills/opendash-elephant/SKILL.md`, `README.md`, `cms/README.md`, `cms/crates/opendash-server/README.md`, `cms/scripts/README.md`, `docs/{README,architecture/CMS_ARCHITECTURE}.md` | Modify | Đồng bộ 4 crates, `check-tier1-fast.py`, `worktree.py` cache, quy trình sync `origin/main` trước Tầng 1 ở cuối Bước 5 | Tài liệu |

---

### Slice S01 — Tách Micro-Crate `opendash-embedded-assets` (`AdminAssets` & `vi.mo`)
- **Dependencies:** Không có (tạo nền sạch và cố định sớm `Cargo.lock`).
- **File Ownership:** `cms/Cargo.toml`, `cms/Cargo.lock`, `cms/crates/opendash-embedded-assets/{Cargo.toml,build.rs,src/lib.rs,README.md}`, `cms/crates/opendash-server/{Cargo.toml,build.rs (delete),src/{app.rs,routes/builder.rs,l10n/{mod.rs,registry.rs,metadata_middleware_benchmark_tests.rs},content_render/l10n.rs,plugin/runtime/store_limits/host_read.rs}}`, `cms/scripts/{bump-version.py,check-standards.py}`, `README.md`, `cms/README.md`, `cms/crates/opendash-server/README.md`, `cms/scripts/README.md`, `docs/{README.md,architecture/CMS_ARCHITECTURE.md}`.
- **Acceptance Criteria:**
  1. `opendash-embedded-assets` biên dịch qua `--locked`, đóng gói đầy đủ `cms/admin/dist/` (hỗ trợ forwarded feature `debug-embed = ["rust-embed/debug-embed"]`) và `$OUT_DIR/vi.mo` sau ranh giới hàm `get_admin_asset` / `embedded_vi_mo`.
  2. Chỉnh `cms/l10n/vi.po` trong `dev` hoặc cập nhật `cms/admin/dist/` khi build `--features opendash-server/debug-embed` / `--release` chỉ chạy `build.rs` / macro nhúng trên `opendash-embedded-assets`, giữ `opendash-server` không còn `build.rs` riêng.
  3. `python3 cms/scripts/bump-version.py --self-test` và `python3 cms/scripts/check-standards.py && python3 cms/scripts/check-standards.py --self-test` PASS (bao gồm ranh giới `opendash-embedded-assets`).
- **Rollback:** Gỡ `opendash-embedded-assets` khỏi `cms/Cargo.toml`, khôi phục `cms/crates/opendash-server/build.rs`, `AdminAssets` trong `app.rs`, `EMBEDDED_VI_MO` trong `l10n/mod.rs` và `WORKSPACE_CRATES` trong `bump-version.py`.

---

### Slice S02 — Debug-Only Fast Test Mode (`OPENDASH_DEBUG_FAST_TEST` & Template SQLite DB)
- **Dependencies:** `S01` (`Cargo.lock` ổn định).
- **File Ownership:** `cms/crates/opendash-server/src/{config.rs,main.rs,auth.rs,storage/{mod.rs,fast_test_template.rs,plugin_db/pool.rs},package_fs/{fs_ops.rs,mod.rs}}`, `cms/crates/opendash-server/tests/ops/cli_setup_test.rs`, `dev.py` (`OPENDASH_LIVE_SERVER=1`).
- **Acceptance Criteria:**
  1. `debug_fast_test_mode()` trả `false` tuyệt đối trên build `--release`; trong `debug_assertions`, chỉ trả `true` khi thỏa mãn kiểm env hợp lệ (`debug_fast_test_mode_from_env`) **và** `main.rs::async_main` tự vô hiệu hóa fast mode (`disable_debug_fast_test_for_process()`) nếu `runtime_cfg.bind_mode == BindMode::ContainerProxy`; `dev.py` luôn đặt `OPENDASH_LIVE_SERVER=1`.
  2. Khi `fast=true` (`hash_password_with_fast_mode`): tạo `$argon2id$v=19$m=8,t=1,p=1$...` vẫn verify hợp lệ qua `verify_password`; DB mới dùng `SqliteSynchronous::Off`; `package_fs` giữ `File::open(path)?` trong `sync_dir` và chỉ skip `.sync_all()` trừ `OPENDASH_TEST_FORCE_FSYNC=1`.
  3. `fast_test_template.rs` dùng `<schema_block_digest>`, `Mutex` + `File::lock()`, `SqliteJournalMode::Delete` + `close().await`, `sqlite_open_path`, Windows sharing retry, kiểm tra `_sqlx_migrations` + `59` core blocks, và bỏ qua khi `symlink_metadata(db_path)` không phải `NotFound`.
  4. Unit tests trong `auth.rs` & `storage/mod.rs` kiểm chứng cả chế độ mặc định (`fast=false`, `m=19456`, `PRAGMA synchronous = 1`) lẫn fast mode PASS 100%, và `cli_setup_test` tiếp tục test migration thật khi server khởi động sạch.
- **Rollback:** Xóa `storage/fast_test_template.rs`, hoàn nguyên `config.rs`, `main.rs`, `auth.rs`, `storage/mod.rs`, `plugin_db/pool.rs`, `package_fs/`, `cli_setup_test.rs`, `dev.py`.

---

### Slice S03 — Hoàn thiện Định tuyến `run-tests.py` & `cargo-nextest` Unified Runner
- **Dependencies:** `S01`, `S02` (để `run-tests.py` điều khiển đúng crate mới và `OPENDASH_DEBUG_FAST_TEST` + `OPENDASH_TEST_TEMPLATE_DB`).
- **File Ownership:** `cms/scripts/run-tests.py`, `cms/.config/nextest.toml`, `cms/crates/opendash-server/tests/ops/backup_restore_e2e.rs`.
- **Acceptance Criteria:**
  1. Các file miền trong `routes/{api_v1,mcp_http,seo_*,contact_*}`, `storage/{blueprint,template_queries,plugin_db,customers,package_installations,storage_layout*,restore,l10n_compile_sync}`, `cli*.rs`, `mcp/`, `package_fs/`, `opendash-core/src/{schemas,blueprint,seo,block_schema,media,package_storage,runtime_policies}`, `opendash-embedded-assets/` ánh xạ đúng nhóm miền; mọi file bảo mật/Bearer/OAuth/Auth/MCP dispatcher/`field_schema/` giữ nguyên `escalate_all`; toàn bộ `10` `unit_filters` mới được gán đúng nhóm.
  2. `--runner auto` chọn `cargo nextest run` có truyền `-p`/`--bin`/`--test` đúng target + `-E` filterset chuẩn, hỗ trợ `--workspace --filter`, và fallback sạch sang `cargo test` khi `--runner cargo` hoặc thiếu `nextest`.
  3. Chế độ mặc định (không phải `--release` / `--check` / `--no-fast-test`) tạo thư mục tạm `0o700` đặt `OPENDASH_DEBUG_FAST_TEST=1` + `OPENDASH_TEST_TEMPLATE_DB`, dọn trọn trong `finally:`; chạy `--release` tuyệt đối không đặt hai biến này; Windows `TEMP`/`TMP` được canonicalize tương đương macOS `TMPDIR`.
  4. `python3 cms/scripts/run-tests.py --self-test` PASS 100% phủ đủ đường dẫn mới, `10` `unit_filters`, `nextest` target/filterset, và kiểm env `--release`.
- **Rollback:** Khôi phục `cms/scripts/run-tests.py` về revision trước S03.

---

### Slice S04 — Shared Worktree Target Cache, `.gitignore`, `paths_resolve` & Cleanup (`worktree.py`)
- **Dependencies:** Không phụ thuộc code Rust (`S01`–`S03`), thực hiện sau `S03` trên cùng worktree.
- **File Ownership:** `.gitignore`, `dev.py` (unlink symlink `node_modules` trước `npm ci`), `cms/crates/opendash-server/src/paths_resolve.rs`, `cms/scripts/worktree.py`.
- **Acceptance Criteria:**
  1. `.gitignore` dùng `/cms/target` và `/cms/admin/node_modules` (không trailing slash) nên symlink ở `worktree` bị Git ignore hoàn toàn.
  2. `worktree.py create` liên kết `cms/target -> <worktrees_root>/.cargo-target-<agent>` nếu chưa có worktree active khác của agent đó chiếm dụng (ngược lại tự dùng isolated target kèm cảnh báo); trên Windows xử lý `mklink /J` / fallback an toàn; chỉ share `node_modules` khi `package-lock.json` SHA-256 trùng khớp `main` (và `dev.py` unlink symlink trước `npm ci`).
  3. `paths_resolve.rs` ngăn ghi `database/`/`runtime/` vào `.cargo-target-*` khi chạy nhị phân trực tiếp thiếu `--site`/`OPENDASH_SITE_ROOT`.
  4. `worktree.py remove` nhận diện mọi symlink/reparse point/broken symlink (không dùng `.exists()`), gỡ bằng `os.rmdir`/`unlink` không đi qua junction, dọn rác `.DS_Store`/gitignored an toàn để `--delete-branch` luôn thành công; `worktree.py clean-cache` và `python3 cms/scripts/worktree.py --self-test` PASS 100%.
- **Rollback:** Hoàn nguyên `.gitignore`, `dev.py`, `paths_resolve.rs`, `worktree.py`.

---

### Slice S05 — Parallel Tier-1 Static Runner (`check-tier1-fast.py`) & Sync-Before-Tier-1 Docs
- **Dependencies:** `S01`–`S04` (tham chiếu chính xác 4 workspace crates và cờ/script mới).
- **File Ownership:** `cms/scripts/check-tier1-fast.py`, `AGENTS.md`, `.agents/skills/opendash-elephant/SKILL.md`.
- **Acceptance Criteria:**
  1. `python3 cms/scripts/check-tier1-fast.py` dùng `sys.executable`, chạy song song 11 kiểm tra tĩnh Tầng 1 (bao gồm `worktree.py --self-test`), báo gợi ý rõ nếu thiếu `cms/admin/node_modules/typescript`, hỗ trợ `--skip-i18n`/`--json`/`--dry-run`, và `python3 cms/scripts/check-tier1-fast.py --self-test` PASS.
  2. `AGENTS.md` và `.agents/skills/opendash-elephant/SKILL.md` phản ánh đúng quy trình kéo `origin/main` trước Tầng 1 ở cuối Bước 5, `check-tier1-fast.py`, và lưu ý truyền `--site` / `--isolated-target` trên worktree.
  3. `python3 cms/scripts/check-plans.py && python3 cms/scripts/check-plans.py --self-test` và `python3 .agents/scripts/check-agent-artifacts.py` PASS `0` lỗi.
- **Rollback:** Xóa `cms/scripts/check-tier1-fast.py` và hoàn nguyên `AGENTS.md`, `.agents/skills/opendash-elephant/SKILL.md`.

---

### Verification Plan

1. **Tầng 0 (giữa các Slice trung gian S01..S04 — chỉ kiểm nhanh, không chạy integration suite):**
   - `python3 cms/scripts/run-tests.py --check`
2. **Tầng 1 (một đợt khi code xong toàn bộ S01–S05 trên worktree `feat/build-and-test-speedup`):**
   - Kiểm tra tĩnh song song & self-tests:
     ```bash
     python3 cms/scripts/check-tier1-fast.py
     python3 cms/scripts/check-tier1-fast.py --self-test
     ```
   - Kiểm tra cô lập `opendash-embedded-assets` (`S01`):
     - Chạm tạm `cms/l10n/vi.po` (khôi phục ngay sau test) rồi chạy `cargo check --manifest-path cms/Cargo.toml --locked -p opendash-server` xác nhận `opendash-server` không chạy lại `build.rs` nội bộ.
     - Kiểm build detached embedding với `cargo check --manifest-path cms/Cargo.toml --locked -p opendash-server --features opendash-server/debug-embed` (với `cms/admin/dist/` đã build sẵn).
   - Chạy thử nghiệm thực đo bộ test đã tối ưu trên worktree (ghi nhận rõ thời gian thực chạy):
     ```bash
     python3 cms/scripts/run-tests.py --changed --runner nextest
     python3 cms/scripts/run-tests.py --group ops --runner cargo --filter cli_setup_test
     ```
   - Xác minh không ảnh hưởng hành vi `--release` & kiểm thử migration/durability thật:
     - Chạy `cargo test --manifest-path cms/Cargo.toml --locked --release -p opendash-server --bin opendash auth::tests` & `storage::tests` (kiểm nhận `debug_fast_test_mode() == false` ở `--release`, ngay cả khi thử đặt `OPENDASH_DEBUG_FAST_TEST=1`).
     - Chạy `python3 cms/scripts/run-tests.py --group content --filter acf_migration_0061` và `--group ops --filter restore_failpoints` để chứng minh DB tồn tại sẵn vẫn chạy full migration/restore chuẩn xác dưới fast mode.
   - Rà soát `git diff --check` + 1 lượt `/egm-drift-report` gọn trước Bước 6.
3. **Tầng 2 (theo đợt release):**
   - `python3 cms/scripts/run-tests.py --group all --release` (không bật `OPENDASH_DEBUG_FAST_TEST`, không thêm vào PR thường theo `AGENTS.md`).
