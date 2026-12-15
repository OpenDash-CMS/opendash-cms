# Đợt Kiểm chứng Tầng 2 (`--release`) chuẩn bị phát hành `v0.4.0` (2026-12-12)

- **Phiên bản phát hành chuẩn bị:** `0.4.0` (`v0.4.0` đồng bộ trên cả `7` crates `opendash-*` và [`cms/Cargo.lock`](../../cms/Cargo.lock) qua [`bump-version.py`](../../cms/scripts/bump-version.py))
- **Commit nền (`main`):** `6fe286b3d55d4434865264119bc5b51a9a93e72c` (bao gồm `13` PR hậu `v0.3.0`: `#742`–`#748` đã nghiệm thu Tầng 2 tại `#750`, `#749` đồng bộ docs/MCP, `#751` English Core-Block Demos & Theme Modernization, `#752` Token-First Section Container & Per-Side Spacing Longhands, `#753` Built-in Pre-Installed `opendash-starter` `v3.0.0` & `opendash-storefront` `v1.1.0`, `#754` AI Theme Authoring & Remote Discovery) trên worktree cô lập `../worktrees/orion-release-v0-4-0` (nhánh `chore/release-v0-4-0`).
- **Môi trường kiểm chứng:** `macOS 15.8.2` (`Darwin x86_64`), `rustc 1.99.1 (58cf8f9c3 2026-10-13)`, `cargo-nextest 0.9.152 (26ebeda79 2026-11-13)`, `Node.js v24.22.3` (`npm 11.19.1`, Vite `v6.4.6`), Chrome `158.0.8127.108` (Playwright `.venv-e2e`, `jsonschema==4.23.0`), `SQLite 3.51.3`, `TMPDIR=/private/tmp`, Cargo `--locked --release`.
- **Kết quả chung:** **`PASS`** — đủ điều kiện nâng trạng thái **`Verified`** cho [`ai-theme-remote-discovery.md`](../designs/ai-theme-remote-discovery.md) (`#754`), [`builtin-starter-and-storefront-themes.md`](../designs/builtin-starter-and-storefront-themes.md) (`#753`), [`english-core-block-demos.md`](../designs/english-core-block-demos.md) (`#751`) và [`section-container-tokens.md`](../designs/section-container-tokens.md) (`#752`) trong [`SITEMAP.md`](../designs/SITEMAP.md), tiến hành merge PR và phát hành `v0.4.0`.

---

## 1. Admin Build, JS Unit Tests, Schema Contracts, Packaging & Governance Gates

