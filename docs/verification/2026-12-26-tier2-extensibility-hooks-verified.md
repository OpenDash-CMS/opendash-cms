# Báo cáo Kiểm chứng Tầng 2 (`--release`) & Vá Hậu kiểm: Extensibility Hooks & Standard UI Slots (`Waves 1–3`)

- **Ngày kiểm chứng:** 2026-12-26
- **Môi trường:** macOS (`Darwin x86_64`) · Cargo / `rustc` (`--locked`) · `cargo-nextest` · Node.js `v24.22.3` · `.venv-e2e` Playwright Chrome (`TMPDIR=/private/tmp`)
- **Mốc mã nguồn nền (`main`):** `fcd4f6891b17a11a17d7879e9a7b95be59c50c53` (`fcd4f689`, sau merge PR `#834` `feat/extensibility-hooks-wave3`)
- **Commit vá hậu kiểm Tầng 2:** `10ede7b1bcfb71f84f91a0d362e7c82e97bbc1a0` (`10ede7b1` trên nhánh `feat/tier2-commerce-registry-and-e2e`, worktree `worktrees/orion-tier2-commerce-registry-and-e2e`, giữ sạch `repos/opendash-cms` ở `main`)
- **4 đặc tả `Implemented` được nâng trạng thái lên `**Verified**`:**
  1. [`extensibility-hooks-master-plan`](../designs/extensibility-hooks-master-plan.md) — Lộ trình 3 Đợt mở rộng hệ thống hook/filter (`25 -> 62` điểm chặn chiến lược + `16` slot `od_hook` chuẩn phủ 7 miền, `0` SQL migration)
  2. [`extensibility-hooks-wave1`](../designs/extensibility-hooks-wave1.md) — Đợt 1: Declarative Admin & Login UI Slots, vòng đời Auth/User/Customer và Outbound Mail Hooks (`19` hook/filter)
  3. [`extensibility-hooks-wave2`](../designs/extensibility-hooks-wave2.md) — Đợt 2: Content Trash/Restore, Body Render, Navigation, Media/Taxonomy Lifecycles & SEO/Public Edge Hooks (`13` hook/filter)
  4. [`extensibility-hooks-wave3`](../designs/extensibility-hooks-wave3.md) — Đợt 3: `16` convention slot `od_hook` chuẩn (`body_open`, `header_after`, `footer_before`, `entry_*`, `archive_*`, `shop_*`, `product_*`, `cart_*`, `checkout_before_submit`, `order_received_after`) & `5` Commerce lifecycle/cart validation hooks mở rộng

---

## 1. Kiểm chứng Tầng 2 (`--release`) trên nền `main@fcd4f689`

### 1.1 Kiểm tra Tĩnh & Admin UI (`fcd4f689`)

| Hạng mục | Lệnh kiểm tra | Kết quả |
| --- | --- | --- |
| Cài lại dependency Admin (gitignored) | `npm --prefix cms/admin ci` | **PASS**: `84` packages, giữ nguyên `package-lock.json` |
| Cổng Tầng 1 nhanh (`check-tier1-fast.py`) | `python3 cms/scripts/check-tier1-fast.py` | **PASS**: **`19/19` cổng trong `84.06s`** (`standards`, `standards-self-test`, `theme-catalog`, `icons`, `skills-repo`, `plans`, `plans-self-test`, `public-docs`, `studio-blocks`, `agent-artifacts`, `bump-version-self-test`, `run-tests-self-test`, `run-e2e-self-test`, `worktree-self-test`, `cargo-fmt`, `i18n-strict`, `sdk-package-parity`, `admin-unit-tests` 30 suites, `git-diff-check`) |
| TypeScript & Admin production build | `npm --prefix cms/admin run typecheck && npm --prefix cms/admin run build` | **PASS**: `0` lỗi `tsc`; Vite build `555 modules transformed` trong `9.18s` |

### 1.2 Rust Workspace (`--release`), Ngân sách Schema & Binary Smoke (`fcd4f689`)

