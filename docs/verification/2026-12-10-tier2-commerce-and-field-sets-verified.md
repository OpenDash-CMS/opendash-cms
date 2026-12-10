# Báo cáo Kiểm chứng Gộp Tầng 2 (`--release`): Commerce Core, Storefront UI, Legacy M5–M8 Cleanup & Block Field Sets Waves 1–3 (`PR #742`–`#748`)

- **Ngày kiểm chứng:** 2026-12-10
- **Môi trường:** `Darwin 24.6.0 x86_64` (`macOS 15.8.2`) · Rust `1.99.1 (58cf8f9c3 2026-10-13)` · Cargo `1.99.1` · `cargo-nextest 0.9.152` · Node.js `v24.22.3` (`npm 11.19.1`, `vite/6.4.6`) · Playwright `1.65.2` + Headless Chrome `158.0.8127.108` · SQLite `3.51.3`
- **Mốc mã nguồn & Phạm vi đối chiếu:**
  - Nền `origin/main` ban đầu (`PR #748`): `ead15d7bbd73d2818be497637656b72015ecb471`
  - Commit chỉnh test trước đợt chạy chính: `92dc31c623e47a444efafb78574fb197bc8f0573`
  - **Commit kiểm chứng đầy đủ Tầng 2 (`--release` workspace + binary + 6 Chrome E2E):** `476ae82626a2fd0efdbe7b9e1f32fb5cc1c610db`
  - **Commit đồng bộ `origin/main` (`ed498755`, PR `#749` `feat/field-sets-docs-mcp-sync`) + kiểm tra lại có phạm vi:** `94457d48c7d7255d7844815cbfcc844d354d2956`
- **Phiên bản phần mềm:** `0.3.0` (giữ nguyên phiên bản crate, không bump release tag)
- **Đường dẫn kiểm chứng:** Worktree cô lập `orion-tier2-post-v030-verified` (`chore/tier2-post-v030-verified`), giữ sạch repo gốc `main`
- **Phạm vi 8 đặc tả được chốt lên `Verified` (`PR #742`–`#748`):**
  1. [Block Field Sets Wave 3 (`block-field-sets-wave3.md`)](../designs/block-field-sets-wave3.md) — `PR #748`
  2. [Legacy M5–M8 Retirement Level 3 (`legacy-m5-m8-cleanup.md`)](../designs/legacy-m5-m8-cleanup.md) — `PR #747`
  3. [Block Field Sets Wave 2 (`block-field-sets-wave2.md`)](../designs/block-field-sets-wave2.md) — `PR #746`
  4. [Block Field Sets Engine & Wave 1 (`block-field-sets-wave1.md`)](../designs/block-field-sets-wave1.md) — `PR #745`
  5. [Core-First Storefront UI (`commerce-core-storefront-ui.md`)](../designs/commerce-core-storefront-ui.md) — `PR #743`
  6. [OpenDash Commerce Core Phase 3 (`opendash-commerce-phase3.md`)](../designs/opendash-commerce-phase3.md) — `PR #742`
  7. [OpenDash Commerce Core Phase 2 (`opendash-commerce-phase2.md`)](../designs/opendash-commerce-phase2.md) — `PR #742`
  8. [OpenDash Commerce Core Phase 1 (`opendash-commerce-core.md`)](../designs/opendash-commerce-core.md) — `PR #742`

---

## 1. Sửa lỗi phát hiện trong đợt kiểm chứng

Trong quá trình chạy kiểm chứng Tầng 2 (`--release`), phát hiện và khắc phục **1 race concurrency thực tế** trong runtime plugin worker cùng **2 lỗi test bị lệch/nhạy tải**:

