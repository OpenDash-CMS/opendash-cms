# Đợt Kiểm chứng Tầng 2 (`--release`) chuẩn bị phát hành `v0.5.0` (2026-12-16)

- **Phiên bản phát hành chuẩn bị:** `0.5.0` (`v0.5.0` đồng bộ trên cả `7` crates `opendash-*` và [`cms/Cargo.lock`](../../cms/Cargo.lock) qua [`bump-version.py`](../../cms/scripts/bump-version.py))
- **Commit nền (`main`):** `56469676` (kèm hygiene checkpoint `e31ba910`, phục hồi [`theme-demo-distribution.md`](../designs/theme-demo-distribution.md) (`Approved`, D04–D06 deferred) & [`theme-demo-package.md`](theme-demo-package.md), sửa `TRASHED_ENTRY_PREDICATE` trong [`active_entry_predicate.rs`](../../cms/crates/opendash-engine/src/storage/entry_lifecycle/types/active_entry_predicate.rs), cập nhật URL `/product/sample-cup` trong [`dynamic_data_binding_e2e.py`](../../cms/scripts/e2e/studio/dynamic_data_binding_e2e.py) khớp commit `32197935` và chuẩn bị phát hành trên worktree cô lập `../worktrees/orion-release-v0-5-0`, nhánh `chore/release-v0-5-0`)
- **Môi trường kiểm chứng:** `macOS 15.8.2` (`Darwin x86_64`), `rustc 1.99.1 (58cf8f9c3 2026-10-13)`, `cargo-nextest 0.9.152 (26ebeda79 2026-11-13)`, `Node.js v24.22.3` (`npm 11.19.1`, Vite `v6.4.6`), Chrome `159.0.8154.60` (Playwright `.venv-e2e`), `SQLite 3.51.3`, `TMPDIR=/private/tmp`, Cargo `--locked --release`.
- **Kết quả chung:** **`PASS`** — đủ điều kiện nâng trạng thái **`Verified`** cho toàn bộ **`36` đặc tả `Implemented`** còn lại trên [`SITEMAP.md`](../designs/SITEMAP.md) (giữ nguyên `Draft` cho [`opendash-commerce-master-plan.md`](../designs/opendash-commerce-master-plan.md), [`theme-development-master-plan.md`](../designs/theme-development-master-plan.md) và `Approved` cho [`theme-demo-distribution.md`](../designs/theme-demo-distribution.md) theo quyết định của Owner), tiến hành merge Release PR và gắn tag phát hành `v0.5.0`.

---

## 1. Admin Build, JS Unit Tests, Schema Contracts, Packaging & Governance Gates

| Lệnh kiểm tra | Phạm vi | Kết quả | Chứng cứ quan sát |
| --- | --- | --- | --- |
| `cargo check --locked --workspace --all-targets` & `cargo build --release` | Toàn workspace Rust (debug tests + release binary) | **PASS** | **`0` lỗi, `0` cảnh báo compiler** từ toàn bộ workspace crates `opendash-*` sau lượt dọn hygiene & release lints |
| `npm --prefix cms/admin run typecheck && npm --prefix cms/admin run build` | TypeScript strict + Vite bundle `cms/admin/dist/` | **PASS** | `529 modules transformed.`, built in `6.85s` (`dist/index.html` `0.46 kB`, `index-DKmB_VXt.css` `142.77 kB`, `HubPublisherPage-heC3tfrg.js` `21.93 kB`, `tinyMceBundle-T71Tw502.js` `1,586.23 kB`, `index-lZH2T3pU.js` `2,115.00 kB`) |
| `npm --prefix cms/admin test` | Toàn bộ `26` file [`test-*.mjs`](../../cms/admin/package.json) Admin UI (gồm [`test-studio-lifecycle.mjs`](../../cms/admin/scripts/test-studio-lifecycle.mjs)) | **PASS** | `192 tests`, `8 suites`: **`192 pass, 0 fail, 0 skipped`** (`2264.11ms`) |
| `node --test cms/scripts/test_starter_theme_browser.mjs` | Starter theme reader JS tests | **PASS** | **`6 pass, 0 fail`** (`105.00ms`) |
| `python3 cms/scripts/bump-version.py --check && package-release.py check-tag v0.5.0` | Đồng bộ `7` crates + `Cargo.lock` & khớp tag `v0.5.0` | **PASS** | `OK version 0.5.0 synchronized across crates and Cargo.lock` + `OK tag v0.5.0 matches Cargo.toml 0.5.0` |
| [`package-release.py`](../../cms/scripts/package-release.py), [`verify-release-artifact.py`](../../cms/scripts/verify-release-artifact.py), [`test-deploy-scripts.py`](../../cms/scripts/test-deploy-scripts.py), [`build-updates-feed.py`](../../cms/scripts/build-updates-feed.py), [`build-cloud-library.py`](../../cms/scripts/build-cloud-library.py) `--self-test`, [`test_dev_launcher.py`](../../cms/scripts/test_dev_launcher.py), [`run-e2e.py`](../../cms/scripts/run-e2e.py) `--check-imports` & `--self-test` | Packaging, checksum/secret guard, deploy scripts, feed/cloud-library, `dev.py` & E2E runner | **PASS** | Đều **PASS** (`test_dev_launcher`: `11/11` OK; `run-e2e --self-test`: `4/4` OK; `--check-imports`: PASS) |
| `opendash-skills` `sync_contract_check.py`, `check_theme_quality.py`, `check_plugin_quality.py` | Đồng bộ Skills ↔ Rust Core & self-tests validator | **PASS** | `sync_contract_check`: `2/2` self-tests + `"ok": true` (`theme_manifest_fields: 32`, `block_schema_fields: 15`, `builtin_core_blocks: 99`, `core_field_sets: 20`, `plugin_manifest_fields: 23`, `plugin_permissions_fields: 26`, `0` skill diffs, `0` `schemas.rs` diffs); `check_theme_quality --self-test` `6/6` OK; `check_plugin_quality --self-test` `7/7` OK |
| [`check-theme-schemas.py`](../../cms/scripts/check-theme-schemas.py) `cms/target/release/opendash` | Kiểm định Draft 2020-12 schemas, `$ref`, fixtures & built-in themes trên binary `--release` | **PASS** | `PASS Draft 2020-12 schemas, local references, fixtures and built-ins` |
| [`check-standards.py`](../../cms/scripts/check-standards.py) & [`check-tier1-fast.py`](../../cms/scripts/check-tier1-fast.py) | Toàn bộ `17` cổng tĩnh Tầng 1 (bao gồm `admin-unit-tests`) | **PASS** | `17/17` checks **PASS** (`check-standards`: tất cả `8` mutation routers khớp 100%, LOC ratchet đạt) |

