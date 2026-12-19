# Báo cáo Kiểm chứng Tầng 2 (`--release`) Chuẩn bị Phát hành `v0.6.0`: `commerce-blocks-polish` & Đồng bộ `opendash-skills`

- **Ngày kiểm chứng:** 2026-12-19
- **Môi trường:** `Darwin 24.6.0 x86_64` (`macOS 15.8.2`) · `rustc 1.99.1 (58cf8f9c3 2026-10-13)` · `cargo 1.99.1 (5f94df478 2026-08-27)` · `cargo-nextest 0.9.152 (26ebeda79 2026-11-13)` · Node.js `v24.22.3` (`npm 11.19.1`) · Playwright `1.65.2` + Headless Chrome `159.0.8154.108` · macOS `sqlite3 3.43.2` / bundled SQLite `3.51.3` (`TMPDIR=/private/tmp`, Cargo `--locked --release`)
- **Mốc mã nguồn (`opendash-cms`):** `origin/main` @ `d8b3d72c0e3fc93940289c79af277dc9e0193432` (sau merge `PR #811` `feat/commerce-blocks-polish`)
- **Phiên bản crate hiện hành:** `0.5.0` (chưa bump tag `0.6.0`; đợt kiểm chứng chốt toàn bộ nền code trước bước bump release)
- **Đường dẫn kiểm chứng:** Worktree cô lập `../worktrees/orion-tier2-v0-6-0-pre-release` (`feat/tier2-v0-6-0-pre-release`), giữ sạch `repos/opendash-cms` (`main`)
- **Đặc tả `Implemented` được nâng trạng thái lên `Verified`:**
  1. [`commerce-blocks-polish`](../designs/commerce-blocks-polish.md) — `PR #811` (`d8b3d72c`), `0` migration SQL, gỡ 16 ghost transaction blocks (`100` → `87` Core blocks), swatch ảnh/màu + công khai media swatch (`filterable = 1`), nâng cấp `product-card`/`related-products`/`product-categories` đa taxonomy & conversion pack (`recently-viewed-products`, `free-shipping-progress`, `flash-sale`).

---

## 1. Đồng bộ Hệ sinh thái `opendash-skills` (`OpenDash-CMS/opendash-skills#15`)