1. **Vá race hủy `ProcessGuard` khi spawn/checkout plugin worker (`476ae826`):**
   - **Triệu chứng:** Khi chạy `run-tests.py --group all --release` dưới tải `-j 4` (Nextest ID `a59602d4-38c3-44bf-b818-85d99c649e37`), bài test `opendash-server::plugin extensibility_e2e::cuj1_secret_store_redaction_async_webhook_and_maintenance_drain` fail tại `cms/crates/opendash-server/tests/plugin/extensibility_e2e.rs:1035` với thông báo `maintenance drain took 5.012970607s` (vượt ngưỡng `< 5s`).
   - **Nguyên nhân gốc:** Trong cửa sổ giữa `std::thread::Builder::spawn` (hoặc `pooled.child.take()`) và `*active_child_ref.lock() = Some(child)`, `ProcessGuard::cleanup()` có thể gán `cancellation_token = true` (`SeqCst`) rồi khóa `self.child` lúc vẫn là `None` trước khi đợi `handle.join()`. Worker thread sau đó ghi đè `child` mà không kiểm tra `cancellation_token`, khiến tác vụ HTTP treo chạy đủ ngân sách `5.0s` của `DISPATCH_ADMISSION_BUDGET`. Ngoài ra `worker_pool.rs:507` gọi `watch_rx.changed()` có thể bỏ lỡ tín hiệu hủy đã ở trạng thái `true`.
   - **Khắc phục:** Bổ sung hàm khóa mutex tuần tự hóa `install_active_child_checked` tại [`cms/crates/opendash-engine/src/plugin/runtime/wasm_imports.rs`](../../cms/crates/opendash-engine/src/plugin/runtime/wasm_imports.rs) (97 LOC), áp dụng vào `spawn_persistent_worker` + `WarmWorkerPool::run_blocking` và thay `watch_rx.changed()` bằng `crate::hooks::wait_watch_bool(&mut watch_rx, true)` tại [`cms/crates/opendash-engine/src/plugin/runtime/worker_pool.rs`](../../cms/crates/opendash-engine/src/plugin/runtime/worker_pool.rs) (599 LOC, giữ dưới trần 600 LOC). Kiểm tra lại đạt `check-standards.py`, `run-tests.py --check`, và vượt qua toàn bộ suite `--release`.
