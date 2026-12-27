# Báo cáo Kiểm chứng Tầng 2 (`--release`) & Chuẩn bị Phát hành `v0.8.0`

- **Ngày kiểm chứng:** 2026-12-27
- **Môi trường:** macOS (`Darwin x86_64`, Chrome `159.0.8154.113`) · Cargo / `rustc` (`--locked`) · `cargo-nextest` · `.venv-e2e` Playwright Chrome (`TMPDIR=/private/tmp`)
- **Mốc mã nguồn nền (`main`):** `682bb339140b80f1e0f09ea87bb60f11b75f247e` (`682bb339`, sau merge PR `#839`)
- **Nhánh / worktree phát hành:** `feat/release-v0-8-0` (`worktrees/orion-release-v0-8-0`, giữ sạch `repos/opendash-cms` ở `main`)
- **Phiên bản đề xuất:** **`0.8.0`** (`v0.8.0`, đồng bộ 7 workspace crates + `cms/Cargo.lock`)
- **Các nhóm thay đổi chính từ `v0.7.1` (`a4e0a10b`) đến `682bb339`:**
  - **Data Import Suite Waves 1–3 (`PR #829`, `#830`, `#831`):** migration `0003`, UI `#/tools/import`, WordPress WXR 1.2, WooCommerce CSV, Shopee `.xlsx`/`.csv`, Shopify Product CSV, tải ảnh an toàn và hoàn tác lô.
  - **Extensibility Hooks & Standard UI Slots Waves 1–3 (`PR #832`–`#835`):** đã đạt `Verified` trước đó tại [`2026-12-26-tier2-extensibility-hooks-verified.md`](2026-12-26-tier2-extensibility-hooks-verified.md).
  - **Củng cố bảo mật (4 lô PR `#836`, `#837`, `#838`, `#839`):** siết kiểm tra quyền RBAC/2FA/MCP/OAuth, giới hạn giải nén ZIP & trùng lặp entry cho Hub/Cloud Library, bảo vệ checkout/giữ hàng & namespace hook lõi Commerce, làm sạch HTML/rich text & CSP/chống clickjacking cho Admin và storefront, kiểm tra `min_sequence` cho UpdatesV2, chuẩn hóa kiểm tra đường dẫn nội bộ SSRF, cấu hình HTTP client an toàn và bổ sung invariant kiểm tra tự động trong `check-standards.py`.
  - **Đồng bộ tài liệu & dọn dẹp legacy (`PR #828`).**
- **4 đặc tả `Implemented` được nâng trạng thái lên `**Verified**`:**
  1. [`data-import-wave1-wp`](../designs/data-import-wave1-wp.md)
  2. [`data-import-wave2-commerce`](../designs/data-import-wave2-commerce.md)
  3. [`data-import-wave3-shopify`](../designs/data-import-wave3-shopify.md)
  4. [`docs-and-legacy-hygiene`](../designs/docs-and-legacy-hygiene.md)

---

## 1. Đồng bộ Phiên bản, Kiểm tra Tĩnh, License & Admin UI

| Hạng mục | Lệnh kiểm tra | Kết quả |
| --- | --- | --- |
| Đồng bộ phiên bản `0.8.0` | `python3 cms/scripts/bump-version.py 0.8.0 && python3 cms/scripts/bump-version.py --check` | **PASS**: `OK version 0.8.0 synchronized across crates and Cargo.lock` |
| Admin TypeScript & production build | `npm --prefix cms/admin run typecheck && npm --prefix cms/admin run build` | **PASS**: `0` lỗi `tsc`; Vite `555 modules transformed` trong `9.23s` |
| Cổng Tầng 1 (`check-tier1-fast.py`) | `python3 cms/scripts/check-tier1-fast.py` | **PASS**: **`19/19` cổng trong `39.66s`** (`admin-unit-tests` **30** suites, `cargo-fmt`, `i18n-strict`, `standards` + `--self-test`, `plans` + `--self-test`, `studio-blocks`, `theme-catalog`, `icons`, `skills-repo`, `public-docs`, `agent-artifacts`, `bump-version-self-test`, `run-tests-self-test`, `run-e2e-self-test`, `worktree-self-test`, `sdk-package-parity`, `git-diff-check`) |
| Kiểm tra license & phụ thuộc | `python3 cms/scripts/audit_licenses.py && python3 -m unittest discover -s cms/scripts -p 'test_*licenses.py'` | **PASS**: `{"inputs": 582, "issues": []}` · **`11/11` tests OK** (`0.084s`) |
| Tài liệu công khai & script đóng gói/deploy | `check_public_docs.py --check`, `package-release.py --self-test`, `verify-release-artifact.py --self-test`, `test-deploy-scripts.py --self-test`, `run-e2e.py --check-imports` | **PASS**: toàn bộ đạt |