---

## 2. Tier-2 Full Workspace Rust `--release` & Schema Budget

1. **Kiểm tra ngân sách SQLite Schema (`--release`):**
   - `TMPDIR=/private/tmp cargo test --manifest-path cms/Cargo.toml --locked --release -p opendash-engine --lib storage::restore::budget_tests::compiled_schema_budget -- --nocapture`
   - Kết quả: **`PASS`** (`0.04s`, `NATIVE_SQLITE_VERSION=3.51.3`, `SCHEMA_BUDGET_USAGE objects=487 single_sql_bytes=5988 total_sql_bytes=195071`, dưới trần `1,024` objects / `256 KiB` / `2 MiB`).
2. **Toàn bộ Workspace Rust `--release`:**
   - `TMPDIR=/private/tmp NEXTEST_TEST_THREADS=2 python3 cms/scripts/run-tests.py --group all --release`
   - Kết quả: **`PASS` — `1236 tests run: 1236 passed, 0 failed, 4 skipped`** trên toàn bộ `22` binary (`1485.113s` test execution / `1486.1s` tổng, Nextest run ID `0e4ae8cd-8403-4ec4-aada-b7e8cd96be91`; bỏ qua đúng `4` bài `#[ignore]` thiết kế sẵn).
   - *(Ghi chú vận hành: lượt `-j 4` trước đó chạy qua `864/865` thì `phase2_digital_goods::digital_files_grants_claim_download_and_backup_restore_survival` timeout 18s chờ `ops job` do tranh chấp CPU song song khi mã hóa `age`; chạy riêng test này đạt **PASS** trong `11.62s` và toàn bộ suite `1,236` bài chạy sạch `0` lỗi ở `NEXTEST_TEST_THREADS=2`.)*

---

## 3. Chrome Playwright E2E trên Binary `--release` `opendash 0.5.0` (`7/7` PASS)

Chạy tuần tự bằng `.venv-e2e` (Chrome `159.0.8154.60`) trên đúng binary `--release` `cms/target/release/opendash` (`f0b508afc6db...`):