| Hạng mục | Lệnh & Chi tiết | Kết quả |
| --- | --- | --- |
| Rust `--release` toàn workspace (Lần 1) | `TMPDIR=/private/tmp python3 cms/scripts/run-tests.py --group all --release` (Nextest ID `82328252-ce97-409f-8cb5-12c0ec252385`, `2862.4s` gồm compile `--release`) | Dừng fail-fast tại `962/1368 tests run: 961 passed, 1 failed, 4 skipped`: `opendash-server::commerce phase2_digital_goods::digital_files_grants_claim_download_and_backup_restore_survival` timeout `poll_ops_job` (`18s` / `180 × 100ms`) khi chạy song song `-j 4` |
| Tái kiểm cô lập bài test timeout (`--release`) | `TMPDIR=/private/tmp cargo nextest --no-pager run --manifest-path cms/Cargo.toml --locked --show-progress=none --status-level pass --release --test commerce -E 'test(=phase2_digital_goods::digital_files_grants_claim_download_and_backup_restore_survival)'` (Nextest ID `d40d2112-d972-4a99-8ee4-613cc35f0587`) | **PASS**: `1 test run: 1 passed, 30 skipped` (`15.387s`) |
| Rust `--release` toàn workspace (Lần 2) | `TMPDIR=/private/tmp python3 cms/scripts/run-tests.py --group all --release` (Nextest ID `f286b8b6-87f2-4bb0-bbf5-6768a6682ec6`, `24` binaries) | **PASS**: **`1368 tests run: 1368 passed (2 slow), 0 failed, 4 skipped`** (`1775.275s` test / `1776.5s` tổng) |
| Ngân sách Schema biên dịch (`--release`) | `TMPDIR=/private/tmp cargo test --manifest-path cms/Cargo.toml --locked --release -p opendash-engine --lib storage::restore::budget_tests::compiled_schema_budget -- --nocapture` | **PASS** (`0.11s`): `NATIVE_SQLITE_VERSION=3.54.1`, `SCHEMA_BUDGET_USAGE objects=515 single_sql_bytes=5988 total_sql_bytes=204124` |
| Binary `--release` smoke | `TMPDIR=/private/tmp cargo build --manifest-path cms/Cargo.toml --locked --release --bin opendash` | **PASS** (`22m 33s`): `opendash 0.7.1`, kích thước `156,326,520` bytes, SHA-256 `30da185c6385ce90eae8ac2b5b963a9999e31ed1b3c2d40690a94643d1ec64ba` |

### 1.3 Chrome Playwright E2E trên Binary `--release` (`fcd4f689`) — `6/8` PASS, `2/8` Phát hiện Lỗi Cần Vá

- `python3 cms/scripts/run-e2e.py --check-imports`: **PASS** (`.venv-e2e`).

| # | Suite E2E | Kết quả trên `fcd4f689` | Chứng cứ / Chẩn đoán |
| --- | --- | --- | --- |
| 1 | [`open_extensibility_p4_e2e.py`](../../cms/scripts/e2e/plugins/open_extensibility_p4_e2e.py) | **PASS** | `browser_custom_filter_query_multipart_upload: PASS`, `plugin_jobs_fail_and_admin_retry: PASS`, `zero_browser_errors: PASS` |
| 2 | [`open_plugin_platform_e2e.py`](../../cms/scripts/e2e/plugins/open_plugin_platform_e2e.py) | **PASS** | `5/5` checks PASS (`ui_scaffold_edit_validate_reload`, `ui_enable_plugin`, `root_routes_db_crypto_cookie_redirect`, `live_reload_warm_worker_eviction`, `ui_delete_with_purge_data`) |
| 3 | [`open_plugin_ui_customer_templates_e2e.py`](../../cms/scripts/e2e/plugins/open_plugin_ui_customer_templates_e2e.py) | **PASS** | `6/6` checks PASS (`plugin_install_and_enable`, `customer_auth_isolation_and_storefront`, `theme_template_override`, `admin_sidebar_and_iframe_page`, `admin_declarative_plugin_page`, `cpt_metabox_create_handoff_and_db_save`) |
| 4 | [`plugin_icons_e2e.py`](../../cms/scripts/e2e/plugins/plugin_icons_e2e.py) | **PASS** | `PASS plugin packages, REST, HTTP/stdio MCP, picker, template, part, preview and lifecycle` |
| 5 | [`shell_dashboard_media_contact_e2e.py`](../../cms/scripts/e2e/admin/shell_dashboard_media_contact_e2e.py) | **PASS** | **`9/9` checks PASS** (`setup_primary_cta_and_password_toggle`, `cuj01`–`cuj05`, `mobile_390_zero_overflow_and_modal`, `editor_rbac_dashboard_and_palette`, `zero_console_and_page_errors`, chạy với `--artifact-dir` tách riêng) |
| 6 | [`commerce_theme_baseline.py`](../../cms/scripts/e2e/commerce/commerce_theme_baseline.py) | **PASS** | `13s`, PASS parity/preview/public/COD `50000` *(chạy trực tiếp các helper từ [`commerce_transactions_e2e.py`](../../cms/scripts/e2e/commerce/commerce_transactions_e2e.py))* |
| 7 | [`commerce_core_e2e.py`](../../cms/scripts/e2e/commerce/commerce_core_e2e.py) | **FAIL → Đã vá** | Fail ở assertion cuối `zero_browser_errors` do 2 request `GET /api/admin/ui-slots?view=cpt&type_key=product` trả `HTTP 400` khi mở `#/cpt/product/new` & edit sau `toggle_commerce(true)` không restart server |
| 8 | [`session_boot_e2e.py`](../../cms/scripts/e2e/admin/session_boot_e2e.py) | **FAIL → Đã vá** | Fail ở `390x844` dòng `155` (`page.wait_for_function("notices.length >= 2")`) với `EvalError` dưới CSP Admin do truyền chuỗi biểu thức trần thay vì arrow function |

