# Kiểm chứng Tính năng: Package 3 — Plugin Admin UI, Editor Metaboxes, Customer Accounts & Theme-Overridable Templates

- **Spec thiết kế:** [`open-plugin-ui-metabox-customer-templates.md`](../designs/open-plugin-ui-metabox-customer-templates.md) ([`ADR-0022`](../decisions/ADR-0022-plugin-admin-ui-customer-isolation-and-templates.md))
- **Nhánh triển khai:** `feat/open-plugin-ui-metabox-customer-templates` (trên nền `main@a3eb150d6` sau Package 2 [`#691`](https://github.com/thientran2359/opendash-cms/pull/691))
- **Commits:**
  - `5c646d598` — Slice S01 (`0076_customer_accounts.sql`, `/api/customer/*`, `/api/admin/customers*`, `od.customer.*`, `od_customer()`)
  - `41be4797f` — Slice S02 (3-tier plugin templates `templates/plugins/<id>/...`, `od.renderTemplate`, `PluginFallback`, `/api/p/*` standalone fence)
  - `3f0d19f80` — Slice S03 (`admin_extensions.admin_pages`, `GET /api/admin/plugin-pages`, `/api/p/*` admin iframe CSP & `window.__OD_ADMIN__`, dynamic `ui-schema`)
  - `0b5acdce5` — Slice S04 (`editor_panels` `mode: "metabox"`, `PluginMetaboxPanel`, post-commit save & create-to-`/edit` handoff)
  - `c1ce567cc` — Slice S05 (SDK `opendash.d.ts` & `opendash-plugin-sdk`, `schemas.rs`, `PLUGIN_ABI.md`, `M8_WRITER_INVENTORY.md`, i18n strict, 3 bộ Rust integration tests + Chrome Playwright E2E + vá tương thích phát hiện qua Tầng 1: `theme_layout.rs`, `actions.rs`, `trusted_loader.rs`, `plugin_egress_ssrf.rs`, `PanelRegionRenderer.tsx`)
  - `1d1b6b5d8` — Merge `origin/main` ([`#692`](https://github.com/thientran2359/opendash-cms/pull/692) `feat/admin-ui-batch1-polish`) & giữ đồng bộ `SITEMAP.md`/`cms/admin`/`cms/l10n`

---

## 1. Môi trường & Đường dẫn mã chính

- **OS:** macOS (Apple Silicon) · Rust/Cargo `--locked` + Node/Vite (`cms/admin`) + Headless Chromium Playwright (`.venv-e2e`).
- **Đường dẫn mã trọng tâm:**
  - `cms/migrations/0076_customer_accounts.sql`
  - `cms/crates/opendash-core/src/{admin_extensions.rs,schemas.rs,content/{editor_projection/layout_types.rs,roles/{editor_panels.rs,panel_projection.rs}},plugin/{permissions.rs,routes_actions.rs}}`
  - `cms/crates/opendash-plugin-sdk/src/{host_ext.rs,lib.rs}` · `cms/sdk/js/opendash.d.ts`
  - `cms/crates/opendash-server/src/{storage/{customers.rs,plugin_templates.rs,admin_extensions.rs,restore.rs,template_queries/bridge.rs},routes/{customer_auth.rs,dashboard.rs,public_csp.rs,extensions/{handlers.rs,api_handlers.rs,root_fallback.rs,response_fmt.rs,theme_layout.rs},plugin/settings_and_actions.rs},plugin/{package.rs,host_ops/{customer_ops.rs,template_ops.rs},js_runtime/bootstrap_sdk_ext.rs,manager/owner_action/actions.rs},template_sec/policy/trusted_loader.rs}`
  - `cms/admin/src/{api/plugins.ts,shell/{router.ts,AdminShellMenu.tsx,AdminShell.tsx},features/{plugins/{DeclarativePluginUi.tsx,PluginAdminPageView.tsx,usePluginPages.ts,PluginsPanel.tsx},editor/{PluginMetaboxPanel.tsx,metaboxHelpers.ts,PanelRegionRenderer.tsx,SingleEditWorkspace.tsx}}}`
  - Tests & E2E: `cms/crates/opendash-server/tests/plugin/{customer_accounts.rs,templates_override.rs,admin_ui_and_metabox.rs}` & `cms/scripts/open_plugin_ui_customer_templates_e2e.py`

---

## 2. Kết quả Kiểm chứng Thực tế (Tier 1 + Chrome Playwright E2E)

| Kiểm tra | Lệnh thực chạy | Kết quả | Chi tiết chính |
|---|---|---|---|
| **Standards & Guardrails (`1d1b6b5d8`)** | `python3 cms/scripts/check-standards.py && python3 cms/scripts/check-standards.py --self-test` | **PASS** | `0` vi phạm LOC/SQL/I-O/fetch; `43` mutation + `16` public Origin + `10` delegated CSRF self-tests PASS. |
| **Plans & Artifacts (`1d1b6b5d8`)** | `python3 cms/scripts/check-plans.py && python3 cms/scripts/check-plans.py --self-test && python3 .agents/scripts/check-agent-artifacts.py` | **PASS** | `13` plan fixtures + artifact hygiene PASS. |
| **Formatting & Diff (`1d1b6b5d8`)** | `cargo fmt --manifest-path cms/Cargo.toml --all --check && git diff --check` | **PASS** | Sạch `rustfmt` & whitespace. |
| **i18n Strict & Completeness (`1d1b6b5d8`)** | `node cms/scripts/check-i18n.mjs --strict && node --test cms/admin/scripts/test-i18n-completeness.mjs` | **PASS** | `candidates=16059`, `classified=263`, **`failures=0`**; `15/15` JS i18n tests PASS. |
| **Admin Typecheck, Build & Nav (`1d1b6b5d8`)** | `npm --prefix cms/admin run typecheck && npm --prefix cms/admin run build && npm --prefix cms/admin run test:nav` | **PASS** | `0` TS errors; Vite bundle thành công (`8.75s`); `test:nav` `7/7` PASS. |
| **Schema Budget `0076` (`1d1b6b5d8`)** | `cargo test ... storage::restore::budget_tests::compiled_schema_budget -- --nocapture` | **PASS** | `SCHEMA_BUDGET_USAGE objects=405 single_sql_bytes=5988 total_sql_bytes=175068` (`1 passed; 0 failed`). |
| **Rust Unit & Integration bị ảnh hưởng hậu merge (`1d1b6b5d8`)** | `cargo test --test i18n --test plugin` (`RUST_TEST_THREADS=1`) | **PASS** | `--test i18n` **`19/19`** (`112.19s`) · `--test plugin` **`38/38`** (`283.12s`; gồm `p3_customer_auth_isolation_crud_and_host_ops`, `p3_plugin_templates_three_tier_override_and_cpt_fallback`, `p3_admin_pages_csp_boundary_rbac_and_metabox_lifecycle`). |
| **Toàn bộ Workspace Rust (`c1ce567cc`, trước merge #692 vốn không sửa Rust)** | `cargo test --locked --workspace` + toàn bộ `tests/*.rs` (`16` targets, `RUST_TEST_THREADS=1`) | **PASS** | **`1,079 passed; 0 failed; 3 pre-existing ignored`**: `opendash-core` `225/225`, `opendash-plugin-sdk` `9/9`, `opendash-server` bin `516/516` (`2` ignored), `builder` `25/25`, `content` `54/54`, `i18n` `19/19`, `ops` `38/38`, `plugin` `38/38`, `plugin_egress_ssrf` `1/1`, `seo_authoring_foundation` `4/4`, `seo_mcp_proposals` `2/2`, `seo_mcp_transport` `4/4`, `seo_sitemap_consistency` `4/4`, `seo_sitemap_large_site` `3/3`, `site_media_seo` `25/25`, `theme` `112/112` (`1` ignored). |
| **Chrome Playwright E2E (`1d1b6b5d8`)** | `.venv-e2e/bin/python cms/scripts/open_plugin_ui_customer_templates_e2e.py` (trên binary `opendash` build sau merge `origin/main`) | **PASS** | `ok: true`, **`6/6` PASS**, `0` browser `pageerror`, `0` console errors: `plugin_install_and_enable`, `customer_auth_isolation_and_storefront`, `theme_template_override`, `admin_sidebar_and_iframe_page` (iframe `/api/p/*` POST dùng `window.__OD_ADMIN__.csrfToken`), `admin_declarative_plugin_page`, `cpt_metabox_create_handoff_and_db_save` (tạo mới CPT `product` chuyển `/edit` và lưu vào `od.db`). |

---

## 3. Giới hạn & Ghi chú Kiểm chứng

- Kiểm tra **Tier 2** (`python3 cms/scripts/run-tests.py --group all --release`) giữ theo lịch release batch sau đợt PR theo quy định trong [`AGENTS.md`](../../AGENTS.md) (`NOT RUN` trên Feature PR này).
- `node cms/scripts/codegraph-index-docs.mjs` hiện **`NOT RUN`** trên máy chạy phiên này do không có binary `codegraph-mcp` / `codegraph-server` trong `$PATH`.
- Đường dẫn `customer_sessions` được xác minh xóa sạch khi restore qua cả `storage::restore::budget_tests` lẫn bài test HTTP backup/restore trong `tests/plugin/customer_accounts.rs`.
- `plugin_egress_ssrf.rs` được đồng bộ ngưỡng `MAX_HTTP_BODY_BYTES` (`4 MiB` từ Package 2 `#691`) để toàn bộ workspace `--test` targets xanh hoàn toàn.
