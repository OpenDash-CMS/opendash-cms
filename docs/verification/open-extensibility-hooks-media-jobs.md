# Kiểm chứng Tính năng: Package 4 — Open Extensibility Bus (Custom Hooks, Multipart Media Uploads, Taxonomy Write & Persistent Plugin Jobs)

- **Spec thiết kế:** [`open-extensibility-hooks-media-jobs.md`](../designs/open-extensibility-hooks-media-jobs.md) ([`ADR-0023`](../decisions/ADR-0023-open-extensibility-hooks-media-and-jobs.md))
- **Nhánh triển khai:** `feat/open-extensibility-hooks-media-jobs` (trên nền `origin/main@22d93c80e` sau Package 3 [`#694`](https://github.com/thientran2359/opendash-cms/pull/694) & CodeGraph standardization [`#695`](https://github.com/thientran2359/opendash-cms/pull/695))
- **Commits theo Slice:**
  - `9d7ccddb1` — Duyệt đặc tả `open-extensibility-hooks-media-jobs.md` & `ADR-0023`
  - `d5a228a27` — Slice S01 (Dynamic Custom Hooks/Filters Bus + `priority`, `HookEventId`, `nested_custom_hook_semaphore` `dispatch_depth <= 4`, `od.on`/`od.addFilter`/`od.emit`/`od.applyFilters`, chặn leo thang quyền)
  - `c5989eea9` — Slice S02 (`axum::body::Body` stream guard, parser RFC 7578 `multipart/form-data`, `TempUploadStore` + single-use `upload_token`, `od.media.{upload, delete}`, `media/ingest.rs` & SHA-256 dedup preservation)
  - `3f127c53b` — Slice S03 (`od.taxonomy.{create, update, delete}` via internal actor + `MutationLease`, `od.content.list` QueryBuilder filters `taxonomy_key`/`term_slug`/`search`/`sort`/scalar `field_filters` + ACL & `limit <= 100`, `PatchField` null clearing)
  - `e29f53ffe` — Slice S04 (`0077_plugin_jobs.sql`, `storage/plugin/jobs.rs`, `plugin/jobs.rs`, `routes/plugin/jobs.rs`, `od.onJob`/`od.jobs.{enqueue, status}`, `PluginJobWakeup`, Public privilege fence, wildcard `permissions.http` port `80`/`443` & hardened SSRF/internal path checks)
  - `feat(p4-s05)` — Slice S05 (TS/Rust SDKs + `MockP4State`, `schemas.rs`, `PLUGIN_ABI.md`, `M8_WRITER_INVENTORY.md`, `l10n` strict, `bootstrap_js.rs` `_CORE_FILTERS`, `tests/plugin/extensibility_p4.rs`, `tests/plugin_egress_ssrf.rs`, `cms/scripts/open_extensibility_p4_e2e.py`, đồng bộ assertion migration `76 -> 77` / `405 -> 409` và biên bản kiểm chứng)

---

## 1. Môi trường & Đường dẫn mã trọng tâm

- **OS:** macOS (Apple Silicon) · `TMPDIR=/private/tmp RUST_TEST_THREADS=1` · Cargo `--locked` · Node/Vite (`cms/admin`) · Headless Chromium Playwright (`.venv-e2e`).
- **Đường dẫn mã chính:**
  - `cms/migrations/0077_plugin_jobs.sql`
  - `cms/crates/opendash-core/src/{hooks.rs,schemas.rs,plugin/{permissions.rs,permissions_validate.rs,routes_actions.rs,field_access.rs},theme/{manifest.rs,enqueue.rs}}`
  - `cms/crates/opendash-plugin-sdk/src/{host_p4.rs,mock_ext.rs,mock.rs,lib.rs}` · `cms/sdk/js/opendash.d.ts`
  - `cms/crates/opendash-server/src/{app.rs,main.rs,state.rs,hooks/,media/ingest.rs,storage/{entries/,taxonomy/,plugin/{jobs.rs,read/hook_subscriptions.rs},restore.rs},routes/{public.rs,api_v1/media.rs,extensions/multipart.rs,plugin/jobs.rs},plugin/{jobs.rs,egress.rs,host_ops/,js_runtime/{bootstrap_js.rs,bootstrap_sdk_ext.rs},runtime/}}`
  - Tests & E2E: `cms/crates/opendash-server/tests/{plugin/extensibility_p4.rs,plugin_egress_ssrf.rs}` & `cms/scripts/open_extensibility_p4_e2e.py`

---

## 2. Kết quả Kiểm chứng Thực tế (Tier 1 Workspace + Chrome Playwright E2E)

| Kiểm tra | Lệnh / Mục tiêu | Kết quả | Chi tiết quan sát trực tiếp |
|---|---|---|---|
| **Standards & Guardrails** | `python3 cms/scripts/check-standards.py && python3 cms/scripts/check-standards.py --self-test` | **PASS** | `0` vi phạm LOC (`<= 600` / baseline), SQL, I/O, dependency, fetch; `43` mutation + `16` public Origin + `10` delegated CSRF self-tests PASS. |
| **Plans & Artifacts** | `python3 cms/scripts/check-plans.py && --self-test && python3 .agents/scripts/check-agent-artifacts.py` | **PASS** | `13` plan fixtures + artifact hygiene PASS. |
| **Formatting & Whitespace** | `cargo fmt --manifest-path cms/Cargo.toml --all --check && git diff --check` | **PASS** | Sạch `rustfmt` & whitespace. |
| **i18n Strict & Completeness** | `node cms/scripts/check-i18n.mjs --strict && node cms/admin/scripts/test-i18n-completeness.mjs` | **PASS** | `candidates=16142`, `classified=329`, `catalogs=9`, **`failures=0`**; JS i18n completeness **`15/15` PASS**. |
| **Admin Typecheck & Build** | `npm --prefix cms/admin run typecheck && npm --prefix cms/admin run build` | **PASS** | `0` TS errors; Vite build thành công (`9.00s`). |
| **Schema Budget (`0077`)** | `cargo test --locked -p opendash-server --bin opendash storage::restore::budget_tests::compiled_schema_budget -- --nocapture` | **PASS** | `SCHEMA_BUDGET_USAGE objects=409 single_sql_bytes=5988 total_sql_bytes=176115` (`1 passed; 0 failed`, thấp xa ngưỡng `768`/`1,024`). |
| **`opendash-core` & `opendash-plugin-sdk`** | `cargo test --locked -p opendash-core -p opendash-plugin-sdk` | **PASS** | `opendash-core` **`226/226`** (`0.57s`); `opendash-plugin-sdk` **`10/10`** (`0.00s`, gồm `p4_sdk_wrappers_work_on_mock_host`). |
| **`opendash-server` bin unit** | `cargo test --locked -p opendash-server --bin opendash -- --test-threads=1` (+ re-run `storage_migration::tests`) | **PASS** | `515/516` (`2` ignored, `465.69s`) + re-run `actual_schema_0068_converts_and_preserves_content_ids_files_and_plugin_state` **`1/1`** (`17.24s`) sau cập nhật `405 -> 409` = **`516/516`** (`2` ignored). |
| **Tests Plugin & Egress** | `cargo test --locked -p opendash-server --test plugin --test plugin_egress_ssrf -- --test-threads=1` | **PASS** | `--test plugin` **`40/40`** (`303.47s`, gồm `extensibility_p4::*` & `unified_js_runtime::*`); `--test plugin_egress_ssrf` **`2/2`** (`0.08s`, gồm `p4_wildcard_http_ports_ipv6_transition_and_internal_paths`). |
| **Tests Content & Ops** | `--test content` (+ re-run `c4_upgrade_0040_to_0041`) & `--test ops` | **PASS** | `--test content` `53/54` (`257.81s`) + re-run `c4_upgrade_0040_to_0041...` **`1/1`** (`8.64s`) sau cập nhật `76 -> 77` = **`54/54`**; `--test ops` **`38/38`** (`280.31s`). |
| **Các `tests/*.rs` còn lại** | `cargo test --locked -p opendash-server --test builder --test i18n --test site_media_seo --test seo_* --test theme` | **PASS** | `builder` **`25/25`** (`162.10s`) · `i18n` **`19/19`** (`109.20s`) · `seo_authoring_foundation` **`4/4`** (`24.67s`) · `seo_mcp_proposals` **`2/2`** (`11.59s`) · `seo_mcp_transport` **`4/4`** (`20.31s`) · `seo_sitemap_consistency` **`4/4`** (`31.10s`) · `seo_sitemap_large_site` **`3/3`** (`37.50s`) · `site_media_seo` **`25/25`** (`203.09s`) · `theme` **`112/112`** (`1` ignored, `332.58s`). |
| **Tổng cộng Rust Workspace** | Toàn bộ 16 test targets (`crates` + `bin` + `13` integration binaries) | **PASS** | **`1,084 passed; 0 failed; 3 pre-existing ignored`** (không sửa mã production nào sau các lần chạy PASS của từng target). |
| **Chrome Playwright E2E** | `../.venv-e2e/bin/python cms/scripts/open_extensibility_p4_e2e.py --binary "$PWD/cms/target/debug/opendash"` | **PASS** | **`3/3 PASS`**: `browser_custom_filter_query_multipart_upload`, `plugin_jobs_fail_and_admin_retry`, `zero_browser_errors`. |

---

## 3. Đối chiếu Drift (`/egm-drift-report`) & Giới hạn

- **Kiểm tra drift so với [`open-extensibility-hooks-media-jobs.md`](../designs/open-extensibility-hooks-media-jobs.md):** `0` drift kiến trúc hay hợp đồng; cả 4 trụ cột S01–S04, ranh giới bảo mật, `0` dependency mới và migration `0077_plugin_jobs.sql` khớp 100% đặc tả.
- Các chỉnh sửa phát hiện khi chạy Tầng 1 đều được vá gọn: thêm `"filter:content/prepare_save"` vào `_CORE_FILTERS` trong `bootstrap_js.rs` để giữ nguyên nhánh payload chuẩn của filter lõi, và cập nhật 2 test cũ hardcode số migration (`76 -> 77` trong `provider_taxonomy_and_routes.rs` & `migration_and_restore.rs`) và số object schema (`405 -> 409` trong `storage_migration/tests.rs`).
- **Tier 2 (`python3 cms/scripts/run-tests.py --group all --release`):** **`NOT RUN`** trên Feature PR này theo quy định gom đợt release trong [`AGENTS.md`](../../AGENTS.md).
- **`node cms/scripts/codegraph-index-docs.mjs` / `codegraph sync`:** Dành cho bước đồng bộ sau merge vào `main` theo quy trình 7 bước.