---

## 2. Kiểm chứng Rust Workspace (`--release`), Ngân sách Schema & Binary Smoke

| Hạng mục | Lệnh & Chi tiết | Kết quả |
| --- | --- | --- |
| Ngân sách Schema biên dịch (`--release`) | `TMPDIR=/private/tmp cargo test --manifest-path cms/Cargo.toml --locked --release -p opendash-engine --lib storage::restore::budget_tests::compiled_schema_budget -- --nocapture` | **PASS** (`0.06s`): `NATIVE_SQLITE_VERSION=3.54.1`, `SCHEMA_BUDGET_USAGE objects=516 single_sql_bytes=5988 total_sql_bytes=204284` |
| Rust `--release` toàn workspace (Lần 1) | `TMPDIR=/private/tmp python3 cms/scripts/run-tests.py --group all --release` (Nextest ID `2b634df0-9d59-42af-b7d2-ed75cc61e804`, `3458.1s`) | Dừng fail-fast tại `1145/1396 tests run: 1144 passed (1 slow), 1 failed, 4 skipped`: `opendash-server::ops contact_sheets_backup_restore::backup_and_restore_preserves_sheet_secrets_disables_sync_and_marks_inflight_unknown` timeout `poll_job` (`180 × 100ms = 18s`) dưới `-j 4` |
| Tái kiểm cô lập bài test timeout (`--release`) | `TMPDIR=/private/tmp cargo nextest ... --release --test ops -E 'test(=contact_sheets_backup_restore::...)'` (Nextest ID `d7980bf7-ed7a-41f9-b457-69e7ab5f26f0`) | **PASS**: `1 test run: 1 passed, 99 skipped` (`17.792s`) |
| Rust `--release` toàn workspace (Lần 2, `--no-fail-fast`) | `TMPDIR=/private/tmp cargo nextest ... -j 4 --no-fail-fast --release --workspace --lib --tests` (Nextest ID `cbac4f27-c33e-42b6-8761-fe19c35bcc49`, `24` binaries) | **PASS**: **`1,396 tests run: 1,396 passed (3 slow), 0 failed, 4 skipped`** (`1800.202s`, `NEXTEST_RC=0`) |
| Binary `--release` nền (trước vá CSP) | `cargo build --manifest-path cms/Cargo.toml --locked --release --bin opendash` (`22m 02s`) | `opendash 0.8.0` · `157,263,696` bytes · SHA-256 `9edd2dd5cd351a133319bcea2062f156a82f3b46df009a89f08f33af8ef100db` |
| Binary `--release` sau vá hậu kiểm | `cargo build --manifest-path cms/Cargo.toml --locked --release --bin opendash` (`20m 37s`) | **PASS**: `opendash 0.8.0` · **`157,265,784` bytes** · SHA-256 **`372d4b89c31a7e1c6ef0ea7e203236d0233c6210780a1ce11c5a96f54f3a7fcb`** |
| Smoke test CLI/HTTP & security headers (binary sau vá) | `opendash --version`, `opendash check config`, `/api/health`, `HEAD /admin/` (cổng riêng `18809`, site tạm) | **PASS**: `{"status":"ok","database":"ready",...}`, `x-content-type-options: nosniff`, `x-frame-options: DENY`, `referrer-policy: same-origin`, `script-src 'self' http://127.0.0.1:18809 'sha256-eIRJEQaCNTJOcw3sZCuMtYcVilsoC/fvF0Swlm5kWA0=';` (không có `'unsafe-inline'`), `object-src 'none'; frame-ancestors 'none'; base-uri 'self'; form-action 'self'` |