| Lệnh kiểm tra | Phạm vi | Kết quả | Chứng cứ quan sát |
| --- | --- | --- | --- |
| `npm --prefix cms/admin run typecheck && npm --prefix cms/admin run build` | TypeScript strict + Vite bundle `cms/admin/dist/` | **PASS** | `475 modules transformed.`, built in `7.62s` (`index.html` `0.46 kB`, `index-N7Ucos78.css` `133.43 kB`, `HubPublisherPage-BkX8U8Ad.js` `21.94 kB`, `tinyMceBundle-BFa0JoS0.js` `1,586.23 kB`, `index-Bk5JUgJL.js` `1,917.44 kB`) |
| `npm --prefix cms/admin run test:{fields,media-preview,nav,public-blocks,studio-ux,studio-components}` | `6` npm JS suites (`7` files) | **PASS** | `test:fields` `15/15` (`6` suites), `test:media-preview` `5/5`, `test:nav` `13/13`, `test:public-blocks` `8/8` suites, `test:studio-ux` `20/20`, `test:studio-components` `7/7` (`60` `node:test` passes + `8/8` suites) |
| `node --test cms/admin/scripts/test-*.mjs` (`14` files còn lại) + `cms/scripts/test_starter_theme_browser.mjs` | Unit tests Admin UI còn lại & Starter reader JS | **PASS** | Batch 1 (`7` files): `42/42` pass; Batch 2 (`7` Admin files + `test_starter_theme_browser.mjs`): `41/41` pass (tổng `143` `node:test` passes + `8/8` suites trên toàn bộ `21` file JS Admin + `1` file Starter) |
| `python3 cms/scripts/bump-version.py --check && package-release.py check-tag v0.4.0` | Đồng bộ `7` crates + `Cargo.lock` & khớp tag `v0.4.0` | **PASS** | `OK version 0.4.0 synchronized across crates and Cargo.lock` + `OK tag v0.4.0 matches Cargo.toml 0.4.0` |
| `python3 cms/scripts/{package-release,verify-release-artifact,test-deploy-scripts,build-updates-feed,build-cloud-library}.py --self-test` + `unittest test_dev_launcher.py` | Packaging, checksum/secret guard, deploy scripts, feed/cloud-library & `dev.py` | **PASS** | Đều PASS (`test_dev_launcher`: `11/11` tests OK) |
| `python3 .agents/skills/opendash-theme-authoring/scripts/sync_contract_check.py --self-test && sync_contract_check.py` | Đồng bộ hợp đồng Skills ↔ Rust Core | **PASS** | `2/2` self-tests + `ok: true` (`theme_manifest_fields: 32`, `block_schema_fields: 13`, `builtin_core_blocks: 69`, `core_field_sets: 20`, `plugin_manifest_fields: 23`, `plugin_permissions_fields: 27`, `0` skill diffs) |
| `python3 .agents/skills/opendash-{theme,plugin}-authoring/scripts/check_{theme,plugin}_quality.py --self-test` | Validator Theme & Plugin self-tests | **PASS** | `4/4` tests (Theme) + `7/7` tests (Plugin) |
| `check-theme-schemas.py cms/target/release/opendash` | Kiểm định Draft 2020-12 schemas, `$ref`, fixtures & built-in themes trên binary `--release` | **PASS** | `PASS Draft 2020-12 schemas, local references, fixtures and built-ins` |
| `python3 cms/scripts/check-tier1-fast.py` | Toàn bộ `14` cổng tĩnh Tầng 1 (chạy lại lần cuối sau khi cập nhật tài liệu kiểm chứng & `SITEMAP.md`) | **PASS** | `14/14` checks PASSED |

---

## 2. Tier-2 Full Workspace Rust `--release` & Schema Budget

1. **Kiểm tra ngân sách SQLite Schema (`--release`):**
   - `TMPDIR=/private/tmp cargo test --manifest-path cms/Cargo.toml --locked --release -p opendash-engine --lib storage::restore::budget_tests::compiled_schema_budget -- --nocapture`
   - Kết quả: **`PASS`** (`0.52s`, `NATIVE_SQLITE_VERSION=3.51.3`, `SCHEMA_BUDGET_USAGE objects=468 single_sql_bytes=5988 total_sql_bytes=193421`, dưới trần `1,024` objects / `256 KiB` / `2 MiB`).
2. **Toàn bộ Workspace Rust `--release`:**
   - `TMPDIR=/private/tmp python3 cms/scripts/run-tests.py --group all --release`
   - Kết quả: **`PASS` — `1156 tests run: 1156 passed (1 slow), 0 failed, 3 skipped`** trên toàn bộ `22` binary (`1348.163s` test execution / `2775.3s` tổng, Nextest run ID `d9cbe8c1-a91b-440f-b065-a330c6d1d209`; bỏ qua đúng `3` bài `#[ignore]` thiết kế sẵn).

---

## 3. Chrome Playwright E2E trên Binary `--release` `opendash 0.4.0` (`7/7` PASS)

Chạy tuần tự (`concurrency: 1`) bằng `.venv-e2e` (Chrome `158.0.8127.108`) trên đúng binary `--release` `cms/target/release/opendash` (`5070deb54943...`):