- **Worktree & PR:** `../worktrees/orion-opendash-skills-sync-v0-6-0` (`feat/sync-cms-v0-6-0` @ `1e276b91e40a2b341fb7773f6fe8ec38acb20097`) → [`OpenDash-CMS/opendash-skills#15`](https://github.com/OpenDash-CMS/opendash-skills/pull/15) (trạng thái `OPEN`, chờ Owner review/merge).
- **Nội dung đồng bộ (`a5fdd54`, `1e276b9`):**
  - Cập nhật `studio-blocks-catalog.md`, `theme-layout.md`, và `cms-rendering-architecture.md` phản ánh đủ **87** Core blocks (gỡ 16 ghost transaction blocks, ghi rõ 7 route giao dịch dùng template `templates/commerce/<slug>.html`), bổ sung `core/wishlist-badge`, `core/recently-viewed-products`, `core/free-shipping-progress`, `core/flash-sale`, `core/product-categories` đa taxonomy + thumbnail/carousel, `core/related-products` slider, `core/product-card` composable, và cập nhật năng lực Wave 1–3 (`taxonomy-product_cat.html`, `12 MiB` `/api/v1/media`, native `details.od-menu-sub` `Escape`).
  - Chạy `scripts/sync-catalog.py --update d8b3d72c0e3fc93940289c79af277dc9e0193432`: cập nhật `core-catalog.json` và `cms-source.json` (`commit: d8b3d72c0e3fc93940289c79af277dc9e0193432`, `catalog_sha256: 9d03e2da14c5a68ecaa5c180fcc32793c4020bd0c99fdab9080895ecd334b403`).
- **Kiểm chứng trên `1e276b9`:**
  - `sync-catalog.py --cms-root ... --check` → **PASS** (`changed: false`, `builtin_core_blocks: 87`, `Verified 200 icons, including 50 original paths`, `sync_contract_check.py`: `"ok": true`, 0 diff).
  - `python3 packages/opendash-theme-kit/check_contract.py --check` → **PASS** (`PASS theme kit contracts`).
  - `python3 -m unittest discover -s tests` → **PASS** (`Ran 30 tests in 0.203s`, `OK`).

---

## 2. Admin UI, Static Gates & Studio Block Catalog (`d8b3d72c`)

| Hạng mục | Lệnh kiểm tra | Kết quả |
| --- | --- | --- |
| React Admin typecheck, unit tests & build | `npm --prefix cms/admin run typecheck && npm --prefix cms/admin test && npm --prefix cms/admin run build` | **PASS**: `0` lỗi `tsc`; **198 tests, 9 suites: 198 pass, 0 fail, 0 skipped** (`3410.34ms`); Vite build (`536 modules transformed` trong `12.74s`) |
| Studio Core Block Catalog | `python3 cms/scripts/check-studio-blocks.py --check` | **PASS**: `status: "ok"`, `core_count: 87`, `field_consumer_count: 803`, `errors: 0`, `catalog_sha256: 9d03e2da14c5a68ecaa5c180fcc32793c4020bd0c99fdab9080895ecd334b403` |
| Cổng Tầng 1 nhanh (`check-tier1-fast.py`) | `python3 cms/scripts/check-tier1-fast.py` | **PASS**: **17/17 checks** trong `78.88s` (`standards` + `--self-test`, `theme-catalog`, `icons`, `skills-repo`, `plans` + `--self-test`, `agent-artifacts`, `bump-version`, `run-tests`, `run-e2e`, `worktree`, `cargo-fmt`, `i18n-strict`, `sdk-package-parity`, `admin-unit-tests`, `git-diff-check`) |
| Kiểm tra import Chrome E2E | `python3 cms/scripts/run-e2e.py --check-imports` | **PASS** (`.venv-e2e/bin/python`, 71 suites) |

---

## 3. Rust `--release` Workspace & Schema Budget (`d8b3d72c`)

| Hạng mục | Lệnh & Chi tiết | Kết quả |
| --- | --- | --- |
| Full Rust Workspace (`--release`) | `TMPDIR=/private/tmp NEXTEST_TEST_THREADS=2 python3 cms/scripts/run-tests.py --group all --release` (Nextest ID `2eb57ec0-f281-49c0-a541-eff449664ff3`, `22` binaries, `2201.234s` test / `4830.6s` tổng gồm compile từ cache trống) | **PASS**: **1282 tests run: 1282 passed, 4 skipped** |
| Ngân sách Schema biên dịch (`--release`) | `TMPDIR=/private/tmp cargo test --manifest-path cms/Cargo.toml --locked --release -p opendash-engine --lib storage::restore::budget_tests::compiled_schema_budget -- --nocapture` | **PASS** (`0.07s`): `NATIVE_SQLITE_VERSION=3.51.3`, `SCHEMA_BUDGET_USAGE objects=507 single_sql_bytes=5988 total_sql_bytes=199917` |

**Danh sách `4` bài test `#[ignore]` được bỏ qua đúng thiết kế ở lần chạy `1282/1282` (`2eb57ec0`):**
1. `opendash-engine`: `storage::commerce::attribute_filters::tests::facet_latency`
2. `opendash-engine`: `storage::seo::sitemap_index_tests::sitemap_index_working_allocations`
3. `opendash-server`: `metadata_middleware_benchmark_tests::qualify_metadata_response_with_real_catalogs_and_observed_source_queries`
4. `opendash-server::theme`: `starter_typed_urls::actual_old_new_old_binary_roundtrip_preserves_data_and_cas`

---

## 4. Binary `--release`, Kiểm định Theme & Smoke CLI / HTTP (`d8b3d72c`)

- **Binary `--release`:** `cms/target/release/opendash` (`opendash 0.5.0`)
  - **Kích thước:** `147,738,752` bytes
  - **SHA-256:** `d6e56cc6e0ea6ed21461735af4935e89831deaa864989c950cda90350153638a`
- **Kiểm định Theme (`opendash check theme`):**
  - `cms/crates/opendash-server/src/builtin_themes/opendash-starter`: `"ok":true,"theme_id":"opendash-starter","version":"3.0.0","options_count":10`
  - `cms/crates/opendash-server/src/builtin_themes/opendash-storefront`: `"ok":true,"theme_id":"opendash-storefront","version":"1.1.0","options_count":0`
  - `cms/examples/themes/theme-js-starter`: `"ok":true,"theme_id":"theme-js-starter","version":"1.1.0","has_functions":true`
- **Smoke CLI & HTTP trên site cô lập (`/private/tmp/od-tier2-v0-6-0-smoke`, port `18995`):**
  - `opendash init /private/tmp/od-tier2-v0-6-0-smoke --port 18995 --origin http://127.0.0.1:18995 --lang vi --title "Tier2 Pre-v0.6.0 Smoke"` → thành công.
  - `opendash serve --site /private/tmp/od-tier2-v0-6-0-smoke --port 18995`:
    - `GET /api/health` → `HTTP 200` (`{"status":"ok","database":"ready","scaffold":false,"setup_required":true,...}`)
    - `GET /admin/` → `HTTP 200`
    - `opendash healthcheck --site /private/tmp/od-tier2-v0-6-0-smoke --port 18995 --json` → `{"ok":true,"status":200,"url":"http://127.0.0.1:18995/api/health"}`
    - `opendash --site /private/tmp/od-tier2-v0-6-0-smoke doctor --json` → `"ok": true` (`database`: `exists (2138112 bytes)`, `http_health`: `pass`). Đã dừng server và xóa `/private/tmp/od-tier2-v0-6-0-smoke`.

---

## 5. Chrome Playwright E2E trên Binary `--release` (`12/12` Suites PASS)

| # | Suite E2E | Kết quả | Chứng cứ quan sát |
| --- | --- | --- | --- |
| 1 | [`commerce_blocks_polish_e2e.py`](../../cms/scripts/e2e/commerce/commerce_blocks_polish_e2e.py) | **PASS** | `{"desktop_and_mobile_polish_e2e": "PASS", "page_errors": "0", "console_errors": "0", "http_errors": "0"}` |
| 2 | [`commerce_core_e2e.py`](../../cms/scripts/e2e/commerce/commerce_core_e2e.py) | **PASS** | **`17/17` checks PASS** (`OD-2026-000001`, `zero_browser_errors: PASS`) |
| 3 | [`commerce_storefront_ux_e2e.py`](../../cms/scripts/e2e/commerce/commerce_storefront_ux_e2e.py) | **PASS** | `opendash-starter_ux_and_a11y: PASS`, `opendash-storefront_ux_and_a11y: PASS` |
| 4 | [`commerce_theme_baseline.py`](../../cms/scripts/e2e/commerce/commerce_theme_baseline.py) | **PASS** | `PASS schema parity, preview, public markup, stock, pagination, empty category`, `COD cod 50000` *(đồng thời chạy `commerce_attributes_e2e.py` helper)* |
| 5 | [`studio_block_experience_e2e.py`](../../cms/scripts/e2e/studio/studio_block_experience_e2e.py) | **PASS** | `{"status": "PASS", "live_catalog": "Live catalog check: core=87, non_core=0, drift=0"}` |
| 6 | [`studio_interactive_blocks_e2e.py`](../../cms/scripts/e2e/studio/studio_interactive_blocks_e2e.py) | **PASS** | **`12/12` checks PASS** (Chrome `159.0.8154.108`) |
| 7 | [`studio_layout_ux_and_core_page_layouts_e2e.py`](../../cms/scripts/e2e/studio/studio_layout_ux_and_core_page_layouts_e2e.py) | **PASS** | `PASS 1a`, `PASS 1b`, `PASS 2`, `PASS 3 & 4` |
| 8 | [`dynamic_data_binding_e2e.py`](../../cms/scripts/e2e/studio/dynamic_data_binding_e2e.py) | **PASS** | **`8/8` checks PASS** |
| 9 | [`blueprint_builder_contract_e2e.py`](../../cms/scripts/e2e/studio/blueprint_builder_contract_e2e.py) | **PASS** | **`8/8` checks PASS** |
| 10 | [`theme_admin_readiness_e2e.py`](../../cms/scripts/e2e/themes/theme_admin_readiness_e2e.py) | **PASS** | **`4/4` checks PASS** |
| 11 | [`universal_builder_v2_e2e.py`](../../cms/scripts/e2e/studio/universal_builder_v2_e2e.py) | **PASS** | **`7/7` checks PASS** (Chrome `159.0.8154.108`, `video_sha256: 0fcabbb...`) |
| 12 | [`core_blocks_v3_and_studio_route_e2e.py`](../../cms/scripts/e2e/studio/core_blocks_v3_and_studio_route_e2e.py) `--fallback-fixture` | **PASS** | `PASS /treatments public and preview grids at seven widths, sparse and extreme cases`; `{"ok": true, "mode": "fallback-fixture", "form_id": "1", "visual_qa": null}` |

---

## 6. Các mục `NOT RUN` (Ngoài phạm vi đợt kiểm chứng này)

- **Các suite E2E còn lại trong tổng `71` suite của `run-e2e.py`** không thuộc đợt hồi quy Commerce/Studio/Theme trọng tâm này (ví dụ `shell_dashboard_media_contact`, `block_field_sets_wave1`, hay `core_blocks_v3_and_studio_route_e2e.py` dùng fixture ngoài repo `opendash-themes/blueprints/aura-dental`).
- **Bump version `0.6.0`, đóng gói release bundle, gắn Git tag và biên dịch chéo Linux `musl` / Docker / Windows:** `NOT RUN` tại thời điểm khóa biên bản nền `0.5.0` (mục `§7` bên dưới ghi nhận kết quả thực thi bước bump `0.6.0`; riêng build chéo `5` nền tảng & Docker GHCR chạy tự động trên GitHub Actions khi push tag `v0.6.0`).

---

## 7. Cắt phiên bản & Chuẩn bị Tag `v0.6.0` (2026-12-19)

- **Worktree & Nhánh:** `../worktrees/orion-release-v0-6-0` (`feat/release-v0-6-0`, từ `main` @ `7ca916af`).
- **Đồng bộ `0.6.0`:** `python3 cms/scripts/bump-version.py 0.6.0` (chỉ cập nhật `7` crates `opendash-*` + `cms/Cargo.lock`), `bump-version.py --check` (`OK version 0.6.0 synchronized across crates and Cargo.lock`), `package-release.py check-tag v0.6.0` (`OK tag v0.6.0 matches Cargo.toml 0.6.0`).
- **Cổng Packaging, Tầng 1 & Schema `0.6.0`:**
  - `package-release.py --self-test`, `verify-release-artifact.py --self-test`, `test-deploy-scripts.py --self-test`, `build-updates-feed.py --self-test`, `build-cloud-library.py --self-test`: tất cả **PASS**.
  - `npm --prefix cms/admin run build`: **PASS** (`536 modules`, `10.59s`); `check-tier1-fast.py`: **17/17 PASS** (`56.63s`).
  - Debug binary `opendash 0.6.0` (`cargo build --locked -p opendash-server --bin opendash`): `opendash --version` → `opendash 0.6.0`; `.venv-e2e/bin/python cms/scripts/check-theme-schemas.py cms/target/debug/opendash` → `PASS Draft 2020-12 schemas, local references, fixtures and built-ins`; `package-release.py bundle --tag v0.6.0 --target x86_64-apple-darwin` tạo tarball smoke `44M` thành công (`32e74c5543...`, đã dọn sau kiểm tra).
- **Biên dịch chéo `5` nền tảng (`Linux musl x86_64/aarch64`, `macOS arm64/x86_64`, `Windows x86_64`), multi-arch Docker GHCR & GitHub Release:** Do [`.github/workflows/release.yml`](../../.github/workflows/release.yml) dựng và xuất bản tự động khi đẩy tag `v0.6.0`.