---

## 2. Bản vá Hậu kiểm & Tái kiểm chứng (`feat/tier2-commerce-registry-and-e2e` @ `10ede7b1`)

1. **Đồng bộ `state.content_registry` trong Commerce toggle/purge ([`admin_settings.rs`](../../cms/crates/opendash-server/src/routes/commerce/admin_settings.rs)):** Nạp lại `*state.content_registry.write().await = content_storage::load_content_type_catalog(&state.db).await?;` ngay sau `toggle_commerce` và `purge_commerce_data`, kèm test hồi quy trong [`provisioning_and_products.rs`](../../cms/crates/opendash-server/tests/commerce/provisioning_and_products.rs) xác nhận `/api/admin/ui-slots?view=cpt&type_key=product` chuyển `400 -> 200 -> 400` ngay trên server đang chạy không cần restart.
2. **Sửa `wait_for_function` tuân thủ CSP Admin ([`session_boot_e2e.py`](../../cms/scripts/e2e/admin/session_boot_e2e.py)):** Chuyển 3 biểu thức chuỗi trần (`notices.length ...`) sang arrow function `"() => notices.length ..."` để Playwright không gọi `eval()` bị Admin CSP chặn ở lượt poll bất đồng bộ.
3. **Gia cố ngưỡng `poll_ops_job` & cô lập luồng Nextest `--release`:** Tăng timeout `poll_ops_job` từ `18s`/`30s` lên `60s` (`0..600 × 100ms`) trong [`phase2_digital_goods.rs`](../../cms/crates/opendash-server/tests/commerce/phase2_digital_goods.rs) và [`phase3_storefront_and_upgrade.rs`](../../cms/crates/opendash-server/tests/commerce/phase3_storefront_and_upgrade.rs), đồng thời thêm `threads-required = "num-test-threads"` cho nhóm test backup/restore `commerce` trong [`cms/.config/nextest.toml`](../../cms/.config/nextest.toml).

| Hạng mục tái kiểm chứng trên worktree (`10ede7b1`) | Lệnh kiểm tra | Kết quả |
| --- | --- | --- |
| Admin typecheck & build | `npm --prefix cms/admin run typecheck && npm --prefix cms/admin run build` | **PASS**: `555 modules transformed` (`8.25s`) |
| Rust format check | `cargo fmt --manifest-path cms/Cargo.toml --all --check` | **PASS** |
| Rust scoped tests (`run-tests.py --changed`) | `TMPDIR=/private/tmp python3 cms/scripts/run-tests.py --changed` | **PASS** (`869.9s`): `opendash-core` **318/318** (`73be8114`), `opendash-engine` `commerce` filters **13/13** (`521 skipped`, `4f567695`), `opendash-server` `routes::commerce` **3/3** (`49 skipped`, `c2a48e76`), `--test commerce --test wave3_hooks` **34/34** (`48821023`) — tổng **`368/368` passed** |
| Chrome Playwright E2E (`commerce_core` + `session_boot`) | `TMPDIR=/private/tmp cargo build --manifest-path cms/Cargo.toml --locked --bin opendash && python3 cms/scripts/run-e2e.py --check-imports && TMPDIR=/private/tmp python3 cms/scripts/run-e2e.py --suite commerce_core --suite session_boot --binary cms/target/debug/opendash` | **PASS**: `commerce_core_e2e.py` **`17/17` checks PASS** (`OD-2026-000001`, `zero_browser_errors: PASS`); `session_boot_e2e.py` **4/4 PASS** (`1440x900` & `390x844` guest/login/retry/2FA/Shared Summary) |
| Cổng Tầng 1 cuối cùng (cả code + verification docs) | `python3 cms/scripts/check-tier1-fast.py && git diff --check` | **PASS**: **`19/19` cổng PASS** (`0` cảnh báo/lỗi `check-plans.py`, `check-standards.py`, `i18n-strict`, `admin-unit-tests`) |

---

## 3. Các mục `NOT RUN` (Ngoài phạm vi đợt kiểm chứng này)

- **`70/78` bộ Chrome Playwright E2E còn lại** ngoài 8 bộ chọn theo phạm vi Wave 1–3 trong [`run-e2e.py`](../../cms/scripts/run-e2e.py).
- **Chạy lại toàn bộ `1,368` bài Rust `--release`** sau bản vá `10ede7b1` (vì bản vá chỉ động `admin_settings.rs` nạp `content_registry` và ngưỡng/helper test; theo quy tắc *Chạy lại có phạm vi* trong [`AGENTS.md`](../../AGENTS.md), phạm vi bị ảnh hưởng đã được kiểm chứng đầy đủ qua `run-tests.py --changed` **`368/368`** và 2 Chrome E2E tái kiểm trên nền kết quả `1368/1368` của `fcd4f689`).
- **Đóng gói phát hành (release bundle/tarball, bump tag)** và khởi động lại demo site ở `$MAIN`.