---

## 3. Chrome Playwright E2E trên Binary `--release` (`13/13` bộ theo phạm vi PASS)

| # | Suite E2E | Baseline (`9edd2dd5`) | Tái kiểm sau vá (`372d4b89`) | Chứng cứ |
| --- | --- | --- | --- | --- |
| 1 | [`auth_security_reset_2fa_sessions_e2e.py`](../../cms/scripts/e2e/admin/auth_security_reset_2fa_sessions_e2e.py) | **PASS** | — | `PASS auth_security_reset_2fa_sessions_e2e` |
| 2 | [`session_boot_e2e.py`](../../cms/scripts/e2e/admin/session_boot_e2e.py) | **PASS** (`4/4`) | **PASS** (`4/4`) | `1440x900` & `390x844` guest/login/retry/2FA/Shared Summary |
| 3 | [`shell_dashboard_media_contact_e2e.py`](../../cms/scripts/e2e/admin/shell_dashboard_media_contact_e2e.py) | **PASS** (`9/9`) | — | Chạy với `--artifact-dir` tách riêng; `zero_console_and_page_errors: PASS` |
| 4 | [`official_update_center_e2e.py`](../../cms/scripts/e2e/admin/official_update_center_e2e.py) | **PASS** | — | `1440x900` & `390x844` (`OPENDASH_E2E_BINARY`, apply/rollback/overwrite/mobile) |
| 5 | [`data_import_wxr_e2e.py`](../../cms/scripts/e2e/admin/data_import_wxr_e2e.py) | **PASS** (`7/7`) | — | Preflight, import, SEO/sideload, `301`, rollback, `zero_page_errors` |
| 6 | [`data_import_commerce_e2e.py`](../../cms/scripts/e2e/admin/data_import_commerce_e2e.py) | FAIL (race chờ `"Rolled back"`) | **PASS** (`11/11`) | WooCommerce CSV, Shopee `.xlsx`, Shopify CSV preflight/sideload/rollback `404`, `zero_page_errors` |
| 7 | [`commerce_core_e2e.py`](../../cms/scripts/e2e/commerce/commerce_core_e2e.py) | **PASS** (`17/17`) | — | `OD-2026-000001`, VietQR IPN, digital download, refunds, `zero_browser_errors` |
| 8 | [`commerce_storefront_ux_e2e.py`](../../cms/scripts/e2e/commerce/commerce_storefront_ux_e2e.py) | **PASS** (`2/2`) | — | `opendash-starter` & `opendash-storefront` UX/a11y |
| 9 | [`open_extensibility_p4_e2e.py`](../../cms/scripts/e2e/plugins/open_extensibility_p4_e2e.py) | **PASS** (`3/3`) | — | Custom filter, multipart upload, plugin jobs retry, `zero_browser_errors` |
| 10 | [`open_plugin_ui_customer_templates_e2e.py`](../../cms/scripts/e2e/plugins/open_plugin_ui_customer_templates_e2e.py) | **PASS** (`6/6`) | — | Customer isolation, template override, iframe/declarative UI, CPT metabox |
| 11 | [`opendash_hub_publisher_e2e.py`](../../cms/scripts/e2e/ecosystem/opendash_hub_publisher_e2e.py) | **PASS** | — | `PASS opendash_hub_publisher_e2e.py` |
| 12 | [`cloud_template_library_e2e.py`](../../cms/scripts/e2e/ecosystem/cloud_template_library_e2e.py) | FAIL (CSP chặn `srcDoc` bridge) | **PASS** | `Built cloud-library: 3 templates`, chèn mẫu trong `#canvas`, không lỗi CSP |
| 13 | [`builder_ergonomics_e2e.py`](../../cms/scripts/e2e/studio/builder_ergonomics_e2e.py) | — | **PASS** | `cli_seed_idempotent`, `starter_theme_header_and_3col_non_regression`, `desktop_1440_*`, `mobile_390_*`, `zero_console_http_and_csp_errors` (`12s`) |

---

