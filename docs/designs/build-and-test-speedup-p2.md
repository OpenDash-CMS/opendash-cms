# Build & Test Pipeline Speedup — Package 2B (`build-and-test-speedup-p2`)

**Status:** Verified
**Author:** Orion / Elephant
**Created:** 2026-12-06
**Last Updated:** 2026-12-06
**Approved By:** Owner
**Approval Evidence:** Owner replied "duyệt" in chat (2026-12-06)
**SQL Migrations:** 0 (`0` net `sqlite_schema` objects)
**New Dependencies:** 0 (pure internal Cargo workspace split over pinned workspace dependencies; release remains 1 single executable `opendash`)
**Target Branch / Worktree:** `feat/build-and-test-speedup-p2` (`../worktrees/orion-build-and-test-speedup-p2`)
**Goldfish Review:** Round 1 & Round 2 completed & resolved (`egm-design`, `egm-codebase-details`, `egm-structural`: `0` remaining Blocker / `0` remaining Major; see report *(lịch sử review trong Git)*)

---

## Overview

Sau khi Gói 1 ([`build-and-test-speedup`](build-and-test-speedup.md), `PR #709`) tách được `AdminAssets`/`vi.mo`, bật `cargo-nextest` + `OPENDASH_DEBUG_FAST_TEST` (`1,135` tests full workspace trong `~716s` ở `-j 4`) và shared `.cargo-target-<agent>`, nút thắt lớn nhất hiện chuyển về **thời gian biên dịch & link lặp lại của monolith `opendash-server` (`934` file / `249,962` LOC trong 1 `[[bin]]` duy nhất)** và **chi phí dựng Starter Theme + FTS5 trong `148` điểm spawn server test**.

Owner đã chọn **Phương án 2B (Gói 2B)** nhằm giải quyết triệt để ở cấp kiến trúc crate biên dịch mà vẫn giữ nguyên **1 binary tĩnh duy nhất ở `--release`**, **`0` SQL migration**, **`0` thư viện ngoài mới** và **không phá vỡ vùng đan chéo `storage ↔ plugin ↔ theme ↔ page`**:

1. **Mở rộng [`opendash-embedded-assets`](../../cms/crates/opendash-embedded-assets/src/lib.rs) & tách `opendash-migrations`:** Cô lập **`77` file SQL** (`0001`..`0080`) trong `sqlx::migrate!("../../migrations")` sang micro-crate `opendash-migrations`, và chuyển **`146` lệnh `include_str!`/`include_bytes!` + `opendash.pot` + helper tra cứu core block JSON** (`59` builtin blocks, `opendash-starter` gồm cả biên dịch `opendash-starter-vi.po` trong `build.rs`, `PUBLIC_TAILWIND_CSS`, `PUBLIC_BLOCKS_JS`, `PUBLIC_TAILWIND_RUNTIME_JS`, `error_codes.json`) sang hàm công khai trong `opendash-embedded-assets` (giữ nguyên đường dẫn file thô trên đĩa để `i18n-inventory.mjs`, `sync_contract_check.py` và E2E không đổi).
2. **Tách crate lá `opendash-template-sec` (`18,365` LOC, `86` unit tests):** Gỡ cạnh gọi ngược duy nhất `document/types.rs#L242` (`storage::settings::valid_content_language` chỉ gọi `opendash_core::id::valid_bcp47_tag`) để tách `template_sec/` + `document/` thành crate thuần domain với đúng **8 workspace deps** (`opendash-core`, `argon2`, `jiff`, `minijinja`, `serde`, `serde_json`, `sha2`, `url`), không phụ thuộc `sqlx`/`axum`/`tokio`/`wasmi`/`reqwest` (giữ `media_video` `1,633` LOC trong `opendash-engine` vì dùng `ApiError` & `MediaAsset`).
3. **Gỡ `22` tham chiếu production + `4` tham chiếu test ngược & tách `opendash-engine` (`~184K` LOC) khỏi `opendash-server` (`[lib]` + `[[bin]]`, `~47.3K` LOC):** Hạ các type/helper dùng chung thuần lõi (`TempUploadStore`, `check_preconditions` + `header_etag_eq`, `MAX_CONTENT_ENTRY_JSON_BYTES`, `global_cron_guard`, `refresh_active_theme_runtime`, `scaffold_root_document`, `AppState`) và helper `wasmi` (`dev_mode`, `PluginPackage::from_{zip,dir}_default_engine`) vào `opendash-engine`; giữ Axum HTTP middleware (`localize_error_response` + `PrelocalizedErrorResponse`, `metadata_response`, `HostOriginRejected`, `FromRef<AppState> for PublicCspPolicy`) tại `opendash-server`; tách **`43` root module** (`39` core non-test + `2` `#[cfg(test)]` `i18n_redirects`/`i18n_revisions` + `1` `media_video` + `1` wrapper hash `builtin_themes`) sang `opendash-engine`; chuyển `opendash-server` sang `[lib]` (`opendash_server` gồm `cli_main.rs`) + `[[bin]] src/main.rs` (`3` dòng gọi `opendash_server::cli_main::run_main()`); bỏ toàn bộ `#[path = "../../src/..."]` trong `tests/`.
4. **Cập nhật bộ cổng tĩnh (`check-standards.py`, `check-i18n-inventory.json`, `loc-baseline.json`, `bump-version.py`):** Quét toàn bộ `7` workspace crates; khóa `100%` `sqlx::query*`/`sqlx::raw_sql` production nằm trong `cms/crates/opendash-engine/src/storage/` (cấm SQL ở `opendash-server`, `opendash-template-sec`, `opendash-migrations`, `opendash-embedded-assets` và tầng non-storage của `opendash-engine`); đồng bộ ratchet `loc-baseline.json`, SHA-256 i18n và `7` crates trong `bump-version.py`.
5. **Pre-seed trọn gói Calendar Starter Site (`themes/` + `26` Starter blocks + FTS5) trong `fast_test_site_template`:** Giữ template DB trần `od-tpl-<digest>.sqlite` ở `fast_test_template.rs` cho unit tests và thêm module `fast_test_site_template.rs::try_bootstrap_fresh_calendar_site(&paths, has_dev_flags)` (`#[cfg(debug_assertions)]`-only) có file xác nhận `.complete` & cờ bỏ qua re-migration (`preflight`/`MIGRATOR`/`initialize_new_layout`/`ensure_default_starter_theme`/FTS5) cho test spawn server mới sạch.
6. **Nâng cấp [`run-tests.py`](../../cms/scripts/run-tests.py) đa crate & loại bỏ build thừa binary unit-test `165 MB`:** Phát lệnh riêng từng crate (`opendash-template-sec --lib`, `opendash-engine --lib`, `opendash-server --lib` thay `--bin opendash`), không build `--lib` khi chỉ sửa `tests/**` hoặc khi truyền cờ tường minh `--no-unit` (tuyệt đối **không** bỏ `--lib` bằng cách đoán `--filter` theo chuỗi module prefix).

---

## The Problem

Đo đạc trực tiếp trên `main@28db42023` (sau Gói 1; worktree nghiên cứu tạo từ `origin/main@ebe6664ac`):