| Script E2E | Phạm vi kiểm chứng | Kết quả | Chứng cứ quan sát |
| --- | --- | --- | --- |
| [`studio_layout_ux_and_core_page_layouts_e2e.py`](../../cms/scripts/e2e/studio/studio_layout_ux_and_core_page_layouts_e2e.py) | Studio IA, Header/footer vs Shared parts, Core Page Layouts (`default`/`full_width`/`canvas`), Shared component & Inspector | **PASS** | `1a`, `1b`, `2`, `3 & 4` đều PASS |
| [`studio_block_experience_e2e.py`](../../cms/scripts/e2e/studio/studio_block_experience_e2e.py) | BX01–BX12 · Add block UX, spacing, live Core catalog parity | **PASS** | `{"status": "PASS", "live_catalog": "Live catalog check: core=99, non_core=0, drift=0"}` |
| [`dynamic_data_binding_e2e.py`](../../cms/scripts/e2e/studio/dynamic_data_binding_e2e.py) | F09 / F11a term repeater binding, REST/MCP parity, `50` accordions, product `/product/sample-cup` | **PASS** | Đạt cả `8/8` kịch bản sau khi đồng bộ đường dẫn `/products/sample-cup` → `/product/sample-cup` theo commit `32197935` |
| [`theme_admin_readiness_e2e.py`](../../cms/scripts/e2e/themes/theme_admin_readiness_e2e.py) | Theme ZIP, inactive check, starter preview/apply, stale selection, REST/MCP parity, V1/V2 & mobile | **PASS** | `4/4` nhóm PASS |
| [`commerce_core_e2e.py`](../../cms/scripts/e2e/commerce/commerce_core_e2e.py) | Commerce Core Phase 1–3, VietQR IPN, reviews JSON-LD, toggle off/on preserve, mobile 0 overflow | **PASS** | **`17/17` checks PASS** (`OD-2026-000001`, `zero_browser_errors: PASS`) |
| [`shell_dashboard_media_contact_e2e.py`](../../cms/scripts/e2e/admin/shell_dashboard_media_contact_e2e.py) | Hồi quy Admin Shell, Command Palette, Dashboard, Media Style A, Contact, mobile 390, RBAC Editor | **PASS** | **`9/9` checks PASS** (`zero_console_and_page_errors: PASS`) |
| [`universal_builder_v2_e2e.py`](../../cms/scripts/e2e/studio/universal_builder_v2_e2e.py) | Hồi quy Studio Builder V2 (`bg video`, reveal/TOC, SANITIZER, mobile/desktop, zero CSP/console errors) | **PASS** | **`7/7` checks PASS** (`status: "PASS"`, Chrome `159.0.8154.60`) |

---

## 4. Release Single Binary & Archive Smoke (`v0.5.0`)

- **Binary `--release`:** `cms/target/release/opendash` (`TMPDIR=/private/tmp cargo build --manifest-path cms/Cargo.toml --locked --release -p opendash-server --bin opendash`)
  - **Kích thước:** `152,464,936` bytes (`~145.4 MiB`)
  - **SHA-256:** `f0b508afc6dba8dee724363c70da94869dbfd26f25a6c9486078f2ef8a561430`

| Kiểm tra smoke (site cô lập `/private/tmp/od-v050-smoke*`, port `18799`/`18798`) | Kết quả | Chi tiết |
| --- | --- | --- |
| `opendash --version` | **PASS** | `opendash 0.5.0` |
| `opendash check theme` + `check_theme_quality.py` | **PASS** | Built-in `opendash-starter` (`3.0.0`, `0` errors / `0` warnings, `ok: true`), built-in `opendash-storefront` (`1.1.0`, `0` errors / `0` warnings, `ok: true`), example `theme-js-starter` (`1.1.0`, `has_functions: true`, `ok: true`) |
| `opendash check plugin` | **PASS** | `plugin-js-example` (`1.0.0`, `manifest_schema: 4`, `ok: true`), `vietqr-webhook-plugin` (`0.1.0`, `manifest_schema: 4`, `ok: true`) |
| `opendash init`, `check config`, `serve`, `/api/health`, `/admin/`, `healthcheck --json`, `doctor --json` | **PASS** | `/api/health` HTTP `200` (`"status":"ok","database":"ready"`), `/admin/` HTTP `200` (`457 B`), `healthcheck --site ... --port 18798 --json` `{"ok":true,"status":200}`, `doctor --json` `"ok": true` (DB `2,019,328 bytes`) |
| `package-release.py bundle --tag v0.5.0 --target x86_64-apple-darwin` | **PASS** | `opendash-v0.5.0-x86_64-apple-darwin.tar.gz` (`53,619,663` bytes / `~51.1 MiB`, SHA-256 `fee17149d5e5078700b20bcdb42a4575c91d6924ba2c9b257f5d793abb12e332`) |

---

## 5. Hạng mục `NOT RUN` (Ngoài phạm vi chạy local trên macOS)

- **Biên dịch chéo `5` nền tảng & xuất bản Docker/GHCR + GitHub Release (`Linux musl x86_64/aarch64`, `macOS arm64/x86_64`, `Windows x86_64`, `ghcr.io/opendash-cms/opendash-cms:v0.5.0` & `:latest`):** `NOT RUN` cục bộ; được thực thi tự động bởi workflow [`.github/workflows/release.yml`](../../.github/workflows/release.yml) trên GitHub Actions sau khi merge PR và push tag `v0.5.0`. Lượt tag đầu tiên ([Run #49788069879](https://github.com/OpenDash-CMS/opendash-cms/actions/runs/49788069879)) pass Windows + macOS `arm64`/`x86_64` và phát hiện lỗi link `undefined reference to 'renameat2'` dưới `musl` trong [`publish.rs`](../../cms/crates/opendash-engine/src/v1_migration/publish.rs); đã vá sang `libc::syscall(libc::SYS_renameat2, ...)` và thêm nhánh nguồn Linux FFI vào cổng [`.github/workflows/release-validation.yml`](../../.github/workflows/release-validation.yml) trước khi gắn lại tag `v0.5.0`.