## 4. Ba Bản vá Hậu kiểm Tầng 2 (`feat/release-v0-8-0`)

1. **Cho phép đúng SHA-256 của Studio preview bridge trong Admin CSP ([`public_csp.rs`](../../cms/crates/opendash-server/src/routes/public_csp.rs), [`test-studio-ux.mjs`](../../cms/admin/scripts/test-studio-ux.mjs)):**
   - Do `<iframe id="canvas" sandbox="allow-scripts" srcDoc=...>` trên `about:srcdoc` giao thoa CSP của tài liệu cha (`Admin`) với `<meta>` CSP riêng của iframe, việc bỏ `'unsafe-inline'` khỏi `script-src` đã chặn script bridge hợp lệ của Studio (`eIRJEQaCNTJOcw3sZCuMtYcVilsoC/fvF0Swlm5kWA0=`).
   - Đã thêm hằng `STUDIO_PREVIEW_BRIDGE_SCRIPT_SHA256` vào `admin_html_csp_header` (vẫn cấm hoàn toàn `'unsafe-inline'` trong `script-src`), kèm unit test Rust (`routes::public_csp` **1/1 PASS**) và kiểm tra đồng bộ tự động giữa `previewFrameBridge.ts` và `public_csp.rs` trong `test-studio-ux.mjs`.
2. **Ổn định bước chờ hoàn tất rollback trong [`data_import_commerce_e2e.py`](../../cms/scripts/e2e/admin/data_import_commerce_e2e.py):**
   - Trước đó `to_contain_text("Rolled back")` trên toàn bảng khớp ngay dòng WooCommerce cũ khi rollback Shopee đang chạy, gây race với request `GET /product/shopee-e2e-bag`. Đã chờ modal đóng, nút rollback biến mất và **dòng đầu tiên (`tbody tr:first`)** chứa `"Rolled back"` ở cả 3 luồng WooCommerce, Shopee, Shopify.
3. **Tăng ngưỡng `poll_job` cho [`contact_sheets_backup_restore.rs`](../../cms/crates/opendash-server/tests/ops/contact_sheets_backup_restore.rs):**
   - Tăng từ `180` (`18s`, sát ngưỡng thực chạy `17.792s` ở `--release`) lên `600` (`60s`) đồng bộ với `phase2_digital_goods.rs` và `phase3_storefront_and_upgrade.rs`. Tái kiểm cô lập `740a9878`: **PASS (`16.830s`)**.

---

## 5. Các mục `NOT RUN` & Bước Tiếp Theo Sau Khi Owner Duyệt

- **`65/78` bộ Chrome Playwright E2E còn lại** ngoài 13 bộ đã chạy theo phạm vi `v0.8.0`.
- **[`studio_ux_polish_e2e.py`](../../cms/scripts/e2e/studio/studio_ux_polish_e2e.py):** script E2E cũ lỗi fixture (`KeyError: 'selection'` trên phản hồi `/api/admin/themes` hiện hành), chưa sửa trong PR phát hành; đã thay bằng `builder_ergonomics_e2e.py` (**PASS**).
- **Chạy lại toàn bộ `1,396` bài test Rust `--release`** sau bản vá `public_csp.rs` (theo quy tắc *Chạy lại có phạm vi* trong [`AGENTS.md`](../../AGENTS.md), phạm vi ảnh hưởng đã kiểm lại qua `routes::public_csp` **1/1**, `contact_sheets_backup_restore` **1/1**, `check-tier1-fast.py` **19/19** và `4/4` Chrome E2E trên binary sau vá).
- **Build đa nền tảng (Linux `x86_64`/`aarch64` musl, macOS arm64/x86_64, Windows x86_64, Docker distroless)** chạy trên GitHub Actions (`.github/workflows/release.yml`) khi Owner đẩy tag `v0.8.0`.
- **Xác minh receipt `OPENDASH_RELEASE_RIGHTS`** cho commit merge cuối cùng trên `main` và **đồng bộ feed `UpdatesV2`/`V1` (`docs/operations/updates/approved-v2.json`)** thực hiện sau khi bản phát hành GitHub `v0.8.0` được công bố.