1. **Biên dịch & link nhân đôi `250K` LOC (`332.6s` khi link sau PR #708):**
   - [`cms/crates/opendash-server/Cargo.toml`](../../cms/crates/opendash-server/Cargo.toml) chỉ khai báo `[[bin]]` (`src/main.rs`), không có `[lib]`. Mỗi lượt `run-tests.py --group <nhóm>` buộc Cargo compile & link **2 lần** trên cả `934` file (`249,962` LOC, `530` unit tests): nhị phân thường `opendash` (`152 MB` cho `CARGO_BIN_EXE_opendash`) và nhị phân test `opendash` (`165 MB`), chiếm `11 GB` trong `.cargo-target-orion/debug`.
   - `sccache` (đã bật trong `~/.cargo/config.toml`) không cache `crate-type = bin`, dẫn tới `0%` hit rate cho toàn bộ mã server giữa các worktree mới.
   - `9` file trong `cms/crates/opendash-server/tests/` phải dùng `#[path = "../../src/..."]` — riêng `tests/theme/template_roles_csec.rs` biên dịch lại toàn bộ `16,012` LOC của `template_sec` lần thứ 3.
   - Khi sửa chỉ `tests/<group>/*.rs` hoặc chạy `--filter` cho 1 bài integration test (như `--filter cloud_template_library`), `run-tests.py` vẫn gắn `--bin opendash`, ép link thừa binary test `165 MB`.
2. **Hơn `225` file tài nguyên nhúng tĩnh & SQL migrations nằm giữa monolith:**
   - [`storage/mod.rs#L64`](../../cms/crates/opendash-engine/src/storage/mod.rs#L64) nhúng `sqlx::migrate!("../../migrations")` (**`77` file `.sql`**, `0001`..`0080`); [`storage/page/types.rs`](../../cms/crates/opendash-engine/src/storage/page/types.rs) có `70` `include_str!` (`59` core blocks); [`builtin_themes/mod.rs`](../../cms/crates/opendash-engine/src/builtin_themes.rs) và `starter_components.rs` *(đã bỏ ở `opendash-starter` v2.0.0)* có `75` `include_bytes!`/`include_str!`; [`l10n/error_catalog.rs`](../../cms/crates/opendash-engine/src/l10n/error_catalog.rs) nhúng `error_codes.json`; [`routes/l10n.rs#L237`](../../cms/crates/opendash-server/src/routes/l10n.rs#L237) nhúng `opendash.pot`.
3. **Đồ thị phụ thuộc thực tế (Tarjan SCC) & cơ hội cắt sạch:**
   - `38` module (`241,950` LOC) đang dính trong 1 SCC do các cạnh ngược nhỏ, trong khi:
     - `template_sec` (`16,012` LOC, `63` tests) + `document` (`2,353` LOC, `23` tests) chỉ có **1 cạnh** trỏ vào `storage` ([`document/types.rs#L242`](../../cms/crates/opendash-template-sec/src/document/types.rs#L242)). (Ngược lại `media_video/` `1,633` LOC gọi `ApiError` & `MediaAsset`, nên giữ trong `opendash-engine` là sạch nhất.)
     - Toàn bộ `~184K` LOC tầng Engine chỉ có **đúng `22` tham chiếu production + `4` tham chiếu test** gọi ngược vào `routes/`/`app`/`cli_dev`.
     - Vùng lõi `storage` (`110K` LOC) ↔ `plugin` (`19K` LOC) ↔ `theme` (`4.7K` LOC) ↔ `page` (`13K` LOC) gọi chéo >300 điểm cụ thể, không phù hợp tách bằng trait.
4. **Chi phí Starter Theme + FTS5 ở `148` điểm spawn server:**
   - Trong [`main.rs#L290-L320`](../../cms/crates/opendash-server/src/main.rs#L290-L320), mỗi server test sau khi copy DB từ template Gói 1 vẫn phải chạy lại `initialize_new_layout`, `ensure_default_starter_theme` (validate C-SEC toàn bộ templates + `26` Starter blocks, ghi `74` file Starter lên APFS, insert DB), `migrate_demo_entry_builder_docs_on_startup`, và `ensure_search_index_bootstrapped` (FTS5).

---

## Goals & Non-Goals

### Goals
- Chia workspace thành **7 crates (`opendash-core`, `opendash-embedded-assets`, `opendash-migrations`, `opendash-template-sec`, `opendash-engine`, `opendash-server`, `opendash-plugin-sdk`)** theo đồ thị có hướng không chu trình (DAG), giữ `opendash-server` là `[lib]` + `[[bin]] opendash` mỏng.
- Cắt đáng kể thời gian biên dịch tăng dần khi sửa tầng HTTP/MCP/CLI (`~47.3K` LOC `opendash-server` trên `.rlib` đã cache của `opendash-engine`) và cô lập hoàn toàn thay đổi `.sql` / `builtin_blocks` / `builtin_themes` / `template_sec`.
- Mở khóa `sccache` cho toàn bộ mã thư viện `opendash-engine` & `opendash-template-sec` (`.rlib`), xóa `9` chỗ `#[path = "../../src/..."]`, và tránh build/link thừa binary unit-test `165 MB` khi sửa `tests/**` hoặc chạy `--no-unit`.
- Rút ngắn thời gian khởi động test server tích hợp bằng Pre-Seeded Starter Site Template (`db` + `themes/` + FTS5 + skip re-migration) dưới `#[cfg(debug_assertions)]` (`OPENDASH_DEBUG_FAST_TEST`), `0` thay đổi tới bản `--release` 1 binary.
- Giữ vững mọi bất biến bảo mật, ranh giới `SQL in storage` (cấm SQL ở `opendash-server` và tầng non-storage của `opendash-engine`), `CSRF/Origin` verifier, CI `.github/workflows/release*.yml` và `build.ps1`.

### Non-Goals
- **Không** tách nhỏ vùng đan chéo `storage` ↔ `plugin` ↔ `theme` ↔ `page` hoặc tách `media_video` khỏi `opendash-engine`.
- **Không** viết lại `148` test HTTP sang `Router::oneshot` in-process vì [`plugin/runtime/worker_pool.rs`](../../cms/crates/opendash-engine/src/plugin/runtime/worker_pool.rs#L245) và [`backup.rs`](../../cms/crates/opendash-engine/src/backup.rs#L76) phụ thuộc `std::env::current_exe()` để spawn worker.
- **Không** thêm dependency Cargo/npm mới; **không** tạo SQL migration mới; **không** đổi đầu ra phát hành 1 binary (`-p opendash-server --bin opendash`).
- **Không** tách nhỏ các file legacy đang giữ ngưỡng trong [`loc-baseline.json`](../../cms/scripts/loc-baseline.json).

---

## Critical User Journeys

1. **CUJ-1 (Sửa route HTTP / MCP / CLI chỉ recompile `opendash-server` ~47.3K LOC):**
   - *Given* workspace đã warm cache sau 1 lần build.
   - *When* developer sửa handler trong `cms/crates/opendash-server/src/routes/...` và chạy `python3 cms/scripts/run-tests.py --changed`.
   - *Then* Cargo tái sử dụng hoàn toàn `.rlib` của `opendash-core`, `opendash-embedded-assets`, `opendash-migrations`, `opendash-template-sec` và `opendash-engine` (`0` recompile `184K` LOC engine), chỉ biên dịch `opendash-server` (`[lib]` dùng chung cho `[[bin]]` và `tests/`) và link nhanh test đích.
2. **CUJ-2 (Sửa `.sql` migration, `builtin_blocks`, `builtin_themes` hoặc `template_sec` không kéo theo biên dịch thừa):**
   - *Given* workspace đã build sẵn.
   - *When* developer thêm migration `0081_*.sql` hoặc sửa 1 file trong `builtin_themes/opendash-starter/`, `builtin_blocks/`, `cms/l10n/opendash.pot` hay `opendash-template-sec/src/`.
   - *Then* sửa `.sql` chỉ recompile `opendash-migrations` (`~15` LOC) và link lại binary; sửa block/CSS/Starter/error catalog/`.pot` chỉ recompile `opendash-embedded-assets`; sửa `opendash-template-sec` chỉ chạy lại `86` unit test của crate đó trước khi kiểm tra downstream.
3. **CUJ-3 (Chạy integration test `tests/**`-only hoặc `--no-unit --filter` không build thừa binary unit-test):**
   - *Given* developer chỉ sửa `cms/crates/opendash-server/tests/builder/cloud_template_library.rs` và chạy `run-tests.py --changed`, hoặc chạy `run-tests.py --group builder --no-unit --filter cloud_template_library`.
   - *When* `run-tests.py` dựng lệnh `cargo nextest run`.
   - *Then* lệnh không truyền `--lib`, chỉ build `[[bin]] opendash` (qua `.rlib` dùng chung của `opendash-server`) + binary `--test builder`, không build các binary unit test.
4. **CUJ-4 (Spawn test server nhanh với Pre-Seeded Calendar Site + An toàn `--release` 100%):**
   - *Given* test tích hợp khởi động server mới sạch dưới `run-tests.py` (`OPENDASH_DEBUG_FAST_TEST=1`, không truyền `--dev`/`--dev-theme`/`--dev-plugin`).
   - *When* `cli_main::async_main` chạy bước `fresh_site` trước `storage::init_db`.
   - *Then* `try_bootstrap_fresh_calendar_site` copy nguyên tử cặp `od-site-tpl-<digest16>.sqlite` (đủ `77` migrations + `59` core blocks + Starter `26` blocks + FTS5) & `.themes/` vào `site_root`, bỏ qua toàn bộ re-migration & C-SEC validate lặp lại; trong build `--release` hoặc `BindMode::ContainerProxy`, toàn bộ đường nhánh fast-site bị loại bỏ hoàn toàn.

---

## Technical Plan (Architecture)

### 1. Tổng quan Đồ thị Crate (Workspace DAG `7` Crates)

```text
cms/crates/
├── opendash-core/             # Pure Rust domain types & validators (serde, serde_json, url)
├── opendash-embedded-assets/  # Admin dist, vi.mo, opendash-starter-vi.mo, 59 builtin_blocks, builtin_themes/Starter, error_codes.json, opendash.pot
├── opendash-migrations/       # sqlx::migrate!("../../migrations") behind opaque fn migrator()
├── opendash-template-sec/     # template_sec + document (~18,365 LOC, 86 unit tests; 8 pinned deps, zero sqlx/axum/tokio)
├── opendash-engine/           # [lib] toàn bộ core engine + storage + plugin + theme + page + media* (~184K LOC, ~409 unit tests)
├── opendash-server/           # [lib] + thin [[bin]] opendash: routes/, app*, mcp/, cli* (~47.3K LOC, ~35 unit tests) + 13 integration suites trong tests/
└── opendash-plugin-sdk/       # Guest WASM/JS plugin SDK (độc lập)
```

Lưu ý quan trọng về cache, fingerprint & Cargo `resolver = "3"`:
- Giữ nguyên `[profile.dev]` (`debug = "line-tables-only"`, `[profile.dev.package."*"] opt-level = 2`, `wasmi opt-level = 1`) trong [`cms/Cargo.toml`](../../cms/Cargo.toml).
- Không dùng Cargo `feature` flag bật behavior test giữa `--lib` và `[[bin]]`, đồng thời giữ `[dev-dependencies]` của `opendash-engine` chỉ gồm `wat` và `rustls*` (không kích hoạt feature mới trên `tokio`/`sqlx`/`serde`) để `.rlib` của `opendash-engine` có **cùng 1 compilation fingerprint** xuyên suốt `--lib`, `--test` và `--bin`.

---

### 2. Slice S01 — Cô lập `opendash-migrations` & Mở rộng `opendash-embedded-assets`

- **Tạo micro-crate `cms/crates/opendash-migrations/{Cargo.toml,src/lib.rs,README.md}`:**
  - `Cargo.toml`: `version = "0.1.1"`, `edition = "2024"`, `[dependencies] sqlx = { workspace = true }`.
  - `src/lib.rs`: giữ nguyên đường dẫn `../../migrations` (`77` file `.sql` đánh số `0001`..`0080`):
    ```rust
    static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("../../migrations");

    pub fn migrator() -> &'static sqlx::migrate::Migrator {
        &MIGRATOR
    }
    ```
  - Đăng ký `"crates/opendash-migrations"` vào [`cms/Cargo.toml`](../../cms/Cargo.toml), đồng bộ `cms/Cargo.lock`, thay mọi `crate::storage::MIGRATOR` thành `opendash_migrations::migrator()` (có thể giữ re-export mỏng `pub fn migrator()` ở `storage` nếu cần).

- **Mở rộng `cms/crates/opendash-embedded-assets` (`AdminAssets`, `vi.mo`, `opendash-starter-vi.mo`, `builtin_blocks`, `builtin_themes`, `error_codes.json`, `opendash.pot`):**
  - **Giữ nguyên đường dẫn file dữ liệu thô trên đĩa** (`cms/crates/opendash-server/src/builtin_blocks/**`, `cms/crates/opendash-server/src/builtin_themes/**`, `cms/l10n/error_codes.json`, `cms/l10n/opendash.pot`) để [`i18n-inventory.mjs#L101`](../../cms/scripts/i18n-inventory.mjs#L101), [`sync_contract_check.py#L178`](https://github.com/OpenDash-CMS/opendash-cms/blob/c8d1b21440616cc28432a03db0f7373ccaebb087/.agents/skills/opendash-theme-authoring/scripts/sync_contract_check.py#L178) và `tests/` đọc trực tiếp không thay đổi.
  - **Biên dịch `opendash-starter-vi.po` trong `build.rs`:** Để giữ ràng buộc `opendash-embedded-assets/Cargo.toml` chỉ phụ thuộc `rust-embed` (không thêm `opendash-core` vào `[dependencies]`, đúng theo `check-standards.py#L714`), mở rộng [`cms/crates/opendash-embedded-assets/build.rs`](../../cms/crates/opendash-embedded-assets/build.rs) biên dịch thêm `../opendash-server/src/builtin_themes/opendash-starter/languages/opendash-starter-vi.po` → `$OUT_DIR/opendash-starter-vi.mo` lúc build (kèm `cargo:rerun-if-changed`), sau đó `include_bytes!(concat!(env!("OUT_DIR"), "/opendash-starter-vi.mo"))` vào `builtin_starter_theme_files()`!
  - Chia mã nguồn thành các module gọn `<= 350` LOC trong `cms/crates/opendash-embedded-assets/src/`:
    - `lib.rs`: re-export `get_admin_asset`, `embedded_vi_mo`, `error_codes_json()`, `opendash_pot()`, `public_tailwind_css()`, `public_blocks_js()`, `public_tailwind_runtime_js()`, `builtin_starter_theme_files()`, `embedded_core_block_sources()`, `core_block_json(id: &str) -> Option<&'static str>`, `starter_theme_json() -> &'static str`.
    - `error_catalog.rs`: `error_codes_json()` + `opendash_pot()` (chuyển từ [`l10n/error_catalog.rs#L8`](../../cms/crates/opendash-engine/src/l10n/error_catalog.rs#L8) và [`routes/l10n.rs#L237`](../../cms/crates/opendash-server/src/routes/l10n.rs#L237)).
    - `builtin_blocks.rs`: bảng `59` block (`include_str!("../../opendash-server/src/builtin_blocks/...")`) + `core_block_json(&str)` phục vụ [`storage/page/types.rs#L37`](../../cms/crates/opendash-engine/src/storage/page/types.rs#L37), [`page/blocks_layout.rs#L443`](../../cms/crates/opendash-engine/src/page/blocks_layout.rs#L443) (`"row"`) và [`routes/builder.rs#L280`](../../cms/crates/opendash-server/src/routes/builder.rs#L280) (`"spacer"`).
    - `builtin_themes.rs` & `starter_components.rs`: `PUBLIC_TAILWIND_*`, `PUBLIC_BLOCKS_JS`, `builtin_starter_theme_files()` (`languages/opendash-starter-vi.mo` lấy từ `$OUT_DIR`) và `starter_theme_json()` (cho `sitemap_privacy_ingress_tests.rs#L178`). Thay code nhúng trong `opendash-server/src/builtin_themes/{mod,component_resources}.rs` bằng wrapper SHA-256 mỏng (~`35` LOC) gọi `opendash_embedded_assets`.

---

### 3. Slice S02 — Tách Crate Lá `opendash-template-sec` (`template_sec` + `document`)

- **Cắt cạnh phụ thuộc duy nhất `document -> storage`:**
  - Tại [`cms/crates/opendash-server/src/document/types.rs#L242`](../../cms/crates/opendash-template-sec/src/document/types.rs#L242), thay `crate::storage::settings::valid_content_language(trimmed)` bằng `opendash_core::id::valid_bcp47_tag(trimmed)` (vì [`storage/settings/public_site.rs#L39`](../../cms/crates/opendash-engine/src/storage/settings/public_site.rs#L39) chính xác chỉ bọc hàm này).
- **Tạo crate `cms/crates/opendash-template-sec/{Cargo.toml,src/{lib.rs,template_sec/*,document/*},README.md}`:**
  - Di chuyển `template_sec/` (`52` files, `16,012` LOC, `63` unit tests) và `document/` (`9` files, `2,353` LOC, `23` unit tests) tổng `18,365` LOC / `86` unit tests từ `opendash-server/src/` sang `opendash-template-sec/src/`.
  - Giữ `media_video/` (`1,633` LOC, `2` unit tests) ở `opendash-server/src/` cho tới S03 rồi chuyển vào `opendash-engine`, vì `media_video/probe.rs#L14-17` & `streaming/{mp4_boxes,audio_aac}.rs` dùng `ApiError`/`ApiResult`/`MediaAsset`.
  - `[dependencies]` của `opendash-template-sec/Cargo.toml` chỉ gồm đúng **8 workspace crates đã xác minh từ mã thực tế**: `opendash-core`, `argon2`, `jiff`, `minijinja`, `serde`, `serde_json`, `sha2`, `url` (`template_sec/policy/{trusted_loader.rs#L7,types.rs#L316}` dùng `sha2::{Digest, Sha256}`) — **0** `sqlx`, **0** `tokio`, **0** `axum`, **0** `wasmi`, **0** `reqwest`, **0** `image`/`webp`/`zip`.
  - Cập nhật tất cả tham chiếu trong `cms/crates/opendash-server/src/` dùng `opendash_template_sec::{document, template_sec}`. Xóa file `opendash-server/src/{template_sec,document}/` ngay trong `S02` (chưa đụng `opendash-server/src/lib.rs` vốn tạo ở `S03`).
  - Kiểm tra `template_sec/policy/theme_html_walker.rs` (`419` LOC <= `600`) và mọi file trong crate đều <= `600` LOC.

---

### 4. Slice S03 — Gỡ `22` Production + `4` Test Refs Ngược & Tách `opendash-engine` khỏi `opendash-server` (`[lib]` + `[[bin]]`)

#### 4.1. Gỡ sạch toàn bộ tham chiếu ngược từ Engine sang HTTP/App/CLI (`routes/`, `app*`, `cli*`)

| Nhóm cạnh ngược (đã xác minh trực tiếp) | Giải pháp dứt điểm (giữ nguyên hành vi & encapsulation) |
| --- | --- |
| `TempUploadStore` + `ScopedUploadEntry` (`8` refs ở `hooks/`, `plugin/manager/`, `plugin/runtime/`, `worker_pool.rs` test) | Đưa `TempUploadStore` & `ScopedUploadEntry` thuần từ `routes/extensions/multipart.rs#L13-L60` xuống `opendash-engine::plugin::temp_uploads`, rồi `pub use opendash_engine::plugin::temp_uploads::*;` ở `routes/extensions/multipart.rs`. |
| `check_preconditions` + `header_etag_eq` (`5` refs: `storage/plugin/editor_ops/mutations.rs#L12,325,351,416,441`) | Hạ `check_preconditions` & `header_etag_eq` từ [`routes/themes/file_editor_fs.rs#L268-L333`](../../cms/crates/opendash-server/src/routes/themes/file_editor_fs.rs#L268-L333) (chỉ dùng `axum::http`, `error`, `package_fs::hash_file`) xuống `opendash-engine::package_fs` (hoặc `theme::editor_fs`), `pub(crate) use` lại ở `routes/themes/file_editor_fs.rs`. |
| `MAX_CONTENT_ENTRY_JSON_BYTES` (`4` refs ở `storage/builder/`, `storage/cloud_library/`, `storage/revisions/`) | Hạ hằng số xuống `opendash-engine::storage::entries::limits`, `pub use` lại trong `routes/entries/types.rs` (nơi `routes/api_v1/entries.rs#L40,48` tiếp tục dùng bình thường). |
| `global_cron_guard()` (`1` ref ở `plugin/jobs.rs#L243`) | Hạ `static CRON_GUARD` & `pub fn global_cron_guard()` từ [`routes/plugin/cron.rs#L26-L30`](../../cms/crates/opendash-server/src/routes/plugin/cron.rs#L26-L30) xuống `opendash-engine::plugin::cron`, `pub use` lại ở `routes/plugin/{mod,cron}.rs`. |
| `refresh_active_theme_runtime(state, is_active)` (`1` ref ở `storage/theme/batch_ops.rs#L321`) | Hạ hàm từ [`routes/themes/file_editor.rs#L135-L147`](../../cms/crates/opendash-server/src/routes/themes/file_editor.rs#L135-L147) xuống `opendash-engine::theme::runtime_refresh`, `pub use` lại ở `routes/themes/file_editor.rs`. |
| `scaffold_root_document(family, parts)` (`3` refs ở `storage/theme/editor_ops.rs#L89-L91`) | Hạ hàm tạo chuỗi HTML từ [`cli_dev.rs#L240`](../../cms/crates/opendash-server/src/cli_dev.rs#L240) xuống `opendash-engine::theme::scaffold_root_document`, dùng chung cho `cli_dev.rs`, `mcp/tools.rs` và `storage/theme/editor_ops.rs`. |
| `AppState` + 2 HTTP Middlewares (`i18n.rs#L209-250`, `l10n/metadata_response.rs` + `metadata_middleware_benchmark_tests.rs`, `l10n/metadata_sources.rs#L196`, `routes/redirects/csv.rs#L19,L134`, `plugin/jobs.rs#L238`, `state.rs#L89`) | Đặt `AppState` trong `opendash-engine::state`; chuyển `impl FromRef<AppState> for PublicCspPolicy` từ [`state.rs#L89`](../../cms/crates/opendash-engine/src/state.rs#L89) lên `opendash-server/src/app.rs` (hợp lệ theo orphan rule vì `PublicCspPolicy` thuộc `opendash-server`). **Chuyển 2 Axum middleware (`localize_error_response` + `PrelocalizedErrorResponse` dùng ở `routes/redirects/csv.rs#L19`, và `metadata_response` kèm `metadata_middleware_benchmark_tests.rs`) sang `opendash-server`**, giữ `HostOriginRejected` `pub(crate)` an toàn trong `opendash-server` (tránh spoof marker từ ngoài HTTP), mở công khai `read_bounded_body`, `effective_locale_for_error`, `translate_api_message_with_registry` trong `opendash_engine::i18n`, giữ toàn bộ catalog/projection thuần trong `opendash-engine`, và đổi `l10n/metadata_sources.rs#L196` dùng `opendash_engine::state::AppState`. |
| `strip_os_prefix` (`main.rs#L74` được 3 file `cli_setup/` gọi) | Di chuyển `pub(crate) fn strip_os_prefix` từ `main.rs#L74-L97` vào `cli_setup/mod.rs` trong `opendash-server` `[lib]`, để `main.rs` gọi từ `opendash_server::cli_setup`. |
| `2` HTTP tests dính `#[cfg(test)]` nội bộ (`storage/seo/sitemap_privacy_ingress_tests.rs`, `storage_migration/tests.rs#L404`) | 1) Tách riêng **duy nhất** test HTTP/MCP `http_and_mcp_commits_withdraw_published_translation_before_worker_runs` thành [`tests/site_media_seo/sitemap_privacy_ingress.rs`](../../cms/crates/opendash-server/tests/site_media_seo/sitemap_privacy_ingress.rs) (đăng ký trong `tests/site_media_seo.rs`, dùng public APIs của `opendash-engine` + `opendash_server::app::build_router_with_themes_root`); giữ 3 unit tests thuần storage còn lại trong `opendash-engine/src/storage/seo/sitemap_privacy_ingress_tests.rs`.<br>2) Với `storage_migration/tests.rs#L404`: hạ logic tra cứu DB/disk lõi của `legacy_asset` xuống `opendash-engine::storage::theme` để unit test trong `storage_migration/tests.rs` vẫn kiểm chứng cùng `storage_layout_test_support`, đồng thời bổ sung test HTTP route wrapper tại [`tests/ops/legacy_theme_assets.rs`](../../cms/crates/opendash-server/tests/ops/legacy_theme_assets.rs) (đăng ký trong `tests/ops.rs`). |

#### 4.2. Tách `cms/crates/opendash-engine` & Chuyển `cms/crates/opendash-server` sang `[lib]` + `[[bin]]`

- **Tạo `cms/crates/opendash-engine/{Cargo.toml,src/lib.rs,README.md}`:**
  - Chứa **`43` root module** (`39` core non-test + `2` `#[cfg(test)]` `i18n_redirects`/`i18n_revisions` + `1` `media_video` + `1` wrapper hash `builtin_themes` ~`35` LOC): `activity`, `api_audit`, `auth`, `backup` (+ `backup_artifact_tests`), `backup_archive`, `backup_worker`, `builtin_themes` (wrapper SHA-256 mỏng), `cache`, `cloud_library`, `config`, `contact`, `contact_sheets`, `content_render`, `dev_mode`, `error`, `field_hydrate` (+ `field_hydrate_tests`), `hooks`, `i18n`, `i18n_redirects`, `i18n_revisions`, `l10n`, `media`, `media_lifecycle`, `media_video`, `operations`, `operations_worker_process`, `package`, `package_fs`, `page`, `paths`, `paths_resolve`, `plugin`, `public_context`, `redirects`, `restore`, `secrets`, `seo`, `seo_sitemap_worker`, `smtp`, `state`, `storage`, `storage_migration`, `theme` (cùng `pub use opendash_template_sec::{document, template_sec};`).
  - **Đóng gói chuẩn:** chỉ mở `pub` các API biên giới mà `opendash-server` / integration tests thực sự cần; giữ nguyên `pub(in crate::storage)` cho các helper SQL nội bộ (`capture_active_theme_in_conn`, `save_in_tx`...) và tách helper `wasmi::Engine::default()` cho `opendash_engine::dev_mode` cùng `PluginPackage::from_zip_default_engine` / `from_dir_default_engine` trong `opendash_engine::plugin::package` (phục vụ `routes/themes/package_lifecycle.rs#L279` & `cli_dev.rs#L409`) để `opendash-server` không cần phụ thuộc trực tiếp `wasmi`.
  - **Phân bổ chính xác `[dev-dependencies]` & `[target.*]`:**
    - `opendash-engine/Cargo.toml`: chuyển `[target.'cfg(windows)'.dependencies]` (`windows-sys`) & `[target.'cfg(unix)'.dependencies]` (`libc`) từ `opendash-server/Cargo.toml` sang đây (`operations_worker_process`, `package_fs`, `secrets`, `storage`); `[dev-dependencies]` chứa `wat = { workspace = true }` và `rustls`/`tokio-rustls`/`rustls-pemfile`/`rustls-pki-types` (phục vụ `smtp/smtp_tests.rs#L95-108`).
    - `opendash-server/Cargo.toml`: giữ `[package] name = "opendash-server"`, `[features] debug-embed = ["opendash-embedded-assets/debug-embed"]`, khai báo `[lib] name = "opendash_server" path = "src/lib.rs"` + `[[bin]] name = "opendash" path = "src/main.rs"`, giữ `sha2 = { workspace = true }` trong `[dependencies]` (6 file `routes/` + `14` integration tests dùng trực tiếp `sha2`), `[dev-dependencies]` chỉ giữ `age = { workspace = true }` và `wat = { workspace = true }` (`routes/plugin/tests/declarative_ui_tests.rs` & `tests/**/*.rs`), gỡ `rustls*`, `windows-sys`, `libc`, `wasmi`, `argon2`, `boa_engine`, `lettre`, `minijinja`, `jiff`, `subtle`, `webp` khỏi direct dependencies của `opendash-server`.
- **Chuyển `opendash-server/src/` & cập nhật `tests/`:**
  - `opendash-server/src/lib.rs` (~`23` LOC): khai báo `pub mod app; pub mod app_origin; pub mod app_setup; pub mod cli; pub mod cli_dev; pub mod cli_logs; pub mod cli_main; pub mod cli_setup; pub mod cli_storage; pub mod cli_theme; pub mod error_middleware; pub mod mcp; pub mod metadata_response; pub mod routes;` (gồm 2 HTTP middleware + `PrelocalizedErrorResponse` + `HostOriginRejected`); giữ nguyên cấu trúc route registration tại `app.rs` & `routes/auth_security/mod.rs` để `check-standards.py` quét chính xác.
  - `opendash-server/src/main.rs` (`3` LOC mỏng): gọi `opendash_server::cli_main::run_main()`, trong khi toàn bộ CLI entrypoint/shutdown runtime nằm gọn trong `cli_main.rs` — 0 code trùng lặp giữa `[lib]` và `[[bin]]`.
  - **Sửa tất cả đường dẫn tương đối sau tách crate:**
    - [`page/blocks_layout.rs#L443`](../../cms/crates/opendash-engine/src/page/blocks_layout.rs#L443) dùng `opendash_embedded_assets::core_block_json("row")`;
    - [`theme/tests/tests/suite_02.rs#L8-9`](../../cms/crates/opendash-engine/src/theme/tests/tests/suite_02.rs#L8-9) dùng `Path::new(env!("CARGO_MANIFEST_DIR")).join("../opendash-server/src/builtin_themes/opendash-starter")`;
    - [`tests/ops/writer_barrier.rs#L379-421`](../../cms/crates/opendash-server/tests/ops/writer_barrier.rs#L379-421) đọc 4 file source kiểm chứng (`media/replace.rs`, `contact.rs`, `smtp/service.rs`, `contact_sheets/service.rs`) từ `manifest_dir.join("../opendash-engine/src")`;
    - Xóa toàn bộ `9` `#[path = "../../src/..."]` trong `tests/` (`operations_worker_process.rs`, `plugin/egress.rs`, `public_context.rs`, `template_sec/mod.rs`), thay bằng `use opendash_engine::...` và `use opendash_template_sec::...`.

---

### 5. Slice S04 — Đồng bộ `check-standards.py`, `check-i18n-inventory.json`, `loc-baseline.json`, `bump-version.py` & Tài liệu

- **Cập nhật [`cms/scripts/check-standards.py`](../../cms/scripts/check-standards.py) & `--self-test`:**
  1. Kiểm ranh giới cả **`7` crates**:
     - `opendash-migrations`: chỉ cho phép `sqlx` trong `dependencies`; cấm runtime framework (`axum`/`tokio`/`wasmi`/`reqwest`) trong `src/*.rs`.
     - `opendash-embedded-assets`: giữ kiểm tra chỉ phụ thuộc `rust-embed` và cấm runtime framework.
     - `opendash-template-sec`: cấm `sqlx`, `axum`, `tokio`, `wasmi`, `reqwest` và `std::{fs,net,process}` I/O framework trong `production_source`.
     - `opendash-engine/src/`: **100% câu lệnh `sqlx::query*`/`sqlx::raw_sql` trong production code chỉ được phép đặt trong `cms/crates/opendash-engine/src/storage/`**; di chuyển `test_files` exemptions (`plugin/tests*`, `plugin/review_regressions*`, `hooks/tests/tests.rs`) từ `opendash-server` sang `opendash-engine`.
     - `opendash-server/src/`: **CẤM 100% `sqlx::query*`/`sqlx::raw_sql` trong `production_source`**; giữ nguyên `route_functions()`, `app_imports()`, `mutation_handlers()`, `run_plugin` guard trên `cms/crates/opendash-server/src/{app.rs,routes/}`.
  2. `check_loc_limits(root)` quét cả **6 crate** trong `cms/crates/` (`opendash-core`, `opendash-embedded-assets`, `opendash-migrations`, `opendash-template-sec`, `opendash-engine`, `opendash-server`, cộng `opendash-plugin-sdk` nếu có ngưỡng baseline) + `cms/admin/src`.
  3. Cập nhật `self_test()` với fixture 7 crates đầy đủ (`opendash-engine/src/plugin/mod.rs`, `opendash-engine/src/storage/page.rs`) + negative tests cho mọi ranh giới mới.
- **Đồng bộ [`cms/scripts/loc-baseline.json`](../../cms/scripts/loc-baseline.json):** Cập nhật đường dẫn cho các entry chuyển sang `opendash-engine` / `opendash-template-sec` (`app.rs` & `tests/` giữ nguyên tại `opendash-server`; `theme_html_walker.rs` sang `opendash-template-sec`), đồng thời cập nhật ngưỡng `opendash-plugin-sdk/src/mock.rs` (`840`) theo quyết định đã duyệt.
- **Đồng bộ [`cms/scripts/check-i18n-inventory.json`](../../cms/scripts/check-i18n-inventory.json):** Chạy script chuẩn cập nhật `file`, `producer`, `consumer`, `source` và tính lại `id = SHA-256(JSON.stringify([file, kind, source, ordinal]))[..24]` đúng thuật toán của [`i18n-inventory.mjs#L7`](../../cms/scripts/i18n-inventory.mjs#L7), giữ nguyên `catalogs[1]` trỏ `cms/crates/opendash-server/src/builtin_themes/opendash-starter/languages/*`. Xác minh `node cms/scripts/check-i18n.mjs --strict` = `0` lỗi.
- **Đồng bộ [`cms/scripts/bump-version.py`](../../cms/scripts/bump-version.py) & tài liệu:**
  - Thêm `"opendash-migrations"`, `"opendash-template-sec"`, `"opendash-engine"` vào `WORKSPACE_CRATES` (tổng **`7` workspace crates**) và cập nhật cả danh sách `git add` in ra ở `bump-version.py#L187-190` + `--self-test`.
  - Tạo `README.md` cho `opendash-migrations`, `opendash-template-sec`, `opendash-engine` và cập nhật [`README.md`](../../README.md), [`cms/README.md`](../../cms/README.md), [`cms/crates/opendash-server/README.md`](../../cms/crates/opendash-server/README.md), [`cms/scripts/README.md`](../../cms/scripts/README.md), [`docs/README.md`](../../docs/README.md), [`docs/architecture/CMS_ARCHITECTURE.md`](../../docs/architecture/CMS_ARCHITECTURE.md), [`docs/contracts/CORE_FOUNDATION.md`](../../docs/contracts/CORE_FOUNDATION.md).

---

### 6. Slice S05 — Pre-Seeded Calendar Site + Starter Theme + FTS5 Template (`OPENDASH_DEBUG_FAST_TEST`)

- **Giữ nguyên hoàn toàn template DB trần `od-tpl-<schema_digest>.sqlite`** trong `storage/fast_test_template.rs` cho unit tests (dùng chung helper đường dẫn & tệp tạm `pub(super)`); bổ sung module riêng [`opendash-engine/src/storage/fast_test_site_template.rs`](../../cms/crates/opendash-engine/src/storage/fast_test_site_template.rs) (`<= 600` LOC) với **`try_bootstrap_fresh_calendar_site(paths: &SitePaths, has_dev_flags: bool) -> Result<bool, Box<dyn std::error::Error>>`** (re-export tại `storage::try_bootstrap_fresh_calendar_site`) dưới `#[cfg(debug_assertions)]` (bản `--release` trả `Ok(false)` compile-out):
  1. **Digest & Định danh Cache (`compute_site_template_digest()`):** Hash SHA-256 toàn bộ digest schema/migrations (`compute_template_schema_digest()`, `77` migrations & `59` core blocks) cùng toàn bộ `(rel_path, bytes)` của `builtin_starter_theme_files()` → cặp artefact `od-site-tpl-<digest16>.sqlite` + `od-site-tpl-<digest16>.themes/`, kèm lockfile `od-site-tpl-<digest16>.lock` (`SITE_TEMPLATE_INIT_MUTEX` + `std::fs::File::lock()`).
  2. **Tạo & Kiểm tra An toàn Cache:** Dùng `ensure_private_directory_tree` (cùng quyền `0o700` trên Unix) và `open_lock_file` (khóa độc quyền `File::lock()` khi dựng cache, khóa chia sẻ `File::lock_shared()` suốt lúc xác nhận & copy song song để ngăn xóa cache giữa chừng); khi `verify_site_template() == false` bên trong lock độc quyền, kiểm tra `reject_reparse_or_symlink_entry(&final_themes)?` và xóa dir dở dang trước khi dựng `tmp_db` + `tmp_themes/` (`SqliteJournalMode::Wal` với `max_connections(5)`, `SqliteSynchronous::Off`, chạy `preflight_builtin_key_collisions`, `migrator().run`, `ensure_embedded_core_blocks`, `initialize_new_layout`, `ensure_default_starter_theme`, `migrate_demo_entry_builder_docs_on_startup`, `ensure_search_index_bootstrapped`), đóng pool (`pool.close().await`), rồi gọi `finalize_delete_mode()` trên kết nối đơn (`PRAGMA wal_checkpoint(TRUNCATE)` & `PRAGMA journal_mode = DELETE`) để chuyển hẳn header SQLite về rollback mode và xác nhận `0` sidecar `-wal`/`-shm` trước khi rename & **ghi `.complete` cuối cùng**. `verify_site_template()` kết nối với `journal_mode(Delete)` và chỉ trả `true` khi `.complete` tồn tại, `0` symlink/reparse, `0` `-wal`/`-shm`, và DB khớp `installed_packages` (`opendash-starter`), `theme_active_selection`, `site_storage_layout.format = 2`.
  3. **Điều kiện kích hoạt nghiêm ngặt trong `opendash-server/src/cli_main.rs` (ngay sau `dev_mode::validate_startup_guards`):**
     - `debug_fast_test_mode() == true` (`false` tuyệt đối ở `--release`, `OPENDASH_LIVE_SERVER=1`, `BindMode::ContainerProxy`, hoặc `bind_addr.is_unspecified()`),
     - `OPENDASH_TEST_TEMPLATE_DB` khác rỗng,
     - `fresh_site == true` **VÀ** kiểm tra tường minh `is_not_found(db_path)`, `is_not_found(wal)`, `is_not_found(shm)`,
     - `!has_dev_flags` (không bật `--dev`, `--dev-theme`, `--dev-plugin`),
     - `paths.themes_dir()` chưa tồn tại hoặc là thư mục rỗng hoàn toàn (`reject_reparse_or_symlink_entry`).
  4. **Copy Nguyên tử & Xử lý Thư mục Rỗng trên Windows:**
     - Tạo trước `ensure_private_directory_tree(paths.database_dir())` và `ensure_private_directory_tree(paths.themes_dir())`;
     - Copy cây `od-site-tpl-<digest16>.themes/` vào thư mục staging cùng volume `paths.themes_dir().join(format!(".bootstrap.tmp.{}.{}", pid, seq))` (kiểm tra `reject_reparse_or_symlink_entry` trên từng entry, bỏ qua marker `.complete`), rồi dùng `package_fs::rename` dời thư mục con Starter (`opendash-starter`) vào `paths.themes_dir().join("opendash-starter")` và dọn dir staging (không bao giờ `rename` đè lên `themes_dir` rỗng sẵn trên Windows!), sau đó copy nguyên tử `od-site-tpl-<digest16>.sqlite` → `temp_sibling_path(db_path)` → `package_fs::rename(..., db_path)`.
  5. **Bỏ qua re-migration trùng lặp khi `bootstrapped_site == true`:**
     - Nếu `try_bootstrap_fresh_calendar_site` trả `Ok(true)`, mở pool runtime (`SqliteJournalMode::Wal`, `SqliteSynchronous::Off`, `foreign_keys(true)`, `max_connections(5)`) qua `storage::init_preseeded_db(paths.db_path(), &paths.themes_dir())` (tự gọi `record_db_themes_root`) và ở `cli_main.rs` bỏ qua `initialize_new_layout`, `ensure_default_starter_theme`, `migrate_demo_entry_builder_docs_on_startup`, `ensure_search_index_bootstrapped` (nhưng **vẫn giữ** `media_store.cleanup_staging()`, `ensure_plugins_layout_and_quarantine_stale`, `CatalogRegistry::reload_site_with_active_packages`).
     - Đồng thời trong [`storage/theme/types.rs#L159-L170`](../../cms/crates/opendash-engine/src/storage/theme/types.rs#L159-L170), bổ sung gọi `super::live_cache::note_themes_root_in_conn(&mut conn, themes_root).await` (`let mut conn = db.acquire().await?;`) tại nhánh calendar early-return để `infer_themes_root_from_conn` luôn hoạt động chuẩn xác.

---

### 7. Slice S06 — Nâng cấp `run-tests.py` Đa Crate & Loại Bỏ Build Thừa Binary Unit-Test

- **Cập nhật [`classify_changed_file()`](../../cms/scripts/run-tests.py#L280) trong `cms/scripts/run-tests.py`:**
  - Cập nhật tập `Cargo.toml` escalation (`L278-286`) gồm thêm `opendash-migrations`, `opendash-template-sec`, `opendash-engine`, `opendash-embedded-assets`.
  - Ánh xạ `cms/crates/opendash-embedded-assets/`: `error_catalog.rs`, `builtin_blocks.rs`, `builtin_themes.rs`, `starter_components.rs` → `set(ALL_GROUP_NAMES)`; `admin_assets.rs`/`src/lib.rs` → `{"theme", "builder", "i18n", "ops"}`; `build.rs` → `{"i18n", "ops"}`.
  - Ánh xạ `cms/l10n/` → `{"i18n", "ops"}`; `cms/crates/opendash-migrations/` (`src/`/`Cargo.toml`) → `escalate_all`.
  - Ánh xạ `cms/crates/opendash-template-sec/src/`: `template_sec/` → `{"theme", "builder"}`; `document/` → `{"theme", "builder", "content"}`.
  - Ánh xạ `cms/crates/opendash-engine/src/` & `cms/crates/opendash-server/src/` (~100+ module nguồn + `cloud_library/`), cập nhật `WIRING_ONLY_FILES` (`opendash-engine/src/{lib.rs,storage/mod.rs}`, `opendash-server/src/{lib.rs,main.rs,app.rs,routes/mod.rs}`), và bổ sung các `unit_filters` còn thiếu (`cli_setup::` ở `ops`, `routes::public::` ở `theme`, `routes::public_content::admin_bar::` ở `theme`/`builder`, `app_origin::` ở `ops`/`i18n`/`theme`).
- **Tách thực thi đa crate & tránh build thừa `--lib` an toàn tuyệt đối (không heuristic `--filter`):**
  1. Gắn mỗi unit prefix vào crate sở hữu (`template_sec::`/`document::` → `opendash-template-sec`; `routes::`/`app*`/`cli*`/`mcp::` cùng 2 middleware đã tách `metadata_response::`/`error_middleware::` → `opendash-server`; phần dịch/l10n/storage/engine còn lại → `opendash-engine`), phát lệnh **tách riêng từng `-p <crate> --lib`** (hoặc gộp lọc chuẩn trên `binary(=opendash_engine)` / `binary(=opendash_template_sec)` / `binary(=opendash_server)`) và **tách riêng `-p opendash-server --test <stem>`** (tuyệt đối không gộp `-p opendash-engine` với `--test <stem>`).
  2. Chỉ bỏ qua unit test binaries (`--lib`, `opendash-core`, `opendash-plugin-sdk`) trong 2 trường hợp xác định 100%:
     - **`tests/**`-only diff:** `build_plan_from_files` phát hiện toàn bộ file thay đổi là integration test (`cms/crates/opendash-server/tests/...` ngoài `tests/support/*`) → tạo `SelectionPlan` với `run_core=False, run_plugin_sdk=False, unit_filters=()`, chỉ build & chạy `--test <stem>`;
     - **Cờ tường minh `--no-unit`:** developer truyền `--no-unit` khi muốn lặp nhanh 1 integration test (ví dụ `run-tests.py --group builder --no-unit --filter cloud_template_library`).
     *(Khi chạy bình thường không truyền `--no-unit` trên source diff, luôn giữ `--lib` để không bao giờ bỏ sót unit test!)*
  3. Cập nhật & mở rộng `RunTestsSelfTest` phủ đủ đa crate routing, `Cargo.toml` / `WIRING_ONLY_FILES`, tách lệnh `--lib` vs `--test`, `tests/**`-only diff và `--no-unit`.

---

## Alternatives Considered

1. **Dừng ở Gói 2A (không tách `opendash-server` HTTP khỏi `opendash-engine`):**
   - *Không chọn theo chỉ đạo Owner:* Gói 2A không giải quyết việc recompile `184K` LOC engine mỗi lần sửa routes/MCP/CLI (`~47.3K` LOC).
2. **Tách `storage/`, `plugin/`, `theme/`, `page/` hoặc `media_video/` khỏi `opendash-engine`:**
   - *Bị từ chối:* `storage ↔ theme ↔ plugin ↔ page` có >300 cạnh trực tiếp, còn `media_video` gắn chặt `ApiError` & `MediaAsset`; giữ chúng trong `opendash-engine` giữ độ an toàn kiểu cao mà vẫn cho DAG 7 crates sạch tuyệt đối.
3. **Chuyển `148` test HTTP sang in-process `Router::oneshot`:**
   - *Bị từ chối:* Phá vỡ kiểm thử spawn process thật qua `std::env::current_exe()` (`--plugin-worker`, `--operations-worker`, `cli_setup_test`, `ops/`). Pre-seeded Starter Site ở `S05` giữ nguyên 100% tính chân thực.

---

## Non-Functional Requirements

- **1 Single Binary & Release Zero-Overhead:** `cargo build --release --locked --manifest-path cms/Cargo.toml -p opendash-server --bin opendash` xuất ra duy nhất 1 executable; `debug_fast_test_mode()` = `const false`; `try_bootstrap_fresh_calendar_site` biến mất hoàn toàn ở `--release`.
- **Enforceable SQL & Security Boundaries:** `check-standards.py` bắt buộc `100%` `sqlx::query*`/`sqlx::raw_sql` production nằm trong `cms/crates/opendash-engine/src/storage/`, cấm SQL trong `opendash-server`, `opendash-template-sec`, `opendash-migrations`, `opendash-embedded-assets` và non-storage `opendash-engine`; giữ nguyên `CSRF`/`Origin`/`HostOriginRejected` guards.
- **Site Template Safety (`S05`):** Bỏ qua hoàn toàn khi `symlink_metadata(db_path)` / `-wal` / `-shm` khác `NotFound`, `themes_dir` không rỗng, `--dev`/`--dev-theme`/`--dev-plugin` được bật, `BindMode::ContainerProxy` / `bind_addr.is_unspecified()`, hoặc `OPENDASH_LIVE_SERVER=1`. Khóa liên tiến trình (`File::lock()`), kiểm symlink từng file/thư mục copy, witness `.complete`.
- **File LOC & Tool Parity:** Mọi file `.rs` mới trong 7 crates `<= 600` LOC; `check-i18n.mjs --strict`, `bump-version.py --self-test` và `sync_contract_check.py` PASS `0` lỗi.

---

## Detailed Implementation Plan

### Target Files to Create/Modify

| File Path | Action | Reason & Key APIs | Approx. Size |
| --- | --- | --- | --- |
| `cms/crates/opendash-migrations/{Cargo.toml,src/lib.rs,README.md}` | Create | Micro-crate giữ `sqlx::migrate!("../../migrations")` (`77` SQL files `0001`..`0080`, `pub fn migrator()`) | ~15 / ~15 LOC |
| `cms/crates/opendash-embedded-assets/{Cargo.toml,build.rs,src/{lib,error_catalog,builtin_blocks,builtin_themes,starter_components}.rs}` | Modify/Create | Build `opendash-starter-vi.mo` trong `build.rs` (chỉ giữ `rust-embed` dep), hàm công khai cho `error_codes.json`, `opendash.pot`, `59` `builtin_blocks`, `PUBLIC_*`, `builtin_starter_theme_files`, `starter_theme_json` | ~15–330 LOC/file |
| `cms/crates/opendash-template-sec/{Cargo.toml,src/{lib.rs,template_sec/*,document/*},README.md}` | Create/Move | Tách `template_sec` + `document` (`18,365` LOC, `86` tests, 8 pinned deps); `document/types.rs#L242` dùng `opendash_core::id::valid_bcp47_tag` | ~18,365 LOC (moved) |
| `cms/crates/opendash-engine/{Cargo.toml,src/{lib.rs,state.rs,plugin/temp_uploads.rs,plugin/cron.rs,builtin_themes.rs,storage/*,plugin/*,theme/*,page/*,media_video/*,...},README.md}` | Create/Move | Tách `43` root module (`39` core + `2` `#[cfg(test)]` + `media_video` + wrapper `builtin_themes`, `~184K` LOC, `~409` tests), hạ `check_preconditions`, `TempUploadStore`, `MAX_CONTENT_ENTRY_JSON_BYTES`, `global_cron_guard`, `refresh_active_theme_runtime`, `scaffold_root_document`, helper `wasmi`, `wat`+`rustls*` dev-deps & `windows-sys`/`libc`, `S05` `try_bootstrap_fresh_calendar_site` + `note_themes_root_in_conn` | ~184K LOC (moved) |
| `cms/crates/opendash-server/{Cargo.toml,src/{lib.rs,main.rs,app.rs,app_origin.rs,app_setup.rs,mcp/*,cli*,routes/*},tests/**}` | Modify | `[lib]` + thin `[[bin]] opendash` (`routes/`, `app*`, `mcp/`, `cli*`, 2 HTTP middleware ~`47.3K` LOC, `~35` unit tests); giữ `builtin_blocks/**` & `builtin_themes/**` file thô trên đĩa; cập nhật `suite_02.rs`/`writer_barrier.rs`, tách HTTP test `sitemap_privacy_ingress` & `legacy_asset` sang `tests/` & xóa `9` `#[path = "..."]` | ~47.3K LOC (retained) |
| `cms/Cargo.toml` & `cms/Cargo.lock` | Modify | Đăng ký `crates/opendash-migrations`, `crates/opendash-template-sec`, `crates/opendash-engine` | Lock sync |
| `cms/scripts/check-standards.py` | Modify | Quét `7` crates, cấm SQL ngoài `opendash-engine/src/storage/`, dời `test_files` & `self_test()` sang `opendash-engine`, kiểm `opendash-template-sec` & `opendash-migrations` | ~1,450 LOC |
| `cms/scripts/{loc-baseline.json,check-i18n-inventory.json,bump-version.py}` | Modify | Đồng bộ path/SHA-256 i18n (`file`/`producer`/`consumer`/`source`/`id`), ratchet LOC, và `WORKSPACE_CRATES` (`7` crates) + `git add` list | Script configs |
| `cms/scripts/run-tests.py` | Modify | Mapping 7 crates + `cms/l10n/` + `unit_filters` mới + `WIRING_ONLY_FILES`, tách `--lib` theo crate, hỗ trợ `--no-unit` & `tests/**`-only + `RunTestsSelfTest` | ~2,100 LOC |
| `README.md`, `cms/README.md`, `cms/crates/opendash-server/README.md`, `cms/scripts/README.md`, `docs/{README,architecture/CMS_ARCHITECTURE,contracts/CORE_FOUNDATION}.md` | Modify | Đồng bộ sơ đồ 7 workspace crates, đường dẫn `opendash-engine/src/storage/`, và lệnh kiểm chứng mới | Tài liệu |

---

### Slice S01 — Cô lập `opendash-migrations` & Mở rộng `opendash-embedded-assets`
- **Dependencies:** Không có (tạo nền crate lá đầu tiên và khóa `Cargo.lock`).
- **File Ownership:** `cms/Cargo.toml`, `cms/Cargo.lock`, `cms/crates/opendash-migrations/{Cargo.toml,src/lib.rs,README.md}`, `cms/crates/opendash-embedded-assets/{Cargo.toml,build.rs,src/{lib,error_catalog,builtin_blocks,builtin_themes,starter_components}.rs}`, `cms/crates/opendash-server/{Cargo.toml,src/{builtin_themes/mod.rs,builtin_themes/component_resources.rs,l10n/error_catalog.rs,routes/l10n.rs,routes/builder.rs,page/blocks_layout.rs,storage/mod.rs,storage/fast_test_template.rs,storage/page/types.rs,storage_migration/,cli_setup/}}`.
- **Acceptance Criteria:**
  1. `opendash-migrations` biên dịch sạch chỉ phụ thuộc `sqlx` và `opendash_migrations::migrator()` trả đúng `77` migrations (`0001`..`0080`).
  2. Toàn bộ `146` `include_str!`/`include_bytes!` từ `builtin_blocks/`, `builtin_themes/`, `error_codes.json` cùng `opendash.pot` đi qua `opendash-embedded-assets`, `opendash-starter-vi.po` được compile sang `$OUT_DIR/opendash-starter-vi.mo` trong `build.rs` (giữ nguyên `rust-embed` là dependency duy nhất của `opendash-embedded-assets` và giữ nguyên file thô trên đĩa để `sync_contract_check.py` & `check-i18n.mjs --strict` PASS `0` drift).
  3. Mọi file `.rs` trong `opendash-embedded-assets/src/` `<= 600` LOC; `run-tests.py --check` PASS.
- **Rollback:** Gỡ `crates/opendash-migrations` khỏi workspace, khôi phục `MIGRATOR` trong `storage/mod.rs`, `build.rs` cũ trong `opendash-embedded-assets` và `include_*` trong `builtin_themes/`, `storage/page/types.rs`, `l10n/error_catalog.rs`, `routes/{l10n,builder}.rs`, `page/blocks_layout.rs`.

---

### Slice S02 — Tách Crate Lá `opendash-template-sec` (`template_sec` + `document`)
- **Dependencies:** `S01` (`Cargo.lock` ổn định).
- **File Ownership:** `cms/Cargo.toml`, `cms/Cargo.lock`, `cms/crates/opendash-template-sec/{Cargo.toml,src/{lib.rs,template_sec/*,document/*},README.md}`, `cms/crates/opendash-server/{Cargo.toml,src/{template_sec/** (moved),document/** (moved),main.rs,app.rs,content_render/**,page/**,theme/**,plugin/**,hooks/**,storage/**,routes/**,tests/{theme/template_roles_csec.rs,theme/public_context.rs}}}` (cập nhật imports sang `opendash_template_sec::*`).
- **Acceptance Criteria:**
  1. [`document/types.rs#L242`](../../cms/crates/opendash-template-sec/src/document/types.rs#L242) dùng trực tiếp `opendash_core::id::valid_bcp47_tag`, hoàn toàn không nhập `storage`.
  2. `opendash-template-sec/Cargo.toml` chỉ phụ thuộc `opendash-core`, `argon2`, `jiff`, `minijinja`, `serde`, `serde_json`, `sha2`, `url` (`0` `sqlx`/`tokio`/`axum`/`wasmi`/`reqwest`/`image`/`webp`/`zip`) và `cargo test --manifest-path cms/Cargo.toml -p opendash-template-sec --lib` PASS toàn bộ `86` unit tests.
  3. `run-tests.py --check` PASS không còn bất kỳ vòng phụ thuộc nào giữa `template_sec`/`document` và server.
- **Rollback:** Di chuyển `template_sec/`, `document/` về `opendash-server/src/` và xóa `crates/opendash-template-sec`.

---

### Slice S03 — Gỡ `22` Production + `4` Test Refs Ngược & Tách `opendash-engine` khỏi `opendash-server` (`[lib]` + `[[bin]]`)
- **Dependencies:** `S01`, `S02` (để `opendash-engine` dùng trực tiếp `opendash-embedded-assets`, `opendash-migrations`, `opendash-template-sec`).
- **File Ownership:** `cms/Cargo.toml`, `cms/Cargo.lock`, `cms/crates/opendash-engine/{Cargo.toml,src/**,README.md}`, `cms/crates/opendash-server/{Cargo.toml,src/{lib.rs,main.rs,app.rs,app_origin.rs,app_setup.rs,error_middleware.rs,metadata_response.rs,mcp/*,cli*,routes/*},src/<moved engine modules> (delete code; retain raw builtin_blocks/** & builtin_themes/**),tests/**}`.
- **Acceptance Criteria:**
  1. Gỡ sạch `22` prod refs (`check_preconditions` + `TempUploadStore` + `MAX_CONTENT_ENTRY_JSON_BYTES` + `global_cron_guard` + `refresh_active_theme_runtime` + `scaffold_root_document` + `AppState` + `FromRef<AppState> for PublicCspPolicy` + di chuyển `localize_error_response`/`PrelocalizedErrorResponse` + `metadata_response`/`metadata_middleware_benchmark_tests.rs` & `HostOriginRejected` sang `opendash-server` + mở helper `i18n` + `strip_os_prefix` sang `cli_setup/mod.rs` + `wasmi` helper ở `dev_mode` & `PluginPackage::from_{zip,dir}_default_engine`) và tách sạch HTTP test khỏi `sitemap_privacy_ingress_tests.rs` / `legacy_asset` sang `tests/{site_media_seo,ops}/`.
  2. `opendash-engine` biên dịch thành `[lib]` (`~184K` LOC) độc lập không phụ thuộc `routes/`/`app*`/`cli*`, có `[dev-dependencies]` chuẩn (`wat`, `rustls*`) & `[target.*]` (`windows-sys`, `libc`); `opendash-server` biên dịch thành `[lib]` + `[[bin]] opendash` (`~47.3K` LOC, giữ `sha2` trực tiếp và bỏ `wasmi`/`rustls*`/`windows-sys`/`libc`).
  3. `cms/crates/opendash-server/tests/` xóa toàn bộ `9` `#[path = "../../src/..."]`, cập nhật `suite_02.rs` & `writer_barrier.rs`, và `cargo check --workspace --all-targets` PASS.
- **Rollback:** Gộp các module `opendash-engine` lại vào `opendash-server/src/`, khôi phục `[[bin]]` thuần và `#[path = "../../src/..."]`.

---

### Slice S04 — Đồng bộ `check-standards.py`, `check-i18n-inventory.json`, `loc-baseline.json`, `bump-version.py` & Tài liệu
- **Dependencies:** `S03` (cấu trúc `7` crate cố định).
- **File Ownership:** `cms/scripts/{check-standards.py,loc-baseline.json,check-i18n-inventory.json,bump-version.py,README.md}`, `README.md`, `cms/README.md`, `cms/crates/opendash-server/README.md`, `docs/{README,architecture/CMS_ARCHITECTURE,contracts/CORE_FOUNDATION}.md`.
- **Acceptance Criteria:**
  1. `python3 cms/scripts/check-standards.py && python3 cms/scripts/check-standards.py --self-test` PASS 100% (bao gồm quét `7` crates trong `check_loc_limits`, test negative cho SQL ngoài `opendash-engine/src/storage/`, SQL trong `opendash-server`, `opendash-template-sec` dùng `sqlx`/`axum`, và `opendash-migrations` thêm dep ngoài `sqlx`).
  2. `node cms/scripts/check-i18n.mjs --strict`, `python3 cms/scripts/bump-version.py --self-test` (`7` workspace crates), `python3 cms/scripts/check-plans.py`, và `python3 .agents/skills/opendash-theme-authoring/scripts/sync_contract_check.py` PASS `0` lỗi.
- **Rollback:** Hoàn nguyên bộ kiểm tra, baseline/inventory và tài liệu về trạng thái trước `S04`.

---

### Slice S05 — Pre-Seeded Calendar Site + Starter Theme + FTS5 Template (`OPENDASH_DEBUG_FAST_TEST`)
- **Dependencies:** `S03`, `S04`.
- **File Ownership:** `cms/crates/opendash-engine/src/storage/{fast_test_template.rs,theme/types.rs,mod.rs}`, `cms/crates/opendash-server/src/main.rs`.
- **Acceptance Criteria:**
  1. Trong `debug_assertions` khi `debug_fast_test_mode() && OPENDASH_TEST_TEMPLATE_DB.is_some() && fresh_site && !has_dev_flags` (không `--dev`/`--dev-theme`/`--dev-plugin`), `db_path`/`-wal`/`-shm` không tồn tại và `themes_dir` rỗng/chưa có, `try_bootstrap_fresh_calendar_site` copy nguyên tử cặp `od-site-tpl-<digest16>.sqlite` + `od-site-tpl-<digest16>.themes/` (dùng staging trong `themes_dir` + `package_fs::rename` `opendash-starter` để tương thích Windows; khóa `File::lock()` & witness `.complete`), rồi mở `init_preseeded_db` bỏ qua `preflight`/`MIGRATOR`/`initialize_new_layout`/`ensure_default_starter_theme`/FTS5 trùng lặp.
  2. `storage/theme/types.rs#L159` gọi `note_themes_root_in_conn(&mut conn, themes_root)` ngay cả ở nhánh calendar early-return để `live_cache` nhận diện đúng `themes_root`.
  3. Các bài `--dev`/`--dev-theme`/`--dev-plugin`, `cli_setup_test`, `storage_migration` unit tests, và bản build `--release` (nơi `try_bootstrap_fresh_calendar_site` biến mất hoàn toàn) đều PASS 100%.
- **Rollback:** Xóa lời gọi `try_bootstrap_fresh_calendar_site` & `init_preseeded_db` để dùng lại template DB trần Gói 1.

---

### Slice S06 — Nâng cấp `run-tests.py` Đa Crate & Loại Bỏ Build Thừa Binary Unit-Test
- **Dependencies:** `S03`, `S04` (tên crate & đường dẫn module cố định).
- **File Ownership:** `cms/scripts/run-tests.py`.
- **Acceptance Criteria:**
  1. `classify_changed_file()` ánh xạ chuẩn mọi đường dẫn `opendash-migrations/`, `opendash-embedded-assets/`, `opendash-template-sec/`, `opendash-engine/`, `opendash-server/`, `cms/l10n/`, cập nhật `Cargo.toml` escalation & `WIRING_ONLY_FILES`, và bổ sung `cli_setup::`, `routes::public::`, `routes::public_content::admin_bar::`, `app_origin::` vào `unit_filters`.
  2. `build_nextest_commands()` & `build_cargo_commands()` phát lệnh riêng theo từng crate (`opendash-template-sec --lib`, `opendash-engine --lib`, `opendash-server --lib`, `opendash-server --test <stem>`), bỏ hẳn `--bin opendash` unit-test binary, và chỉ bỏ qua `--lib` khi diff chỉ sửa `tests/**` (ngoài `tests/support/*`) hoặc khi truyền `--no-unit`.
  3. `python3 cms/scripts/run-tests.py --self-test` PASS 100% phủ đủ multi-crate routing, security escalation, tách `--lib`/`--test`, `tests/**`-only skip và `--no-unit`.
- **Rollback:** Khôi phục `cms/scripts/run-tests.py` về revision trước `S06`.

---

### Verification Plan

1. **Tầng 0 (giữa các Slice trung gian `S01`..`S05` — chỉ kiểm biên dịch nhanh):**
   - `python3 cms/scripts/run-tests.py --check` (hoặc `cargo check --manifest-path cms/Cargo.toml --workspace --all-targets` sau `S03`)
   - `cargo test --manifest-path cms/Cargo.toml --locked -p opendash-template-sec --lib` (tại `S02`)
2. **Tầng 1 (một đợt khi code xong `S01`–`S06` và sync `origin/main` cuối Bước 5):**
   - Kiểm tra tĩnh song song & contract skills:
     ```bash
     python3 cms/scripts/check-tier1-fast.py
     python3 cms/scripts/check-tier1-fast.py --self-test
     python3 .agents/skills/opendash-theme-authoring/scripts/sync_contract_check.py
     ```
   - Kiểm chứng **cô lập biên dịch 7 crates** (thao tác xong hoàn nguyên sạch `touch`/revert):
     - Sửa tạm comment 1 dòng trong `cms/crates/opendash-server/src/routes/health.rs` -> chạy `cargo check --manifest-path cms/Cargo.toml --locked -p opendash-server`: xác nhận Cargo **không** recompile `opendash-core`, `opendash-embedded-assets`, `opendash-migrations`, `opendash-template-sec`, `opendash-engine` (`0` rebuild `184K` LOC engine).
     - Chạm tạm `cms/migrations/0001_builder_slice.sql` và `cms/crates/opendash-server/src/builtin_themes/opendash-tailwind.css` -> xác nhận chỉ `opendash-migrations` / `opendash-embedded-assets` recompile cục bộ trước bước link.
   - Kiểm chứng thực thi test đầy đủ & filtered (đo thời gian thực tế so với mốc Gói 1 `716.4s` / `1,135` tests):
     ```bash
     TMPDIR=/private/tmp python3 cms/scripts/run-tests.py --changed --runner nextest
     TMPDIR=/private/tmp python3 cms/scripts/run-tests.py --group builder --no-unit --runner nextest --filter cloud_template_library
     TMPDIR=/private/tmp python3 cms/scripts/run-tests.py --group ops --runner cargo --filter cli_setup_test
     ```
   - Kiểm chứng **1 binary phát hành & an toàn `--release`**:
     ```bash
     cargo build --manifest-path cms/Cargo.toml --locked --release -p opendash-server --bin opendash
     TMPDIR=/private/tmp OPENDASH_DEBUG_FAST_TEST=1 cargo test --manifest-path cms/Cargo.toml --locked --release -p opendash-engine --lib fast_test_mode_guards_against_live_or_public_bindings
     TMPDIR=/private/tmp OPENDASH_DEBUG_FAST_TEST=1 cargo test --manifest-path cms/Cargo.toml --locked --release -p opendash-engine --lib init_db_default_mode_preserves_normal_sync_and_migrations
     TMPDIR=/private/tmp OPENDASH_DEBUG_FAST_TEST=1 cargo test --manifest-path cms/Cargo.toml --locked --release -p opendash-engine --lib release_builds_permanently_disable_fast_test_mode
     TMPDIR=/private/tmp OPENDASH_DEBUG_FAST_TEST=1 cargo test --manifest-path cms/Cargo.toml --locked --release -p opendash-engine --lib release_builds_ignore_fast_test_template_env
     ```
   - Rà soát `git diff --check` + 1 lượt `/egm-drift-report` gọn trước Bước 6.
3. **Tầng 2 (theo đợt release):**
   - `python3 cms/scripts/run-tests.py --group all --release` (giữ lịch theo đợt release theo `AGENTS.md`).