| Script E2E | Phạm vi PR liên quan | Kết quả | Chứng cứ quan sát |
| --- | --- | --- | --- |
| [`remote_theme_e2e.py`](../../cms/scripts/e2e/themes/remote_theme_e2e.py) | `#754` | **PASS** | Scope checks, registry & schema parity, REST & MCP `service` + `shop` (`12` surfaces & Studio round trip, preview không kích hoạt theme) |
| [`section_container_tokens_e2e.py`](../../cms/scripts/e2e/studio/section_container_tokens_e2e.py) | `#752`, `#753` | **PASS** | `starter_od_container_and_bleed_parity` & `storefront_public_commerce_and_studio_override` |
| [`commerce_core_e2e.py`](../../cms/scripts/e2e/commerce/commerce_core_e2e.py) | Commerce + `#751`, `#753` | **PASS** | `15/15` checks (`OD-2026-000001`, VietQR webhook IPN, reviews JSON-LD, toggle off/on preserve, mobile 0 overflow, `zero_browser_errors`) |
| [`block_field_sets_wave1_e2e.py`](../../cms/scripts/e2e/studio/block_field_sets_wave1_e2e.py) | Block Field Sets Wave 1 + `#753` | **PASS** | `5/5` checks (`studio_list_entry_card_display_pruned_vi`, `studio_product_list_slider_vi`, `studio_custom_block_core_l10n_fallback_vi`, `public_slider_and_responsive_320px`, `zero_browser_errors`) |
| [`block_field_sets_wave3_e2e.py`](../../cms/scripts/e2e/studio/block_field_sets_wave3_e2e.py) | Block Field Sets Wave 3 + `#753` | **PASS** | `4/4` checks (`studio_mode2_save_and_base_to_md`, `studio_pagination_none_placeholder`, `public_routes_desktop_and_320px`, `zero_browser_errors`) |
| [`shell_dashboard_media_contact_e2e.py`](../../cms/scripts/e2e/admin/shell_dashboard_media_contact_e2e.py) | Hồi quy Admin Core | **PASS** | `9/9` checks (`setup`, `cuj01`–`cuj05`, `mobile_390_zero_overflow_and_modal`, `editor_rbac_dashboard_and_palette`, `zero_console_and_page_errors`) |
| [`universal_builder_v2_e2e.py`](../../cms/scripts/e2e/studio/universal_builder_v2_e2e.py) | Hồi quy Studio Builder V2 | **PASS** | `7/7` checks (`status: "PASS"`, `zero_console_http_and_csp_errors`, Chrome `158.0.8127.108`) |

---

## 4. Release Single Binary & Archive Smoke (`v0.4.0`)

- **Binary `--release`:** `cms/target/release/opendash` (`TMPDIR=/private/tmp cargo build --manifest-path cms/Cargo.toml --locked --release -p opendash-server --bin opendash`)
  - **Kích thước:** `143,123,000` bytes (`136M`)
  - **SHA-256:** `5070deb549439e5fe005907bd099fa42d4b97d9c913194751526ea17cf0d529c`

| Kiểm tra smoke (site cô lập `/private/tmp/od-v040-smoke-24245`, `OPENDASH_PORT=18799`) | Kết quả | Chi tiết |
| --- | --- | --- |
| `opendash --version` | **PASS** | `opendash 0.4.0` |
| `opendash check theme` + `check_theme_quality.py` | **PASS** | Built-in `opendash-starter` (`3.0.0`, `0` errors / `0` warnings, `ok: true`), built-in `opendash-storefront` (`1.1.0`, `0` errors / `0` warnings, `ok: true`), example `theme-js-starter` (`1.1.0`, `has_functions: true`, `ok: true`) |
| `opendash check plugin` | **PASS** | `plugin-js-example` (`1.0.0`, `manifest_schema: 3`, `ok: true`), `vietqr-webhook-plugin` (`0.1.0`, `manifest_schema: 4`, `ok: true`) |
| `opendash init`, `check config`, `serve`, `/api/health`, `/admin/`, `healthcheck --json`, `doctor --json` | **PASS** | `/api/health` HTTP `200` (`"status":"ok","database":"ready"`), `/admin/` HTTP `200` (`457 B`), `healthcheck --json` `{"ok":true,"status":200}`, `doctor --json` `"ok": true` (DB `1,298,432 bytes`) |
| `package-release.py bundle --tag v0.4.0 --target x86_64-apple-darwin` | **PASS** | `opendash-v0.4.0-x86_64-apple-darwin.tar.gz` (`48M`, SHA-256 `abf341bef5d931a793ab6685b51a8159d651193a7d758ff30048967b27efcdb0`) |

---

## 5. Hạng mục `NOT RUN` (Ngoài phạm vi chạy local trên macOS)

- **Biên dịch chéo `5` nền tảng & xuất bản Docker/GHCR + GitHub Release (`Linux musl x86_64/aarch64`, `macOS arm64/x86_64`, `Windows x86_64`, `ghcr.io/opendash-cms/opendash-cms:v0.4.0` & `:latest`):** `NOT RUN` cục bộ; được thực thi tự động bởi workflow [`.github/workflows/release.yml`](../../.github/workflows/release.yml) trên GitHub Actions sau khi merge PR và push tag `v0.4.0`.