2. **Đồng bộ ngưỡng test JS `MixedBody` (`92dc31c6`):**
   - **Triệu chứng:** [`cms/admin/scripts/test-mixed-body-editor.mjs`](../../cms/admin/scripts/test-mixed-body-editor.mjs#L48-L50) fail vì vẫn kiểm tra chuỗi `'a'.repeat(384 * 1024 + 1)` từ ngưỡng cũ 384 KiB trước commit `e3577c7d`, trong khi `BLOCK_BODY_BYTES` của `mixedBodyCodec.ts` và `MAX_BUILDER_BLOCK_BODY_BYTES` trong Rust đã đồng bộ lên `8 MiB` (`8 * 1024 * 1024`).
   - **Khắc phục:** Cập nhật test dùng `codec.BLOCK_BODY_BYTES + 1` và kiểm khớp thông báo `/Body exceeds 8 MiB/`.
3. **Gia cố vòng polling bất đồng bộ trong test projection plugin (`92dc31c6`):**
   - **Triệu chứng:** Trong lần chạy lạnh đầu tiên (Nextest ID `38948e8c-9e30-4c63-a316-48330ee06ece`), `opendash-server::plugin pipelines_and_projections::s03_projections_seo_jsonld_escape_noindex_entry_ext_and_lifecycle` fail dưới tải `-j 4` tại dòng `1003` (`Deadline 6s` thoát vòng lặp âm thầm không `assert_eq!(count, 2)`, hoặc đọc ngay khoảng trống giữa `tx.commit().await` và `SiteCacheEpoch::global().bump()`).
   - **Khắc phục:** Nâng `deadline` và `deadline_en` lên `20s`, `assert_eq!(last_count, 2, ...)` sau vòng lặp DB, và poll `GET /proj-post` tới khi nhận đủ `Proj Post|ext=vip|missing=ok`.

---

## 2. Kiểm chứng Admin UI, JS Tests, Governance & Packaging

| Hạng mục | Lệnh chạy | Kết quả thực tế | Trạng thái |
| :--- | :--- | :--- | :--- |
| React Admin deps, typecheck & Vite build | `npm --prefix cms/admin ci && npm --prefix cms/admin run typecheck && npm --prefix cms/admin run build` | `tsc --noEmit` + `tsc && vite build` (`475 modules transformed`, `0` lỗi) | **PASS** |
| Admin JS unit suites (6 npm scripts / 7 files) | `npm --prefix cms/admin run test:{fields,media-preview,nav,public-blocks,studio-ux,studio-components}` | `15` + `5` + `13` + `8/8 suites` (`test-public-blocks-js`) + `20` + `8` = `61` node:test passes + `8/8` suites | **PASS** |
| Admin JS unit suites (14 `node --test` files còn lại, 2 batch) | `node --test cms/admin/scripts/test-*.mjs` (batch 1: 7 files; batch 2: 7 files) | Batch 1: `42/42` passes (gồm `test-mixed-body-editor.mjs`); Batch 2: `35/35` passes (tổng 21/21 files JS: `138` passes + `8/8` suites) | **PASS** |
| Cổng Tầng 1 nhanh (`check-tier1-fast.py`) | `python3 cms/scripts/check-tier1-fast.py` | **14/14** cổng (`standards` + `--self-test`, `plans` + `--self-test`, `agent-artifacts`, `bump-version`, `run-tests`, `worktree`, `theme-kit`, `cargo-fmt`, `i18n-strict`, `sdk-package-parity`, `git-diff-check`) | **PASS** |
| Đồng bộ hợp đồng Skills ↔ Rust Core (`sync_contract_check.py`) | `python3 .agents/skills/opendash-theme-authoring/scripts/sync_contract_check.py --self-test && python3 .agents/skills/opendash-theme-authoring/scripts/sync_contract_check.py` | `ok: true` (`theme_manifest_fields: 32`, `block_schema_fields: 13`, `builtin_core_blocks: 69`, `core_field_sets: 20`, `plugin_manifest_fields: 23`, `plugin_permissions_fields: 27`, `0` drift) + `1/1` self-test | **PASS** |
| Kiểm định chất lượng Theme & Plugin (`--self-test`) | `python3 .agents/skills/opendash-theme-authoring/scripts/check_theme_quality.py --self-test && python3 .agents/skills/opendash-plugin-authoring/scripts/check_plugin_quality.py --self-test` | `4/4` tests (Theme) + `7/7` tests (Plugin) | **PASS** |
| Đóng gói, artifact & Dev Launcher self-tests | `python3 cms/scripts/{package-release,verify-release-artifact,test-deploy-scripts}.py --self-test && python3 -m unittest cms/scripts/test_dev_launcher.py` | Đều PASS (`test_dev_launcher`: `11/11` tests OK) | **PASS** |

---

## 3. Kiểm chứng Rust Workspace (`--release`) & Ngân sách Schema

| Kiểm tra | Commit | Lệnh & Chi tiết | Kết quả |
| :--- | :--- | :--- | :--- |
| Full Rust Workspace (`--release`) | `476ae826` | `TMPDIR=/private/tmp python3 cms/scripts/run-tests.py --group all --release` (Nextest run ID `7c68ee65-6a91-405b-92ca-b09383127912`, `582.743s` test execution / `2358.0s` tổng; 22 binaries, `-j 4`) | **PASS (`1145 passed, 0 failed, 3 skipped`)** |
| Ngân sách Schema biên dịch | `476ae826` | `TMPDIR=/private/tmp cargo test --manifest-path cms/Cargo.toml --locked --release -p opendash-engine --lib storage::restore::budget_tests::compiled_schema_budget -- --nocapture` | **PASS (`0.48s`)**: `NATIVE_SQLITE_VERSION=3.51.3`, `SCHEMA_BUDGET_USAGE objects=468 single_sql_bytes=5988 total_sql_bytes=193421` (`468 / 1,024 = 45.7%`) |
| Kiểm tra lại có phạm vi hậu `PR #749` (`ed498755`) | `94457d48` | `TMPDIR=/private/tmp cargo test --manifest-path cms/Cargo.toml --locked --release -p opendash-core --lib` *(sau khi merge `origin/main` `ed498755` vốn chỉ cập nhật `schemas.rs::ai_docs_markdown()` và 4 file `.md`)* | **PASS (`274 passed, 0 failed, 0 ignored` trong `0.05s`, gồm `schemas_match_live_block_and_theme_contracts_and_ai_docs`)** |

**Danh sách 3 bài test `#[ignore]` được bỏ qua đúng thiết kế:**
1. `opendash-engine`: `storage::seo::sitemap_index_tests::sitemap_index_working_allocations` — `#[ignore = "explicit single-threaded Rust working-allocation campaign"]`
2. `opendash-server`: `metadata_middleware_benchmark_tests::qualify_metadata_response_with_real_catalogs_and_observed_source_queries` — `#[ignore = "Run isolated with --include-ignored; uses the process-wide source cache and epoch"]`
3. `opendash-server` (`theme`): `starter_typed_urls::actual_old_new_old_binary_roundtrip_preserves_data_and_cas` — `#[ignore = "requires external OPENDASH_STARTER_V100_BIN legacy binary"]`

---

## 4. Kiểm chứng Trình duyệt Thực tế (Chrome Playwright E2E trên Binary `--release`)

Tất cả **6/6** suite chạy tuần tự trên Headless Chrome `158.0.8127.108` trỏ trực tiếp tới `--binary cms/target/release/opendash` (commit `476ae826`), tổng thời gian `1m05s`, `0` lỗi console/HTTP/CSP:

| Suite E2E | Lệnh chạy | Kết quả thực tế | Trạng thái |
| :--- | :--- | :--- | :--- |
| Commerce Core + Phase 2 & 3 | `commerce_core_e2e.py --binary cms/target/release/opendash` | `15/15` hạng mục PASS (`OD-2026-000001`, VietQR webhook IPN, reviews JSON-LD, partial refund/CSP print, toggle off/on preserve data, mobile 0 overflow, 0 browser errors) | **PASS** |
| Block Field Sets Wave 1 | `block_field_sets_wave1_e2e.py --binary cms/target/release/opendash` | `5/5` kiểm tra PASS (`studio_list_entry_card_display_pruned_vi`, `studio_product_list_slider_vi`, `studio_custom_block_core_l10n_fallback_vi`, `public_slider_and_responsive_320px`, `zero_browser_errors`) | **PASS** |
| Block Field Sets Wave 2 | `block_field_sets_wave2_e2e.py --binary cms/target/release/opendash` | `5/5` kiểm tra PASS (`studio_custom_theme_icon_picker_and_save`, `public_wave2_render_and_responsive_320px`, `theme_switch_public_missing_icon_suppressed`, `theme_switch_studio_preview_placeholder`, `zero_browser_errors`) | **PASS** |
| Block Field Sets Wave 3 | `block_field_sets_wave3_e2e.py --binary cms/target/release/opendash` | `4/4` kiểm tra PASS (`studio_mode2_save_and_base_to_md`, `studio_pagination_none_placeholder`, `public_routes_desktop_and_320px`, `zero_browser_errors`) | **PASS** |
| Studio Interactive Blocks | `studio_interactive_blocks_e2e.py --binary cms/target/release/opendash` | `12/12` kiểm tra PASS (`starter_5_marketing_blocks_zero_js_and_csp`, Drawer, Tabs, Slider, Lightbox, Share, Popup Video/Contact/Backdrop/Cross-page, Studio reveal, `zero_public_http_and_csp_errors`) | **PASS** |
| Direct Storage Format 2 | `direct_storage_e2e.py --binary cms/target/release/opendash --artifacts /private/tmp/od-tier2-direct-storage` | `1/1` PASS (`chrome_format2_package_lifecycle_and_calendar_media`); đã dọn thư mục tạm | **PASS** |

---

## 5. Kiểm chứng Binary `--release` & CLI/Package Smoke

- **Binary `--release` (`476ae826`):** `cms/target/release/opendash` (`opendash 0.3.0`)
  - Kích thước: `142,078,560` bytes (`135M`)
  - SHA-256: `37ddf20bfc7e7dd0bee2bdae5eb0c1f530ae937a78ae1c5f35bf2997b6cfecad`
- **Kiểm định Theme (`opendash check theme` + `check_theme_quality.py`):** **4/4** theme hoạt động PASS với `0 errors`:
  - `cms/crates/opendash-server/src/builtin_themes/opendash-starter` (`theme_id: opendash-starter`, `2.0.0`)
  - `cms/examples/themes/opendash-starter-theme` (`theme_id: opendash-starter-theme`, `1.2.0`)
  - `cms/examples/themes/opendash-storefront-theme` (`theme_id: opendash-storefront`, `1.0.0`, kèm `featured_categories`/`product_showcase`/`store_hero` & `opendash-storefront/featured-drop`)
  - `cms/examples/themes/theme-js-starter` (`theme_id: theme-js-starter`, `1.1.0`, `has_functions: true`)
- **Kiểm định Plugin (`opendash check plugin` + `check_plugin_quality.py`):** **2/2** plugin hoạt động PASS với `0 errors`:
  - `cms/examples/plugins/plugin-js-example` (`manifest_schema: 3`, `1.0.0`)
  - `cms/examples/plugins/vietqr-webhook-plugin` (`manifest_schema: 4`, `0.1.0`, `0 warnings`)
- **Smoke CLI & HTTP trên site cô lập (`/private/tmp/od-tier2-smoke-68140`, port `18991`):**
  - `opendash init "$TMP_SITE" --port 18991 --origin http://127.0.0.1:18991 --lang vi --title "Tier2 Smoke"` → `config/site.json` hợp lệ.
  - `opendash serve --site "$TMP_SITE" --port 18991` → `GET /api/health` trả `{"status":"ok","database":"ready","setup_required":true,...}`, `GET /admin/` trả `HTTP 200`, `opendash healthcheck --port 18991 --json` trả `{"ok":true,"status":200,...}`, `opendash --site "$TMP_SITE" doctor --json` trả `"ok": true` (DB `1,888,256 bytes`), dừng tiến trình và dọn sạch thư mục tạm.

---

## 6. Mục `NOT RUN` & Giới hạn Phạm vi

- **`NOT RUN` — Linux `x86_64-unknown-linux-musl` static bundle & Docker distroless smoke (`build-release-linux.sh` / `.github/workflows/release-validation.yml`):** Chưa chạy trên máy macOS `x86_64` cục bộ; thuộc luồng Linux CI/release container.
- **`NOT RUN` — Bump phiên bản crate & phát hành GitHub Release tag:** Không nằm trong phạm vi đợt nghiệm thu gộp Tầng 2 hậu `v0.3.0` (giữ nguyên `0.3.0`).
- **`NOT RUN` — Build lại toàn bộ workspace `--release` sau merge `PR #749` (`ed498755`):** `PR #749` chỉ cập nhật chuỗi tài liệu tĩnh `ai_docs_markdown()` trong `opendash-core` + 4 file Markdown (không sửa logic runtime/DB/Admin), nên đã áp dụng chạy lại có phạm vi `cargo test --locked --release -p opendash-core --lib` (`274/274` PASS) tại `94457d48` theo quy tắc `AGENTS.md` §4.
